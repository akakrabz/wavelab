//! Wavefront shells; pattern on a surface.
//!
//! Shells: far-field phase and amplitude per
//! direction, spheres moving out at c.

use egui::{Color32, ColorImage, RichText, Slider, TextureHandle, TextureOptions, Ui};
use lab_ui::scene3d::{ColourBar, Corner, Scene, V3};
use lab_ui::Palette;
use rf_core::C64;
use std::cell::RefCell;
use std::f64::consts::{PI, TAU};

use super::flow::{add, dot, exit_distance, extent, len, mean_flow, smooth, sub, unit, P3};
use super::{Layer, LayerCtx};
use crate::model::FieldSource;

/// Far radius for phase samples, λ.
const FAR: f64 = 1000.0;
/// Cells per wall side, full detail.
const WALL_CELLS: usize = 64;
/// Faces dimmer than this are skipped.
const DIM: f32 = 0.03;

/// Where the pattern is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Canvas {
    Off,
    /// Sphere just inside the box.
    Sphere,
    /// Box walls facing away.
    Walls,
}

/// One lat-long patch of a shell.
#[derive(Clone, Copy, Debug)]
struct Face {
    v: [u32; 4],
    /// Reference phase, cycles.
    phase: f32,
    /// Corner phases minus reference, cycles.
    d: [f32; 4],
    /// Phase jumps here: a null between.
    null: [bool; 4],
    /// Beyond this radius: outside the box.
    reach: f32,
}

/// Lat-long grid of unit directions.
struct Grid {
    nt: usize,
    np: usize,
    dirs: Vec<P3>,
}

impl Grid {
    fn new(nt: usize, np: usize) -> Self {
        let mut dirs = Vec::with_capacity((nt + 1) * (np + 1));
        for i in 0..=nt {
            let th = PI * i as f64 / nt as f64;
            for j in 0..=np {
                let ph = TAU * j as f64 / np as f64;
                dirs.push([th.sin() * ph.cos(), th.sin() * ph.sin(), th.cos()]);
            }
        }
        Self { nt, np, dirs }
    }

    fn quads(&self) -> impl Iterator<Item = [u32; 4]> + '_ {
        let w = self.np + 1;
        (0..self.nt).flat_map(move |i| {
            (0..self.np).map(move |j| {
                let k = |a: usize, b: usize| (a * w + b) as u32;
                [k(i, j), k(i + 1, j), k(i + 1, j + 1), k(i, j + 1)]
            })
        })
    }
}

/// Far-field phasors along û, ×R e^{jkR}.
///
/// û: toward the wire axis, ⟂ r̂.
fn far_phasors(src: &dyn FieldSource, c: P3, dirs: &[P3]) -> Vec<C64> {
    let pts: Vec<P3> = dirs.iter().map(|d| add(c, *d, FAR)).collect();
    let back = C64::from_polar(FAR, TAU * FAR);
    let zero = C64::new(0.0, 0.0);
    let mut e = vec![[zero; 3]; pts.len()];
    match src.elements().first() {
        Some(g) if src.fill_e(&pts, &mut e) => e
            .iter()
            .zip(dirs)
            .map(|(e, d)| {
                let mut u = add(g.axis, *d, -dot(g.axis, *d));
                if len(u) < 1e-9 {
                    u = [1.0, 0.0, 0.0];
                }
                let u = unit(u);
                (e[0] * u[0] + e[1] * u[1] + e[2] * u[2]) * back
            })
            .collect(),
        _ => pts.iter().map(|p| src.scalar(*p) * back).collect(),
    }
}

/// Wrap to (−½, ½] cycles.
fn wrap(x: f32) -> f32 {
    x - x.round()
}

/// First shell radius along phase `ph`, 0…1.
///
/// Crests: t − r + φ whole.
#[inline]
fn crest(t: f32, ph: f32) -> f32 {
    // t in 0…1, ph in ±½
    let x = t + ph;
    if x < 0.0 {
        x + 1.0
    } else if x >= 1.0 {
        x - 1.0
    } else {
        x
    }
}

/// Room for a box-clipped quad.
const CLIP: usize = 10;

/// Clip a polygon to the box.
///
/// Returns the new vertex count.
fn clip_box(poly: &mut [(V3, f32); CLIP], mut n: usize, min: V3, max: V3) -> usize {
    let get = |p: &V3, k: usize| [p.x, p.y, p.z][k];
    for k in 0..3 {
        for (lim, s) in [(get(&min, k), 1.0), (get(&max, k), -1.0)] {
            let side = |p: &V3| s * (get(p, k) - lim);
            if poly[..n].iter().all(|p| side(&p.0) >= 0.0) {
                continue;
            }
            let src = *poly;
            let mut m = 0;
            for i in 0..n {
                let (a, b) = (src[i], src[(i + 1) % n]);
                let (da, db) = (side(&a.0), side(&b.0));
                if da >= 0.0 && m < CLIP {
                    poly[m] = a;
                    m += 1;
                }
                if (da >= 0.0) != (db >= 0.0) && m < CLIP {
                    let t = da / (da - db);
                    poly[m] = (a.0.lerp(b.0, t), a.1 + t * (b.1 - a.1));
                    m += 1;
                }
            }
            n = m;
            if n < 3 {
                return 0;
            }
        }
    }
    n
}

