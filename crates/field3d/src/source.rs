//! Field models behind the tab.
//!
//! `ExactSource`: closed forms from rf-core.
//! Tests cross-check it with Hertzian segments.

use rf_core::{Antenna, Element, Emitter, NearField, Sources, C0, C64, ETA0};
use std::f64::consts::TAU;
use std::rc::Rc;

use crate::model::{place, ElementGeom, FieldSource, Phasor3, Pose};

/// The field source the tab uses.
pub fn make_source(ant: &Antenna, pose: &Pose) -> Rc<dyn FieldSource> {
    Rc::new(ExactSource::new(ant, pose))
}

/// Placed elements: scalar wave, wire test.
struct Layout {
    geom: Vec<ElementGeom>,
    waves: Sources,
    pose: rf_core::Pose,
    /// Unit vector along the array.
    along: [f64; 3],
    spacing: f64,
}

impl Layout {
    fn new(ant: &Antenna, pose: &Pose) -> Self {
        Self {
            geom: place(ant, pose),
            waves: ant.sources(),
            pose: rf_core::Pose::from_angles(
                pose.position,
                pose.tilt_deg.to_radians(),
                pose.azimuth_deg.to_radians(),
                pose.roll_deg.to_radians(),
            ),
            along: ant.array.axis.along(1.0),
            spacing: ant.array.spacing_wl,
        }
    }

    fn scalar(&self, p: [f64; 3]) -> C64 {
        self.waves.phasor(self.pose.to_local(p))
    }

    /// Only the nearest element can count.
    fn near_wire(&self, p: [f64; 3], tol: f64) -> bool {
        let Some(first) = self.geom.first() else {
            return false;
        };
        let q = self.pose.to_local(p);
        let u = self.along;
        // elements sit evenly about the centre
        let mid = 0.5 * (self.geom.len() - 1) as f64;
        let t = q[0] * u[0] + q[2] * u[2];
        let i = (t / self.spacing + mid + 0.5).clamp(0.0, 2.0 * mid + 0.5);
        let at = (i.trunc() - mid) * self.spacing;
        let (dx, dz) = (q[0] - at * u[0], q[2] - at * u[2]);
        // past the wire's end, if so
        let dz = (dz.abs() - first.half_len).max(0.0);
        dx * dx + q[1] * q[1] + dz * dz < tol * tol
    }
}

/// Closed-form fields from `rf_core::nearfield`.
///
/// Far `|E|·r` equals the Antennas-tab pattern.
pub struct ExactSource {
    element: Element,
    layout: Layout,
    field: NearField,
}

impl ExactSource {
    pub fn new(ant: &Antenna, pose: &Pose) -> Self {
        // λ = 1 m: metres are wavelengths
        let short_len_wl = 0.01;
        let amps = match ant.element {
            // far |E|·r = 1 broadside
            Element::Hertzian => 2.0 / (ETA0 * short_len_wl),
            // far |E|·r = F(θ)
            _ => TAU / ETA0,
        };
        let layout = Layout::new(ant, pose);
        let em = Emitter {
            antenna: *ant,
            current: C64::new(amps, 0.0),
            short_len_wl,
            freq_hz: C0,
            pose: layout.pose,
        };
        Self {
            element: ant.element,
            layout,
            field: NearField::new(&em),
        }
    }
}

impl FieldSource for ExactSource {
    fn eh(&self, p: [f64; 3]) -> Option<[Phasor3; 2]> {
        let (e, h) = self.field.eh(p)?;
        Some([e, h.map(|c| c * ETA0)])
    }

    fn fill_e(&self, p: &[[f64; 3]], e: &mut [Phasor3]) -> bool {
        self.field.fill(p, e, None)
    }

    fn fill_eh(&self, p: &[[f64; 3]], e: &mut [Phasor3], h: &mut [Phasor3]) -> bool {
        let ok = self.field.fill(p, e, Some(h));
        if ok {
            h.iter_mut().flatten().for_each(|c| *c *= ETA0);
        }
        ok
    }

    fn scalar(&self, p: [f64; 3]) -> C64 {
        self.layout.scalar(p)
    }

    fn elements(&self) -> &[ElementGeom] {
        &self.layout.geom
    }

    fn near_wire(&self, p: [f64; 3], tol: f64) -> bool {
        self.layout.near_wire(p, tol)
    }

