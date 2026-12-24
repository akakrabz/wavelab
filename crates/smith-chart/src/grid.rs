//! Adaptive Smith-chart grid, no GUI types.
//!
//! Lines stay where neighbours are `min_px` apart:
//! |dΓ/dz| = 2 / ((1+r)² + x²).

use rf_core::{gamma_to_z, z_to_gamma, C64};
use std::f64::consts::{PI, TAU};

/// Circular arc: `center + radius·e^{jθ}`.
#[derive(Clone, Copy, Debug)]
pub struct Arc {
    pub center: C64,
    pub radius: f64,
    pub start: f64,
    /// Signed sweep in radians.
    pub sweep: f64,
}

impl Arc {
    pub fn full(center: C64, radius: f64) -> Self {
        Self {
            center,
            radius,
            start: 0.0,
            sweep: TAU,
        }
    }

    /// Point at parameter `t` in 0..=1.
    pub fn at(&self, t: f64) -> C64 {
        self.center + C64::from_polar(self.radius, self.start + self.sweep * t)
    }

    /// Image under Γ → −Γ (admittance chart).
    pub fn mirrored(&self) -> Self {
        Self {
            center: -self.center,
            start: self.start + PI,
            ..*self
        }
    }

    /// Circle about the origin: constant |Γ|.
    pub fn swr_circle(mag: f64) -> Self {
        Self::full(C64::new(0.0, 0.0), mag)
    }

    /// SWR-circle travel, `d` toward generator.
    pub fn travel(from: C64, d_lambda: f64) -> Self {
        Self {
            center: C64::new(0.0, 0.0),
            radius: from.norm(),
            start: from.arg(),
            sweep: -4.0 * PI * d_lambda,
        }
    }
}

/// Whole constant-resistance circle.
pub fn r_circle(r: f64) -> Arc {
    Arc::full(C64::new(r / (1.0 + r), 0.0), 1.0 / (1.0 + r))
}

/// Constant-resistance circle for |x| ≤ `x_max`.
pub fn r_arc(r: f64, x_max: f64) -> Arc {
    let c = C64::new(r / (1.0 + r), 0.0);
    let end = z_to_gamma(C64::new(r, x_max)) - c;
    let phi = end.arg();
    Arc {
        center: c,
        radius: 1.0 / (1.0 + r),
        start: phi,
        sweep: TAU - 2.0 * phi,
    }
}

/// Constant-reactance arc, r from 0 to `r_max`.
///
/// `None` runs to Γ = 1.
pub fn x_arc(x: f64, r_max: Option<f64>) -> Arc {
    let c = C64::new(1.0, 1.0 / x);
    let a0 = (z_to_gamma(C64::new(0.0, x)) - c).arg();
    let a1 = match r_max {
        Some(r) => (z_to_gamma(C64::new(r, x)) - c).arg(),
        None => -x.signum() * PI / 2.0,
    };
    Arc {
        center: c,
        radius: 1.0 / x.abs(),
        start: a0,
        sweep: wrap_pi(a1 - a0),
    }
}

fn wrap_pi(a: f64) -> f64 {
    let mut a = a % TAU;
    if a > PI {
        a -= TAU;
    } else if a < -PI {
        a += TAU;
    }
    a
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Resistance,
    Reactance,
}

/// One grid line, ready to draw.
#[derive(Clone, Copy, Debug)]
pub struct GridLine {
    pub family: Family,
    /// r, or signed x.
    pub value: f64,
    pub arc: Arc,
    /// 0 just appearing, 1 established.
    pub strength: f32,
    /// Value step of this line's tier.
    pub step: f64,
    /// Natural label spot: axis or rim.
    pub anchor: C64,
    /// Neighbours at the anchor are far enough.
    pub label_at_anchor: bool,
}

impl GridLine {
    /// Screen spacing to neighbours at `z`.
    pub fn spacing_at(&self, z: C64, scale: f64) -> f64 {
        2.0 * self.step * scale / ((1.0 + z.re) * (1.0 + z.re) + z.im * z.im)
    }
}

/// Inputs for [`build`].
#[derive(Clone, Copy, Debug)]
pub struct GridParams {
    /// Pixels per unit of Γ.
    pub scale: f64,
    /// Minimum spacing between neighbours.
    pub min_px: f64,
    /// Spacing needed before a line is labelled.
    pub label_px: f64,
    /// Visible Γ rectangle (min, max), if known.
    pub window: Option<(C64, C64)>,
}

