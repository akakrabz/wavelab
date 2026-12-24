//! Box around array, target and scan.

use egui::Align2;
use lab_ui::scene3d::{v3, V3};
use lab_ui::Palette;
use sonic_core::{Law, Scan};

use super::stage::Stage;
use crate::setup::Config;

/// What the view is built around.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// World unit and its name.
    pub per_m: f64,
    pub unit: &'static str,
    /// Tick spacing, world units.
    pub step: f32,
    /// Half widths in x, y; metres.
    pub half: [f64; 2],
    /// Height, metres.
    pub top: f64,
    /// Where the slices cross, metres.
    pub cut: [f64; 3],
    /// Reach of the scan about `cut`.
    pub sweep: [f64; 3],
    /// The law has a target point.
    pub aimed: bool,
    /// Distance shown for a mere direction.
    ray: f64,
}

/// Round number at or below `x`.
fn nice(x: f64) -> f64 {
    let p = 10f64.powf(x.log10().floor());
    let m = x / p;
    p * if m >= 4.999 {
        5.0
    } else if m >= 1.999 {
        2.0
    } else {
        1.0
    }
}

/// Scan centre, as `Setup` picks it.
pub fn centre(cfg: &Config) -> [f64; 3] {
    let ahead = cfg.law.direction().map(|c| 0.1 * c);
    cfg.law.target().unwrap_or(ahead)
}

/// The scan does something to this law.
pub fn scanned(cfg: &Config) -> bool {
    cfg.scan != Scan::Off && cfg.law != Law::Flat
}

/// Aim point at scan phase `s`.
///
/// Steering only has a direction: `ray` out.
fn spot(cfg: &Config, ray: f64, s: f64) -> [f64; 3] {
    let p = if scanned(cfg) {
        cfg.scan.at(centre(cfg), s)
    } else {
        centre(cfg)
    };
    if cfg.law.target().is_some() {
        return p;
    }
    p.map(|x| x * ray / sonic_core::norm(p).max(1e-9))
}

impl Bounds {
    pub fn new(cfg: &Config, wavelength: f64) -> Self {
        let r = cfg.spec.radius;
        let (mut ex, mut ey) = (r, r);
        for p in cfg.spec.positions() {
            ex = ex.max(p[0].abs() + r);
            ey = ey.max(p[1].abs() + r);
        }
        // beams part beyond the near field
        let wide = 2.0 * ex.max(ey);
        let reach = (0.375 * wide * wide / wavelength)
            .min(5.0 * wide)
            .max(1.6 * wide)
            .max(16.0 * wavelength);
        let scanning = scanned(cfg);
        let aimed = cfg.law.target().is_some();
        let ray = 0.6 * reach;
        let still = Config {
            scan: Scan::Off,
            ..cfg.clone()
        };
        let cut = spot(&still, ray, 0.0);
        let mut pts = vec![cut];
        if let (Law::TwoFoci { b, .. }, false) = (cfg.law, scanning) {
            pts.push(b);
        }
        if scanning {
            pts.extend((0..64).map(|i| spot(cfg, ray, i as f64 / 64.0)));
        }
        let far = |a: usize| pts.iter().map(|p| p[a].abs()).fold(0.0, f64::max);
        let sweep = [0, 1, 2].map(|a| {
            pts.iter()
                .map(|p| (p[a] - cut[a]).abs())
                .fold(0.0, f64::max)
        });
        let top = if aimed { 1.5 * far(2) } else { reach };
        let top = top.max(0.8 * ex.max(ey)).max(4.0 * wavelength);
        let tick = nice(top / 5.0);
        // whole ticks high, half ticks wide
        let up = |x: f64, q: f64| (x / q - 1e-6).ceil() * q;
        let wide = |e: f64, a: usize| up((1.1 * e).max(1.18 * far(a)).max(0.36 * top), 0.5 * tick);
        let (per_m, unit) = if tick >= 0.1999 {
            (1.0, "m")
        } else if tick >= 0.00999 {
            (1e2, "cm")
        } else {
            (1e3, "mm")
        };
        Self {
            per_m,
            unit,
            step: (tick * per_m) as f32,
            half: [wide(ex, 0), wide(ey, 1)],
            top: up(top, tick),
            cut,
            sweep,
            aimed,
            ray,
        }
    }

    /// Aim point at scan phase `s`, metres.
    pub fn spot(&self, cfg: &Config, s: f64) -> [f64; 3] {
        spot(cfg, self.ray, s)
    }

    /// Metres to world.
    pub fn world(&self, p: [f64; 3]) -> V3 {
        V3::from_f64(p.map(|x| x * self.per_m))
    }

    pub fn scale(&self, m: f64) -> f32 {
        (m * self.per_m) as f32
    }

    /// Box corners, metres.
    pub fn lo(&self) -> [f64; 3] {
        [-self.half[0], -self.half[1], 0.0]
    }

    pub fn hi(&self) -> [f64; 3] {
        [self.half[0], self.half[1], self.top]
    }

    /// Middle and radius, world units.
    pub fn ball(&self) -> (V3, f32) {
        let half = v3(
            self.scale(self.half[0]),
            self.scale(self.half[1]),
            0.5 * self.scale(self.top),
        );
        (v3(0.0, 0.0, half.z), half.len())
    }

