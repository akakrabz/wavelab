//! Surfaces of equal pressure around the focus.
//!
//! Complex envelope on a coarse grid,
//! doubled smoothly, then surface nets.

use std::collections::HashMap;

use egui::Color32;
use lab_ui::scene3d::{v3, zero_line, Light, Shadow, V3};
use lab_ui::Palette;
use sonic_core::V3 as M3;

use super::bounds::Bounds;
use super::stage::{Stage, Vert};
use super::sum::{Adaptive, Detail, Kernel, C, P};

/// Regular grid, x fastest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vol {
    pub lo: P,
    pub h: P,
    pub n: [usize; 3],
}

impl Vol {
    fn len(&self) -> usize {
        self.n.iter().product()
    }

    fn at(&self, i: usize, j: usize, k: usize) -> usize {
        i + self.n[0] * (j + self.n[1] * k)
    }

    fn point(&self, i: usize, j: usize, k: usize) -> P {
        [
            self.lo[0] + self.h[0] * i as f32,
            self.lo[1] + self.h[1] * j as f32,
            self.lo[2] + self.h[2] * k as f32,
        ]
    }

    pub fn hi(&self) -> P {
        [0, 1, 2].map(|a| self.lo[a] + self.h[a] * (self.n[a] - 1) as f32)
    }
}

/// Finest structure of |p| at a point.
///
/// λ over the spread of arrival directions.
pub fn periods(els: &[M3], at: M3, wave: f64) -> [f64; 3] {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for e in els {
        let d = sonic_core::sub(at, *e);
        let r = sonic_core::norm(d).max(1e-9);
        for a in 0..3 {
            lo[a] = lo[a].min(d[a] / r);
            hi[a] = hi[a].max(d[a] / r);
        }
    }
    [0, 1, 2].map(|a| wave / (hi[a] - lo[a]).max(1e-3))
}

/// Grid over box or target region.
///
/// `fine`: points per usual point, settled view.
pub fn layout(b: &Bounds, els: &[M3], wave: f64, fine: f32, d: Detail) -> (Vol, Vec<P>) {
    let n = els.len().max(1);
    let most = match d {
        Detail::Moving => (190_000 / n).clamp(1800, 5000),
        Detail::Live => (600_000 / n).clamp(4000, 10_000),
        Detail::Still => {
            let usual = (5_000_000 / n).clamp(28_000, 80_000);
            (usual as f32 * fine) as usize
        }
    } as f64;
    let (mut lo, mut hi) = (b.lo(), b.hi());
    // skip the crowded near field
    lo[2] = if b.aimed {
        let low = b.cut[2] - b.sweep[2];
        (0.33 * low).max(0.04 * b.top)
    } else {
        0.3 * b.top
    };
    let mut p = periods(els, b.cut, wave);
    if d == Detail::Still {
        // finer structure nearer the array
        let below = [b.cut[0], b.cut[1], 0.6 * b.cut[2]];
        let q = periods(els, below, wave);
        p = [0, 1, 2].map(|a| p[a].min(q[a]));
    }
    let full = [0, 1, 2].map(|a| hi[a] - lo[a]);
    // envelope steps, with a shape floor
    let fine = [0, 1, 2].map(|a| (p[a] / 2.6).min(full[a] / 11.0));
    let count = |s: [f64; 3], q: f64| (0..3).map(|a| s[a] / (q * fine[a]) + 1.0).product::<f64>();
    let window = |k: f64| [0, 1, 2].map(|a| full[a].min(2.0 * (k * p[a] + b.sweep[a])));
    let mut size = full;
    if count(full, 1.0) > most {
        let (mut a, mut c) = (1.6, 40.0);
        for _ in 0..24 {
            let m = 0.5 * (a + c);
            if count(window(m), 1.0) > most {
                c = m;
            } else {
                a = m;
            }
        }
        size = window(a);
    }
    // spend what is left on finer steps
    let (mut a, mut c) = (0.35, 8.0);
    for _ in 0..24 {
        let m = 0.5 * (a + c);
        if count(size, m) > most {
            a = m;
        } else {
            c = m;
        }
    }
    for i in 0..3 {
        let half = 0.5 * size[i];
        let mid = b.cut[i].clamp(lo[i] + half, (hi[i] - half).max(lo[i] + half));
        (lo[i], hi[i]) = (mid - half, mid + half);
    }
    let n = [0, 1, 2].map(|i| ((size[i] / (c * fine[i])) as usize + 1).clamp(5, 160));
    let vol = Vol {
        lo: lo.map(|x| x as f32),
        h: [0, 1, 2].map(|i| (size[i] / (n[i] - 1) as f64) as f32),
        n,
    };
    let mut pts = Vec::with_capacity(vol.len());
    for k in 0..n[2] {
        for j in 0..n[1] {
            for i in 0..n[0] {
                pts.push(vol.point(i, j, k));
            }
        }
    }
    (vol, pts)
}

