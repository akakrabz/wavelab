//! Immediate-mode draw list, painted back to front.

use egui::epaint::Vertex;
use egui::{pos2, vec2, Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, TextureId};
use std::sync::Arc;

use super::camera::Lens;
use super::{sprites, v3, Camera, V3};
use crate::render::{Fog, Sun};

/// Marks a label item.
const LABEL: u16 = u16::MAX;

/// Most vertices a clipped polygon has.
const MAX_POLY: usize = 8;

/// Most cells per side, textured quads.
const MAX_CELLS: usize = 64;

/// How an item stores its triangles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// `nv` vertices from `v0`, a fan.
    Fan,
    /// Own vertices, listed triangles.
    Mesh,
    /// Triangles over shared vertices.
    Shared,
}

/// Coarse paint order, before depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rank {
    /// Behind everything.
    Back = 0,
    /// By depth, around the sheet.
    Depth = 1,
    /// The dividing sheet itself.
    Sheet = 2,
    /// Over everything.
    Top = 4,
}

/// One sortable piece of the draw list.
#[derive(Clone, Copy, Debug)]
struct Item {
    /// Centre in view space, bias applied.
    mid: V3,
    v0: u32,
    i0: u32,
    nv: u16,
    ni: u16,
    /// Texture slot, or `LABEL`.
    tex: u16,
    kind: Kind,
    rank: Rank,
}

/// First textured quad: divides the scene.
///
/// Whatever is beyond it paints first.
#[derive(Clone, Copy, Debug)]
struct Sheet {
    /// Plane `n·v = d`, eye side positive.
    n: V3,
    d: f32,
}

impl Sheet {
    fn new(q: &[V3; 4], flat: bool) -> Option<Self> {
        // diagonals span the plane
        let n = (q[2] - q[0]).cross(q[3] - q[1]);
        let size = (q[2] - q[0]).len() * (q[3] - q[1]).len();
        if n.len() <= 1e-4 * size || size <= 0.0 {
            return None;
        }
        let n = n.norm();
        let d = n.dot(q[0]);
        // corner off the plane: not a sheet
        if q.iter().any(|p| (n.dot(*p) - d).abs() > 1e-2 * size.sqrt()) {
            return None;
        }
        let eye = if flat { -n.z } else { -d };
        Some(if eye < 0.0 {
            Self { n: -n, d: -d }
        } else {
            Self { n, d }
        })
    }

    /// Eye side; the plane itself counts.
    #[inline]
    fn near(&self, p: V3) -> bool {
        self.n.dot(p) - self.d >= -1e-4 * (1.0 + p.z.abs())
    }
}

#[derive(Clone, Debug)]
struct Label {
    at: Pos2,
    text: String,
    size: f32,
    color: Color32,
    anchor: Align2,
    halo: Option<Color32>,
}

/// View-space vertex before projection.
#[derive(Clone, Copy, Debug)]
struct Cv {
    v: V3,
    color: Color32,
    uv: Pos2,
}

/// Vertex shared by several faces.
///
/// From [`Scene::corner`]; valid until `clear`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Corner {
    v: V3,
    i: u32,
}

/// Triangles, lines, points and labels in 3-D.
///
/// Fill each frame, then [`Scene::paint`].
pub struct Scene {
    cam: Camera,
    lens: Lens,
    view: Rect,
    verts: Vec<Vertex>,
    idx: Vec<u32>,
    items: Vec<Item>,
    labels: Vec<Label>,
    /// Slot 0: sprites, filled at paint.
    textures: Vec<TextureId>,
    sheet: Option<Sheet>,
    sorter: Sorter,
    /// Old index to batch index.
    remap: Vec<u32>,
    /// Batch that last wrote `remap`.
    stamp: Vec<u32>,
    /// Mesh buffers of the last frame.
    spare: Vec<Arc<Mesh>>,
    /// Pulls new items toward the eye.
    pub depth_bias: f32,
    /// Lights rods, balls and arrows.
    pub sun: Sun,
    pub fog: Fog,
}

impl Scene {
    pub fn new(cam: Camera) -> Self {
        Self {
            cam,
            lens: cam.lens(),
            view: cam.viewport(),
            verts: Vec::new(),
            idx: Vec::new(),
            items: Vec::new(),
            labels: Vec::new(),
            textures: vec![TextureId::default()],
            sheet: None,
            sorter: Sorter::default(),
            remap: Vec::new(),
            stamp: Vec::new(),
            spare: Vec::new(),
            depth_bias: 0.0,
            sun: Sun::default(),
            fog: Fog::default(),
        }
    }

    /// Empty the list; memory and light stay.
    pub fn clear(&mut self, cam: Camera) {
        self.cam = cam;
        self.lens = cam.lens();
        self.view = cam.viewport();
        self.verts.clear();
        self.idx.clear();
        self.items.clear();
        self.labels.clear();
        self.textures.truncate(1);
        self.sheet = None;
        self.depth_bias = 0.0;
    }

    pub fn camera(&self) -> &Camera {
        &self.cam
    }

    pub(super) fn lens(&self) -> &Lens {
        &self.lens
    }

    /// Items queued so far.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Triangles queued so far.
    pub fn triangles(&self) -> usize {
        self.items
            .iter()
            .map(|it| match it.kind {
                Kind::Fan => (it.nv as usize).saturating_sub(2),
                _ => it.ni as usize / 3,
            })
            .sum()
    }

    fn tex_slot(&mut self, tex: TextureId) -> u16 {
        if let Some(i) = self.textures.iter().skip(1).position(|t| *t == tex) {
            return i as u16 + 1;
        }
        self.textures.push(tex);
        (self.textures.len() - 1) as u16
    }