/// Shell vertex, worked out once per frame.
#[derive(Clone, Copy)]
struct Node {
    p: V3,
    /// Opacity, before the face's null test.
    a: f32,
    /// Walls it lies beyond, 6 bits.
    out: u8,
    corner: Option<Corner>,
}

/// Frame scratch, kept for its memory.
#[derive(Default)]
struct Nodes {
    /// Node per shell and direction, +1.
    slot: Vec<u32>,
    list: Vec<Node>,
    /// First crest per direction.
    base: Vec<f32>,
}

/// Walls that `p` lies beyond.
fn beyond(p: V3, min: V3, max: V3) -> u8 {
    (p.x < min.x) as u8
        | ((p.x > max.x) as u8) << 1
        | ((p.y < min.y) as u8) << 2
        | ((p.y > max.y) as u8) << 3
        | ((p.z < min.z) as u8) << 4
        | ((p.z > max.z) as u8) << 5
}

/// Translucent colour; glows on dark themes.
fn glow(c: Color32, a: f32, dark: bool) -> Color32 {
    if dark {
        // low alpha: mostly additive blend
        let f = |x: u8| (x as f32 * a).min(255.0) as u8;
        let al = (a * 0.35 * 255.0).min(255.0) as u8;
        Color32::from_rgba_premultiplied(f(c.r()), f(c.g()), f(c.b()), al)
    } else {
        // plain blend needs more ink
        Palette::fade(c, (1.6 * a).min(1.0))
    }
}

/// Inside distance to the nearest wall.
fn wall_gap(p: P3, min: P3, max: P3) -> f64 {
    (0..3)
        .map(|k| (p[k] - min[k]).min(max[k] - p[k]))
        .fold(f64::INFINITY, f64::min)
}

pub struct Shells {
    on: bool,
    pub shells: bool,
    /// Crests and troughs, every λ/2.
    pub half_step: bool,
    pub opacity: f32,
    /// Brightness ∝ |E|², not |E|.
    pub power: bool,
    pub canvas: Canvas,
    pub floor_db: f32,
    // caches below
    grid: Grid,
    /// Far amplitude, max 1.
    amp: Vec<f32>,
    /// Far phase per direction, cycles.
    phase: Vec<f32>,
    /// Brightness per direction, max 1.
    weight: Vec<f32>,
    /// Grid directions, single precision.
    dirs: Vec<V3>,
    /// Centre to wall per direction.
    reach: Vec<f32>,
    faces: Vec<Face>,
    nodes: RefCell<Nodes>,
    centre: P3,
    r_start: f32,
    r_end: f32,
    /// Pattern sphere radius.
    sphere_r: f64,
    /// dB per sphere vertex.
    sphere_db: Vec<f32>,
    wall_n: usize,
    wall_tex: [Option<TextureHandle>; 6],
    wall_key: Option<(u32, u64, u64)>,
    /// Counts rebuilds, for repaint keys.
    built: u64,
    /// dB per wall vertex, 6 walls.
    wall_db: Vec<f32>,
    /// Finer walls still being sampled.
    scan: Option<Scan>,
    /// Rebuilt this frame: refine later.
    fresh: bool,
    coarse: bool,
    scalar_only: bool,
    pal: Palette,
}

impl Default for Shells {
    fn default() -> Self {
        Self {
            on: false,
            shells: true,
            half_step: false,
            opacity: 0.35,
            power: false,
            canvas: Canvas::Off,
            floor_db: -30.0,
            grid: Grid::new(2, 4),
            amp: Vec::new(),
            phase: Vec::new(),
            weight: Vec::new(),
            dirs: Vec::new(),
            reach: Vec::new(),
            faces: Vec::new(),
            nodes: RefCell::default(),
            centre: [0.0; 3],
            r_start: 1.0,
            r_end: 1.0,
            sphere_r: 1.0,
            sphere_db: Vec::new(),
            wall_n: 0,
            wall_tex: Default::default(),
            wall_key: None,
            built: 0,
            wall_db: Vec::new(),
            scan: None,
            fresh: false,
            coarse: false,
            scalar_only: false,
            pal: Palette::new(true),
        }
    }
}

/// Wall `w`: axis, outward sign.
fn wall(w: usize) -> (usize, f64) {
    (w / 2, if w.is_multiple_of(2) { -1.0 } else { 1.0 })
}