/// Part of a grid above `floor` (|p|²).
fn crop(vol: &Vol, val: &[C], floor: f32) -> Option<(Vol, Vec<C>)> {
    let (mut lo, mut hi) = ([usize::MAX; 3], [0; 3]);
    let mut any = false;
    for k in 0..vol.n[2] {
        for j in 0..vol.n[1] {
            let row = &val[vol.at(0, j, k)..][..vol.n[0]];
            let on = |v: &C| v[0] * v[0] + v[1] * v[1] >= floor;
            let Some(a) = row.iter().position(on) else {
                continue;
            };
            let c = row.iter().rposition(on).unwrap_or(a);
            for (axis, (x, y)) in [(a, c), (j, j), (k, k)].into_iter().enumerate() {
                lo[axis] = lo[axis].min(x);
                hi[axis] = hi[axis].max(y);
            }
            any = true;
        }
    }
    if !any {
        return None;
    }
    let lo = lo.map(|x| x.saturating_sub(2));
    let hi = [0, 1, 2].map(|a| (hi[a] + 2).min(vol.n[a] - 1));
    let sub = Vol {
        lo: vol.point(lo[0], lo[1], lo[2]),
        h: vol.h,
        n: [0, 1, 2].map(|a| hi[a] - lo[a] + 1),
    };
    let mut out = Vec::with_capacity(sub.len());
    for k in lo[2]..=hi[2] {
        for j in lo[1]..=hi[1] {
            out.extend_from_slice(&val[vol.at(lo[0], j, k)..=vol.at(hi[0], j, k)]);
        }
    }
    Some((sub, out))
}

/// One more layer all round, extrapolated.
fn pad(vol: &Vol, val: &[C]) -> (Vol, Vec<C>) {
    let big = Vol {
        lo: [0, 1, 2].map(|a| vol.lo[a] - vol.h[a]),
        h: vol.h,
        n: vol.n.map(|n| n + 2),
    };
    let mut out = vec![[0.0; 2]; big.len()];
    for k in 0..vol.n[2] {
        for j in 0..vol.n[1] {
            out[big.at(1, j + 1, k + 1)..][..vol.n[0]]
                .copy_from_slice(&val[vol.at(0, j, k)..][..vol.n[0]]);
        }
    }
    // straight on along x, then y, then z
    let step = [1, big.n[0], big.n[0] * big.n[1]];
    for a in 0..3 {
        for i in 0..out.len() {
            let at = i / step[a] % big.n[a];
            let (one, two) = match at {
                0 => (i + step[a], i + 2 * step[a]),
                x if x == big.n[a] - 1 => (i - step[a], i - 2 * step[a]),
                _ => continue,
            };
            out[i] = [0, 1].map(|c| 2.0 * out[one][c] - out[two][c]);
        }
    }
    (big, out)
}

