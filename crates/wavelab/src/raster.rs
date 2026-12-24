//! egui meshes to pixels, on the CPU.
//!
//! Same blending as the window: gamma space, premultiplied.
//! Every pixel is the mean of n×n samples.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use egui::epaint::textures::TexturesDelta;
use egui::epaint::{ClippedPrimitive, ImageData, Mesh, Primitive, Vertex};
use egui::{Color32, ColorImage, TextureFilter, TextureId};

/// Output rows done at once.
const BAND: usize = 24;
/// Vertex positions snap to 1/256 sample.
const SNAP: f32 = 256.0;

/// Textures as the window would hold them.
#[derive(Default)]
pub struct Textures(HashMap<TextureId, (ColorImage, bool)>);

impl Textures {
    /// Take the changes of one frame.
    pub fn apply(&mut self, delta: &mut TexturesDelta) {
        for (id, list) in delta.set.drain() {
            for d in list {
                let ImageData::Color(img) = d.image;
                let smooth = d.options.magnification == TextureFilter::Linear;
                let Some([x, y]) = d.pos else {
                    self.0.insert(id, ((*img).clone(), smooth));
                    continue;
                };
                if let Some((whole, _)) = self.0.get_mut(&id) {
                    let ([w, h], full) = (img.size, whole.size[0]);
                    for row in 0..h {
                        whole.pixels[(y + row) * full + x..][..w]
                            .copy_from_slice(&img.pixels[row * w..][..w]);
                    }
                }
            }
        }
        for id in delta.free.drain() {
            self.0.remove(&id);
        }
    }
}

fn floats(c: Color32) -> [f32; 4] {
    c.to_array().map(f32::from)
}

/// Texel mix at `u`, `v`; edges repeat.
fn sample((img, smooth): &(ColorImage, bool), u: f32, v: f32) -> [f32; 4] {
    let [w, h] = img.size;
    let at = |x: isize, y: isize| {
        let x = x.clamp(0, w as isize - 1) as usize;
        let y = y.clamp(0, h as isize - 1) as usize;
        floats(img.pixels[y * w + x])
    };
    let (x, y) = (u * w as f32, v * h as f32);
    if !smooth {
        return at(x.floor() as isize, y.floor() as isize);
    }
    let (x, y) = (x - 0.5, y - 0.5);
    let (i, j) = (x.floor(), y.floor());
    let (f, g) = (x - i, y - j);
    let (i, j) = (i as isize, j as isize);
    let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
    std::array::from_fn(|k| {
        let top = a[k] + f * (b[k] - a[k]);
        let low = c[k] + f * (d[k] - c[k]);
        top + g * (low - top)
    })
}

/// A strip of samples being painted.
struct Strip {
    /// First sample row and size.
    y0: i64,
    w: usize,
    h: usize,
    px: Vec<[f32; 3]>,
}

/// Sample rectangle, half open.
#[derive(Clone, Copy)]
struct Clip {
    x: (i64, i64),
    y: (i64, i64),
}

impl Strip {
    fn mesh(&mut self, m: &Mesh, tex: Option<&(ColorImage, bool)>, k: f32, clip: Clip) {
        for t in m.indices.chunks(3) {
            if let &[a, b, c] = t {
                let v = [a, b, c].map(|i| &m.vertices[i as usize]);
                self.triangle(v, tex, k, clip);
            }
        }
    }

