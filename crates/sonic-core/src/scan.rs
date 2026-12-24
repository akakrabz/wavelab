//! Moving the target over time.

use std::f64::consts::TAU;

use crate::V3;

/// Path of the scanned target.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Scan {
    /// Target stays put.
    #[default]
    Off,
    /// Swing in x–z about the target.
    Sector { half_angle: f64 },
    /// Circle of this radius about the target.
    Circle { radius: f64 },
    /// Lines in x, stepping in y.
    Raster {
        width: f64,
        height: f64,
        lines: usize,
    },
}

/// Sector stops this far off axis.
const MAX_ANGLE: f64 = 85.0 * std::f64::consts::PI / 180.0;

impl Scan {
    /// Target at scan phase 0 to 1.
    pub fn at(&self, centre: V3, s: f64) -> V3 {
        let s = s.rem_euclid(1.0);
        match *self {
            Scan::Off => centre,
            Scan::Sector { half_angle } => {
                // 0→1→0 triangle
                let tri = 1.0 - (2.0 * s - 1.0).abs();
                let (r, lo, hi) = arc(centre, half_angle);
                let a = lo + (hi - lo) * tri;
                [r * a.sin(), centre[1], r * a.cos()]
            }
            Scan::Circle { radius } => [
                centre[0] + radius * (TAU * s).cos(),
                centre[1] + radius * (TAU * s).sin(),
                centre[2],
            ],
            Scan::Raster {
                width,
                height,
                lines,
            } => {
                let n = lines.max(1);
                let u = s * n as f64;
                let row = (u as usize).min(n - 1);
                let f = u - row as f64;
                let x = if row.is_multiple_of(2) { f } else { 1.0 - f } - 0.5;
                let y = if n > 1 {
                    row as f64 / (n - 1) as f64 - 0.5
                } else {
                    0.0
                };
                [centre[0] + width * x, centre[1] + height * y, centre[2]]
            }
        }
    }

    /// Distance driven per pass, metres.
    ///
    /// Raster line steps are jumps.
    pub fn path_length(&self, centre: V3) -> f64 {
        match *self {
            Scan::Off => 0.0,
            Scan::Sector { half_angle } => {
                let (r, lo, hi) = arc(centre, half_angle);
                2.0 * r * (hi - lo)
            }
            Scan::Circle { radius } => TAU * radius.abs(),
            Scan::Raster { width, lines, .. } => width.abs() * lines.max(1) as f64,
        }
    }

    /// Target speed for this pass time, m/s.
    pub fn speed(&self, centre: V3, pass_s: f64) -> f64 {
        self.path_length(centre) / pass_s.max(1e-12)
    }
}

/// Radius and end angles of a sector.
fn arc(centre: V3, half_angle: f64) -> (f64, f64, f64) {
    let r = centre[0].hypot(centre[2]);
    let mid = centre[0].atan2(centre[2]);
    (
        r,
        (mid - half_angle).clamp(-MAX_ANGLE, MAX_ANGLE),
        (mid + half_angle).clamp(-MAX_ANGLE, MAX_ANGLE),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{norm, sub};

    const C: V3 = [0.03, 0.01, 0.1];

    #[test]
    fn sector_swings_about_the_target() {
        let s = Scan::Sector { half_angle: 0.4 };
        // quarter pass is the middle
        for q in [0.25, 0.75] {
            assert!(norm(sub(s.at(C, q), C)) < 1e-12);
        }
        let angle = |p: V3| p[0].atan2(p[2]);
        let mid = angle(C);
        assert!((angle(s.at(C, 0.0)) - (mid - 0.4)).abs() < 1e-12);
        assert!((angle(s.at(C, 0.5)) - (mid + 0.4)).abs() < 1e-12);
        // never behind the array
        let wide = Scan::Sector { half_angle: 3.0 };
        for i in 0..100 {
            assert!(wide.at(C, i as f64 / 100.0)[2] > 0.0);
        }
    }

    #[test]
    fn paths_measure_as_stated() {
        for scan in [
            Scan::Sector { half_angle: 0.4 },
            Scan::Circle { radius: 0.02 },
            Scan::Raster {
                width: 0.04,
                height: 0.02,
                lines: 5,
            },
        ] {
            let n = 50_000;
            let len: f64 = (0..n)
                .map(|i| {
                    let s = |j: usize| (j as f64 + 0.5) / n as f64;
                    norm(sub(scan.at(C, s(i + 1)), scan.at(C, s(i))))
                })
                // drop line steps
                .filter(|d| *d < 1e-3)
                .sum();
            let want = scan.path_length(C);
            assert!((len / want - 1.0).abs() < 1e-3, "{scan:?} {len} {want}");
        }
    }

    #[test]
    fn raster_covers_its_box() {
        let r = Scan::Raster {
            width: 0.04,
            height: 0.02,
            lines: 5,
        };
        let a = r.at(C, 0.0);
        let b = r.at(C, 0.999_999);
        assert!((a[0] - C[0] + 0.02).abs() < 1e-9 && (a[1] - C[1] + 0.01).abs() < 1e-9);
        assert!((b[0] - C[0] - 0.02).abs() < 1e-5 && (b[1] - C[1] - 0.01).abs() < 1e-9);
    }
}