/// Halve the step along one axis.
///
/// Cubic midpoints: (−1, 9, 9, −1)/16.
fn double(vol: &mut Vol, val: &[C], axis: usize) -> Vec<C> {
    let n = vol.n[axis];
    if n < 3 {
        return val.to_vec();
    }
    let run: usize = vol.n[..axis].iter().product();
    let mut out = Vec::with_capacity(val.len() * 2);
    for block in val.chunks(run * n) {
        let row = |m: usize| &block[m * run..(m + 1) * run];
        for m in 0..n - 1 {
            out.extend_from_slice(row(m));
            let (b, c) = (row(m), row(m + 1));
            if m == 0 || m == n - 2 {
                // one-sided at the ends
                let (e, s) = if m == 0 {
                    (row(2), true)
                } else {
                    (row(m - 1), false)
                };
                out.extend(b.iter().zip(c).zip(e).map(|((b, c), e)| {
                    let (u, v) = if s { (0.375, 0.75) } else { (0.75, 0.375) };
                    [0, 1].map(|i| u * b[i] + v * c[i] - 0.125 * e[i])
                }));
                continue;
            }
            let (a, d) = (row(m - 1), row(m + 2));
            out.extend(
                a.iter()
                    .zip(b)
                    .zip(c.iter().zip(d))
                    .map(|((a, b), (c, d))| {
                        [
                            0.5625 * (b[0] + c[0]) - 0.0625 * (a[0] + d[0]),
                            0.5625 * (b[1] + c[1]) - 0.0625 * (a[1] + d[1]),
                        ]
                    }),
            );
        }
        out.extend_from_slice(row(n - 1));
    }
    vol.n[axis] = 2 * n - 1;
    vol.h[axis] *= 0.5;
    out
}

/// Patches the surface would have, roughly.
fn crossings(vol: &Vol, val: &[C], iso: f32) -> usize {
    let on: Vec<bool> = val
        .iter()
        .map(|v| v[0] * v[0] + v[1] * v[1] >= iso * iso)
        .collect();
    let count = |step: usize| on.iter().zip(&on[step..]).filter(|(a, b)| a != b).count();
    count(1) + count(vol.n[0]) + count(vol.n[0] * vol.n[1])
}

/// A smooth mesh of quads.
#[derive(Clone, Debug, Default)]
pub struct Surface {
    pub pos: Vec<P>,
    pub normal: Vec<P>,
    /// Envelope phase, turns.
    pub phase: Vec<f32>,
    /// Triangles repeat their last corner.
    pub quads: Vec<[u32; 4]>,
    /// Edges left by a cut.
    pub rim: Vec<[u32; 2]>,
}

impl Surface {
    /// Keep what lies beyond a plane.
    ///
    /// `sign` 1 keeps the high side.
    fn cut(&mut self, axis: usize, at: f32, sign: f32) {
        let side: Vec<f32> = self.pos.iter().map(|p| sign * (p[axis] - at)).collect();
        if side.iter().all(|s| *s >= 0.0) {
            return;
        }
        let mut made: HashMap<[u32; 2], u32> = HashMap::new();
        let quads = std::mem::take(&mut self.quads);
        for q in quads {
            let s = q.map(|i| side[i as usize]);
            if s.iter().all(|s| *s >= 0.0) {
                self.quads.push(q);
                continue;
            }
            if s.iter().all(|s| *s < 0.0) {
                continue;
            }
            let mut poly: Vec<u32> = Vec::with_capacity(6);
            let mut ends = Vec::with_capacity(2);
            for i in 0..4 {
                let (a, b) = (q[i], q[(i + 1) % 4]);
                let (u, v) = (s[i], s[(i + 1) % 4]);
                if u >= 0.0 && poly.last() != Some(&a) {
                    poly.push(a);
                }
                if (u >= 0.0) != (v >= 0.0) {
                    // same point from both faces
                    let key = [a.min(b), a.max(b)];
                    let new = *made
                        .entry(key)
                        .or_insert_with(|| self.between(a, b, u / (u - v)));
                    self.pos[new as usize][axis] = at;
                    poly.push(new);
                    ends.push(new);
                }
            }
            if poly.len() > 1 && poly.first() == poly.last() {
                poly.pop();
            }
            for k in (1..poly.len().saturating_sub(1)).step_by(2) {
                let last = poly.get(k + 2).unwrap_or(&poly[k + 1]);
                self.quads.push([poly[0], poly[k], poly[k + 1], *last]);
            }
            if let [a, b] = ends[..] {
                self.rim.push([a, b]);
            }
        }
        // an earlier cut's edge may be gone
        let keep = |i: &u32| side.get(*i as usize).is_none_or(|s| *s >= 0.0);
        self.rim.retain(|e| e.iter().all(keep));
    }