    /// Fill with the top-left rule: no seams.
    fn triangle(&mut self, v: [&Vertex; 3], tex: Option<&(ColorImage, bool)>, k: f32, clip: Clip) {
        let snap = |x: f32| (x * k * SNAP).round() as i64;
        let mut p = v.map(|v| [snap(v.pos.x), snap(v.pos.y)]);
        let mut v = v;
        let area = |p: &[[i64; 2]; 3]| {
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0])
        };
        let mut size = area(&p);
        if size == 0 {
            return;
        }
        if size < 0 {
            p.swap(1, 2);
            v.swap(1, 2);
            size = -size;
        }
        let one = SNAP as i64;
        let (lo, hi) = p
            .iter()
            .fold((i64::MAX, i64::MIN), |(l, h), p| (l.min(p[1]), h.max(p[1])));
        let first = lo.div_euclid(one).max(clip.y.0).max(self.y0);
        let last = (hi.div_euclid(one) + 1)
            .min(clip.y.1)
            .min(self.y0 + self.h as i64);
        if first >= last {
            return;
        }
        // edge i lies opposite corner i
        let edges: [(i64, i64, i64); 3] = std::array::from_fn(|i| {
            let (a, b) = (p[(i + 1) % 3], p[(i + 2) % 3]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let own = dy < 0 || (dy == 0 && dx > 0);
            // w = dx·(y − ay) − dy·(x − ax)
            (-dy, dx, dy * a[0] - dx * a[1] - i64::from(!own))
        });
        let c = v.map(|v| floats(v.color));
        let flat_uv = v[0].uv == v[1].uv && v[1].uv == v[2].uv;
        let paint = match (tex, flat_uv) {
            (Some(t), true) => Some(sample(t, v[0].uv.x, v[0].uv.y)),
            (Some(_), false) => None,
            (None, _) => Some([255.0; 4]),
        };
        let inv = 1.0 / size as f32;
        for y in first..last {
            let yc = y * one + one / 2;
            let (mut from, mut to) = (clip.x.0, clip.x.1);
            for (a, b, c) in edges {
                // a·x + rest ≥ 0 at sample centres
                let rest = b * yc + c + a * (one / 2);
                let step = a * one;
                match step.signum() {
                    1 => from = from.max((-rest + step - 1).div_euclid(step)),
                    -1 => to = to.min(rest.div_euclid(-step) + 1),
                    _ if rest < 0 => to = from,
                    _ => {}
                }
            }
            if from >= to {
                continue;
            }
            let row = (y - self.y0) as usize * self.w;
            let out = &mut self.px[row + from as usize..row + to as usize];
            // corner weights along the row
            let w = |i: usize, x: i64| {
                let (a, b, c) = edges[i];
                (a * (x * one + one / 2) + b * yc + c) as f32 * inv
            };
            let start = [0, 1, 2].map(|i| w(i, from));
            let step = [0, 1, 2].map(|i| (edges[i].0 * one) as f32 * inv);
            for (n, px) in out.iter_mut().enumerate() {
                let w: [f32; 3] = std::array::from_fn(|i| start[i] + n as f32 * step[i]);
                let mix = |f: [f32; 3]| f[0] * w[0] + f[1] * w[1] + f[2] * w[2];
                let t = match (paint, tex) {
                    (Some(t), _) => t,
                    (None, Some(t)) => sample(
                        t,
                        mix([v[0].uv.x, v[1].uv.x, v[2].uv.x]),
                        mix([v[0].uv.y, v[1].uv.y, v[2].uv.y]),
                    ),
                    (None, None) => [255.0; 4],
                };
                let s: [f32; 4] =
                    std::array::from_fn(|k| mix([c[0][k], c[1][k], c[2][k]]) * t[k] / 255.0);
                let left = 1.0 - s[3] / 255.0;
                for k in 0..3 {
                    px[k] = (s[k] + px[k] * left).clamp(0.0, 255.0);
                }
            }
        }
    }
}

