//! Soft planar shadows as one small texture.
//!
//! Each solid is flattened along the sunlight,
//! so overlapping faces never darken twice.

use egui::{Color32, ColorImage, TextureHandle, TextureId, TextureOptions, Ui};

use super::{v3, V3};

/// Texels along the longer side.
const SIZE: f32 = 384.0;
/// Lowest sun that still casts.
const LOWEST: f32 = 0.05;

/// Shadow of solids on the plane z = `z`.
pub struct Shadow {
    /// Shift in x, y per unit of height.
    slope: [f32; 2],
    z: f32,
    lo: [f32; 2],
    /// World units per texel.
    texel: f32,
    n: [usize; 2],
    /// Coverage of the solid being added.
    mask: Vec<f32>,
    /// Light still getting through.
    clear: Vec<f32>,
}

impl Shadow {
    /// Room for the shadows of `points`.
    ///
    /// None when the sun is too low.
    pub fn new(
        toward_sun: V3,
        z: f32,
        points: impl Iterator<Item = V3>,
        spare: f32,
        most: f32,
    ) -> Option<Self> {
        if toward_sun.z < LOWEST {
            return None;
        }
        let slope = [-toward_sun.x / toward_sun.z, -toward_sun.y / toward_sun.z];
        let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for p in points {
            let q = [
                p.x + slope[0] * (p.z - z).max(0.0),
                p.y + slope[1] * (p.z - z).max(0.0),
            ];
            for a in 0..2 {
                lo[a] = lo[a].min(q[a]);
                hi[a] = hi[a].max(q[a]);
            }
        }
        if !(lo[0] < hi[0] && lo[1] < hi[1]) {
            return None;
        }
        // long evening shadows end somewhere
        let lo = lo.map(|x| (x - spare).max(-most));
        let hi = hi.map(|x| (x + spare).min(most));
        let size = [hi[0] - lo[0], hi[1] - lo[1]];
        if size[0] <= 0.0 || size[1] <= 0.0 {
            return None;
        }
        let texel = size[0].max(size[1]) / SIZE;
        let n = size.map(|s| ((s / texel) as usize).max(8));
        Some(Self {
            slope,
            z,
            lo,
            texel,
            n,
            mask: vec![0.0; n[0] * n[1]],
            clear: vec![1.0; n[0] * n[1]],
        })
    }

    /// Where a point's shadow falls, texels.
    fn fall(&self, p: V3) -> [f32; 2] {
        let h = (p.z - self.z).max(0.0);
        [
            (p.x + self.slope[0] * h - self.lo[0]) / self.texel,
            (p.y + self.slope[1] * h - self.lo[1]) / self.texel,
        ]
    }

    /// Add one face of the current solid.
    ///
    /// `cover` 0…1; the densest face counts.
    pub fn triangle(&mut self, p: [V3; 3], cover: f32) {
        let q = p.map(|p| self.fall(p));
        let [nx, ny] = self.n;
        let range = |a: usize, n: usize| {
            let lo = q.iter().map(|q| q[a]).fold(f32::INFINITY, f32::min);
            let hi = q.iter().map(|q| q[a]).fold(f32::NEG_INFINITY, f32::max);
            (lo - 0.5).ceil().max(0.0) as usize..((hi + 0.5).floor().max(0.0) as usize).min(n)
        };
        let side = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
            (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        };
        let area = side(q[0], q[1], q[2]);
        if area.abs() < 1e-9 {
            return;
        }
        let turn = area.signum();
        for j in range(1, ny) {
            for i in range(0, nx) {
                let c = [i as f32 + 0.5, j as f32 + 0.5];
                let inside = (0..3).all(|k| turn * side(q[k], q[(k + 1) % 3], c) >= 0.0);
                if inside {
                    let m = &mut self.mask[j * nx + i];
                    *m = m.max(cover);
                }
            }
        }
    }

    /// Convex face of the current solid.
    pub fn face(&mut self, p: &[V3], cover: f32) {
        for k in 1..p.len().saturating_sub(1) {
            self.triangle([p[0], p[k], p[k + 1]], cover);
        }
    }

    /// Blur the solid, lay it down.
    ///
    /// `soft`: world units.
    pub fn done(&mut self, darkness: f32, soft: f32) {
        let r = (soft / self.texel).round().max(1.0) as usize;
        // three boxes: nearly a Gaussian
        for _ in 0..3 {
            blur(&mut self.mask, self.n, r);
        }
        for (c, m) in self.clear.iter_mut().zip(&mut self.mask) {
            *c *= 1.0 - darkness * *m;
            *m = 0.0;
        }
    }