    /// New vertex on the edge from `a` to `b`.
    fn between(&mut self, a: u32, b: u32, t: f32) -> u32 {
        let (a, b) = (a as usize, b as usize);
        let mix = |p: P, q: P| [0, 1, 2].map(|k| p[k] + t * (q[k] - p[k]));
        let pos = mix(self.pos[a], self.pos[b]);
        let n = mix(self.normal[a], self.normal[b]);
        let n = v3(n[0], n[1], n[2]).norm();
        self.pos.push(pos);
        self.normal.push([n.x, n.y, n.z]);
        let turn = self.phase[b] - self.phase[a];
        self.phase.push(self.phase[a] + t * (turn - turn.round()));
        self.pos.len() as u32 - 1
    }
}

/// Surface nets: one vertex per crossed cell.
fn nets(vol: &Vol, val: &[C], mag: &[f32], iso: f32) -> Surface {
    let [nx, ny, nz] = vol.n;
    let mut s = Surface::default();
    if nx < 2 || ny < 2 || nz < 2 {
        return s;
    }
    let (sy, sz) = (nx, nx * ny);
    // vertex of each cell, two layers
    let mut ids = [vec![u32::MAX; sz], vec![u32::MAX; sz]];
    let steps = [1, sy, sz];
    let corner = [0, 1, sy, sy + 1, sz, sz + 1, sz + sy, sz + sy + 1];
    for k in 0..nz - 1 {
        ids.swap(0, 1);
        ids[1].fill(u32::MAX);
        for j in 0..ny - 1 {
            let base = vol.at(0, j, k);
            let rows = [0, sy, sz, sz + sy].map(|o| &mag[base + o..base + o + nx]);
            // four corners shared with the next cell
            let bits = |i: usize| {
                usize::from(rows[0][i] >= iso)
                    | usize::from(rows[1][i] >= iso) << 1
                    | usize::from(rows[2][i] >= iso) << 2
                    | usize::from(rows[3][i] >= iso) << 3
            };
            let mut left = bits(0);
            for i in 0..nx - 1 {
                let right = bits(i + 1);
                let both = left | right << 4;
                left = right;
                if both == 0 || both == 0xff {
                    continue;
                }
                let c0 = base + i;
                let m = corner.map(|o| mag[c0 + o]);
                let mut f = [0.0f32; 3];
                let mut count = 0.0;
                for a in 0..8usize {
                    for (axis, bit) in [1usize, 2, 4].into_iter().enumerate() {
                        if a & bit != 0 {
                            continue;
                        }
                        let (ma, mb) = (m[a], m[a | bit]);
                        if (ma >= iso) == (mb >= iso) {
                            continue;
                        }
                        let t = (iso - ma) / (mb - ma);
                        for (x, b) in f.iter_mut().zip([1usize, 2, 4]) {
                            *x += f32::from(u8::from(a & b != 0));
                        }
                        f[axis] += t;
                        count += 1.0;
                    }
                }
                let f = f.map(|x| x / count);
                let mut z = [0.0f32; 2];
                for (a, o) in corner.iter().enumerate() {
                    let w = [1usize, 2, 4]
                        .iter()
                        .zip(f)
                        .map(|(b, x)| if a & b != 0 { x } else { 1.0 - x })
                        .product::<f32>();
                    z[0] += w * val[c0 + o][0];
                    z[1] += w * val[c0 + o][1];
                }
                let id = s.pos.len() as u32;
                ids[1][i + sy * j] = id;
                let o = vol.point(i, j, k);
                s.pos.push([0, 1, 2].map(|a| o[a] + f[a] * vol.h[a]));
                s.phase.push(z[1].atan2(z[0]) / std::f32::consts::TAU);
                // edges leaving the low corner
                let here = [i, j, k];
                let inside = m[0] >= iso;
                for a in 0..3 {
                    let (b, c) = ((a + 1) % 3, (a + 2) % 3);
                    if here[b] == 0 || here[c] == 0 {
                        continue;
                    }
                    if (mag[c0 + steps[a]] >= iso) == inside {
                        continue;
                    }
                    let cell = |db: usize, dc: usize| {
                        let mut q = here;
                        q[b] -= db;
                        q[c] -= dc;
                        ids[1 - (k - q[2])][q[0] + sy * q[1]]
                    };
                    let q = [cell(0, 0), cell(1, 0), cell(1, 1), cell(0, 1)];
                    if q.contains(&u32::MAX) {
                        continue;
                    }
                    // outward: from inside to outside
                    s.quads
                        .push(if inside { q } else { [q[0], q[3], q[2], q[1]] });
                }
            }
        }
    }
    normals(&mut s);
    s
}

