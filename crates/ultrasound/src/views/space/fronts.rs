//! One wave crest per element, with delays.

use egui::Color32;
use lab_ui::scene3d::V3;
use lab_ui::Palette;
use sonic_core::{norm, sub, Law, V3 as M3};
use std::f64::consts::TAU;

use super::bounds::Bounds;
use super::slices::ink;
use super::stage::Stage;

/// Head start as a path, metres.
///
/// Unwrapped drive phase over k.
pub fn lead(law: &Law, els: &[M3], phase: &[f64], wave: f64) -> Vec<Crest> {
    let to = |p: &M3, at: M3| (norm(sub(at, *p)), V3::from_f64(sub(at, *p)).norm());
    let k = TAU / wave;
    els.iter()
        .zip(phase)
        .map(|(p, phase)| {
            // turns the law adds to it
            let extra = |(path, _): &(f64, V3)| ((phase - k * path) / TAU + 0.25).rem_euclid(1.0);
            let base = match *law {
                Law::Steer { theta, phi } => {
                    let (s, c) = theta.sin_cos();
                    let d = [s * phi.cos(), s * phi.sin(), c];
                    (-(p[0] * d[0] + p[1] * d[1]), V3::from_f64(d))
                }
                Law::TwoFoci { a, b } => {
                    let (a, b) = (to(p, a), to(p, b));
                    let off = |f: &(f64, V3)| (extra(f) - 0.25).abs();
                    if off(&a) <= off(&b) {
                        a
                    } else {
                        b
                    }
                }
                _ => law.target().map_or((0.0, V3::Z), |at| to(p, at)),
            };
            Crest {
                lead: base.0 + (extra(&base) - 0.25) * wave,
                toward: base.1,
            }
        })
        .collect()
}

/// Head start and heading of one element.
pub struct Crest {
    pub lead: f64,
    toward: V3,
}

pub struct Fronts<'a> {
    pub law: &'a Law,
    pub els: &'a [M3],
    pub amp: &'a [f64],
    pub phase: &'a [f64],
    pub wave: f64,
    /// Wave periods elapsed.
    pub turns: f64,
    /// Periods between shown crests.
    pub gap: f64,
}

impl Fronts<'_> {
    pub fn draw(&self, stage: &mut Stage, b: &Bounds, pal: &Palette) {
        let crests = lead(self.law, self.els, self.phase, self.wave);
        let most = crests
            .iter()
            .map(|c| c.lead)
            .fold(f64::NEG_INFINITY, f64::max);
        let least = crests.iter().map(|c| c.lead).fold(f64::INFINITY, f64::min);
        // crests end past the target
        let end = if b.aimed {
            0.3 * norm(b.cut)
        } else {
            0.9 * b.top - least
        };
        let gap = self.gap.max(1.0) * self.wave;
        let mut path = (self.turns * self.wave).rem_euclid(gap);
        while path - gap > -most {
            path -= gap;
        }
        let n = self.els.len();
        let sides = if n > 160 {
            5
        } else if n > 80 {
            7
        } else {
            9
        };
        let color = if pal.dark {
            Color32::from_rgb(190, 235, 255)
        } else {
            Color32::from_rgb(20, 60, 110)
        };
        let far = self
            .els
            .iter()
            .map(|e| e[0].hypot(e[1]))
            .fold(0.0, f64::max);
        let there = if b.aimed { norm(b.cut) } else { f64::INFINITY };
        while path < end {
            // caps pile up near the focus
            let own = 0.13 * (path + most).max(0.0);
            let bowl = own + far * (path / there).abs().min(1.0);
            let pile = (n as f64 * (own / bowl.max(1e-9)).powi(2)).max(1.0) as f32;
            let alpha = 1.0 - 0.3f32.powf(1.0 / pile);
            let alpha = alpha.min(0.42);
            // appear at emission, fade past the target
            let out = ((end - path) / (0.8 * end + 1e-9)).clamp(0.0, 1.0) as f32;
            for (i, e) in self.els.iter().enumerate() {
                let r = path + crests[i].lead;
                let amp = self.amp.get(i).copied().unwrap_or(0.0) as f32;
                if r < 0.3 * self.wave || r > 1.5 * b.top || amp <= 0.0 {
                    continue;
                }
                let on = ((r / self.wave - 0.3) as f32).clamp(0.0, 1.0);
                let a = alpha * amp * on * out;
                if a > 0.004 {
                    self.cap(
                        stage,
                        b,
                        (e, crests[i].toward),
                        r,
                        sides,
                        ink(color, a, pal.dark),
                    );
                }
            }
            path += gap;
        }
    }

    /// Patch of a sphere about one element.
    fn cap(&self, stage: &mut Stage, b: &Bounds, from: (&M3, V3), r: f64, n: usize, rim: Color32) {
        let c = b.world(*from.0);
        let r = b.scale(r);
        let d = from.1;
        let u = d.any_perp();
        let v = d.cross(u);
        let at = |tilt: f32, k: usize| {
            let (s, q) = (std::f32::consts::TAU * k as f32 / n as f32).sin_cos();
            let (st, ct) = tilt.sin_cos();
            c + (d * ct + (u * q + v * s) * st) * r
        };
        let mid = rim.gamma_multiply(0.45);
        let clear = Color32::TRANSPARENT;
        let tip = c + d * r;
        let z = stage.zone(tip);
        // brighter ring reads as a wavefront
        for k in 0..n {
            let (p0, p1) = (at(0.1, k), at(0.1, k + 1));
            let (q0, q1) = (at(0.15, k), at(0.15, k + 1));
            z.triangle([tip, p0, p1], [mid, rim, rim]);
            z.quad([p0, q0, q1, p1], [rim, clear, clear, rim]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonic_core::ArraySpec;

    /// Path lead is the unwrapped drive phase.
    #[test]
    fn leads_match_the_drive() {
        let els = ArraySpec::default().positions();
        let wave = 8.6e-3;
        let k = TAU / wave;
        let at = [0.01, -0.02, 0.09];
        for law in [
            Law::Flat,
            Law::Steer {
                theta: 0.4,
                phi: 1.1,
            },
            Law::Focus { at },
            Law::Twin { at },
            Law::Vortex { at, charge: 2 },
            Law::Bottle { at },
            Law::TwoFoci {
                a: at,
                b: [0.0, 0.0, 0.1],
            },
        ] {
            let drive = law.drive(&els, k);
            for (c, p) in lead(&law, &els, &drive.phase, wave)
                .iter()
                .zip(&drive.phase)
            {
                let d = (k * c.lead - p).rem_euclid(TAU);
                assert!(d.min(TAU - d) < 1e-6, "{law:?}: {d}");
            }
        }
        // plain focus: the lead is the distance
        let law = Law::Focus { at };
        let drive = law.drive(&els, k);
        for (c, e) in lead(&law, &els, &drive.phase, wave).iter().zip(&els) {
            assert!((c.lead - norm(sub(at, *e))).abs() < 1e-9);
        }
    }
}