    /// Shadow colour with coverage as alpha.
    pub fn image(&self, ink: Color32) -> ColorImage {
        let [nx, ny] = self.n;
        // no hard cut at the border
        let edge = |i: usize, n: usize| (10.0 * (i.min(n - 1 - i) as f32) / n as f32).min(1.0);
        let px = self.clear.iter().enumerate().map(|(k, c)| {
            let a = (1.0 - c) * edge(k % nx, nx) * edge(k / nx, ny);
            ink.gamma_multiply(a)
        });
        ColorImage::new([nx, ny], px.collect())
    }

    /// Corners at uv (0,0) (1,0) (1,1) (0,1).
    pub fn corners(&self) -> [V3; 4] {
        let [w, h] = self.n.map(|n| n as f32 * self.texel);
        let at = |u: f32, v: f32| v3(self.lo[0] + u * w, self.lo[1] + v * h, self.z);
        [at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)]
    }
}

/// A shadow kept until something moves.
#[derive(Default)]
pub struct ShadowMap {
    key: Option<u64>,
    texture: Option<TextureHandle>,
    corners: Option<[V3; 4]>,
}

impl ShadowMap {
    /// Cast again when `key` changed.
    pub fn update(
        &mut self,
        ui: &Ui,
        key: u64,
        ink: Color32,
        cast: impl FnOnce() -> Option<Shadow>,
    ) {
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        let shadow = cast();
        self.corners = shadow.as_ref().map(Shadow::corners);
        if let Some(s) = shadow {
            let img = s.image(ink);
            match &mut self.texture {
                Some(t) => t.set(img, TextureOptions::LINEAR),
                None => {
                    let t = ui
                        .ctx()
                        .load_texture("scene3d_shadow", img, TextureOptions::LINEAR);
                    self.texture = Some(t);
                }
            }
        }
    }

    /// Texture and corners, uv (0,0) first.
    pub fn quad(&self) -> Option<(TextureId, [V3; 4])> {
        Some((self.texture.as_ref()?.id(), self.corners?))
    }
}

/// Running mean of `2r + 1` texels, both ways.
fn blur(v: &mut [f32], n: [usize; 2], r: usize) {
    let mut line = vec![0.0; n[0].max(n[1])];
    let mut pass = |v: &mut [f32], start: usize, step: usize, n: usize| {
        for (i, l) in line[..n].iter_mut().enumerate() {
            *l = v[start + i * step];
        }
        let k = 1.0 / (2 * r + 1) as f32;
        let mut sum: f32 = line[..r.min(n)].iter().sum();
        for i in 0..n {
            if i + r < n {
                sum += line[i + r];
            }
            if i > r {
                sum -= line[i - r - 1];
            }
            v[start + i * step] = (k * sum).max(0.0);
        }
    };
    for j in 0..n[1] {
        pass(v, j * n[0], 1, n[0]);
    }
    for i in 0..n[0] {
        pass(v, i, n[0], n[1]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unit plate at height `z`.
    fn plate(z: f32) -> [V3; 4] {
        [
            v3(-0.5, -0.5, z),
            v3(0.5, -0.5, z),
            v3(0.5, 0.5, z),
            v3(-0.5, 0.5, z),
        ]
    }

    /// Centre of darkness and its total area.
    fn weigh(s: &Shadow) -> ([f32; 2], f32) {
        let (mut m, mut at) = (0.0, [0.0; 2]);
        for (k, c) in s.clear.iter().enumerate() {
            let w = 1.0 - c;
            m += w;
            at[0] += w * (s.lo[0] + (k % s.n[0]) as f32 * s.texel);
            at[1] += w * (s.lo[1] + (k / s.n[0]) as f32 * s.texel);
        }
        (at.map(|x| x / m), m * s.texel * s.texel)
    }

    #[test]
    fn shadow_falls_away_from_the_sun() {
        // sun at 45° over +x: shift equals height
        let sun = v3(1.0, 0.0, 1.0).norm();
        let p = plate(2.0);
        let mut s = Shadow::new(sun, 0.0, p.into_iter(), 1.0, 50.0).unwrap();
        s.face(&p, 1.0);
        // the same face twice is no darker
        s.face(&p, 1.0);
        s.done(0.5, 0.1);
        let (at, area) = weigh(&s);
        assert!((at[0] + 2.0).abs() < 0.05 && at[1].abs() < 0.05, "{at:?}");
        assert!((area - 0.5).abs() < 0.02, "{area}");
    }

    #[test]
    fn no_sun_no_shadow() {
        let p = plate(1.0);
        assert!(Shadow::new(-V3::Z, 0.0, p.into_iter(), 1.0, 9.0).is_none());
        assert!(Shadow::new(V3::X, 0.0, p.into_iter(), 1.0, 9.0).is_none());
        assert!(Shadow::new(V3::Z, 0.0, std::iter::empty(), 1.0, 9.0).is_none());
        // sun 6° up: the shadow falls past the edge
        let low = v3(-1.0, 0.0, 0.1).norm();
        assert!(Shadow::new(low, 0.0, plate(4.0).into_iter(), 1.0, 9.0).is_none());
    }
}