/// Point (u, v ∈ 0…1), wall `w`.
fn wall_point(w: usize, u: f64, v: f64, min: P3, max: P3, out: f64) -> P3 {
    let (k, s) = wall(w);
    let (a, b) = ((k + 1) % 3, (k + 2) % 3);
    let mut p = [0.0; 3];
    p[k] = if s > 0.0 { max[k] + out } else { min[k] - out };
    p[a] = min[a] + u * (max[a] - min[a]);
    p[b] = min[b] + v * (max[b] - min[b]);
    p
}

/// Power densities to dB re max.
fn to_db(v: &mut [f32]) {
    let top = v.iter().copied().fold(0.0f32, f32::max);
    for x in v.iter_mut() {
        *x = if top > 0.0 {
            10.0 * (x.max(top * 1e-9) / top).log10()
        } else {
            -90.0
        };
    }
}

/// Power density along the normals, ≥ 0.
fn flux(ctx: &LayerCtx, pts: &[P3], normal: impl Fn(usize) -> P3, out: &mut Vec<f32>) {
    let (src, c) = (ctx.source, ctx.emitter);
    let zero = [C64::new(0.0, 0.0); 3];
    let (mut e, mut h) = (vec![zero; pts.len()], vec![zero; pts.len()]);
    ctx.spend(pts.len());
    if src.fill_eh(pts, &mut e, &mut h) {
        let s = e.iter().zip(&h).enumerate();
        out.extend(s.map(|(i, (e, h))| dot(mean_flow(e, h), normal(i)).max(0.0) as f32));
    } else {
        out.extend(pts.iter().enumerate().map(|(i, p)| {
            let cos = dot(unit(sub(*p, c)), normal(i)).max(0.0);
            (src.scalar(*p).norm_sqr() * cos) as f32
        }));
    }
}

/// Wall patterns still being sampled.
struct Scan {
    /// Cells per wall side.
    n: usize,
    /// Six walls, one after another.
    power: Vec<f32>,
}

impl Scan {
    fn new(n: usize) -> Self {
        Self {
            n,
            power: Vec::with_capacity(6 * (n + 1) * (n + 1)),
        }
    }
}

impl Shells {
    #[allow(clippy::needless_range_loop)]
    fn build_shells(&mut self, src: &dyn FieldSource) {
        self.faces.clear();
        if !self.shells {
            return;
        }
        let far = self.far_field(src);
        self.amp = far.iter().map(|f| f.norm() as f32).collect();
        self.phase = far.iter().map(|f| (f.arg() / TAU) as f32).collect();
        let top = self.amp.iter().copied().fold(0.0f32, f32::max);
        if top > 0.0 {
            self.amp.iter_mut().for_each(|a| *a /= top);
        }
        let k = self.power;
        self.weight = self
            .amp
            .iter()
            .map(|a| if k { a * a } else { *a })
            .collect();
        for v in self.grid.quads() {
            let a = v.map(|i| self.amp[i as usize]);
            // reference: brightest corner
            let r = (0..4).fold(0, |b, k| if a[k] > a[b] { k } else { b });
            if a[r] < DIM {
                continue;
            }
            let phase = self.phase[v[r] as usize];
            let mut d = v.map(|i| wrap(self.phase[i as usize] - phase));
            let null = d.map(|d| d.abs() > 0.25);
            for k in 0..4 {
                if null[k] {
                    d[k] = 0.0;
                }
            }
            if (0..4).all(|k| null[k] || self.weight[v[k] as usize] < DIM) {
                continue;
            }
            // slack: box corners poke through
            let reach = v.map(|i| self.reach[i as usize]);
            let reach = 1.08 * reach.into_iter().fold(0.0, f32::max) + 0.05;
            self.faces.push(Face {
                v,
                phase,
                d,
                null,
                reach,
            });
        }
    }

    /// Far phasor per grid direction.
    ///
    /// Poles and seam computed once.
    fn far_field(&self, src: &dyn FieldSource) -> Vec<C64> {
        let (nt, w) = (self.grid.nt, self.grid.np + 1);
        let twin = |i: usize| match (i / w, i % w) {
            (0, _) => 0,
            (t, _) if t == nt => nt * w,
            (t, p) if p == w - 1 => t * w,
            _ => i,
        };
        let n = self.grid.dirs.len();
        let own: Vec<usize> = (0..n).filter(|i| twin(*i) == *i).collect();
        let dirs: Vec<P3> = own.iter().map(|i| self.grid.dirs[*i]).collect();
        let f = far_phasors(src, self.centre, &dirs);
        let mut out = vec![C64::new(0.0, 0.0); n];
        for (i, f) in own.iter().zip(f) {
            out[*i] = f;
        }
        for i in 0..n {
            out[i] = out[twin(i)];
        }
        out
    }