    #[inline]
    fn cv(&self, p: V3, color: Color32) -> Cv {
        let v = self.lens.view(p);
        Cv {
            v,
            color: self.fog.over(color, v.z),
            uv: sprites::WHITE,
        }
    }

    /// Shift toward the eye by the bias.
    #[inline]
    fn biased(&self, mid: V3) -> V3 {
        if self.depth_bias == 0.0 {
            return mid;
        }
        if self.lens.flat.is_some() {
            return v3(mid.x, mid.y, mid.z - self.depth_bias);
        }
        // along the ray: sheets see it
        let k = 1.0 - self.depth_bias / mid.len().max(1e-6);
        mid * k.max(1e-3)
    }

    /// Nothing of `from..` is on screen.
    #[inline]
    fn off_screen(&self, from: usize) -> bool {
        let r = &self.view;
        let v = &self.verts[from..];
        v.iter().all(|p| p.pos.x < r.min.x)
            || v.iter().all(|p| p.pos.x > r.max.x)
            || v.iter().all(|p| p.pos.y < r.min.y)
            || v.iter().all(|p| p.pos.y > r.max.y)
    }

    /// Clip, project and queue a convex polygon.
    fn poly(&mut self, pts: &[Cv], tex: u16, rank: Rank) {
        let mut buf = [pts[0]; MAX_POLY];
        let mut n = pts.len().min(MAX_POLY);
        buf[..n].copy_from_slice(&pts[..n]);
        // fully transparent: nothing to paint
        if pts.iter().all(|c| c.color == Color32::TRANSPARENT) {
            return;
        }
        let near = self.lens.near;
        let inside = buf[..n].iter().filter(|c| c.v.z >= near).count();
        if inside == 0 {
            return;
        }
        if inside < n {
            let src = buf;
            n = clip_near(&src[..n], near, &mut buf);
            if n < 3 {
                return;
            }
        }
        let v0 = self.verts.len();
        let mut mid = V3::ZERO;
        for c in &buf[..n] {
            mid += c.v;
            self.verts.push(Vertex {
                pos: self.lens.screen(c.v),
                uv: c.uv,
                color: c.color,
            });
        }
        if self.off_screen(v0) {
            self.verts.truncate(v0);
            return;
        }
        self.items.push(Item {
            mid: self.biased(mid * (1.0 / n as f32)),
            v0: v0 as u32,
            i0: 0,
            nv: n as u16,
            ni: 0,
            tex,
            kind: Kind::Fan,
            rank,
        });
    }

    /// Triangle with per-vertex colour.
    pub fn triangle(&mut self, p: [V3; 3], c: [Color32; 3]) {
        let pts = [
            self.cv(p[0], c[0]),
            self.cv(p[1], c[1]),
            self.cv(p[2], c[2]),
        ];
        self.poly(&pts, 0, Rank::Depth);
    }

    /// Planar convex quad, corners in order.
    pub fn quad(&mut self, p: [V3; 4], c: [Color32; 4]) {
        let pts = [
            self.cv(p[0], c[0]),
            self.cv(p[1], c[1]),
            self.cv(p[2], c[2]),
            self.cv(p[3], c[3]),
        ];
        self.poly(&pts, 0, Rank::Depth);
    }

    /// Vertex for [`Scene::face`], projected once.
    #[inline]
    pub fn corner(&mut self, p: V3, color: Color32) -> Corner {
        let v = self.lens.view(p);
        let i = self.verts.len() as u32;
        self.verts.push(Vertex {
            pos: self.lens.screen(v),
            uv: sprites::WHITE,
            color: self.fog.over(color, v.z),
        });
        Corner { v, i }
    }

    /// Convex face over shared corners.
    pub fn face(&mut self, c: &[Corner]) {
        let n = c.len().min(MAX_POLY);
        if n < 3 {
            return;
        }
        let near = self.lens.near;
        if c.iter().any(|c| c.v.z < near) {
            // rare: clip private copies
            let mut pts = [Cv {
                v: V3::ZERO,
                color: Color32::TRANSPARENT,
                uv: sprites::WHITE,
            }; MAX_POLY];
            for (p, c) in pts.iter_mut().zip(c) {
                p.v = c.v;
                p.color = self.verts[c.i as usize].color;
            }
            self.poly(&pts[..n], 0, Rank::Depth);
            return;
        }
        let r = &self.view;
        let mut mid = V3::ZERO;
        let (mut lit, mut out) = (false, [true; 4]);
        for c in &c[..n] {
            mid += c.v;
            let v = &self.verts[c.i as usize];
            lit |= v.color != Color32::TRANSPARENT;
            out[0] &= v.pos.x < r.min.x;
            out[1] &= v.pos.x > r.max.x;
            out[2] &= v.pos.y < r.min.y;
            out[3] &= v.pos.y > r.max.y;
        }
        if !lit || out != [false; 4] {
            return;
        }
        let i0 = self.idx.len() as u32;
        for k in 1..n - 1 {
            self.idx.extend_from_slice(&[c[0].i, c[k].i, c[k + 1].i]);
        }
        self.items.push(Item {
            mid: self.biased(mid * (1.0 / n as f32)),
            v0: 0,
            i0,
            nv: 0,
            ni: 3 * (n as u16 - 2),
            tex: 0,
            kind: Kind::Shared,
            rank: Rank::Depth,
        });
    }

