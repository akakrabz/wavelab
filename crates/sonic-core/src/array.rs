//! Transducers and how they are laid out.

use crate::V3;

/// Closest pair in a unit sunflower.
const SPIRAL_GAP: f64 = 1.546_034;

/// Element positions in the plane z=0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Layout {
    /// Along x.
    Line {
        n: usize,
    },
    Grid {
        nx: usize,
        ny: usize,
    },
    /// Hexagonal rings around a centre element.
    Hex {
        rings: usize,
    },
    /// Sunflower: raised side-lobe floor instead.
    ///
    /// Grating lobes smear out, not vanish.
    Spiral {
        n: usize,
    },
}

impl Layout {
    pub fn len(&self) -> usize {
        match *self {
            Layout::Line { n } | Layout::Spiral { n } => n,
            Layout::Grid { nx, ny } => nx * ny,
            Layout::Hex { rings } => 1 + 3 * rings * (rings + 1),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Centres, metres, about the origin.
    ///
    /// No two are closer than `pitch`.
    pub fn positions(&self, pitch: f64) -> Vec<V3> {
        let mid = |i: usize, n: usize| i as f64 - (n as f64 - 1.0) / 2.0;
        match *self {
            Layout::Line { n } => (0..n).map(|i| [mid(i, n) * pitch, 0.0, 0.0]).collect(),
            Layout::Grid { nx, ny } => (0..ny)
                .flat_map(|j| (0..nx).map(move |i| (i, j)))
                .map(|(i, j)| [mid(i, nx) * pitch, mid(j, ny) * pitch, 0.0])
                .collect(),
            Layout::Hex { rings } => {
                let r = rings as i64;
                let mut out = Vec::with_capacity(self.len());
                for b in -r..=r {
                    for a in -r..=r {
                        if (a + b).abs() <= r {
                            let x = a as f64 + 0.5 * b as f64;
                            let y = b as f64 * 0.75f64.sqrt();
                            out.push([x * pitch, y * pitch, 0.0]);
                        }
                    }
                }
                out
            }
            Layout::Spiral { n } => {
                // closest pair, 0 and 3: pitch apart
                let step = pitch / SPIRAL_GAP;
                let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
                (0..n)
                    .map(|i| {
                        let r = step * (i as f64 + 0.5).sqrt();
                        let t = golden * i as f64;
                        [r * t.cos(), r * t.sin(), 0.0]
                    })
                    .collect()
            }
        }
    }
}

/// An array of identical round transducers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArraySpec {
    pub layout: Layout,
    /// Wanted centre-to-centre distance, metres.
    pub pitch: f64,
    /// Radiating radius, metres.
    pub radius: f64,
    pub freq_hz: f64,
    /// On-axis pressure amplitude at 1 m, Pa.
    ///
    /// 2.7: 40 kHz transducer, 16 V square.
    pub source_pa_m: f64,
}

impl Default for ArraySpec {
    /// 8×8 of 10 mm, 40 kHz.
    fn default() -> Self {
        Self {
            layout: Layout::Grid { nx: 8, ny: 8 },
            pitch: 10.0e-3,
            radius: 4.5e-3,
            freq_hz: 40.0e3,
            source_pa_m: 2.7,
        }
    }
}

/// Source strength per drive volt, Pa·m/Vpp.
///
/// Peak; 10 mm, 40 kHz, square drive.
pub const PA_M_PER_VPP: f64 = 0.17;

/// `source_pa_m` from a square drive's Vpp.
///
/// Linear; real parts fall short.
pub fn source_from_vpp(vpp: f64) -> f64 {
    PA_M_PER_VPP * vpp.max(0.0)
}

impl ArraySpec {
    /// Pitch used: elements cannot overlap.
    pub fn spacing(&self) -> f64 {
        self.pitch.max(2.0 * self.radius)
    }

    /// Wanted pitch would overlap elements.
    pub fn too_tight(&self) -> bool {
        self.pitch < 2.0 * self.radius * (1.0 - 1e-9)
    }

    pub fn positions(&self) -> Vec<V3> {
        self.layout.positions(self.spacing())
    }

    /// Diameter of the enclosing circle, metres.
    pub fn aperture(&self) -> f64 {
        let far = self
            .positions()
            .iter()
            .map(|p| p[0].hypot(p[1]))
            .fold(0.0, f64::max);
        2.0 * (far + self.radius)
    }

    /// Outline width in x and y.
    pub fn extent(&self) -> [f64; 2] {
        let span = |axis: usize| {
            let (lo, hi) = self.positions().iter().fold((0.0f64, 0.0f64), |(l, h), p| {
                (l.min(p[axis]), h.max(p[axis]))
            });
            hi - lo + 2.0 * self.radius
        };
        [span(0), span(1)]
    }

    /// Radiating share of the outline circle.
    pub fn fill(&self) -> f64 {
        self.layout.len() as f64 * (2.0 * self.radius / self.aperture()).powi(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{norm, sub};

    fn gap(p: &[V3]) -> f64 {
        let mut best = f64::MAX;
        for i in 0..p.len() {
            for j in 0..i {
                best = best.min(norm(sub(p[i], p[j])));
            }
        }
        best
    }

    const ALL: [Layout; 5] = [
        Layout::Line { n: 9 },
        Layout::Grid { nx: 8, ny: 5 },
        Layout::Hex { rings: 4 },
        Layout::Spiral { n: 4 },
        Layout::Spiral { n: 256 },
    ];

    #[test]
    fn closest_pair_is_the_pitch() {
        for l in ALL {
            let p = l.positions(0.01);
            assert_eq!(p.len(), l.len());
            let g = gap(&p);
            assert!((g - 0.01).abs() < 1e-8, "{l:?}: {g}");
        }
    }

    #[test]
    fn elements_never_overlap() {
        for layout in ALL {
            let s = ArraySpec {
                layout,
                pitch: 5e-3,
                radius: 4.5e-3,
                ..Default::default()
            };
            assert!(s.too_tight());
            assert!(gap(&s.positions()) > 2.0 * s.radius - 1e-9);
        }
        assert!(!ArraySpec::default().too_tight());
    }

    #[test]
    fn regular_layouts_are_centred() {
        for l in &ALL[..3] {
            let p = l.positions(0.01);
            for axis in 0..2 {
                let mean = p.iter().map(|q| q[axis]).sum::<f64>();
                assert!(mean.abs() < 1e-12, "{l:?}");
            }
        }
    }

    #[test]
    fn default_outline() {
        let s = ArraySpec::default();
        let [w, h] = s.extent();
        assert!((w - 0.079).abs() < 1e-12 && (h - 0.079).abs() < 1e-12);
        let diag = 0.07 * 2f64.sqrt() + 0.009;
        assert!((s.aperture() - diag).abs() < 1e-12);
        assert!(s.fill() < 1.0);
        // default level is 16 Vpp
        assert!((source_from_vpp(16.0) - s.source_pa_m).abs() < 0.03);
    }
}