    /// Power density through the sphere.
    fn build_sphere(&mut self, ctx: &LayerCtx) {
        let c = self.centre;
        self.sphere_r = (0.94 * wall_gap(c, ctx.min, ctx.max)).max(0.2);
        let r = self.sphere_r;
        let dirs = &self.grid.dirs;
        let pts: Vec<P3> = dirs.iter().map(|d| add(c, *d, r)).collect();
        let mut out = Vec::with_capacity(pts.len());
        flux(ctx, &pts, |i| dirs[i], &mut out);
        out.iter_mut().for_each(|x| *x *= (r * r) as f32);
        to_db(&mut out);
        self.sphere_db = out;
    }

    /// Continue a wall scan while budget lasts.
    fn scan_walls(&mut self, ctx: &LayerCtx, mut scan: Scan, room: usize) {
        let side = scan.n + 1;
        let total = 6 * side * side;
        let from = scan.power.len();
        let to = (from + room).min(total);
        let place = |i: usize| (i / (side * side), i / side % side, i % side);
        let pts: Vec<P3> = (from..to)
            .map(|i| {
                let (w, a, b) = place(i);
                let (u, v) = (a as f64 / scan.n as f64, b as f64 / scan.n as f64);
                wall_point(w, u, v, ctx.min, ctx.max, 0.0)
            })
            .collect();
        let normal = |i: usize| {
            let (k, s) = wall(place(from + i).0);
            let mut n = [0.0; 3];
            n[k] = s;
            n
        };
        flux(ctx, &pts, normal, &mut scan.power);
        if to < total {
            self.scan = Some(scan);
            return;
        }
        to_db(&mut scan.power);
        self.wall_n = scan.n;
        self.wall_db = scan.power;
        self.built += 1;
    }

    /// Colour for a dB value.
    fn paint(&self, pal: &Palette, db: f32, alpha: f32) -> Color32 {
        let x = 1.0 - db / self.floor_db;
        // continuous fade below the floor
        let a = alpha * (0.3 + 0.7 * smooth(-0.4, 0.0, x));
        Palette::fade(pal.level(x.max(0.0)), a)
    }

    fn draw_sphere(&self, scene: &mut Scene, ctx: &LayerCtx) {
        let cam = ctx.camera;
        let ortho = cam.near().is_none();
        let (eye, back) = (cam.eye(), cam.back());
        let c = V3::from_f64(self.centre);
        let r = self.sphere_r as f32;
        let corners: Vec<Corner> = self
            .dirs
            .iter()
            .zip(&self.sphere_db)
            .map(|(d, db)| {
                let p = c + *d * r;
                let to_eye = if ortho { back } else { (eye - p).norm() };
                // see through the near side
                let near = smooth(-0.12, 0.12, d.dot(to_eye));
                scene.corner(p, self.paint(&ctx.pal, *db, 0.85 - 0.73 * near))
            })
            .collect();
        for v in self.grid.quads() {
            scene.face(&v.map(|i| corners[i as usize]));
        }
    }