    /// Small body sorted as one piece.
    ///
    /// Triangles must not hide each other:
    /// pass the visible side only.
    pub fn solid(&mut self, p: &[V3], c: &[Color32], tris: &[[u16; 3]]) {
        let n = p.len().min(c.len());
        if n == 0 || tris.is_empty() || n > u16::MAX as usize {
            return;
        }
        let v0 = self.verts.len();
        let mut mid = V3::ZERO;
        let mut clipped = 3 * tris.len() > u16::MAX as usize;
        for (p, c) in p[..n].iter().zip(c) {
            let v = self.lens.view(*p);
            clipped |= v.z < self.lens.near;
            mid += v;
            self.verts.push(Vertex {
                pos: self.lens.screen(v),
                uv: sprites::WHITE,
                color: self.fog.over(*c, v.z),
            });
        }
        if clipped {
            self.verts.truncate(v0);
            for t in tris {
                let t = t.map(|i| i as usize);
                self.triangle(t.map(|i| p[i]), t.map(|i| c[i]));
            }
            return;
        }
        if self.off_screen(v0) {
            self.verts.truncate(v0);
            return;
        }
        let i0 = self.idx.len() as u32;
        self.idx.extend(tris.iter().flatten().map(|i| *i as u32));
        self.items.push(Item {
            mid: self.biased(mid * (1.0 / n as f32)),
            v0: v0 as u32,
            i0,
            nv: n as u16,
            ni: 3 * tris.len() as u16,
            tex: 0,
            kind: Kind::Mesh,
            rank: Rank::Depth,
        });
    }

    /// Projected body, sorted at view point `mid`.
    pub(super) fn body(&mut self, v: &[(Pos2, Color32)], tris: &[[u16; 3]], mid: V3) {
        let v0 = self.verts.len();
        let fog = self.fog;
        self.verts.extend(v.iter().map(|(pos, color)| Vertex {
            pos: *pos,
            uv: sprites::WHITE,
            color: fog.over(*color, mid.z),
        }));
        if self.off_screen(v0) {
            self.verts.truncate(v0);
            return;
        }
        let i0 = self.idx.len() as u32;
        self.idx.extend(tris.iter().flatten().map(|i| *i as u32));
        self.items.push(Item {
            mid: self.biased(mid),
            v0: v0 as u32,
            i0,
            nv: v.len() as u16,
            ni: 3 * tris.len() as u16,
            tex: 0,
            kind: Kind::Mesh,
            rank: Rank::Depth,
        });
    }

    /// Texture on a 3-D quad, split n×n.
    ///
    /// Corners take uv (0,0) (1,0) (1,1) (0,1).
    /// The first planar one divides the scene:
    /// others sort exactly in front or behind.
    pub fn textured_quad(&mut self, tex: TextureId, p: [V3; 4], tint: Color32, n: usize) {
        let mut rank = Rank::Depth;
        if self.sheet.is_none() {
            let q = p.map(|p| self.lens.view(p));
            self.sheet = Sheet::new(&q, self.lens.flat.is_some());
            if self.sheet.is_some() {
                rank = Rank::Sheet;
            }
        }
        self.textured(tex, p, tint, n, rank);
    }

    /// Textured quad painted under everything else.
    pub fn backdrop_quad(&mut self, tex: TextureId, p: [V3; 4], tint: Color32, n: usize) {
        self.textured(tex, p, tint, n, Rank::Back);
    }

    fn textured(&mut self, tex: TextureId, p: [V3; 4], tint: Color32, n: usize, rank: Rank) {
        let slot = self.tex_slot(tex);
        let n = n.clamp(1, MAX_CELLS);
        let q = p.map(|p| self.lens.view(p));
        let step = 1.0 / n as f32;
        let at = |i: usize, j: usize| {
            let (u, v) = (i as f32 * step, j as f32 * step);
            Cv {
                v: q[0].lerp(q[1], u).lerp(q[3].lerp(q[2], u), v),
                color: tint,
                uv: pos2(u, v),
            }
        };
        // one flat piece: share the grid
        if rank != Rank::Depth && q.iter().all(|v| v.z >= self.lens.near) {
            let v0 = self.verts.len() as u32;
            let i0 = self.idx.len() as u32;
            let w = n as u32 + 1;
            for j in 0..=n {
                for i in 0..=n {
                    let c = at(i, j);
                    self.verts.push(Vertex {
                        pos: self.lens.screen(c.v),
                        uv: c.uv,
                        color: c.color,
                    });
                }
            }
            for j in 0..n as u32 {
                for i in 0..n as u32 {
                    let k = j * w + i;
                    self.idx
                        .extend_from_slice(&[k, k + 1, k + w + 1, k, k + w + 1, k + w]);
                }
            }
            self.items.push(Item {
                mid: (q[0] + q[2]) * 0.5,
                v0,
                i0,
                nv: (w * w) as u16,
                ni: (6 * n * n) as u16,
                tex: slot,
                kind: Kind::Mesh,
                rank,
            });
            return;
        }
        for j in 0..n {
            for i in 0..n {
                let pts = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                self.poly(&pts, slot, rank);
            }
        }
    }

    /// Segment of constant pixel width.
    pub fn line(&mut self, a: V3, b: V3, width: f32, color: Color32) {
        let (mut va, mut vb) = (self.lens.view(a), self.lens.view(b));
        let near = self.lens.near;
        if va.z < near || vb.z < near {
            if va.z < near && vb.z < near {
                return;
            }
            let t = (near - va.z) / (vb.z - va.z);
            let cut = va.lerp(vb, t);
            if va.z < near {
                va = cut;
            } else {
                vb = cut;
            }
        }
        let (pa, pb) = (self.lens.screen(va), self.lens.screen(vb));
        self.screen_line(pa, pb, width, color, (va + vb) * 0.5);
    }