    fn model(&self) -> &'static str {
        match self.element {
            Element::Isotropic => "scalar spherical waves (no vector field)",
            Element::Hertzian => "exact Hertzian dipole fields",
            Element::Dipole { .. } => "exact fields of the assumed sinusoidal current",
        }
    }
}

/// Independent check: Hertzian segments, summed.
#[cfg(test)]
mod segments {
    use super::*;
    use crate::model::Shape;
    use std::f64::consts::PI;

    /// Short current element with its weight.
    struct Seg {
        at: [f64; 3],
        dir: [f64; 3],
        /// Includes (k/2)·I·Δℓ and the feed.
        amp: C64,
    }

    pub struct SimpleSource {
        layout: Layout,
        segs: Vec<Seg>,
    }

    impl SimpleSource {
        pub fn new(ant: &Antenna, pose: &Pose) -> Self {
            let layout = Layout::new(ant, pose);
            let mut segs = Vec::new();
            for g in &layout.geom {
                match g.shape {
                    Shape::Point => {}
                    // unit far field broadside
                    Shape::Short => segs.push(Seg {
                        at: g.centre,
                        dir: g.axis,
                        amp: g.weight,
                    }),
                    Shape::Wire => {
                        let len = 2.0 * g.half_len;
                        let m = ((len / 0.04).ceil() as usize).clamp(6, 80);
                        let dl = len / m as f64;
                        for s in 0..m {
                            let z = -g.half_len + (s as f64 + 0.5) * dl;
                            // I(z) = sin k(L/2 − |z|)
                            let i = (TAU * (g.half_len - z.abs())).sin();
                            segs.push(Seg {
                                at: [0, 1, 2].map(|k| g.centre[k] + z * g.axis[k]),
                                dir: g.axis,
                                amp: g.weight * (PI * i * dl),
                            });
                        }
                    }
                }
            }
            Self { layout, segs }
        }
    }

    /// Exact fields of one Hertzian segment.
    ///
    /// Unit `amp`: far |E|·r = 1 broadside;
    /// returns η·H.
    fn hertzian(seg: &Seg, p: [f64; 3], e: &mut Phasor3, h: &mut Phasor3) {
        let d = [p[0] - seg.at[0], p[1] - seg.at[1], p[2] - seg.at[2]];
        let r = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
        let n = [d[0] / r, d[1] / r, d[2] / r];
        let u = seg.dir;
        let nu = n[0] * u[0] + n[1] * u[1] + n[2] * u[2];
        let kr = TAU * r;
        let inv = 1.0 / kr;
        // 1/(jkr) = −j/kr
        let a = C64::new(1.0 - inv * inv, -inv);
        let b = C64::new(-inv * inv, -inv) * 2.0;
        let c = C64::new(1.0, -inv);
        let g = seg.amp * C64::from_polar(1.0 / r, -kr);
        let ge = g * C64::new(0.0, -1.0);
        let gh = g * C64::new(0.0, 1.0);
        let cross = [
            u[1] * n[2] - u[2] * n[1],
            u[2] * n[0] - u[0] * n[2],
            u[0] * n[1] - u[1] * n[0],
        ];
        for k in 0..3 {
            let perp = u[k] - n[k] * nu;
            e[k] += ge * (a * perp - b * (n[k] * nu));
            h[k] += gh * c * cross[k];
        }
    }

    impl FieldSource for SimpleSource {
        fn eh(&self, p: [f64; 3]) -> Option<[Phasor3; 2]> {
            if self.segs.is_empty() {
                return None;
            }
            let z = C64::new(0.0, 0.0);
            let (mut e, mut h) = ([z; 3], [z; 3]);
            for s in &self.segs {
                hertzian(s, p, &mut e, &mut h);
            }
            Some([e, h])
        }

        fn scalar(&self, p: [f64; 3]) -> C64 {
            self.layout.scalar(p)
        }

        fn elements(&self) -> &[ElementGeom] {
            &self.layout.geom
        }

        fn near_wire(&self, p: [f64; 3], tol: f64) -> bool {
            self.layout.near_wire(p, tol)
        }

        fn model(&self) -> &'static str {
            "Hertzian segments"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::segments::SimpleSource;
    use super::*;
    use crate::model::segment_distance;
    use rf_core::{ArrayAxis, LinearArray, Taper};

    fn mag(v: &Phasor3) -> f64 {
        v.iter().map(|c| c.norm_sqr()).sum::<f64>().sqrt()
    }