/// Value steps; each divides the next.
const STEPS: [f64; 15] = [
    1e-4, 2e-4, 1e-3, 2e-3, 1e-2, 2e-2, 0.1, 0.2, 1.0, 2.0, 10.0, 20.0, 100.0, 200.0, 1000.0,
];
const MAX_PER_STEP: i64 = 4000;

/// Build the impedance grid for one frame.
///
/// Excludes unit circle and real axis.
pub fn build(p: &GridParams) -> Vec<GridLine> {
    let mut out = Vec::new();
    let Some(b) = Bounds::of(p.window) else {
        return out;
    };
    for k in 0..STEPS.len() {
        let s = STEPS[k];
        let q = if k + 1 < STEPS.len() {
            (STEPS[k + 1] / s).round() as i64
        } else {
            5
        };
        let s_up = s * q as f64;
        // (1+r)² + x² must stay below this
        let budget = 2.0 * s * p.scale / p.min_px;
        if budget <= 1.0 {
            continue;
        }

        // constant-resistance circles
        let v_max = budget.sqrt() - 1.0;
        let n0 = ((b.r.0 / s).ceil() as i64).max(1);
        let n1 = ((b.r.1.min(v_max) / s).floor() as i64).min(n0 + MAX_PER_STEP);
        for n in n0..=n1 {
            if n % q == 0 {
                continue;
            }
            let v = n as f64 * s;
            let room = budget - (1.0 + v) * (1.0 + v);
            if room <= 0.0 {
                break;
            }
            let xm = snap(room.sqrt(), s, s_up);
            if xm <= 0.0 || b.x.0 > xm || b.x.1 < -xm {
                continue;
            }
            let spacing = 2.0 * s * p.scale / ((1.0 + v) * (1.0 + v));
            out.push(GridLine {
                family: Family::Resistance,
                value: v,
                arc: r_arc(v, xm),
                strength: strength(spacing, p.min_px),
                step: s,
                anchor: C64::new((v - 1.0) / (v + 1.0), 0.0),
                label_at_anchor: spacing >= p.label_px,
            });
        }

        // constant-reactance arcs, both signs
        let v_max = (budget - 1.0).sqrt();
        let n0 = (b.x.0.max(-v_max) / s).ceil() as i64;
        let n1 = ((b.x.1.min(v_max) / s).floor() as i64).min(n0 + 2 * MAX_PER_STEP);
        for n in n0..=n1 {
            if n == 0 || n % q == 0 {
                continue;
            }
            let v = n as f64 * s;
            let room = budget - v * v;
            if room <= 1.0 {
                continue;
            }
            let rm = snap(room.sqrt() - 1.0, s, s_up);
            if rm <= 0.0 || b.r.0 > rm {
                continue;
            }
            let spacing = 2.0 * s * p.scale / (1.0 + v * v);
            out.push(GridLine {
                family: Family::Reactance,
                value: v,
                arc: x_arc(v, Some(rm)),
                strength: strength(spacing, p.min_px),
                step: s,
                anchor: z_to_gamma(C64::new(0.0, v)),
                label_at_anchor: spacing >= p.label_px,
            });
        }
    }
    out
}

fn strength(spacing: f64, min_px: f64) -> f32 {
    (((spacing / min_px) - 1.0) / 2.0).clamp(0.0, 1.0) as f32
}

/// Round an extent down, tidily.
fn snap(m: f64, s: f64, s_up: f64) -> f64 {
    let a = (m / s_up).floor() * s_up;
    if a >= s_up {
        a
    } else {
        (m / s).floor() * s
    }
}

/// Ranges of r and x in view.
struct Bounds {
    r: (f64, f64),
    x: (f64, f64),
}

impl Bounds {
    const ALL: Bounds = Bounds {
        r: (0.0, f64::INFINITY),
        x: (f64::NEG_INFINITY, f64::INFINITY),
    };