fn normals(s: &mut Surface) {
    s.normal = vec![[0.0; 3]; s.pos.len()];
    let v = |p: P| V3 {
        x: p[0],
        y: p[1],
        z: p[2],
    };
    for q in &s.quads {
        let p = q.map(|i| v(s.pos[i as usize]));
        let n = (p[2] - p[0]).cross(p[3] - p[1]);
        for i in q {
            let m = &mut s.normal[*i as usize];
            *m = [m[0] + n.x, m[1] + n.y, m[2] + n.z];
        }
    }
    for n in &mut s.normal {
        let u = v(*n).norm();
        *n = [u.x, u.y, u.z];
    }
}

/// One drawn level.
pub struct Shell {
    /// dB below the peak, negative.
    pub db: f32,
    pub color: Color32,
    pub surface: Surface,
}

#[derive(Default)]
pub struct Iso {
    pub data: Adaptive<Vol>,
    pub shells: Vec<Shell>,
    /// Strongest point near the target.
    pub peak_at: P,
    pub peak: f32,
    /// Fade-in heights above the array.
    rise: [f32; 2],
    /// Counts new surfaces.
    pub version: u64,
}

/// Looks of the surfaces.
pub struct Skin<'a> {
    pub opacity: f32,
    /// Cyclic colours when colouring by phase.
    pub cycle: Option<&'a [Color32]>,
    pub pal: &'a Palette,
    /// Metres between height rings.
    pub ring: f64,
}

/// Lamp beside the viewer: right, up, back.
const LAMP: V3 = v3(-0.5, 0.7, 0.5);

impl Iso {
    /// Highest |p| near the target.
    ///
    /// `null`: the target itself is dark.
    pub fn find_peak(&mut self, k: &Kernel, target: Option<M3>, null: bool) {
        let Some((vol, field)) = self.data.shown() else {
            return;
        };
        let (lo, hi) = (vol.lo, vol.hi());
        let near = target.map(|t| t.map(|x| x as f32));
        let inside = |t: &P| (0..3).all(|a| t[a] >= lo[a] && t[a] <= hi[a]);
        let start = match near.filter(|t| !null && inside(t)) {
            Some(t) => t,
            None => {
                let mut best = (0usize, -1.0f32);
                for (i, (v, p)) in field.val.iter().zip(&field.pts).enumerate() {
                    let m = v[0] * v[0] + v[1] * v[1];
                    // stay around the target
                    let ok = near.is_none_or(|t| (p[2] - t[2]).abs() < 0.5 * t[2]);
                    if m > best.1 && ok {
                        best = (i, m);
                    }
                }
                field.pts[best.0]
            }
        };
        let (p, m) = k.climb(start, vol.h, &lo, &hi);
        self.peak_at = p;
        self.peak = m.sqrt().max(1e-30);
    }