    #[test]
    fn hertzian_far_field_is_transverse() {
        let s = SimpleSource::new(&Antenna::single(Element::Hertzian), &Pose::default());
        let r = 40.0;
        let [e, h] = s.eh([r, 0.0, 0.0]).unwrap();
        // |E|·r → 1 and η|H| = |E|
        assert!((mag(&e) * r - 1.0).abs() < 1e-3);
        assert!((mag(&h) - mag(&e)).abs() < 1e-3 * mag(&e));
        assert!(e[0].norm() < 1e-3 * mag(&e), "no radial part far out");
        assert!(e[2].norm() > 0.99 * mag(&e));
        // S = ½E×H* points outward
        let sx = (e[1] * h[2].conj() - e[2] * h[1].conj()).re;
        assert!(sx > 0.0);
        // on the axis: no far field
        let [e, _] = s.eh([0.0, 0.0, r]).unwrap();
        assert!(mag(&e) * r < 1e-2);
    }

    #[test]
    fn hertzian_near_field_is_quasi_static() {
        // r ≪ λ: quasi-static dipole shape
        let s = SimpleSource::new(&Antenna::single(Element::Hertzian), &Pose::default());
        let r = 0.01;
        let [ax, _] = s.eh([0.0, 0.0, r]).unwrap();
        let [side, _] = s.eh([r, 0.0, 0.0]).unwrap();
        let ratio = mag(&ax) / mag(&side);
        assert!((ratio - 2.0).abs() < 1e-2, "{ratio}");
    }

    #[test]
    fn half_wave_matches_far_pattern() {
        let ant = Antenna::single(Element::Dipole { len_wl: 0.5 });
        let s = SimpleSource::new(&ant, &Pose::default());
        let r = 60.0;
        for th in [30f64, 60.0, 90.0] {
            let t = th.to_radians();
            let [e, _] = s.eh([r * t.sin(), 0.0, r * t.cos()]).unwrap();
            let want = ant.element.field(t).abs();
            assert!(
                (mag(&e) * r - want).abs() < 0.01,
                "{th}: {} vs {want}",
                mag(&e) * r
            );
        }
    }

    #[test]
    fn array_beam_follows_phase() {
        let ant = Antenna {
            element: Element::Hertzian,
            array: LinearArray {
                n: 2,
                spacing_wl: 0.25,
                phase: -std::f64::consts::FRAC_PI_2,
                axis: ArrayAxis::X,
                taper: Taper::Uniform,
            },
        };
        let s = SimpleSource::new(&ant, &Pose::default());
        let [fwd, _] = s.eh([30.0, 0.0, 0.0]).unwrap();
        let [back, _] = s.eh([-30.0, 0.0, 0.0]).unwrap();
        // cardioid: beam +x, null −x
        assert!(mag(&back) < 1e-2 * mag(&fwd));
        assert!(s.scalar([-30.0, 0.0, 0.0]).norm() < 1e-2 * s.scalar([30.0, 0.0, 0.0]).norm());
    }

    #[test]
    fn isotropic_is_scalar_and_wires_are_found() {
        let s = SimpleSource::new(&Antenna::single(Element::Isotropic), &Pose::default());
        assert!(s.eh([1.0, 0.0, 0.0]).is_none());
        assert!((s.scalar([2.0, 0.0, 0.0]).norm() - 0.5).abs() < 1e-12);
        let pose = Pose {
            position: [1.0, 0.0, 0.0],
            tilt_deg: 90.0,
            ..Default::default()
        };
        let d = SimpleSource::new(&Antenna::single(Element::Dipole { len_wl: 0.5 }), &pose);
        // tilted 90°: wire along x
        assert!(d.near_wire([1.2, 0.0, 0.0], 0.01));
        assert!(!d.near_wire([1.0, 0.0, 0.2], 0.01));
    }