    fn draw_walls(&self, scene: &mut Scene, ctx: &LayerCtx) {
        let cam = ctx.camera;
        let ortho = cam.near().is_none();
        let eye = cam.eye().to_f64();
        // just outside: grid lines stay visible
        let out = 0.004 * (ctx.max[0] - ctx.min[0]);
        for w in 0..6 {
            let (k, s) = wall(w);
            let mid = wall_point(w, 0.5, 0.5, ctx.min, ctx.max, 0.0);
            let to_eye = if ortho {
                cam.back().to_f64()
            } else {
                sub(eye, mid)
            };
            // only walls behind the scene
            if to_eye[k] * s >= 0.0 {
                continue;
            }
            let Some(tex) = &self.wall_tex[w] else {
                continue;
            };
            let at = |u: f64, v: f64| V3::from_f64(wall_point(w, u, v, ctx.min, ctx.max, out));
            let quad = [at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)];
            // far walls: always behind the rest
            scene.backdrop_quad(tex.id(), quad, Color32::WHITE, 12);
        }
    }

    /// Wall images for the current floor.
    fn paint_walls(&mut self, ui: &Ui, pal: &Palette) {
        let key = (self.floor_db.to_bits(), pal.key(), self.built);
        if self.wall_key == Some(key) || self.wall_db.is_empty() {
            return;
        }
        self.wall_key = Some(key);
        let n = self.wall_n + 1;
        for w in 0..6 {
            let base = w * n * n;
            // row ↔ v, column ↔ u
            let pixels = (0..n * n)
                .map(|i| {
                    let (row, col) = (i / n, i % n);
                    self.paint(pal, self.wall_db[base + col * n + row], 0.85)
                })
                .collect();
            let img = ColorImage::new([n, n], pixels);
            match &mut self.wall_tex[w] {
                Some(t) => t.set(img, TextureOptions::LINEAR),
                None => {
                    let name = format!("field3d_wall{w}");
                    self.wall_tex[w] =
                        Some(ui.ctx().load_texture(name, img, TextureOptions::LINEAR));
                }
            }
        }
    }

    #[inline(never)]
    fn draw_shells(&self, scene: &mut Scene, ctx: &LayerCtx, t: f64) {
        let cam = ctx.camera;
        let ortho = cam.near().is_none();
        let (eye, back) = (cam.eye(), cam.back());
        let step = if self.half_step { 0.5 } else { 1.0 };
        // shells per whole λ
        let per = if self.half_step { 2 } else { 1 };
        // nothing shows inside `r_start`
        let (lo, hi) = (self.r_start - 0.25, self.r_end + 0.25);
        // emitter larger than the box
        if hi <= lo {
            return;
        }
        let c = V3::from_f64(self.centre);
        let (min, max) = (V3::from_f64(ctx.min), V3::from_f64(ctx.max));
        let (crest_ink, trough) = (ctx.pal.h, ctx.pal.e);
        let dark = ctx.pal.dark;
        let t = t.rem_euclid(1.0) as f32;
        // opacity at direction `i`, radius `r`
        let shade = |i: usize, r: f32, p: V3| {
            let to_eye = if ortho { back } else { (eye - p).norm() };
            // brighter where seen edge-on
            let edge = (1.0 - self.dirs[i].dot(to_eye).abs()).max(0.0);
            let rim = 0.06 + 0.94 * edge * edge.sqrt();
            let gap = (p.x - min.x)
                .min(max.x - p.x)
                .min((p.y - min.y).min(max.y - p.y))
                .min((p.z - min.z).min(max.z - p.z));
            self.opacity
                * self.weight[i]
                * rim
                * smooth(self.r_start, self.r_start + 0.6, r)
                * (0.4 + 0.6 * smooth(0.0, 0.3, gap))
        };
        let node = |i: usize, r: f32| {
            let p = c + self.dirs[i] * r;
            Node {
                p,
                a: f32::NAN,
                out: beyond(p, min, max),
                corner: None,
            }
        };
        // shells `first..`, one row each
        let first = (lo / step).floor() as i32 - 2 * per;
        let rows = ((hi / step).ceil() as i32 + 2 * per - first + 1) as usize;
        let n = self.dirs.len();
        let mut nodes = self.nodes.borrow_mut();
        let Nodes { slot, list, base } = &mut *nodes;
        base.clear();
        base.extend(self.phase.iter().map(|ph| crest(t, *ph)));
        slot.clear();
        slot.resize(rows * n, 0);
        list.clear();
        for f in &self.faces {
            let first_r = crest(t, f.phase);
            // whole λ between face and corner
            let mut hop = [0; 4];
            for k in 0..4 {
                let own = base[f.v[k] as usize];
                hop[k] = (first_r + f.d[k] - own + 8.5) as i32 - 8;
            }
            let m0 = ((lo - first_r) / step).ceil() as i32;
            let m1 = ((hi.min(f.reach) - first_r) / step).floor() as i32;
            for m in m0..=m1 {
                let r = first_r + m as f32 * step;
                let mut at = [0usize; 4];
                let (mut all, mut any) = (0x3f, 0);
                for k in 0..4 {
                    let i = f.v[k] as usize;
                    if f.null[k] {
                        // across a null: private, unlit
                        let mut q = node(i, r);
                        q.a = 0.0;
                        list.push(q);
                        at[k] = list.len() - 1;
                    } else {
                        let row = (m + hop[k] * per - first) as usize;
                        let s = &mut slot[row * n + i];
                        if *s == 0 {
                            list.push(node(i, r + f.d[k]));
                            *s = list.len() as u32;
                        }
                        at[k] = *s as usize - 1;
                    }
                    let q = &list[at[k]];
                    all &= q.out;
                    any |= q.out;
                }
                // all beyond one wall
                if all != 0 {
                    continue;
                }
                let mut top = 0.0f32;
                for k in 0..4 {
                    let q = &mut list[at[k]];
                    if q.a.is_nan() {
                        q.a = shade(f.v[k] as usize, r + f.d[k], q.p);
                    }
                    top = top.max(q.a);
                }
                if top <= 0.006 {
                    continue;
                }
                let ink = if self.half_step && m.rem_euclid(2) == 1 {
                    trough
                } else {
                    crest_ink
                };
                if any == 0 {
                    let mut q = [Corner::default(); 4];
                    for k in 0..4 {
                        let v = &mut list[at[k]];
                        if v.corner.is_none() {
                            v.corner = Some(scene.corner(v.p, glow(ink, v.a, dark)));
                        }
                        q[k] = v.corner.unwrap_or_default();
                    }
                    scene.face(&q);
                    continue;
                }
                let mut poly = [(V3::ZERO, 0.0f32); CLIP];
                for k in 0..4 {
                    poly[k] = (list[at[k]].p, list[at[k]].a);
                }
                let sides = clip_box(&mut poly, 4, min, max);
                if sides < 3 {
                    continue;
                }
                let mut q = [Corner::default(); CLIP];
                for (q, (p, a)) in q.iter_mut().zip(&poly[..sides]) {
                    *q = scene.corner(*p, glow(ink, *a, dark));
                }
                scene.face(&q[..sides.min(8)]);
                if sides > 8 {
                    scene.face(&[q[0], q[7], q[8], q[sides - 1]]);
                }
            }
        }
    }
}