    /// Connected segments.
    pub fn polyline(&mut self, pts: &[V3], width: f32, color: Color32) {
        for w in pts.windows(2) {
            self.line(w[0], w[1], width, color);
        }
    }

    /// Small curve sorted as one piece.
    ///
    /// Joined corners; best for tight loops.
    pub fn curve(&mut self, pts: &[V3], width: f32, color: Color32) {
        let n = pts.len();
        if n < 2 || 2 * n > u16::MAX as usize / 3 {
            return;
        }
        let (w, color) = if width < 1.0 {
            (1.0, color.gamma_multiply(width.max(0.0)))
        } else {
            (width, color)
        };
        if color == Color32::TRANSPARENT {
            return;
        }
        let closed = (pts[0] - pts[n - 1]).len() <= 1e-3 * (pts[0] - pts[n / 2]).len();
        let s = sprites::disc(0.5 * w);
        let v0 = self.verts.len();
        let mut mid = V3::ZERO;
        // centre line first, twice each
        for p in pts {
            let v = self.lens.view(*p);
            if v.z < self.lens.near {
                self.verts.truncate(v0);
                self.polyline(pts, width, color);
                return;
            }
            mid += v;
            for side in [-1.0, 1.0] {
                self.verts.push(Vertex {
                    pos: self.lens.screen(v),
                    uv: pos2(s.mid.x + side * s.uv.x, s.mid.y),
                    color,
                });
            }
        }
        if self.off_screen(v0) {
            self.verts.truncate(v0);
            return;
        }
        // then push both edges out
        let v = &mut self.verts[v0..];
        let normal = |a: Pos2, b: Pos2| {
            let d = b - a;
            let l = d.length();
            if l > 1e-3 {
                vec2(-d.y, d.x) / l
            } else {
                vec2(0.0, 0.0)
            }
        };
        let first = normal(v[0].pos, v[2].pos);
        let mut before = if closed {
            normal(v[2 * n - 4].pos, v[2 * n - 2].pos)
        } else {
            first
        };
        for i in 0..n {
            let at = v[2 * i].pos;
            let after = match i + 1 < n {
                true => normal(at, v[2 * i + 2].pos),
                false if closed => first,
                false => before,
            };
            // mitre, at most twice as wide
            let sum = before + after;
            let out = sum * (2.0 / sum.length_sq().max(1.0)) * s.ext;
            v[2 * i].pos = at - out;
            v[2 * i + 1].pos = at + out;
            before = after;
        }
        let i0 = self.idx.len() as u32;
        for k in (0..2 * (n as u32 - 1)).step_by(2) {
            self.idx
                .extend_from_slice(&[k, k + 2, k + 3, k, k + 3, k + 1]);
        }
        self.items.push(Item {
            mid: self.biased(mid * (1.0 / n as f32)),
            v0: v0 as u32,
            i0,
            nv: 2 * n as u16,
            ni: 6 * (n as u16 - 1),
            tex: 0,
            kind: Kind::Mesh,
            rank: Rank::Depth,
        });
    }

    /// Queue four sprite corners.
    #[inline]
    fn sprite(&mut self, p: [Pos2; 4], uv: [Pos2; 4], color: Color32, mid: V3) {
        if color == Color32::TRANSPARENT {
            return;
        }
        let color = self.fog.over(color, mid.z);
        let r = &self.view;
        let min = p[0].min(p[1]).min(p[2]).min(p[3]);
        let max = p[0].max(p[1]).max(p[2]).max(p[3]);
        // NaN fails these too
        let seen = max.x >= r.min.x && min.x <= r.max.x && max.y >= r.min.y && min.y <= r.max.y;
        if !seen {
            return;
        }
        let v0 = self.verts.len() as u32;
        self.verts.extend([0, 1, 2, 3].map(|k| Vertex {
            pos: p[k],
            uv: uv[k],
            color,
        }));
        self.items.push(Item {
            mid: self.biased(mid),
            v0,
            i0: 0,
            nv: 4,
            ni: 0,
            tex: 0,
            kind: Kind::Fan,
            rank: Rank::Depth,
        });
    }

    /// One segment, edges from the sprite.
    fn screen_line(&mut self, a: Pos2, b: Pos2, width: f32, color: Color32, mid: V3) {
        let d = b - a;
        let len = d.length();
        if !len.is_finite() || len < 1e-3 {
            return;
        }
        // thin lines fade instead
        let (w, color) = if width < 1.0 {
            (1.0, color.gamma_multiply(width.max(0.0)))
        } else {
            (width, color)
        };
        let t = d / len;
        let over = t * (0.25 * (w - 1.0));
        let (a, b) = (a - over, b + over);
        // across: a cut through the disc
        let s = sprites::disc(0.5 * w);
        let n = vec2(-t.y, t.x) * s.ext;
        let (u0, u1) = (
            pos2(s.mid.x - s.uv.x, s.mid.y),
            pos2(s.mid.x + s.uv.x, s.mid.y),
        );
        self.sprite([a - n, b - n, b + n, a + n], [u0, u0, u1, u1], color, mid);
    }

    /// Disc, `radius` pixels, at a point.
    pub fn point(&mut self, p: V3, radius: f32, color: Color32) {
        let v = self.lens.view(p);
        if v.z < self.lens.near || color == Color32::TRANSPARENT {
            return;
        }
        let c = self.lens.screen(v);
        if radius > sprites::MAX_R {
            self.disc(c, radius, color, v);
        } else {
            self.stamp_sprite(c, sprites::disc(radius), color, v);
        }
    }

    /// Disc with a soft halo, one quad.
    pub fn spark(&mut self, p: V3, radius: f32, color: Color32) {
        let v = self.lens.view(p);
        if v.z >= self.lens.near {
            self.stamp_sprite(self.lens.screen(v), sprites::spark(radius), color, v);
        }
    }

