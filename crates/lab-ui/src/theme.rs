//! Series colours for both themes.

use egui::Color32;

use crate::render::RenderStyle;

/// One colour per role, fixed everywhere.
///
/// Okabe–Ito hues: distinct under colour-vision deficiency.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub frame: Color32,
    pub grid: Color32,
    pub ink: Color32,
    pub weak: Color32,
    /// Electric field or voltage.
    pub e: Color32,
    /// Magnetic field or current.
    pub h: Color32,
    /// Forward or incident wave.
    pub fwd: Color32,
    /// Backward or reflected wave.
    pub bwd: Color32,
    /// Lossless reference, envelopes.
    pub reference: Color32,
    /// Probes and highlighted markers.
    pub mark: Color32,
    /// Light, shadows and ink that go along.
    pub look: RenderStyle,
}

impl Palette {
    /// Colours of the theme and render style.
    pub fn of(ui: &egui::Ui) -> Self {
        RenderStyle::of(ui.ctx()).palette(ui.visuals().dark_mode)
    }

    /// Theme colours, default render style.
    pub fn new(dark: bool) -> Self {
        let look = RenderStyle::default();
        if dark {
            Self {
                dark,
                bg: Color32::from_rgb(17, 19, 23),
                frame: Color32::from_gray(95),
                grid: Color32::from_gray(44),
                ink: Color32::from_gray(228),
                weak: Color32::from_gray(150),
                e: Color32::from_rgb(86, 180, 233),
                h: Color32::from_rgb(240, 138, 60),
                fwd: Color32::from_rgb(60, 200, 150),
                bwd: Color32::from_rgb(222, 150, 196),
                reference: Color32::from_gray(128),
                mark: Color32::from_rgb(240, 214, 66),
                look,
            }
        } else {
            Self {
                dark,
                bg: Color32::from_rgb(253, 253, 251),
                frame: Color32::from_gray(120),
                grid: Color32::from_gray(226),
                ink: Color32::from_gray(26),
                weak: Color32::from_gray(105),
                e: Color32::from_rgb(0, 114, 178),
                h: Color32::from_rgb(213, 94, 0),
                fwd: Color32::from_rgb(0, 140, 105),
                bwd: Color32::from_rgb(170, 70, 135),
                reference: Color32::from_gray(140),
                mark: Color32::from_rgb(176, 120, 0),
                look,
            }
        }
    }

    /// `c` at reduced opacity.
    pub fn fade(c: Color32, alpha: f32) -> Color32 {
        c.gamma_multiply(alpha)
    }

    /// Number that changes with any colour.
    ///
    /// Key for textures painted once.
    pub fn key(&self) -> u64 {
        let all = [
            self.bg,
            self.frame,
            self.grid,
            self.ink,
            self.weak,
            self.e,
            self.h,
            self.fwd,
            self.bwd,
            self.reference,
            self.mark,
            self.level(0.0),
            self.level(0.5),
            self.level(1.0),
        ];
        let start = u64::from(self.dark) + 1;
        all.iter().fold(start, |k, c| {
            // FNV-style mixing
            let c = u32::from_le_bytes(c.to_array()) as u64;
            (k ^ c).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(23)
        })
    }

    /// Small disc behind a corner gizmo.
    pub fn gizmo_plate(&self) -> Color32 {
        if self.look.restyled() {
            mix(self.bg, self.ink, 0.06)
        } else if self.dark {
            Color32::from_rgb(20, 22, 28)
        } else {
            Color32::from_rgb(240, 242, 246)
        }
    }

    /// Sequential map: 0 low, 1 high.
    ///
    /// High contrasts with the background.
    pub fn level(&self, t: f32) -> Color32 {
        const DARK: [[u8; 3]; 5] = [
            [58, 62, 138],
            [44, 124, 188],
            [56, 184, 162],
            [168, 220, 108],
            [253, 232, 70],
        ];
        const LIGHT: [[u8; 3]; 5] = [
            [206, 232, 190],
            [128, 204, 180],
            [56, 164, 194],
            [34, 104, 172],
            [28, 44, 122],
        ];
        let own = if self.dark { &DARK } else { &LIGHT };
        let stops = self.look.look.scheme().ramp().unwrap_or(own);
        let x = t.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
        let i = (x as usize).min(stops.len() - 2);
        let (a, b) = (stops[i], stops[i + 1]);
        mix(
            Color32::from_rgb(a[0], a[1], a[2]),
            Color32::from_rgb(b[0], b[1], b[2]),
            x - i as f32,
        )
    }

    /// Diverging map on −1…1.
    ///
    /// Zero is the plot background.
    pub fn diverging(&self, v: f32) -> Color32 {
        let v = v.clamp(-1.0, 1.0);
        let end = if v < 0.0 { self.e } else { self.h };
        mix(self.bg, end, v.abs())
    }
}

/// Blend opaque colours; `t`: share of `b`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// `c` darkened or lit by `k`.
pub fn shade(c: Color32, k: f32) -> Color32 {
    let f = |x: u8| (x as f32 * k).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_hit_their_ends() {
        for dark in [true, false] {
            let p = Palette::new(dark);
            assert_eq!(p.diverging(0.0), p.bg);
            assert_eq!(p.diverging(1.0), p.h);
            assert_eq!(p.diverging(-3.0), p.e);
            assert_ne!(p.level(0.0), p.level(1.0));
            assert_eq!(p.level(2.0), p.level(1.0));
        }
        let (a, b) = (Color32::from_rgb(0, 100, 200), Color32::from_rgb(100, 0, 0));
        assert_eq!(mix(a, b, 0.5), Color32::from_rgb(50, 50, 100));
        assert_eq!(shade(a, 0.5), Color32::from_rgb(0, 50, 100));
    }
}