    /// Extract the wanted levels again.
    ///
    /// `section`: cut cleanly where the region ends.
    /// `fine`: patches per usual patch.
    pub fn extract(&mut self, levels: &[(f32, Color32)], section: bool, fine: f32) {
        self.shells.clear();
        self.version += 1;
        let Some(low) = levels.iter().map(|l| l.0).reduce(f32::min) else {
            return;
        };
        let Some((vol, field)) = self.data.shown() else {
            return;
        };
        let iso = |db: f32| self.peak * 10f32.powf(db / 20.0);
        let floor = (0.6 * iso(low)).powi(2);
        self.rise = [vol.lo[2], 0.8 * vol.lo[2]];
        let (lo, hi) = (vol.lo, vol.hi());
        let Some((mut vol, mut val)) = crop(vol, &field.val, floor) else {
            return;
        };
        // nodes and patches allowed
        let (nodes, patches) = if self.data.is_fine() {
            (330_000, 11_000.0)
        } else {
            (36_000, 5000.0)
        };
        let nodes = (nodes as f32 * fine) as usize;
        let patches: f32 = patches * fine;
        // doubling adds about 60 % patches
        let mut crossed = 1.6 * crossings(&vol, &val, iso(low)) as f32;
        while 2 * vol.len() <= nodes && crossed * levels.len() as f32 <= patches {
            crossed *= 1.6;
            let axis = (0..3).filter(|a| vol.n[*a] >= 3).max_by(|a, b| {
                // the beam is long: relax z
                let w = |a: usize| vol.h[a] * if a == 2 { 0.45 } else { 1.0 };
                w(*a).total_cmp(&w(*b))
            });
            let Some(axis) = axis else {
                break;
            };
            val = double(&mut vol, &val, axis);
        }
        if section {
            (vol, val) = pad(&vol, &val);
        }
        let mag: Vec<f32> = val
            .iter()
            .map(|v| (v[0] * v[0] + v[1] * v[1]).sqrt())
            .collect();
        self.shells = levels
            .iter()
            .map(|(db, color)| {
                let mut surface = nets(&vol, &val, &mag, iso(*db));
                if section {
                    for a in 0..3 {
                        surface.cut(a, lo[a], 1.0);
                        surface.cut(a, hi[a], -1.0);
                    }
                }
                Shell {
                    db: *db,
                    color: *color,
                    surface,
                }
            })
            .collect();
    }

    pub fn quads(&self) -> usize {
        self.shells.iter().map(|s| s.surface.quads.len()).sum()
    }

    pub fn draw(&self, stage: &mut Stage, b: &Bounds, skin: &Skin) {
        let cam = *stage.camera();
        let eye = cam.eye();
        let look = &skin.pal.look;
        let dark = skin.pal.dark;
        let light = Light::with_lamp(&cam, &look.sun, LAMP);
        let mut verts: Vec<Vert> = Vec::new();
        // how much each vertex faces us
        let mut face: Vec<f32> = Vec::new();
        for s in &self.shells {
            let f = &s.surface;
            // inner levels are denser
            let depth = (-s.db / 12.0).clamp(0.1, 1.5);
            let base = skin.opacity * (0.62 - 0.4 * depth).max(0.12);
            let base = if dark { base } else { 0.75 * base };
            let base = if look.glass < 0.0 {
                base - look.glass * (0.96 - base)
            } else {
                base * (1.0 - look.glass)
            };
            let edge = 0.55 + 0.4 * look.glass.max(0.0);
            verts.clear();
            face.clear();
            verts.extend(
                f.pos
                    .iter()
                    .zip(&f.normal)
                    .zip(&f.phase)
                    .map(|((p, n), t)| {
                        // near-field clutter fades out
                        let up = ((p[2] - self.rise[0]) / self.rise[1].max(1e-9)).clamp(0.0, 1.0);
                        let p = b.world(p.map(|x| x as f64));
                        let n = V3 {
                            x: n[0],
                            y: n[1],
                            z: n[2],
                        };
                        let v = (eye - p).norm();
                        let facing = n.dot(v);
                        face.push(facing);
                        // light both sides
                        let n = if facing < 0.0 { -n } else { n };
                        let hue = match skin.cycle {
                            Some(c) => {
                                c[((t.rem_euclid(1.0) * c.len() as f32) as usize).min(c.len() - 1)]
                            }
                            None => s.color,
                        };
                        let [direct, sky] = light.level(n, 0.45, 0.6);
                        let k = light.tint().map(|t| direct * t + sky);
                        let shine = 0.5 * light.shine(n, 24) + light.rim(n);
                        let rim = (1.0 - facing.abs()).powi(3);
                        let a = (base + (1.0 - base) * edge * rim * skin.opacity).min(1.0) * up;
                        (p, shaded(hue, k, a, shine * a.max(0.25 * up), dark))
                    }),
            );
            stage.mesh(&verts, &f.quads);
            self.ink(stage, b, skin, s, &face);
        }
    }