    #[inline]
    fn stamp_sprite(&mut self, c: Pos2, s: sprites::Sprite, color: Color32, v: V3) {
        let (e, u) = (s.ext, s.uv);
        let corner = |x: f32, y: f32| (c + vec2(x * e, y * e), s.mid + vec2(x * u.x, y * u.y));
        let q = [
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ];
        self.sprite(q.map(|c| c.0), q.map(|c| c.1), color, v);
    }

    /// Large disc, own feathered rim.
    fn disc(&mut self, c: Pos2, radius: f32, color: Color32, v: V3) {
        let k = (radius * 1.5).clamp(16.0, 64.0) as u32;
        let v0 = self.verts.len();
        let i0 = self.idx.len() as u32;
        let mut push = |p: Pos2, color| {
            self.verts.push(Vertex {
                pos: p,
                uv: sprites::WHITE,
                color,
            })
        };
        push(c, color);
        for i in 0..k {
            let a = std::f32::consts::TAU * i as f32 / k as f32;
            let u = vec2(a.cos(), a.sin());
            push(c + u * (radius - 0.5), color);
            push(c + u * (radius + 0.5), Color32::TRANSPARENT);
        }
        if self.off_screen(v0) {
            self.verts.truncate(v0);
            return;
        }
        for i in 0..k {
            let j = (i + 1) % k;
            let (a, b) = (1 + 2 * i, 1 + 2 * j);
            self.idx
                .extend_from_slice(&[0, a, b, a, a + 1, b + 1, a, b + 1, b]);
        }
        self.items.push(Item {
            mid: self.biased(v),
            v0: v0 as u32,
            i0,
            nv: (1 + 2 * k) as u16,
            ni: (9 * k) as u16,
            tex: 0,
            kind: Kind::Mesh,
            rank: Rank::Depth,
        });
    }

    /// Text anchored at a 3-D point.
    pub fn label(
        &mut self,
        p: V3,
        text: impl Into<String>,
        size: f32,
        color: Color32,
        anchor: Align2,
    ) {
        self.label_ex(p, text.into(), size, color, anchor, None, false);
    }

    /// Label with halo, optionally on top.
    #[allow(clippy::too_many_arguments)]
    pub fn label_ex(
        &mut self,
        p: V3,
        text: String,
        size: f32,
        color: Color32,
        anchor: Align2,
        halo: Option<Color32>,
        on_top: bool,
    ) {
        let v = self.lens.view(p);
        if v.z < self.lens.near {
            return;
        }
        let at = self.lens.screen(v);
        // roomy: text size is unknown here
        let room = size * (2.0 + text.len() as f32);
        if !self.view.expand(room).contains(at) {
            return;
        }
        self.labels.push(Label {
            at,
            text,
            size,
            color,
            anchor,
            halo,
        });
        self.items.push(Item {
            mid: self.biased(v),
            v0: (self.labels.len() - 1) as u32,
            i0: 0,
            nv: 0,
            ni: 0,
            tex: LABEL,
            kind: Kind::Fan,
            rank: if on_top { Rank::Top } else { Rank::Depth },
        });
    }

    /// Paint order: rank, side, far to near.
    ///
    /// Stable for ties.
    fn sort(&mut self) {
        let sheet = self.sheet;
        self.sorter
            .run(self.items.iter().enumerate().map(|(i, it)| {
                let rank = match (it.rank, sheet) {
                    // beyond 1, sheet 2, before 3
                    (Rank::Depth, Some(s)) if s.near(it.mid) => 3,
                    (r, _) => r as u32,
                };
                (rank << 29 | far_first(it.mid.z) >> 3, i as u32)
            }));
    }

    /// Meshes in paint order; labels as indices.
    fn batches(&mut self) -> Vec<Batch> {
        self.sort();
        self.remap.resize(self.verts.len().max(self.remap.len()), 0);
        self.stamp.clear();
        self.stamp.resize(self.verts.len(), 0);
        let mut out = Vec::new();
        // last frame's buffers, if egui let go
        let mut free: Vec<Mesh> = self
            .spare
            .drain(..)
            .filter_map(|mut m| Arc::get_mut(&mut m).map(std::mem::take))
            .collect();
        // open mesh and its texture slot
        let mut open: Option<(Mesh, u16)> = None;
        let mut batch = 0;
        for &key in self.sorter.keys() {
            let it = self.items[key as u32 as usize];
            if open.as_ref().is_some_and(|(_, tex)| *tex != it.tex) {
                out.extend(open.take().map(|(m, _)| Batch::Mesh(m.into())));
            }
            if it.tex == LABEL {
                out.push(Batch::Label(it.v0 as usize));
                continue;
            }
            let (m, _) = open.get_or_insert_with(|| {
                batch += 1;
                let mut m = free.pop().unwrap_or_default();
                m.clear();
                m.texture_id = self.textures[it.tex as usize];
                (m, it.tex)
            });
            let base = m.vertices.len() as u32;
            let (v0, nv) = (it.v0 as usize, it.nv as usize);
            let tris = it.i0 as usize..it.i0 as usize + it.ni as usize;
            match it.kind {
                Kind::Fan => {
                    m.vertices.extend_from_slice(&self.verts[v0..v0 + nv]);
                    for k in 1..nv as u32 - 1 {
                        m.indices.extend_from_slice(&[base, base + k, base + k + 1]);
                    }
                }
                Kind::Mesh => {
                    m.vertices.extend_from_slice(&self.verts[v0..v0 + nv]);
                    m.indices.extend(self.idx[tris].iter().map(|i| i + base));
                }
                Kind::Shared => {
                    for &i in &self.idx[tris] {
                        let i = i as usize;
                        if self.stamp[i] != batch {
                            self.stamp[i] = batch;
                            self.remap[i] = m.vertices.len() as u32;
                            m.vertices.push(self.verts[i]);
                        }
                        m.indices.push(self.remap[i]);
                    }
                }
            }
        }
        out.extend(open.map(|(m, _)| Batch::Mesh(m.into())));
        out
    }