impl Layer for Shells {
    fn name(&self) -> &'static str {
        "Wavefront shells"
    }

    fn enabled(&self) -> bool {
        self.on
    }

    fn set_enabled(&mut self, on: bool) {
        self.on = on;
    }

    fn controls(&mut self, ui: &mut Ui, _ctx: &LayerCtx) -> bool {
        let before = self.canvas;
        let mut changed = false;
        changed |= ui
            .checkbox(&mut self.shells, "Wavefronts")
            .on_hover_text("Surfaces of constant phase, moving out at c")
            .changed();
        if self.shells {
            ui.horizontal(|ui| {
                ui.label("every");
                ui.selectable_value(&mut self.half_step, false, "λ (crests)");
                ui.selectable_value(&mut self.half_step, true, "λ/2 (+ troughs)");
            });
            ui.add(
                Slider::new(&mut self.opacity, 0.1..=1.0)
                    .clamping(egui::SliderClamping::Edits)
                    .text("opacity"),
            );
            ui.horizontal(|ui| {
                ui.label("brightness by");
                changed |= ui.selectable_value(&mut self.power, false, "|E|").changed();
                changed |= ui.selectable_value(&mut self.power, true, "|E|²").changed();
            });
            ui.label(
                RichText::new(format!(
                    "Far-field construction, from r = {} λ: bright where that direction radiates.",
                    lab_ui::fmt::fixed(self.r_start as f64, 1)
                ))
                .weak()
                .small(),
            );
        }
        ui.horizontal(|ui| {
            ui.label("pattern");
            ui.selectable_value(&mut self.canvas, Canvas::Off, "off");
            ui.selectable_value(&mut self.canvas, Canvas::Sphere, "sphere");
            ui.selectable_value(&mut self.canvas, Canvas::Walls, "walls");
        })
        .response
        .on_hover_text("Time-average power density arriving there, dB");
        if self.canvas != Canvas::Off {
            ui.add(
                Slider::new(&mut self.floor_db, -50.0..=-10.0)
                    .clamping(egui::SliderClamping::Edits)
                    .text("floor")
                    .suffix(" dB"),
            );
            if self.scalar_only {
                ui.label(RichText::new("Scalar model: |ψ|².").weak().small());
            }
        }
        changed || self.canvas != before
    }

    fn rebuild(&mut self, ctx: &LayerCtx) {
        let src = ctx.source;
        self.centre = ctx.emitter;
        self.scalar_only = src.eh(add(ctx.emitter, [0.3, 0.2, 0.9], 1.0)).is_none();
        // arrays have finer lobes
        let fine = if src.elements().len() >= 4 { 36 } else { 26 };
        // coarse only if full would lag
        let heavy = 2 * fine * fine > ctx.points_per_frame() / 2;
        self.coarse = ctx.interacting && heavy;
        let nt = if self.coarse { 16 } else { fine };
        if self.grid.nt != nt {
            self.grid = Grid::new(nt, 2 * nt);
            self.dirs = self.grid.dirs.iter().map(|d| V3::from_f64(*d)).collect();
        }
        // past the reactive near field
        self.r_start = (extent(src, ctx.emitter) + 1.0) as f32;
        let c = self.centre;
        self.r_end = (0..8)
            .map(|i| {
                let corner = [0, 1, 2].map(|k| {
                    if i >> k & 1 == 1 {
                        ctx.max[k]
                    } else {
                        ctx.min[k]
                    }
                });
                len(sub(corner, c))
            })
            .fold(0.0, f64::max) as f32;
        self.reach.clear();
        let wall = |d: &P3| exit_distance(c, *d, ctx.min, ctx.max) as f32;
        self.reach.extend(self.grid.dirs.iter().map(wall));
        self.build_shells(src);
        ctx.spend(self.grid.dirs.len());
        self.sphere_db.clear();
        self.wall_db.clear();
        self.scan = None;
        self.fresh = true;
        match self.canvas {
            Canvas::Off => {}
            Canvas::Sphere => self.build_sphere(ctx),
            Canvas::Walls => {
                // sketch now, detail over frames
                let room = ctx.points_per_frame();
                let n = [WALL_CELLS, 24, 16]
                    .into_iter()
                    .find(|n| 6 * (n + 1) * (n + 1) <= room)
                    .unwrap_or(16);
                self.scan_walls(ctx, Scan::new(n), usize::MAX / 2);
                self.scan = (n < WALL_CELLS).then(|| Scan::new(WALL_CELLS));
            }
        }
    }

    fn frame(&mut self, ui: &Ui, ctx: &LayerCtx, _t: f64) {
        self.pal = ctx.pal;
        if self.coarse && !ctx.interacting {
            self.rebuild(ctx);
        }
        if let Some(scan) = self.scan.take() {
            if std::mem::take(&mut self.fresh) {
                self.scan = Some(scan);
            } else {
                self.scan_walls(ctx, scan, ctx.points_left());
            }
            if self.scan.is_some() {
                ui.ctx().request_repaint();
            }
        }
        if self.canvas == Canvas::Walls {
            self.paint_walls(ui, &ctx.pal);
        }
    }

    fn draw(&self, scene: &mut Scene, ctx: &LayerCtx, t: f64) {
        match self.canvas {
            Canvas::Sphere if !self.sphere_db.is_empty() => self.draw_sphere(scene, ctx),
            Canvas::Walls if !self.wall_db.is_empty() => self.draw_walls(scene, ctx),
            _ => {}
        }
        if self.shells {
            self.draw_shells(scene, ctx, t);
        }
    }

    fn colour_bar(&self) -> Option<ColourBar> {
        let title = match self.canvas {
            Canvas::Off => return None,
            Canvas::Sphere => "power on sphere",
            Canvas::Walls => "power into walls",
        };
        let pal = &self.pal;
        Some(ColourBar {
            title: title.into(),
            lo: format!("{} dB", self.floor_db.round()).replace('-', "−"),
            hi: "0 dB".into(),
            mid: None,
            stops: (0..9).map(|i| pal.level(i as f32 / 8.0)).collect(),
        })
    }

    fn readout(&self, _ctx: &LayerCtx) -> Vec<(String, String)> {
        let mut rows = Vec::new();
        if self.shells {
            rows.push((
                "Wavefronts".into(),
                format!(
                    "every {}, from {} λ",
                    if self.half_step { "λ/2" } else { "λ" },
                    lab_ui::fmt::fixed(self.r_start as f64, 1)
                ),
            ));
        }
        match self.canvas {
            Canvas::Off => {}
            Canvas::Sphere => rows.push((
                "Pattern sphere".into(),
                format!(
                    "radial S·r², r = {} λ",
                    lab_ui::fmt::fixed(self.sphere_r, 2)
                ),
            )),
            Canvas::Walls => rows.push(("Pattern walls".into(), "S into wall, dB re max".into())),
        }
        rows
    }

    fn caption(&self) -> Option<String> {
        let mut parts = Vec::new();
        if self.shells {
            parts.push("wavefronts (far-field phase)");
        }
        match self.canvas {
            Canvas::Off => {}
            Canvas::Sphere => parts.push("pattern on sphere"),
            Canvas::Walls => parts.push("pattern on walls"),
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Pose;
    use crate::source::make_source;
    use lab_ui::scene3d::Camera;
    use rf_core::{Antenna, ArrayAxis, Element, LinearArray, Taper};

    fn row(n: usize, d: f64, deg: f64) -> Antenna {
        Antenna {
            element: Element::Dipole { len_wl: 0.5 },
            array: LinearArray {
                n,
                spacing_wl: d,
                phase: deg.to_radians(),
                axis: ArrayAxis::X,
                taper: Taper::Uniform,
            },
        }
    }

    fn built(ant: &Antenna, half: f64, canvas: Canvas) -> Shells {
        let src = make_source(ant, &Pose::default());
        let cam = Camera::new(V3::ZERO, 0.0, 0.3, 10.0);
        let ctx = LayerCtx {
            source: src.as_ref(),
            half,
            min: [-half; 3],
            max: [half; 3],
            wavelength_m: 1.0,
            pal: Palette::new(true),
            generation: 1,
            camera: &cam,
            emitter: [0.0; 3],
            interacting: false,
            beam: None,
            budget: std::cell::Cell::new(LayerCtx::BUDGET),
        };
        let mut s = Shells {
            canvas,
            ..Default::default()
        };
        s.rebuild(&ctx);
        s
    }

    #[test]
    fn crests_match_the_exact_field() {
        let ant = Antenna::single(Element::Dipole { len_wl: 0.5 });
        let src = make_source(&ant, &Pose::default());
        let d = unit([0.8, 0.3, 0.5]);
        let f = far_phasors(src.as_ref(), [0.0; 3], &[d])[0];
        let phase = (f.arg() / TAU) as f32;
        let t = 0.3;
        let r = crest(t as f32, phase) as f64 + 5.0;
        // exact Re{Ez e^{jωt}}·r near r
        let probe = |x: f64| {
            let [e, _] = src.eh(add([0.0; 3], d, x)).unwrap();
            (e[2] * C64::from_polar(1.0, TAU * t)).re * x
        };
        let best = (0..=60)
            .map(|i| r - 0.3 + 0.01 * i as f64)
            .max_by(|a, b| probe(*a).total_cmp(&probe(*b)))
            .unwrap();
        assert!((best - r).abs() < 0.03, "crest {r} vs field max {best}");
        assert!(probe(r) > 0.0, "crest is positive Ez");
        // half a period later: λ/2 out
        let r2 = crest(t as f32 + 0.5, phase) as f64;
        assert!(((r2 - r).rem_euclid(1.0) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn steered_brightness_and_cardioid_null() {
        let s = built(&row(8, 0.5, -90.0), 5.0, Canvas::Off);
        let (i, _) = s
            .amp
            .iter()
            .enumerate()
            .fold((0, 0.0), |b, (i, a)| if *a > b.1 { (i, *a) } else { b });
        // cone about x, cos γ = ½
        let cx = s.grid.dirs[i][0];
        assert!((cx - 0.5).abs() < 0.06, "{cx}");
        let c = built(&row(2, 0.25, -90.0), 3.0, Canvas::Off);
        let dark = c
            .faces
            .iter()
            .filter(|f| f.v.iter().all(|v| c.grid.dirs[*v as usize][0] < -0.95))
            .count();
        assert_eq!(dark, 0, "no shells toward the null");
        assert!(c.faces.len() > 500);
    }

    #[test]
    fn walls_show_the_doughnut() {
        let s = built(&Antenna::single(Element::Hertzian), 3.0, Canvas::Walls);
        let n = s.wall_n;
        let mid = |w: usize| s.wall_db[w * (n + 1) * (n + 1) + (n / 2) * (n + 1) + n / 2];
        // walls 0..3: x, y; 4, 5: z
        assert!(mid(1) > -0.5, "{}", mid(1));
        assert!(mid(5) < -25.0, "{}", mid(5));
        let p = built(&Antenna::single(Element::Hertzian), 3.0, Canvas::Sphere);
        assert!((p.sphere_r - 2.82).abs() < 1e-9);
        assert!(p.sphere_db.iter().all(|x| *x <= 1e-4));
    }
}

#[cfg(test)]
mod timing {
    use super::*;
    use crate::model::Pose;
    use crate::source::make_source;
    use lab_ui::scene3d::Camera;
    use rf_core::{Antenna, ArrayAxis, Element, LinearArray, Taper};

    #[test]
    fn shells_rebuild_and_draw_time() {
        let ant = Antenna {
            element: Element::Dipole { len_wl: 0.5 },
            array: LinearArray {
                n: 8,
                spacing_wl: 0.5,
                phase: -1.5,
                axis: ArrayAxis::X,
                taper: Taper::Uniform,
            },
        };
        let src = make_source(&ant, &Pose::default());
        let mut cam = Camera::new(V3::ZERO, 0.6, 0.4, 20.0);
        cam.set_viewport(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 640.0),
        ));
        for (half, worst) in [(5.0, true), (5.0, false), (3.0, false)] {
            let ctx = LayerCtx {
                source: src.as_ref(),
                half,
                min: [-half; 3],
                max: [half; 3],
                wavelength_m: 1.0,
                pal: Palette::new(true),
                generation: 1,
                camera: &cam,
                emitter: [0.0; 3],
                interacting: false,
                beam: None,
                budget: std::cell::Cell::new(LayerCtx::BUDGET),
            };
            let mut s = Shells {
                canvas: if worst { Canvas::Walls } else { Canvas::Off },
                half_step: worst,
                ..Default::default()
            };
            let t0 = std::time::Instant::now();
            s.rebuild(&ctx);
            let ms = t0.elapsed().as_secs_f64() * 1e3;
            let mut scene = Scene::new(cam);
            let t1 = std::time::Instant::now();
            s.draw(&mut scene, &ctx, 0.3);
            let draw = t1.elapsed().as_secs_f64() * 1e3;
            println!(
                "shells half {half} worst {worst}: rebuild {ms:.0} ms, draw {draw:.2} ms, {} items",
                scene.len()
            );
        }
    }
}

#[cfg(test)]
mod clip_tests {
    use super::*;

    #[test]
    fn clip_square_by_box() {
        let mut poly = [(V3::ZERO, 1.0f32); CLIP];
        let sq = [
            [-1.0, -1.0, 0.0],
            [3.0, -1.0, 0.0],
            [3.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
        ];
        for k in 0..4 {
            poly[k] = (V3::from_f64(sq[k]), k as f32);
        }
        let n = clip_box(&mut poly, 4, V3::ONE * -2.0, V3::ONE * 2.0);
        assert_eq!(n, 4);
        assert!(poly[..n].iter().all(|(p, _)| p.x <= 2.0 + 1e-6));
        // fully outside: nothing left
        for k in 0..4 {
            poly[k] = (V3::from_f64([sq[k][0] + 10.0, sq[k][1], 0.0]), 0.0);
        }
        assert_eq!(clip_box(&mut poly, 4, V3::ONE * -2.0, V3::ONE * 2.0), 0);
    }
}