    /// Outlines and height rings of a shell.
    fn ink(&self, stage: &mut Stage, b: &Bounds, skin: &Skin, s: &Shell, face: &[f32]) {
        let look = &skin.pal.look;
        if look.edges <= 0.0 && !look.rings {
            return;
        }
        let f = &s.surface;
        let at = |i: u32| b.world(f.pos[i as usize].map(|x| x as f64));
        let up = |z: f32| ((z - self.rise[0]) / self.rise[1].max(1e-9)).clamp(0.0, 1.0);
        let step = skin.ring.max(1e-6) as f32;
        let ring = Palette::fade(skin.pal.tint(s.color), 0.7);
        stage.bias(0.004 * b.ball().1);
        for q in &f.quads {
            let p = q.map(at);
            let z = q.map(|i| f.pos[i as usize][2]);
            let on = up(0.25 * z.iter().sum::<f32>());
            if on <= 0.02 {
                continue;
            }
            if look.edges > 0.0 {
                if let Some([a, c]) = zero_line(p, q.map(|i| face[i as usize])) {
                    let ink = Palette::fade(skin.pal.ink, 0.75 * on);
                    stage.line(a, c, look.edges, ink);
                }
            }
            if look.rings {
                let (lo, hi) = z
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(l, h), z| (l.min(*z), h.max(*z)));
                let mut k = (lo / step).ceil();
                while k * step < hi {
                    if let Some([a, c]) = zero_line(p, z.map(|z| z - k * step)) {
                        stage.line(a, c, look.edges.max(0.8), Palette::fade(ring, on));
                    }
                    k += 1.0;
                }
            }
        }
        if look.edges > 0.0 {
            let ink = Palette::fade(skin.pal.ink, 0.75);
            for e in &f.rim {
                let on = up(f.pos[e[0] as usize][2]);
                if on > 0.02 {
                    stage.line(at(e[0]), at(e[1]), look.edges, Palette::fade(ink, on));
                }
            }
        }
        stage.bias(0.0);
    }

    /// Every surface vertex, metres.
    pub fn points(&self) -> impl Iterator<Item = &P> {
        self.shells.iter().flat_map(|s| &s.surface.pos)
    }

    /// Surfaces into a shadow, thinner outside.
    pub fn cast(&self, shadow: &mut Shadow, b: &Bounds) {
        for s in &self.shells {
            let f = &s.surface;
            let cover = 10f32.powf(0.5 * s.db / 20.0);
            for q in &f.quads {
                shadow.face(
                    &q.map(|i| b.world(f.pos[i as usize].map(|x| x as f64))),
                    cover,
                );
            }
        }
    }
}