    /// Depth-sort and paint everything.
    pub fn paint(&mut self, painter: &Painter) {
        if self.items.is_empty() {
            return;
        }
        self.textures[0] = sprites::texture(painter.ctx());
        let batches = self.batches();
        let clip = painter.clip_rect();
        let mut shapes = Vec::with_capacity(batches.len() * 2);
        for b in batches {
            match b {
                Batch::Mesh(m) => {
                    // reuse the buffers next frame
                    self.spare.push(m.clone());
                    shapes.push(Shape::Mesh(m));
                }
                Batch::Label(i) => {
                    let l = &mut self.labels[i];
                    let text = std::mem::take(&mut l.text);
                    let font = FontId::proportional(l.size);
                    let galley = painter.layout_no_wrap(text, font, l.color);
                    let rect = l.anchor.anchor_size(l.at, galley.size());
                    if !clip.intersects(rect) {
                        continue;
                    }
                    if let Some(h) = l.halo {
                        shapes.push(Shape::rect_filled(rect.expand(2.0), 3.0, h));
                    }
                    shapes.push(Shape::galley(rect.min, galley, l.color));
                }
            }
        }
        painter.extend(shapes);
    }
}

enum Batch {
    Mesh(Arc<Mesh>),
    Label(usize),
}

/// Depth as bits, farthest smallest.
#[inline]
fn far_first(z: f32) -> u32 {
    let b = z.to_bits();
    // rising unsigned order, then flipped
    !(b ^ (((b as i32) >> 31) as u32 | 0x8000_0000))
}

/// Stable radix sort of 32-bit keys.
///
/// Entries: key above, item index below.
#[derive(Default)]
struct Sorter {
    a: Vec<u64>,
    b: Vec<u64>,
}

impl Sorter {
    const BITS: u32 = 11;
    const SIZE: usize = 1 << Self::BITS;

    fn run(&mut self, items: impl Iterator<Item = (u32, u32)>) {
        self.a.clear();
        self.a
            .extend(items.map(|(key, i)| (key as u64) << 32 | i as u64));
        let n = self.a.len();
        if n < 600 {
            // index in the key: stable
            self.a.sort_unstable();
            return;
        }
        let digit = |k: u64, pass: u32| (k >> (32 + Self::BITS * pass)) as usize & (Self::SIZE - 1);
        let mut count = vec![[0u32; 3]; Self::SIZE];
        for &k in &self.a {
            for p in 0..3 {
                count[digit(k, p)][p as usize] += 1;
            }
        }
        let mut sum = [0u32; 3];
        for c in &mut count {
            for p in 0..3 {
                (c[p], sum[p]) = (sum[p], sum[p] + c[p]);
            }
        }
        self.b.clear();
        self.b.resize(n, 0);
        for p in 0..3 {
            for &k in &self.a {
                let c = &mut count[digit(k, p)][p as usize];
                self.b[*c as usize] = k;
                *c += 1;
            }
            std::mem::swap(&mut self.a, &mut self.b);
        }
    }

    /// Sorted entries; index in the low half.
    fn keys(&self) -> &[u64] {
        &self.a
    }
}

/// Keep the part with depth ≥ near.
fn clip_near(input: &[Cv], near: f32, out: &mut [Cv; MAX_POLY]) -> usize {
    let src = input;
    let mut n = 0;
    for i in 0..src.len() {
        let (a, b) = (src[i], src[(i + 1) % src.len()]);
        let (ia, ib) = (a.v.z >= near, b.v.z >= near);
        if ia && n < MAX_POLY {
            out[n] = a;
            n += 1;
        }
        if ia != ib && n < MAX_POLY {
            let t = (near - a.v.z) / (b.v.z - a.v.z);
            out[n] = Cv {
                v: a.v.lerp(b.v, t),
                color: lerp_color(a.color, b.color, t),
                uv: a.uv + (b.uv - a.uv) * t,
            };
            out[n].v.z = near;
            n += 1;
        }
    }
    n
}

/// Componentwise blend of premultiplied colours.
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        f(a.r(), b.r()),
        f(a.g(), b.g()),
        f(a.b(), b.b()),
        f(a.a(), b.a()),
    )
}

#[cfg(test)]
mod tests {
    use super::super::{v3, CameraPreset, Projection};
    use super::*;
    use egui::Rect;

