//! Scan path, focus trail and target marks.

use egui::{Align2, Color32};
use lab_ui::scene3d::{v3, Light, V3};
use lab_ui::Palette;
use sonic_core::{Beam, V3 as M3};

use super::bounds::{scanned, Bounds};
use super::stage::Stage;
use super::sum::{Kernel, P};
use crate::setup::Config;

/// Samples of one scan pass.
const STEPS: usize = 192;
/// Share of a pass the trail covers.
const TAIL: f64 = 0.3;

/// Aimed drive, as `Setup` solves it.
fn aimed(cfg: &Config, els: &[M3], k: f64, at: M3) -> Beam {
    let law = cfg.law.aimed_at(at);
    let mut drive = law.drive(els, k).quantized(cfg.phase_steps);
    for &i in &cfg.dead {
        if let Some(a) = drive.amp.get_mut(i) {
            *a = 0.0;
        }
    }
    Beam::new(&cfg.spec, &cfg.medium, &drive)
}

/// Focus pressure along the scan.
#[derive(Default)]
pub struct Track {
    made_for: Option<(Config, bool)>,
    /// Peak pressure per step, Pa.
    pub loud: Vec<f32>,
}

impl Track {
    /// `rough`: fewer steps while dragging.
    pub fn update(
        &mut self,
        cfg: &Config,
        b: &Bounds,
        els: &[M3],
        kernel: &Kernel,
        reach: P,
        rough: bool,
    ) {
        let done = |(c, r): &(Config, bool)| c == cfg && (rough || !*r);
        if self.made_for.as_ref().is_some_and(done) {
            return;
        }
        self.made_for = Some((cfg.clone(), rough));
        self.loud.clear();
        if !scanned(cfg) {
            return;
        }
        let mut kernel = kernel.clone();
        let k = std::f64::consts::TAU / cfg.medium.wavelength(cfg.spec.freq_hz);
        let most = if rough { 48 } else { STEPS };
        let steps = most.min(24_000 / els.len().max(1)).max(48);
        self.loud.extend((0..steps).map(|i| {
            let at = b.spot(cfg, i as f64 / steps as f64);
            kernel.set_weights(&aimed(cfg, els, k, at).weights);
            let p = at.map(|x| x as f32);
            let m2 = if cfg.law.is_trap() {
                // brightest spot beside the null
                let lo = [0, 1, 2].map(|a| p[a] - reach[a]);
                let hi = [0, 1, 2].map(|a| p[a] + reach[a]);
                let side = [p[0] + 0.5 * reach[0], p[1], p[2]];
                kernel.climb(side, reach.map(|r| 0.25 * r), &lo, &hi).1
            } else {
                let v = kernel.at(&p);
                v[0] * v[0] + v[1] * v[1]
            };
            m2.sqrt()
        }));
    }

    pub fn is_empty(&self) -> bool {
        self.loud.is_empty()
    }

    /// Quietest and loudest focus, Pa.
    pub fn range(&self) -> (f32, f32) {
        let lo = self.loud.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = self.loud.iter().copied().fold(0.0, f32::max);
        (lo, hi)
    }

    /// Colour scale: at least 3 dB wide.
    pub fn scale(&self) -> (f32, f32) {
        let (lo, hi) = self.range();
        (lo.min(hi * 0.708), hi)
    }

    /// Pressure at scan phase `s`.
    fn at(&self, s: f64) -> f32 {
        let n = self.loud.len();
        let x = s.rem_euclid(1.0) * n as f64;
        let i = (x as usize).min(n - 1);
        let (a, b) = (self.loud[i], self.loud[(i + 1) % n]);
        a + (b - a) * (x - i as f64) as f32
    }