    /// Edges and ticks of the box.
    pub fn draw(&self, stage: &mut Stage, pal: &Palette) {
        let (lo, hi) = (self.world(self.lo()), self.world(self.hi()));
        let eye = stage.camera().eye();
        let at = |i: usize| {
            v3(
                if i & 1 == 0 { lo.x } else { hi.x },
                if i & 2 == 0 { lo.y } else { hi.y },
                if i & 4 == 0 { lo.z } else { hi.z },
            )
        };
        // walls facing us are in front
        let get = |p: V3, a: usize| [p.x, p.y, p.z][a];
        let faces_eye = |a: usize, high: bool| {
            if high {
                get(eye, a) > get(hi, a)
            } else {
                get(eye, a) < get(lo, a)
            }
        };
        let edge = Palette::fade(pal.frame, if pal.dark { 0.8 } else { 0.9 });
        for i in 0..8usize {
            for a in 0..3 {
                if i & (1 << a) != 0 {
                    continue;
                }
                let near = (0..3)
                    .filter(|b| *b != a)
                    .any(|b| faces_eye(b, i & (1 << b) != 0));
                let scene = if near {
                    &mut stage.front
                } else {
                    &mut stage.back
                };
                scene.line(at(i), at(i | (1 << a)), 1.1, edge);
            }
        }
        self.ticks(stage, pal, lo, hi);
    }

    fn ticks(&self, stage: &mut Stage, pal: &Palette, lo: V3, hi: V3) {
        let cam = *stage.camera();
        let mid = (lo + hi) * 0.5;
        let axes = [V3::X, V3::Y, V3::Z];
        let mut taken: Vec<egui::Pos2> = Vec::new();
        let (l, h) = ([lo.x, lo.y, lo.z], [hi.x, hi.y, hi.z]);
        for a in 0..3 {
            let (b, c) = ((a + 1) % 3, (a + 2) % 3);
            // outermost of four edges on screen
            let mut best: Option<(f32, V3, V3)> = None;
            for k in 0..4 {
                let mut p = [0.0; 3];
                p[b] = if k & 1 == 0 { l[b] } else { h[b] };
                p[c] = if k & 2 == 0 { l[c] } else { h[c] };
                let mut q = p;
                p[a] = l[a];
                q[a] = h[a];
                let (p, q) = (v3(p[0], p[1], p[2]), v3(q[0], q[1], q[2]));
                let Some((s, _)) = cam.project((p + q) * 0.5) else {
                    continue;
                };
                let score = if a == 2 { -s.x } else { s.y };
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, p, q));
                }
            }
            let Some((_, p, q)) = best else {
                continue;
            };
            // skip an axis seen end-on
            let (Some(sp), Some(sq)) = (cam.project(p), cam.project(q)) else {
                continue;
            };
            let long = (sp.0 - sq.0).length();
            let dir = axes[a];
            if long < 40.0 || cam.forward().dot(dir).abs() > 0.94 {
                continue;
            }
            let off = (p + q) * 0.5 - mid;
            let out = (off - dir * off.dot(dir)).norm();
            let gap = 13.0 / cam.scale_at_target();
            let n = ((h[a] - l[a]) / self.step).max(1.0);
            // labels at least 26 px apart
            let every = (26.0 * n / long).ceil().max(1.0) as i32;
            let mut i = (l[a] / self.step - 1e-3).ceil() as i32;
            while i as f32 * self.step <= h[a] + 1e-3 * self.step {
                let t = i as f32 * self.step;
                let at = p + dir * (t - l[a]);
                stage.front.line(at, at + out * (0.35 * gap), 1.0, pal.weak);
                let spot = cam.project(at + out * gap).map(|s| s.0);
                let free = |s: egui::Pos2| taken.iter().all(|o| (s - *o).length() > 24.0);
                if i % every == 0 && spot.is_some_and(free) {
                    taken.extend(spot);
                    let text = lab_ui::fmt::fixed(t as f64, usize::from(self.step < 0.999));
                    stage.labels.label_ex(
                        at + out * gap,
                        text,
                        11.0,
                        pal.weak,
                        Align2::CENTER_CENTER,
                        None,
                        true,
                    );
                }
                i += 1;
            }
            let name = format!("{} / {}", ["x", "y", "z"][a], self.unit);
            stage.labels.label_ex(
                (p + q) * 0.5
                    + out * (if a == 2 { 2.0 } else { 3.0 } * gap)
                    + dir * (0.5 * self.step),
                name,
                12.0,
                pal.weak,
                if a == 2 {
                    Align2::RIGHT_CENTER
                } else {
                    Align2::CENTER_CENTER
                },
                None,
                true,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonic_core::Layout;

    #[test]
    fn box_holds_array_target_and_scan() {
        let mut cfg = Config::default();
        let b = Bounds::new(&cfg, 8.6e-3);
        assert_eq!((b.unit, b.step), ("cm", 2.0));
        assert!(b.top >= 0.12 && b.top <= 0.2, "{}", b.top);
        assert!(b.half[0] > 0.04);
        cfg.scan = Scan::Sector { half_angle: 0.6 };
        let b = Bounds::new(&cfg, 8.6e-3);
        assert!(b.half[0] > 0.0565 && b.sweep[0] > 0.05);
        // tiny medical line, millimetres
        cfg.scan = Scan::Off;
        cfg.spec.layout = Layout::Line { n: 64 };
        cfg.spec.pitch = 0.25e-3;
        cfg.spec.radius = 0.12e-3;
        cfg.law = Law::Focus {
            at: [0.0, 0.0, 0.01],
        };
        let b = Bounds::new(&cfg, 0.5e-3);
        assert_eq!(b.unit, "mm");
        assert!(b.half[0] > 0.008 && b.top > 0.012);
    }

    #[test]
    fn nice_steps() {
        for (x, want) in [(0.03, 0.02), (0.05, 0.05), (1.9, 1.0), (7.0, 5.0)] {
            assert!((nice(x) / want - 1.0).abs() < 1e-9, "{x}");
        }
    }
}
