//! Transducers standing on their board.

use egui::Color32;
use lab_ui::scene3d::{v3, Light, Shadow, V3};
use lab_ui::theme::{mix, shade};
use lab_ui::Palette;
use sonic_core::V3 as M3;

use super::bounds::Bounds;
use super::stage::Stage;

/// Hue wheel of even brightness, turns 0…1.
///
/// OKLCH, so no phase looks brighter.
pub fn cycle(dark: bool) -> Vec<Color32> {
    let (l, c) = if dark { (0.74, 0.135) } else { (0.62, 0.14) };
    (0..96)
        .map(|i| {
            let h = std::f32::consts::TAU * (i as f32 / 96.0 + 0.08);
            let (a, b) = (c * h.cos(), c * h.sin());
            let x = (l + 0.396_337_8 * a + 0.215_803_76 * b).powi(3);
            let y = (l - 0.105_561_35 * a - 0.063_854_17 * b).powi(3);
            let z = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
            let out = |v: f32| {
                let v = v.clamp(0.0, 1.0);
                let s = if v <= 0.003_130_8 {
                    12.92 * v
                } else {
                    1.055 * v.powf(1.0 / 2.4) - 0.055
                };
                (255.0 * s).round() as u8
            };
            Color32::from_rgb(
                out(4.076_741_7 * x - 3.307_711_6 * y + 0.230_969_94 * z),
                out(-1.268_438 * x + 2.609_757_4 * y - 0.341_319_4 * z),
                out(-0.004_196_086_3 * x - 0.703_418_6 * y + 1.707_614_7 * z),
            )
        })
        .collect()
}

/// The array as it is driven now.
pub struct Board<'a> {
    pub els: &'a [M3],
    /// Face radius, metres.
    pub radius: f64,
    pub phase: &'a [f64],
    pub amp: &'a [f64],
    /// Wave periods elapsed.
    pub turns: f64,
    pub cycle: &'a [Color32],
}

/// Rim direction `k` of a polygon.
fn ring(k: usize, sides: usize) -> V3 {
    let (s, c) = (std::f32::consts::TAU * (k as f32 + 0.5) / sides as f32).sin_cos();
    v3(c, s, 0.0)
}

/// Puts the board behind or before.
const LAYER: f32 = 1e6;