    /// Path line and fading trail.
    pub fn draw(&self, stage: &mut Stage, b: &Bounds, cfg: &Config, now: f64, pal: &Palette) {
        if self.is_empty() {
            return;
        }
        let at = |s: f64| b.world(b.spot(cfg, s));
        let n = STEPS;
        let long = (0..n)
            .map(|i| (at(i as f64 / n as f64) - at((i + 1) as f64 / n as f64)).len())
            .fold((0.0f32, 0.0f32), |(s, m), l| (s + l, m.max(l)));
        // raster restart jumps: leave it open
        let jump = (6.0 * long.0 / n as f32).max(1e-6);
        let faint = Palette::fade(pal.ink, if pal.dark { 0.3 } else { 0.4 });
        for i in 0..n {
            let (p, q) = (at(i as f64 / n as f64), at((i + 1) as f64 / n as f64));
            if (p - q).len() < jump {
                stage.line(p, q, 1.2, faint);
            }
        }
        let (lo, hi) = self.scale();
        let span = 20.0 * (hi / lo.max(1e-30)).log10();
        let m = 64;
        for i in (0..m).rev() {
            let (a, c) = (i as f64 / m as f64, (i + 1) as f64 / m as f64);
            let (p, q) = (at(now - TAIL * a), at(now - TAIL * c));
            if (p - q).len() > jump * (TAIL * n as f64 / m as f64).max(1.0) as f32 {
                continue;
            }
            let db = 20.0 * (self.at(now - TAIL * a) / hi).max(1e-6).log10();
            let color = pal.level(1.0 + db / span.max(1e-3));
            let fade = (1.0 - a as f32).powf(1.4);
            stage.line(p, q, 9.0 * fade + 2.0, Palette::fade(color, 0.22 * fade));
            stage.line(p, q, 3.5 * fade + 1.0, Palette::fade(color, 0.95 * fade));
        }
    }
}

/// Cross, stem and distance of a target.
pub fn target(stage: &mut Stage, b: &Bounds, at: M3, name: String, pal: &Palette) {
    let p = b.world(at);
    let arm = 0.03 * b.ball().1;
    let c = pal.mark;
    for e in [V3::X, V3::Y, V3::Z] {
        stage.line(p - e * arm, p - e * (0.25 * arm), 1.6, c);
        stage.line(p + e * (0.25 * arm), p + e * arm, 1.6, c);
    }
    let stem = Palette::fade(c, 0.6);
    stage.dashed(V3::ZERO, p, 0.035 * b.ball().1, 1.2, stem);
    let halo = Palette::fade(pal.bg, 0.72);
    let gap = 26.0 / stage.camera().scale_at_target();
    let side = stage.camera().right() * gap + stage.camera().up() * (0.8 * gap);
    stage.labels.label_ex(
        p + side,
        name,
        12.0,
        c,
        Align2::LEFT_BOTTOM,
        Some(halo),
        true,
    );
}

/// Shiny ball, cut by the slice planes.
pub fn bead(stage: &mut Stage, c: V3, r: f32, color: Color32, light: &Light) {
    let eye = stage.camera().eye();
    let (rings, around) = (10, 16);
    let dir = |i: usize, j: usize| {
        let (st, ct) = (std::f32::consts::PI * i as f32 / rings as f32).sin_cos();
        let (sp, cp) = (std::f32::consts::TAU * j as f32 / around as f32).sin_cos();
        v3(st * cp, st * sp, ct)
    };
    for i in 0..rings {
        for j in 0..around {
            let d = [dir(i, j), dir(i + 1, j), dir(i + 1, j + 1), dir(i, j + 1)];
            let m = (d[0] + d[1] + d[2] + d[3]).norm();
            if m.dot(eye - (c + m * r)) > 0.0 {
                stage.quad(d.map(|n| (c + n * r, light.shade(color, n, 0.7))));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonic_core::{Layout, Scan};

    #[test]
    fn track_follows_the_solved_focus() {
        let mut cfg = Config {
            scan: Scan::Sector { half_angle: 0.6 },
            phase_steps: 8,
            dead: vec![3, 9],
            ..Config::default()
        };
        cfg.spec.layout = Layout::Grid { nx: 6, ny: 6 };
        let els = cfg.spec.positions();
        let k = std::f64::consts::TAU / cfg.medium.wavelength(cfg.spec.freq_hz);
        let b = Bounds::new(&cfg, cfg.medium.wavelength(cfg.spec.freq_hz));
        let kernel = Kernel::new(&aimed(&cfg, &els, k, b.cut));
        let mut t = Track::default();
        t.update(&cfg, &b, &els, &kernel, [0.01; 3], false);
        assert!(!t.is_empty());
        // same as the shared solver
        let mut s = crate::setup::Setup::default();
        s.cfg = cfg.clone();
        for phase in [0.0, 0.25, 0.5] {
            s.clock.t = phase * s.scan_time;
            let law = s.law_now();
            let at = law.target().unwrap();
            let want = s.solve().beam.pressure(at).norm();
            let got = t.at(phase) as f64;
            assert!((got / want - 1.0).abs() < 0.01, "{phase}: {got} {want}");
        }
        let (lo, hi) = t.range();
        assert!(lo < hi, "steering costs level");
    }
}
