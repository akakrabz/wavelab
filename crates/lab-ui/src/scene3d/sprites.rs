//! Pre-drawn discs in one small texture.
//!
//! Lines and discs become one quad:
//! 4 vertices, smooth edges built in.

use egui::{pos2, vec2, Color32, ColorImage, Pos2, TextureId, TextureOptions, Vec2};

/// Texture size, texels.
const SIZE: [usize; 2] = [128, 96];

/// Centre of the opaque white patch.
pub(super) const WHITE: Pos2 = pos2(124.5 / SIZE[0] as f32, 92.5 / SIZE[1] as f32);

/// One disc: radius, texels per point.
struct Spot {
    r: f32,
    dense: f32,
    /// Centre texel.
    at: [usize; 2],
}

const fn spot(r: f32, dense: f32, x: usize, y: usize) -> Spot {
    Spot {
        r,
        dense,
        at: [x, y],
    }
}

/// Radii about 25% apart, edges 1 point.
const SPOTS: [Spot; 12] = [
    spot(0.5, 4.0, 6, 80),
    spot(0.75, 4.0, 19, 80),
    spot(1.0, 4.0, 34, 80),
    spot(1.25, 4.0, 51, 80),
    spot(1.5, 4.0, 109, 55),
    spot(2.0, 4.0, 86, 55),
    spot(2.5, 4.0, 60, 55),
    spot(3.25, 4.0, 28, 55),
    spot(4.0, 2.0, 107, 19),
    spot(5.0, 2.0, 83, 19),
    spot(6.5, 2.0, 54, 19),
    spot(8.0, 2.0, 19, 19),
];

/// Core with halo: centre, texels per radius.
const SPARK: ([usize; 2], f32) = ([82, 82], 4.0);
/// Halo radius over core radius.
const HALO: f32 = 2.6;
/// Halo strength beside the core.
const HALO_TOP: f32 = 0.4;

/// Largest radius the sprites serve.
pub(super) const MAX_R: f32 = 9.5;

/// Where a sprite sits, how big.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sprite {
    /// Texture position of the centre.
    pub mid: Pos2,
    /// Centre to clear edge, texture units.
    pub uv: Vec2,
    /// Centre to clear edge, points.
    pub ext: f32,
}

fn uv(at: [usize; 2]) -> Pos2 {
    pos2(
        (at[0] as f32 + 0.5) / SIZE[0] as f32,
        (at[1] as f32 + 0.5) / SIZE[1] as f32,
    )
}

fn span(texels: f32) -> Vec2 {
    vec2(texels / SIZE[0] as f32, texels / SIZE[1] as f32)
}

/// Closest disc, scaled to `radius` points.
#[inline]
pub(super) fn disc(radius: f32) -> Sprite {
    let r = radius.clamp(0.25, 2.0 * MAX_R);
    // geometric midpoints split the sizes
    let i = SPOTS
        .windows(2)
        .position(|w| r * r < w[0].r * w[1].r)
        .unwrap_or(SPOTS.len() - 1);
    let s = &SPOTS[i];
    let edge = s.r + 0.5;
    Sprite {
        mid: uv(s.at),
        uv: span(edge * s.dense),
        ext: edge * (r / s.r),
    }
}

/// Disc of `radius` with a soft halo.
#[inline]
pub(super) fn spark(radius: f32) -> Sprite {
    let (at, dense) = SPARK;
    Sprite {
        mid: uv(at),
        uv: span(HALO * dense),
        ext: HALO * radius,
    }
}

fn image() -> ColorImage {
    let mut img = ColorImage::filled(SIZE, Color32::TRANSPARENT);
    let mut put = |x: usize, y: usize, a: f32| {
        let a = (255.0 * a).round().clamp(0.0, 255.0) as u8;
        img.pixels[y * SIZE[0] + x] = Color32::from_rgba_premultiplied(a, a, a, a);
    };
    let mut stamp = |at: [usize; 2], reach: usize, f: &dyn Fn(f32) -> f32| {
        for y in at[1] - reach..=at[1] + reach {
            for x in at[0] - reach..=at[0] + reach {
                let d = (x as f32 - at[0] as f32).hypot(y as f32 - at[1] as f32);
                put(x, y, f(d));
            }
        }
    };
    for s in &SPOTS {
        let reach = ((s.r + 0.5) * s.dense).ceil() as usize;
        stamp(s.at, reach, &|d| (s.r + 0.5 - d / s.dense).clamp(0.0, 1.0));
    }
    let (at, dense) = SPARK;
    stamp(at, (HALO * dense).ceil() as usize, &|d| {
        let x = d / dense;
        let core = ((1.0 - x) * 2.0 + 0.5).clamp(0.0, 1.0);
        let fall = ((HALO - x) / (HALO - 1.0)).clamp(0.0, 1.0);
        core + (1.0 - core) * HALO_TOP * fall * fall
    });
    for y in 90..95 {
        for x in 122..127 {
            put(x, y, 1.0);
        }
    }
    img
}

/// Shared texture; made on first use.
pub(super) fn texture(ctx: &egui::Context) -> TextureId {
    let key = egui::Id::unique("scene3d_sprites");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        return t.id();
    }
    let t = ctx.load_texture("scene3d_sprites", image(), TextureOptions::LINEAR);
    let id = t.id();
    ctx.data_mut(|d| d.insert_temp(key, t));
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_do_not_touch() {
        // reach plus one clear texel
        let mut boxes: Vec<[f32; 4]> = SPOTS
            .iter()
            .map(|s| (s.at, (s.r + 0.5) * s.dense))
            .chain([(SPARK.0, HALO * SPARK.1), ([124, 92], 2.0)])
            .map(|(at, r)| {
                let (x, y, r) = (at[0] as f32, at[1] as f32, r.ceil());
                [x - r, y - r, x + r, y + r]
            })
            .collect();
        while let Some(a) = boxes.pop() {
            assert!(a[0] >= 0.0 && a[1] >= 0.0, "{a:?}");
            assert!(a[2] < SIZE[0] as f32 && a[3] < SIZE[1] as f32, "{a:?}");
            for b in &boxes {
                let apart = a[2] < b[0] || b[2] < a[0] || a[3] < b[1] || b[3] < a[1];
                assert!(apart, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn discs_keep_their_area() {
        let img = image();
        for r in [0.5f32, 0.8, 1.3, 2.0, 2.6, 4.5, 7.0, 9.0] {
            let s = disc(r);
            // integrate coverage along a diameter
            let n = 2000;
            let mut sum = 0.0;
            for i in 0..n {
                let u = 2.0 * (i as f32 + 0.5) / n as f32 - 1.0;
                let x = (s.mid.x + u * s.uv.x) * SIZE[0] as f32 - 0.5;
                let row = (s.mid.y * SIZE[1] as f32 - 0.5).round() as usize;
                let (i0, f) = (x.floor(), x - x.floor());
                let at = |c: f32| img.pixels[row * SIZE[0] + c as usize].a() as f32 / 255.0;
                sum += at(i0) * (1.0 - f) + at(i0 + 1.0) * f;
            }
            let width = sum * 2.0 * s.ext / n as f32;
            assert!((width / (2.0 * r) - 1.0).abs() < 0.03, "{r}: {width}");
        }
        assert_eq!(img.pixels[92 * SIZE[0] + 124], Color32::WHITE);
    }
}