    fn cam() -> Camera {
        let mut c = Camera::new(V3::ZERO, 0.0, 0.0, 10.0);
        c.set_viewport(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)));
        c
    }

    fn meshes(s: &mut Scene) -> Vec<Arc<Mesh>> {
        s.batches()
            .into_iter()
            .filter_map(|b| match b {
                Batch::Mesh(m) => Some(m),
                Batch::Label(_) => None,
            })
            .collect()
    }

    #[test]
    fn far_items_paint_first() {
        // camera on +x looking at origin
        let mut s = Scene::new(cam());
        let red = Color32::RED;
        let blue = Color32::BLUE;
        let tri = |x: f32| [v3(x, -1.0, 0.0), v3(x, 1.0, 0.0), v3(x, 0.0, 1.0)];
        s.triangle(tri(2.0), [red; 3]);
        s.triangle(tri(-2.0), [blue; 3]);
        s.point(v3(0.0, 0.0, 0.0), 3.0, Color32::GREEN);
        let m = meshes(&mut s);
        assert_eq!(m.len(), 1, "one batch without textures");
        let v = &m[0].vertices;
        assert_eq!(v[0].color, blue, "farthest first");
        assert_eq!(v[3].color, Color32::GREEN);
        assert_eq!(v.last().unwrap().color, red);
    }

    #[test]
    fn labels_and_textures_split_batches_in_order() {
        let mut s = Scene::new(cam());
        let tex = TextureId::User(7);
        let sq = |x: f32| {
            [
                v3(x, -1.0, 1.0),
                v3(x, 1.0, 1.0),
                v3(x, 1.0, -1.0),
                v3(x, -1.0, -1.0),
            ]
        };
        s.quad(sq(-3.0), [Color32::WHITE; 4]);
        s.textured_quad(tex, sq(0.0), Color32::WHITE, 1);
        s.label(
            v3(1.0, 0.0, 0.0),
            "near",
            12.0,
            Color32::WHITE,
            Align2::CENTER_CENTER,
        );
        s.quad(sq(2.0), [Color32::WHITE; 4]);
        let b = s.batches();
        let kinds: Vec<String> = b
            .iter()
            .map(|b| match b {
                Batch::Mesh(m) => format!("{:?}", m.texture_id),
                Batch::Label(_) => "label".into(),
            })
            .collect();
        assert_eq!(kinds.len(), 4, "{kinds:?}");
        assert_eq!(kinds[2], "label");
        assert!(kinds[1].contains("User"));
    }

    #[test]
    fn sheet_divides_exactly() {
        // slanted sheet through the origin
        let sheet = [
            v3(-4.0, -4.0, 4.0),
            v3(-4.0, 4.0, 4.0),
            v3(4.0, 4.0, -4.0),
            v3(4.0, -4.0, -4.0),
        ];
        for proj in [Projection::Perspective, Projection::Orthographic] {
            let mut c = cam();
            c.projection = proj;
            let mut s = Scene::new(c);
            // nearer than its middle, yet beyond
            s.point(v3(1.0, 0.0, -3.0), 2.0, Color32::RED);
            // farther than the middle, yet in front
            s.point(v3(-1.0, 0.0, 3.0), 2.0, Color32::GREEN);
            s.textured_quad(TextureId::User(1), sheet, Color32::WHITE, 6);
            // on the sheet: bias lifts it
            s.depth_bias = 0.05;
            s.point(v3(2.0, 0.0, -2.0), 2.0, Color32::BLUE);
            let m = meshes(&mut s);
            assert_eq!(m.len(), 3, "one sheet, two sides");
            assert_eq!(m[0].vertices.len(), 4);
            assert_eq!(m[0].vertices[0].color, Color32::RED);
            assert_eq!(m[1].texture_id, TextureId::User(1));
            assert_eq!(m[1].vertices.len(), 49, "grid shares vertices");
            assert_eq!(m[2].vertices.len(), 8);
        }
    }

    #[test]
    fn second_texture_still_sorts_by_cell() {
        let mut s = Scene::new(cam());
        let sq = |x: f32| {
            [
                v3(x, -1.0, 1.0),
                v3(x, 1.0, 1.0),
                v3(x, 1.0, -1.0),
                v3(x, -1.0, -1.0),
            ]
        };
        s.textured_quad(TextureId::User(1), sq(0.0), Color32::WHITE, 4);
        s.textured_quad(TextureId::User(2), sq(1.0), Color32::WHITE, 4);
        s.textured_quad(TextureId::User(3), sq(-1.0), Color32::WHITE, 4);
        s.backdrop_quad(TextureId::User(4), sq(2.0), Color32::WHITE, 2);
        let order: Vec<_> = meshes(&mut s).iter().map(|m| m.texture_id).collect();
        assert_eq!(order, [4, 3, 1, 2].map(TextureId::User));
    }

    #[test]
    fn radix_matches_a_stable_sort() {
        let mut x = 0x1234_5678u32;
        for n in [10, 5000] {
            let z: Vec<f32> = (0..n)
                .map(|i| {
                    x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    // ties and both signs
                    if i % 7 == 0 {
                        2.5
                    } else {
                        (x >> 8) as f32 * 1e-6 - 5.0
                    }
                })
                .collect();
            let mut want: Vec<u32> = (0..n).collect();
            want.sort_by(|a, b| z[*b as usize].total_cmp(&z[*a as usize]));
            let mut s = Sorter::default();
            s.run((0..n).map(|i| (far_first(z[i as usize]), i)));
            let got: Vec<u32> = s.keys().iter().map(|k| *k as u32).collect();
            assert_eq!(got, want);
        }
    }

    #[test]
    fn shared_corners_are_sent_once() {
        let mut s = Scene::new(cam());
        let c: Vec<Corner> = (0..9)
            .map(|i| {
                let p = v3(0.0, (i % 3) as f32 - 1.0, (i / 3) as f32 - 1.0);
                s.corner(p, Color32::WHITE)
            })
            .collect();
        for k in [0, 1, 3, 4] {
            s.face(&[c[k], c[k + 1], c[k + 4], c[k + 3]]);
        }
        let m = meshes(&mut s);
        assert_eq!((m[0].vertices.len(), m[0].indices.len()), (9, 24));
        assert!(m[0].is_valid());
        // behind the eye: clipped, still finite
        s.clear(cam());
        let c = [
            s.corner(v3(0.0, 0.0, 0.0), Color32::WHITE),
            s.corner(v3(0.0, 1.0, 0.0), Color32::WHITE),
            s.corner(v3(30.0, 1.0, 1.0), Color32::WHITE),
        ];
        s.face(&c);
        let m = meshes(&mut s);
        assert_eq!(m[0].vertices.len(), 4);
        assert!(m[0].vertices.iter().all(|v| v.pos.x.is_finite()));
    }

    #[test]
    fn curve_keeps_its_width() {
        let mut s = Scene::new(cam());
        let ring: Vec<V3> = (0..=24)
            .map(|i| {
                let a = std::f32::consts::TAU * i as f32 / 24.0;
                v3(0.0, a.cos(), a.sin())
            })
            .collect();
        s.curve(&ring, 2.0, Color32::WHITE);
        assert_eq!(s.len(), 1);
        let m = meshes(&mut s);
        let v = &m[0].vertices;
        assert_eq!(v.len(), 50);
        // clear edges 1.5 points off centre
        for p in v.chunks(2) {
            let d = (p[0].pos - p[1].pos).length();
            assert!((d - 3.0).abs() < 0.1, "{d}");
        }
        assert!((v[0].pos - v[48].pos).length() < 1e-2, "closed");
        // through the eye: falls back to lines
        s.clear(cam());
        s.curve(&[V3::ZERO, v3(20.0, 0.1, 0.0)], 2.0, Color32::WHITE);
        assert_eq!(s.len(), 1);
        assert_eq!(meshes(&mut s)[0].vertices.len(), 4);
    }

    #[test]
    fn unseen_items_are_dropped() {
        let mut s = Scene::new(cam());
        let w = Color32::WHITE;
        s.point(v3(0.0, 90.0, 0.0), 3.0, w);
        s.line(v3(0.0, 90.0, 0.0), v3(0.0, 80.0, 5.0), 2.0, w);
        s.quad([v3(0.0, 0.0, 70.0); 4], [w; 4]);
        s.point(V3::ZERO, 3.0, Color32::TRANSPARENT);
        s.triangle([V3::ZERO, V3::Y, V3::Z], [Color32::TRANSPARENT; 3]);
        s.point(v3(f32::NAN, 0.0, 0.0), 3.0, w);
        assert!(s.is_empty(), "{}", s.len());
        // big enough to reach back in
        s.point(v3(0.0, 5.2, 0.0), 60.0, w);
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn near_plane_clips_cleanly() {
        let mut c = cam();
        c.distance = 1.0;
        let mut s = Scene::new(c);
        // quad passes through the eye
        let q = [
            v3(5.0, -1.0, -1.0),
            v3(5.0, 1.0, -1.0),
            v3(-5.0, 1.0, -1.0),
            v3(-5.0, -1.0, -1.0),
        ];
        s.quad(q, [Color32::WHITE; 4]);
        s.line(v3(5.0, 0.0, 0.0), v3(-5.0, 0.0, 0.5), 2.0, Color32::WHITE);
        let m = meshes(&mut s);
        for v in &m[0].vertices {
            assert!(v.pos.x.is_finite() && v.pos.y.is_finite());
            assert!(v.pos.x.abs() < 1e6 && v.pos.y.abs() < 1e6, "{:?}", v.pos);
        }
        // fully behind: nothing
        let mut s = Scene::new(c);
        s.triangle(
            [v3(3.0, 0.0, 0.0), v3(3.0, 1.0, 0.0), v3(3.0, 0.0, 1.0)],
            [Color32::RED; 3],
        );
        assert!(s.is_empty());
    }

    #[test]
    fn clip_keeps_attributes_between_ends() {
        let a = Cv {
            v: v3(0.0, 0.0, -1.0),
            color: Color32::BLACK,
            uv: pos2(0.0, 0.0),
        };
        let b = Cv {
            v: v3(0.0, 0.0, 1.0),
            color: Color32::WHITE,
            uv: pos2(1.0, 0.0),
        };
        let c = Cv {
            v: v3(1.0, 0.0, 1.0),
            ..b
        };
        let mut out = [a; MAX_POLY];
        let n = clip_near(&[a, b, c], 0.0, &mut out);
        assert_eq!(n, 4);
        assert!(out[..n].iter().all(|p| p.v.z >= 0.0));
        let mid = out[..n].iter().find(|p| p.uv.x == 0.5).unwrap();
        assert_eq!(mid.color.r(), 128);
    }

    #[test]
    fn budget_20k_triangles_5k_points() {
        let mut c = cam();
        c.look(CameraPreset::Iso);
        let mut s = Scene::new(c);
        let t0 = std::time::Instant::now();
        let frames = 10;
        for f in 0..frames {
            s.clear(c);
            for i in 0..20_000 {
                let x = (i % 200) as f32 * 0.05 - 5.0;
                let y = (i / 200) as f32 * 0.1 - 5.0 + 0.001 * f as f32;
                let col = Color32::from_rgba_premultiplied(100, 60, 30, 160);
                s.triangle(
                    [v3(x, y, 0.0), v3(x + 0.05, y, 0.0), v3(x, y + 0.1, 0.2)],
                    [col; 3],
                );
            }
            for i in 0..5_000 {
                let a = i as f32 * 0.01;
                s.point(
                    v3(a.cos() * 3.0, a.sin() * 3.0, a * 0.01),
                    2.5,
                    Color32::YELLOW,
                );
            }
            let m = meshes(&mut s);
            assert_eq!(m.len(), 1);
        }
        let ms = t0.elapsed().as_secs_f64() * 1e3 / frames as f64;
        println!("scene3d budget: {ms:.1} ms per frame");
        assert!(ms < 250.0);
    }
}