    #[test]
    fn exact_agrees_with_segments() {
        let ant = Antenna {
            element: Element::Dipole { len_wl: 0.5 },
            array: LinearArray {
                n: 4,
                spacing_wl: 0.5,
                phase: -1.0,
                axis: ArrayAxis::X,
                taper: Taper::Uniform,
            },
        };
        let pose = Pose {
            position: [0.3, -0.2, 0.1],
            tilt_deg: 35.0,
            azimuth_deg: 110.0,
            roll_deg: 20.0,
        };
        let exact = ExactSource::new(&ant, &pose);
        let seg = SimpleSource::new(&ant, &pose);
        for p in [[1.3, 0.4, -0.7], [-2.0, 1.5, 3.0], [0.6, 0.6, 0.6]] {
            let [e1, h1] = exact.eh(p).unwrap();
            let [e2, h2] = seg.eh(p).unwrap();
            for k in 0..3 {
                assert!((e1[k] - e2[k]).norm() < 5e-3 * mag(&e2), "E {p:?}");
                assert!((h1[k] - h2[k]).norm() < 5e-3 * mag(&h2), "H {p:?}");
            }
        }
        // single Hertzian: identical models
        let ant = Antenna::single(Element::Hertzian);
        let exact = ExactSource::new(&ant, &pose);
        let seg = SimpleSource::new(&ant, &pose);
        let p = [0.9, 0.2, 0.4];
        let ([e1, _], [e2, _]) = (exact.eh(p).unwrap(), seg.eh(p).unwrap());
        for k in 0..3 {
            assert!((e1[k] - e2[k]).norm() < 1e-9 * mag(&e2));
        }
    }

    #[test]
    fn wire_test_matches_every_element() {
        for (axis, n, element) in [
            (ArrayAxis::X, 5, Element::Dipole { len_wl: 0.5 }),
            (ArrayAxis::Z, 4, Element::Dipole { len_wl: 0.9 }),
            (ArrayAxis::Z, 1, Element::Hertzian),
        ] {
            let ant = Antenna {
                element,
                array: LinearArray {
                    n,
                    spacing_wl: 0.4,
                    phase: 0.0,
                    axis,
                    taper: Taper::Uniform,
                },
            };
            let pose = Pose {
                position: [0.3, -0.2, 0.1],
                tilt_deg: 35.0,
                azimuth_deg: 110.0,
                roll_deg: 20.0,
            };
            let src = make_source(&ant, &pose);
            let (mut near, mut far) = (0, 0);
            for i in 0..8000 {
                let at = |k: usize| ((i / k) % 20) as f64 * 0.13 - 1.24;
                let p = [at(1), at(20), at(400)];
                let want = src.elements().iter().any(|g| {
                    let end = |s: f64| [0, 1, 2].map(|k| g.centre[k] + s * g.half_len * g.axis[k]);
                    segment_distance(p, end(-1.0), end(1.0)) < 0.15
                });
                assert_eq!(src.near_wire(p, 0.15), want, "{axis:?} {p:?}");
                *if want { &mut near } else { &mut far } += 1;
            }
            assert!(near > 5 && far > 5);
        }
    }

    /// Mean CPU ms per call: load-proof.
    fn cpu_ms(f: &mut dyn FnMut()) -> f64 {
        let now = || {
            let s = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
            let ns = s.split(' ').next().and_then(|v| v.parse::<f64>().ok());
            ns.unwrap_or(0.0) * 1e-6
        };
        f();
        let (t0, mut runs) = (now(), 0);
        while now() - t0 < 150.0 && runs < 20_000 {
            (0..8).for_each(|_| f());
            runs += 8;
        }
        (now() - t0) / runs as f64
    }

    #[test]
    #[ignore = "timing report, run by hand"]
    fn slice_times() {
        use std::hint::black_box;
        let ant = Antenna {
            element: Element::Dipole { len_wl: 0.5 },
            array: LinearArray {
                n: 8,
                spacing_wl: 0.5,
                phase: -1.5,
                axis: ArrayAxis::X,
                taper: Taper::Uniform,
            },
        };
        let build = cpu_ms(&mut || {
            black_box(make_source(&ant, &Pose::default()));
        });
        let src = make_source(&ant, &Pose::default());
        let n = 144;
        let at = |i: usize| (i as f64 - 71.5) / 71.5 * 5.0;
        let pts: Vec<_> = (0..n * n).map(|i| [at(i % n), at(i / n), 0.0]).collect();
        let eh = cpu_ms(&mut || {
            for p in &pts {
                black_box(src.eh(*p));
            }
        });
        let scalar = cpu_ms(&mut || {
            for p in &pts {
                black_box(src.scalar(*p));
            }
        });
        let wire = cpu_ms(&mut || {
            for p in &pts {
                black_box(src.near_wire(*p, 0.08));
            }
        });
        println!("144²: eh {eh:.2}  scalar {scalar:.2}  near_wire {wire:.2}  build {build:.3} ms");
    }
}