    /// `None` when the disk is offscreen.
    fn of(window: Option<(C64, C64)>) -> Option<Bounds> {
        let Some((lo, hi)) = window else {
            return Some(Self::ALL);
        };
        let inside = |g: C64| g.re >= lo.re && g.re <= hi.re && g.im >= lo.im && g.im <= hi.im;
        if lo.re <= -1.0 && lo.im <= -1.0 && hi.re >= 1.0 && hi.im >= 1.0 {
            return Some(Self::ALL);
        }
        let mut b = Bounds {
            r: (f64::INFINITY, 0.0),
            x: (f64::INFINITY, f64::NEG_INFINITY),
        };
        let mut any = false;
        let mut take = |g: C64| {
            let z = gamma_to_z(g);
            if z.re.is_finite() && z.im.is_finite() {
                b.r = (b.r.0.min(z.re), b.r.1.max(z.re));
                b.x = (b.x.0.min(z.im), b.x.1.max(z.im));
                any = true;
            }
        };
        // harmonic: extremes sit on the boundary
        const N: usize = 96;
        for i in 0..=N {
            let t = i as f64 / N as f64;
            let xs = lo.re + (hi.re - lo.re) * t;
            let ys = lo.im + (hi.im - lo.im) * t;
            for g in [
                C64::new(xs, lo.im),
                C64::new(xs, hi.im),
                C64::new(lo.re, ys),
                C64::new(hi.re, ys),
            ] {
                if g.norm_sqr() < 1.0 {
                    take(g);
                }
            }
        }
        for i in 0..2880 {
            let g = C64::from_polar(1.0, TAU * i as f64 / 2880.0);
            if inside(g) {
                take(g * (1.0 - 1e-12));
            }
        }
        if !any {
            return None;
        }
        if inside(C64::new(1.0, 0.0)) {
            b.r.1 = f64::INFINITY;
            b.x = (f64::NEG_INFINITY, f64::INFINITY);
        }
        // sampling slack
        let (dr, dx) = ((b.r.1 - b.r.0) * 0.03, (b.x.1 - b.x.0) * 0.03);
        b.r = ((b.r.0 - dr).max(0.0), b.r.1 + dr);
        b.x = (b.x.0 - dx, b.x.1 + dx);
        Some(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_r(g: C64, r: f64) -> bool {
        (gamma_to_z(g).re - r).abs() < 1e-7 * (1.0 + r)
    }

    #[test]
    fn r_arc_stays_on_circle() {
        let a = r_arc(0.5, 2.0);
        for i in 0..=20 {
            assert!(on_r(a.at(i as f64 / 20.0), 0.5));
        }
        assert!((gamma_to_z(a.at(0.0)).im - 2.0).abs() < 1e-9);
        assert!((gamma_to_z(a.at(1.0)).im + 2.0).abs() < 1e-9);
        assert!(gamma_to_z(a.at(0.5)).im.abs() < 1e-9);
    }

    #[test]
    fn x_arc_stays_on_arc() {
        for &x in &[0.3, -0.3, 2.0, -5.0] {
            let a = x_arc(x, Some(3.0));
            for i in 0..=20 {
                let z = gamma_to_z(a.at(i as f64 / 20.0));
                assert!((z.im - x).abs() < 1e-7, "x = {x}");
                assert!(z.re > -1e-9 && z.re < 3.0 + 1e-7);
            }
            let whole = x_arc(x, None);
            assert!((whole.at(1.0) - C64::new(1.0, 0.0)).norm() < 1e-9);
            assert!(whole.at(0.5).norm() < 1.0);
        }
    }

    #[test]
    fn mirror_is_admittance() {
        let a = r_circle(1.0).mirrored();
        for i in 0..8 {
            let y = rf_core::gamma_to_y(a.at(i as f64 / 8.0 + 0.01));
            assert!((y.re - 1.0).abs() < 1e-7);
        }
    }

    #[test]
    fn default_view_has_classic_lines() {
        let g = build(&GridParams {
            scale: 320.0,
            min_px: 24.0,
            label_px: 48.0,
            window: None,
        });
        let has = |f: Family, v: f64| {
            g.iter()
                .any(|l| l.family == f && (l.value - v).abs() < 1e-9)
        };
        for v in [0.2, 0.4, 1.0, 2.0] {
            assert!(has(Family::Resistance, v), "r = {v}");
            assert!(
                has(Family::Reactance, v) && has(Family::Reactance, -v),
                "x = {v}"
            );
        }
        assert!(g.len() > 20 && g.len() < 200, "{} lines", g.len());
    }

    #[test]
    fn zooming_refines_and_culls() {
        let w = Some((C64::new(-0.02, -0.02), C64::new(0.02, 0.02)));
        let g = build(&GridParams {
            scale: 30_000.0,
            min_px: 24.0,
            label_px: 48.0,
            window: w,
        });
        assert!(!g.is_empty() && g.len() < 400, "{} lines", g.len());
        // every line passes near the window
        assert!(g
            .iter()
            .all(|l| l.family == Family::Reactance || (l.value - 1.0).abs() < 0.2));
        // window off the chart: nothing
        let off = Some((C64::new(2.0, 2.0), C64::new(3.0, 3.0)));
        assert!(build(&GridParams {
            scale: 300.0,
            min_px: 24.0,
            label_px: 48.0,
            window: off
        })
        .is_empty());
    }
}
