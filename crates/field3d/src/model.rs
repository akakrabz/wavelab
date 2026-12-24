//! Emitter pose and the field-source interface.

use rf_core::{Antenna, ArrayAxis, Element, C64};

/// Complex vector phasor `[x, y, z]`.
pub type Phasor3 = [C64; 3];

/// Emitter position and orientation.
///
/// Local frame: Antennas tab (dipoles along z′).
/// Applied in order: roll about z′, tilt
/// toward +x about y, azimuth about z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Centre in wavelengths.
    pub position: [f64; 3],
    pub tilt_deg: f64,
    pub azimuth_deg: f64,
    pub roll_deg: f64,
}

impl Default for Pose {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            tilt_deg: 0.0,
            azimuth_deg: 0.0,
            roll_deg: 0.0,
        }
    }
}

impl Pose {
    /// Rotation `Rz(az)·Ry(tilt)·Rz(roll)`, rows.
    pub fn matrix(&self) -> [[f64; 3]; 3] {
        let (sa, ca) = self.azimuth_deg.to_radians().sin_cos();
        let (st, ct) = self.tilt_deg.to_radians().sin_cos();
        let (sr, cr) = self.roll_deg.to_radians().sin_cos();
        let rz = |s: f64, c: f64| [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]];
        let ry = [[ct, 0.0, st], [0.0, 1.0, 0.0], [-st, 0.0, ct]];
        mul(mul(rz(sa, ca), ry), rz(sr, cr))
    }

    /// Local direction to world.
    pub fn dir(&self, d: [f64; 3]) -> [f64; 3] {
        apply(&self.matrix(), d)
    }

    /// Local point to world.
    pub fn point(&self, p: [f64; 3]) -> [f64; 3] {
        let r = self.dir(p);
        [
            r[0] + self.position[0],
            r[1] + self.position[1],
            r[2] + self.position[2],
        ]
    }
}

fn mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut m = [[0.0; 3]; 3];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}

pub fn apply(m: &[[f64; 3]; 3], d: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| m[i][0] * d[0] + m[i][1] * d[1] + m[i][2] * d[2])
}

/// Shape of one radiator, for drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Isotropic point source.
    Point,
    /// Infinitesimal current element.
    Short,
    /// Thin wire of finite length.
    Wire,
}

/// One element in world coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElementGeom {
    pub centre: [f64; 3],
    /// Unit vector along the wire.
    pub axis: [f64; 3],
    /// Half length, wavelengths; 0 for points.
    pub half_len: f64,
    pub shape: Shape,
    /// Feed amplitude and phase.
    pub weight: C64,
}

/// Antenna elements placed by a pose.
pub fn place(ant: &Antenna, pose: &Pose) -> Vec<ElementGeom> {
    let arr = &ant.array;
    let axis = pose.dir([0.0, 0.0, 1.0]);
    let (shape, half_len) = match ant.element {
        Element::Isotropic => (Shape::Point, 0.0),
        Element::Hertzian => (Shape::Short, 0.0),
        Element::Dipole { len_wl } => (Shape::Wire, 0.5 * len_wl),
    };
    arr.weights()
        .iter()
        .zip(arr.positions())
        .enumerate()
        .map(|(i, (w, p))| {
            let local = match arr.axis {
                ArrayAxis::Z => [0.0, 0.0, p],
                ArrayAxis::X => [p, 0.0, 0.0],
            };
            ElementGeom {
                centre: pose.point(local),
                axis,
                half_len,
                shape,
                weight: C64::from_polar(*w, i as f64 * arr.phase),
            }
        })
        .collect()
}

/// Anything that radiates into the box.
///
/// Points in wavelengths, `e^{jωt}` phasors.
pub trait FieldSource {
    /// E and η·H at a point.
    ///
    /// `None` for a scalar-only emitter.
    fn eh(&self, p: [f64; 3]) -> Option<[Phasor3; 2]>;

    /// Scalar wave amplitude at a point.
    fn scalar(&self, p: [f64; 3]) -> C64;

    /// E at many points, no H.
    ///
    /// False, untouched, for a scalar-only emitter.
    fn fill_e(&self, p: &[[f64; 3]], e: &mut [Phasor3]) -> bool {
        for (p, e) in p.iter().zip(e) {
            let Some([v, _]) = self.eh(*p) else {
                return false;
            };
            *e = v;
        }
        true
    }

    /// E and η·H at many points.
    fn fill_eh(&self, p: &[[f64; 3]], e: &mut [Phasor3], h: &mut [Phasor3]) -> bool {
        for ((p, e), h) in p.iter().zip(e).zip(h) {
            let Some(f) = self.eh(*p) else {
                return false;
            };
            [*e, *h] = f;
        }
        true
    }

    /// Radiators, for drawing.
    fn elements(&self) -> &[ElementGeom];

    /// Within `tol` wavelengths of a conductor.
    fn near_wire(&self, p: [f64; 3], tol: f64) -> bool;

    /// Few words on the field model.
    fn model(&self) -> &'static str;
}