/// Paint into an image of `size` pixels.
///
/// `scale`: pixels per point; `n`: samples per side.
pub fn paint(
    prims: &[ClippedPrimitive],
    textures: &Textures,
    size: [usize; 2],
    scale: f32,
    n: usize,
    back: Color32,
) -> ColorImage {
    let [w, h] = size;
    let k = scale * n as f32;
    let next = AtomicUsize::new(0);
    let rows = Mutex::new(vec![Color32::BLACK; w * h]);
    let work = || loop {
        let y = next.fetch_add(BAND, Ordering::Relaxed);
        if y >= h {
            return;
        }
        let tall = BAND.min(h - y);
        let [r, g, b, _] = floats(back);
        let mut s = Strip {
            y0: (y * n) as i64,
            w: w * n,
            h: tall * n,
            px: vec![[r, g, b]; w * n * tall * n],
        };
        for p in prims {
            let Primitive::Mesh(m) = &p.primitive else {
                continue;
            };
            // whole pixels, as the window clips
            let edge = |x: f32, most: usize| ((x * scale).round() as i64).clamp(0, most as i64);
            let one = n as i64;
            let clip = Clip {
                x: (
                    edge(p.clip_rect.min.x, w) * one,
                    edge(p.clip_rect.max.x, w) * one,
                ),
                y: (
                    edge(p.clip_rect.min.y, h) * one,
                    edge(p.clip_rect.max.y, h) * one,
                ),
            };
            if clip.y.0 < s.y0 + s.h as i64 && clip.y.1 > s.y0 && clip.x.0 < clip.x.1 {
                s.mesh(m, textures.0.get(&m.texture_id), k, clip);
            }
        }
        let share = 1.0 / (n * n) as f32;
        let mut out = Vec::with_capacity(w * tall);
        for row in 0..tall {
            for col in 0..w {
                let mut sum = [0.0f32; 3];
                for j in 0..n {
                    for px in &s.px[(row * n + j) * s.w + col * n..][..n] {
                        for (a, b) in sum.iter_mut().zip(px) {
                            *a += b;
                        }
                    }
                }
                let [r, g, b] = sum.map(|x| (x * share + 0.5) as u8);
                out.push(Color32::from_rgb(r, g, b));
            }
        }
        let mut all = rows.lock().expect("no painter panics");
        all[y * w..(y + tall) * w].copy_from_slice(&out);
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(work);
        }
    });
    ColorImage::new(size, rows.into_inner().expect("no painter panics"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, Rect};

    fn quad(m: &mut Mesh, r: Rect, c: Color32) {
        let i = m.vertices.len() as u32;
        for p in [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
        ] {
            m.colored_vertex(p, c);
        }
        m.add_triangle(i, i + 1, i + 2);
        m.add_triangle(i, i + 2, i + 3);
    }

    fn shot(m: Mesh, clip: Rect, n: usize) -> ColorImage {
        let p = ClippedPrimitive {
            clip_rect: clip,
            primitive: Primitive::Mesh(m),
        };
        paint(&[p], &Textures::default(), [8, 6], 2.0, n, Color32::WHITE)
    }

    #[test]
    fn shared_edges_blend_once() {
        let half = Color32::from_black_alpha(128);
        let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(4.0, 3.0));
        for n in [1, 2, 3] {
            let mut m = Mesh::default();
            quad(&mut m, all, half);
            let img = shot(m, all, n);
            assert!(img.pixels.iter().all(|p| *p == Color32::from_gray(127)));
        }
    }

    #[test]
    fn covers_by_area_and_clips() {
        // half a pixel at 2 pixels per point
        let r = Rect::from_min_max(pos2(0.25, 0.0), pos2(4.0, 3.0));
        let clip = Rect::from_min_max(pos2(0.0, 0.0), pos2(4.0, 2.0));
        let mut m = Mesh::default();
        quad(&mut m, r, Color32::BLACK);
        let img = shot(m, clip, 2);
        assert_eq!(img.pixels[0], Color32::from_gray(128));
        assert_eq!(img.pixels[1], Color32::BLACK);
        assert_eq!(img.pixels[4 * 8 + 3], Color32::WHITE, "below the clip");
    }

    #[test]
    fn textures_mix_and_patch() {
        let grey = |g| ColorImage::filled([2, 1], Color32::from_gray(g));
        let mut img = grey(0);
        img.pixels[1] = Color32::from_gray(200);
        let t = (img, true);
        assert_eq!(sample(&t, 0.5, 0.5)[0], 100.0);
        assert_eq!(sample(&t, 0.0, 0.5)[0], 0.0);
        assert_eq!(sample(&(t.0, false), 0.6, 0.5)[0], 200.0);
    }
}