impl Board<'_> {
    pub fn draw(&self, stage: &mut Stage, b: &Bounds, pal: &Palette) {
        let cam = *stage.camera();
        let eye = cam.eye();
        let r = b.scale(self.radius);
        let tall = self.tall(b);
        let light = Light::new(&cam, &pal.look.sun);
        self.slab(stage, b, pal, &light, eye);
        let scene = &mut stage.under;
        let metal = pal.tint(if pal.dark {
            Color32::from_rgb(150, 156, 168)
        } else {
            Color32::from_rgb(168, 174, 184)
        });
        // walls repeat: light them once
        let walls = [6, 8, 12, 18].map(|sides| {
            (0..sides)
                .map(|k| {
                    let n = (ring(k, sides) + ring(k + 1, sides)).norm();
                    let foot = light.shade(shade(metal, 0.55), n, 0.1);
                    (n, light.shade(metal, n, 0.4), foot)
                })
                .collect::<Vec<_>>()
        });
        let rim = light.shade(metal, V3::Z, 0.3);
        for (i, e) in self.els.iter().enumerate() {
            let c = b.world(*e);
            let Some((_, depth)) = cam.project(c) else {
                continue;
            };
            let px = r * cam.scale_at_target() * cam.distance / depth.max(1e-6);
            let lod = [5.0, 11.0, 22.0].iter().filter(|x| px >= **x).count();
            let sides = walls[lod].len();
            let ring = |k: usize| ring(k, sides);
            let down = V3::Z * tall;
            for (k, (n, top, foot)) in walls[lod].iter().enumerate() {
                // only walls that face the eye
                if n.dot(eye - (c + *n * r)) <= 0.0 {
                    continue;
                }
                let (a, z) = (ring(k), ring(k + 1));
                scene.quad(
                    [c + a * r, c + z * r, c + z * r - down, c + a * r - down],
                    [*top, *top, *foot, *foot],
                );
            }
            if eye.z <= 0.0 {
                continue;
            }
            let (hot, base) = self.face(i, pal);
            let lip = if sides > 8 { 0.84 } else { 1.0 };
            if sides > 8 {
                for k in 0..sides {
                    let (a, z) = (ring(k), ring(k + 1));
                    scene.quad(
                        [c + a * (r * lip), c + a * r, c + z * r, c + z * (r * lip)],
                        [shade(rim, 0.75), rim, rim, shade(rim, 0.75)],
                    );
                }
                for k in 0..sides {
                    let (a, z) = (ring(k), ring(k + 1));
                    scene.triangle([c, c + a * (r * lip), c + z * (r * lip)], [hot, base, base]);
                }
            } else {
                // few pixels: flat polygon
                for k in (1..sides - 1).step_by(2) {
                    let p = [0, k, k + 1, k + 2].map(|k| c + ring(k) * r);
                    if k + 2 < sides {
                        scene.quad(p, [mix(base, hot, 0.5); 4]);
                    } else {
                        scene.triangle([p[0], p[1], p[2]], [mix(base, hot, 0.5); 3]);
                    }
                }
            }
            // ink would drown tiny elements
            if pal.look.edges > 0.0 && px > 6.0 * pal.look.edges {
                let (w, line) = (pal.look.edges, Palette::fade(pal.ink, 0.8));
                scene.depth_bias = 0.05 * r;
                for k in 0..sides {
                    scene.line(c + ring(k) * r, c + ring(k + 1) * r, w, line);
                }
                scene.depth_bias = 0.0;
            }
        }
    }

    /// Element height, world units.
    fn tall(&self, b: &Bounds) -> f32 {
        (1.3 * b.scale(self.radius)).max(0.004 * b.scale(b.top))
    }

    /// Half widths, top and foot of the slab.
    fn size(&self, b: &Bounds) -> (f32, f32, f32, f32) {
        let far = |a: usize| {
            let m = self.els.iter().map(|e| e[a].abs()).fold(0.0, f64::max);
            m + 1.9 * self.radius
        };
        let tall = self.tall(b);
        let (x, y) = (b.scale(far(0)), b.scale(far(1).max(0.06 * far(0))));
        let foot = -tall - (0.35 * tall).max(0.006 * b.scale(b.top));
        (x, y, -tall, foot)
    }

    /// Ground the board lies on, world z.
    pub fn ground(&self, b: &Bounds) -> f32 {
        self.size(b).3
    }

    /// Slab corners, top then foot.
    pub fn corners(&self, b: &Bounds) -> [V3; 8] {
        let (x, y, top, foot) = self.size(b);
        std::array::from_fn(|i| {
            let s = |bit: usize| if i & bit == 0 { -1.0 } else { 1.0 };
            v3(s(1) * x, s(2) * y, if i & 4 == 0 { top } else { foot })
        })
    }

    /// Slab and elements into a shadow.
    pub fn cast(&self, shadow: &mut Shadow, b: &Bounds) {
        let c = self.corners(b);
        shadow.face(&[c[0], c[1], c[3], c[2]], 1.0);
        for [i, j] in [[0, 1], [1, 3], [3, 2], [2, 0]] {
            shadow.face(&[c[i], c[j], c[j + 4], c[i + 4]], 1.0);
        }
        let (r, down) = (b.scale(self.radius), V3::Z * self.tall(b));
        for e in self.els {
            let p = b.world(*e);
            let disc: [V3; 12] = std::array::from_fn(|k| p + ring(k, 12) * r);
            shadow.face(&disc, 1.0);
            for k in 0..12 {
                let (a, z) = (disc[k], disc[(k + 1) % 12]);
                shadow.face(&[a, z, z - down, a - down], 1.0);
            }
        }
    }

    /// Centre and edge colour of a face.
    fn face(&self, i: usize, pal: &Palette) -> (Color32, Color32) {
        let amp = self.amp.get(i).copied().unwrap_or(0.0) as f32;
        if amp <= 0.0 {
            let g = if pal.dark { 74 } else { 150 };
            return (Color32::from_gray(g), Color32::from_gray(g - 14));
        }
        let turn = self.phase[i] / std::f64::consts::TAU;
        let k = (turn.rem_euclid(1.0) * self.cycle.len() as f64) as usize;
        let hue = self.cycle[k.min(self.cycle.len() - 1)];
        let now = ((self.turns + turn) * std::f64::consts::TAU).cos() as f32;
        // brightness follows the drive voltage
        let up = 0.5 + 0.5 * now * amp;
        let (low, glow) = if pal.dark {
            (shade(hue, 0.42), mix(hue, Color32::WHITE, 0.45))
        } else {
            (mix(hue, Color32::BLACK, 0.3), mix(hue, Color32::WHITE, 0.6))
        };
        (mix(shade(hue, 0.75), glow, up), mix(low, hue, up))
    }

    fn slab(&self, stage: &mut Stage, b: &Bounds, pal: &Palette, light: &Light, eye: V3) {
        let (x, y, top, foot) = self.size(b);
        let color = pal.tint(if pal.dark {
            Color32::from_rgb(26, 62, 52)
        } else {
            Color32::from_rgb(120, 170, 148)
        });
        let ink = Palette::fade(pal.ink, 0.8);
        // a thin slab takes thinner ink
        let cam = stage.camera();
        let edge = pal
            .look
            .edges
            .min(0.25 * (top - foot) * cam.scale_at_target());
        let scene = &mut stage.under;
        scene.depth_bias = if eye.z > top { -LAYER } else { LAYER };
        let at = |sx: f32, sy: f32, z: f32| v3(sx * x, sy * y, z);
        let mut side = |p: [V3; 4], n: V3| {
            let mid = (p[0] + p[2]) * 0.5;
            if n.dot(eye - mid) > 0.0 {
                scene.quad(p, [light.shade(color, n, 0.15); 4]);
                if pal.look.edges > 0.0 {
                    let layer = scene.depth_bias;
                    scene.depth_bias += 4.0 * (x + y);
                    for i in 0..4 {
                        scene.line(p[i], p[(i + 1) % 4], edge, ink);
                    }
                    scene.depth_bias = layer;
                }
            }
        };
        side(
            [
                at(-1.0, -1.0, top),
                at(1.0, -1.0, top),
                at(1.0, 1.0, top),
                at(-1.0, 1.0, top),
            ],
            V3::Z,
        );
        side(
            [
                at(-1.0, -1.0, foot),
                at(1.0, -1.0, foot),
                at(1.0, 1.0, foot),
                at(-1.0, 1.0, foot),
            ],
            -V3::Z,
        );
        for (s, n) in [(1.0, V3::X), (-1.0, -V3::X)] {
            side(
                [
                    at(s, -1.0, top),
                    at(s, 1.0, top),
                    at(s, 1.0, foot),
                    at(s, -1.0, foot),
                ],
                n,
            );
        }
        for (s, n) in [(1.0, V3::Y), (-1.0, -V3::Y)] {
            side(
                [
                    at(-1.0, s, top),
                    at(1.0, s, top),
                    at(1.0, s, foot),
                    at(-1.0, s, foot),
                ],
                n,
            );
        }
        scene.depth_bias = 0.0;
    }
}