/// Distance from `p` to a segment.
pub fn segment_distance(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let ll = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    let t = if ll > 0.0 {
        ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / ll).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let d = [ap[0] - t * ab[0], ap[1] - t * ab[1], ap[2] - t * ab[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Plain words for an antenna.
///
/// E.g. "8 half-wave dipoles, …".
pub fn describe(ant: &Antenna) -> String {
    let n = ant.array.n.max(1);
    let plural = if n > 1 { "s" } else { "" };
    let element = match ant.element {
        Element::Isotropic => format!("isotropic source{plural}"),
        Element::Hertzian => format!("Hertzian dipole{plural}"),
        Element::Dipole { len_wl } if (len_wl - 0.5).abs() < 1e-9 => {
            format!("half-wave dipole{plural}")
        }
        Element::Dipole { len_wl } if (len_wl - 1.0).abs() < 1e-9 => {
            format!("full-wave dipole{plural}")
        }
        Element::Dipole { len_wl } => format!("{} λ dipole{plural}", trim(len_wl, 2)),
    };
    if n == 1 {
        let mut s = element;
        if let Some(c) = s.get_mut(0..1) {
            c.make_ascii_uppercase();
        }
        return s;
    }
    let arr = &ant.array;
    let mut s = format!(
        "{n} {element}, d = {} λ, α = {}°",
        trim(arr.spacing_wl, 3),
        trim(arr.phase.to_degrees(), 1)
    );
    if arr.axis == ArrayAxis::Z {
        s.push_str(", collinear");
    }
    if arr.taper == rf_core::Taper::Binomial {
        s.push_str(", binomial");
    }
    s
}

/// Few decimals, no trailing zeros.
fn trim(x: f64, decimals: usize) -> String {
    let s = format!("{x:.decimals$}");
    let s = if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    };
    let s = if s == "-0" { "0".to_owned() } else { s };
    s.replace('-', "−")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rf_core::{LinearArray, Taper};

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-12)
    }

    #[test]
    fn pose_convention() {
        let mut p = Pose::default();
        assert!(close(p.dir([0.0, 0.0, 1.0]), [0.0, 0.0, 1.0]));
        // tilt leans z′ toward +x
        p.tilt_deg = 90.0;
        assert!(close(p.dir([0.0, 0.0, 1.0]), [1.0, 0.0, 0.0]));
        // azimuth then swings it to +y
        p.azimuth_deg = 90.0;
        assert!(close(p.dir([0.0, 0.0, 1.0]), [0.0, 1.0, 0.0]));
        // roll spins x′ about z′ first
        let q = Pose {
            roll_deg: 90.0,
            ..Default::default()
        };
        assert!(close(q.dir([1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]));
        let m = Pose {
            position: [1.0, 2.0, 3.0],
            tilt_deg: 33.0,
            azimuth_deg: -70.0,
            roll_deg: 12.0,
        };
        // rotation keeps lengths
        let d = m.dir([0.3, -0.4, 1.2]);
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        assert!((l - 1.3).abs() < 1e-12);
        assert!(close(m.point([0.0; 3]), [1.0, 2.0, 3.0]));
    }

    #[test]
    fn placed_elements() {
        let ant = Antenna {
            element: Element::Dipole { len_wl: 0.5 },
            array: LinearArray {
                n: 3,
                spacing_wl: 0.5,
                phase: -std::f64::consts::FRAC_PI_2,
                axis: ArrayAxis::X,
                taper: Taper::Uniform,
            },
        };
        let pose = Pose {
            azimuth_deg: 90.0,
            ..Default::default()
        };
        let e = place(&ant, &pose);
        assert_eq!(e.len(), 3);
        assert!(close(e[0].centre, [0.0, -0.5, 0.0]));
        assert_eq!(e[1].half_len, 0.25);
        assert!((e[2].weight.arg() + std::f64::consts::PI).abs() < 1e-12);
    }

    #[test]
    fn words() {
        let mut ant = Antenna::single(Element::Dipole { len_wl: 0.5 });
        assert_eq!(describe(&ant), "Half-wave dipole");
        ant.array = LinearArray {
            n: 8,
            spacing_wl: 0.5,
            phase: -std::f64::consts::FRAC_PI_2,
            axis: ArrayAxis::X,
            taper: Taper::Uniform,
        };
        assert_eq!(describe(&ant), "8 half-wave dipoles, d = 0.5 λ, α = −90°");
        ant.element = Element::Dipole { len_wl: 0.75 };
        assert!(describe(&ant).starts_with("8 0.75 λ dipoles"));
        assert_eq!(
            describe(&Antenna::single(Element::Isotropic)),
            "Isotropic source"
        );
    }

    #[test]
    fn distance_to_segment() {
        let (a, b) = ([0.0, 0.0, -1.0], [0.0, 0.0, 1.0]);
        assert!((segment_distance([0.5, 0.0, 0.3], a, b) - 0.5).abs() < 1e-12);
        assert!((segment_distance([0.0, 0.0, 3.0], a, b) - 2.0).abs() < 1e-12);
        assert!((segment_distance([0.0, 1.0, 0.0], a, a) - 1.0_f64.hypot(1.0)).abs() < 1e-12);
    }
}