/// Lit translucent colour, premultiplied.
fn shaded(c: Color32, k: [f32; 3], a: f32, shine: f32, dark: bool) -> Color32 {
    let dim = |x: u8, k: f32| (x as f32 * k.min(1.0)).round() as u8;
    let c = Color32::from_rgb(dim(c.r(), k[0]), dim(c.g(), k[1]), dim(c.b(), k[2]));
    let f = |x: u8| (x as f32 * a + 255.0 * shine).min(255.0) as u8;
    let cover = if dark { 0.85 * a } else { a };
    Color32::from_rgba_premultiplied(
        f(c.r()),
        f(c.g()),
        f(c.b()),
        ((cover + 0.6 * shine).min(1.0) * 255.0) as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ball of radius `r` as a volume.
    fn ball(n: usize) -> (Vol, Vec<C>) {
        let h = 2.0 / (n - 1) as f32;
        let vol = Vol {
            lo: [-1.0; 3],
            h: [h; 3],
            n: [n; 3],
        };
        let mut val = Vec::new();
        for k in 0..n {
            for j in 0..n {
                for i in 0..n {
                    let p = vol.point(i, j, k);
                    let r2 = p.iter().map(|x| x * x).sum::<f32>();
                    val.push([(-2.0 * r2).exp(), 0.0]);
                }
            }
        }
        (vol, val)
    }

    #[test]
    fn nets_close_around_a_ball() {
        let (vol, val) = ball(24);
        let mag: Vec<f32> = val.iter().map(|v| v[0]).collect();
        // exp(−2r²) at r = 0.6
        let s = nets(&vol, &val, &mag, (-0.72f32).exp());
        assert!(s.quads.len() > 300);
        let mut area = 0.0;
        let v = |i: u32| V3::from_f64(s.pos[i as usize].map(|x| x as f64));
        for q in &s.quads {
            area += 0.5 * (v(q[2]) - v(q[0])).cross(v(q[3]) - v(q[1])).len();
        }
        let want = 4.0 * std::f32::consts::PI * 0.36;
        assert!((area / want - 1.0).abs() < 0.03, "{area} vs {want}");
        for (p, n) in s.pos.iter().zip(&s.normal) {
            let r = p.iter().map(|x| x * x).sum::<f32>().sqrt();
            assert!((r - 0.6).abs() < 0.01, "{r}");
            let out = (0..3).map(|a| p[a] * n[a]).sum::<f32>() / r;
            assert!(out > 0.97, "normals point outward: {out}");
        }
        // closed surface: V − F = 2
        assert_eq!(s.pos.len() as i64 - s.quads.len() as i64, 2);
    }

    #[test]
    fn sections_end_on_the_wall() {
        // sphere of radius 1.14 in a ±1 box
        let (vol, val) = ball(16);
        let level = (-2.0f32 * 1.3).exp();
        let (big, more) = pad(&vol, &val);
        let mag: Vec<f32> = more.iter().map(|v| v[0]).collect();
        let mut s = nets(&big, &more, &mag, level);
        for a in 0..3 {
            s.cut(a, -1.0, 1.0);
            s.cut(a, 1.0, -1.0);
        }
        assert!(s.rim.len() > 60);
        let used = |i: &u32| s.pos[*i as usize];
        for p in s.quads.iter().flatten().map(used) {
            assert!(p.iter().all(|x| x.abs() <= 1.0 + 1e-5), "{p:?}");
        }
        for e in &s.rim {
            for p in e.iter().map(used) {
                let r = p.iter().map(|x| x * x).sum::<f32>();
                assert!(p.iter().any(|x| (x.abs() - 1.0).abs() < 1e-5), "{p:?}");
                assert!((r - 1.3).abs() < 0.06, "smooth rim: {r}");
            }
        }
        // corners stay in range
        assert_eq!(s.pos.len(), s.normal.len());
        assert_eq!(s.pos.len(), s.phase.len());
    }

    #[test]
    fn doubling_keeps_smooth_fields() {
        let (mut vol, val) = ball(12);
        let mut fine = val;
        for a in 0..3 {
            fine = double(&mut vol, &fine, a);
        }
        assert_eq!(vol.n, [23; 3]);
        assert_eq!(fine.len(), vol.len());
        for (i, j, k) in [(5, 11, 7), (11, 11, 11), (1, 12, 9), (21, 3, 10)] {
            let p = vol.point(i, j, k);
            let want = (-2.0 * p.iter().map(|x| x * x).sum::<f32>()).exp();
            let got = fine[vol.at(i, j, k)][0];
            assert!((got - want).abs() < 0.01, "{got} {want}");
        }
    }

    #[test]
    fn crop_keeps_the_strong_part() {
        let (vol, val) = ball(24);
        let (sub, part) = crop(&vol, &val, 0.25).unwrap();
        assert_eq!(part.len(), sub.len());
        assert!(sub.len() < vol.len());
        let mid = sub.at(sub.n[0] / 2, sub.n[1] / 2, sub.n[2] / 2);
        assert!(part[mid][0] > 0.9);
        assert!(crop(&vol, &val, 4.0).is_none());
    }
}
