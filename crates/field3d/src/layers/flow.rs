//! Power flow: packets along ⟨S⟩ streamlines.
//!
//! Seeds ∝ S·r̂ on a small sphere;
//! paths traced once, packets slide at c.

use egui::{Color32, RichText, Ui};
use lab_ui::scene3d::{ColourBar, Scene, V3};
use lab_ui::Palette;
use rf_core::C64;

use super::{Layer, LayerCtx};
use crate::model::{FieldSource, Phasor3};

/// Point or vector, wavelengths.
pub(crate) type P3 = [f64; 3];

pub(crate) fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn add(a: P3, b: P3, k: f64) -> P3 {
    [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]]
}

pub(crate) fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn len(a: P3) -> f64 {
    dot(a, a).sqrt()
}

pub(crate) fn unit(a: P3) -> P3 {
    let l = len(a);
    if l > 0.0 {
        [a[0] / l, a[1] / l, a[2] / l]
    } else {
        [0.0; 3]
    }
}

/// Time-average ½Re(E × (ηH)*).
pub(crate) fn mean_flow(e: &Phasor3, h: &Phasor3) -> P3 {
    let c = |i: usize, j: usize| (e[i] * h[j].conj() - e[j] * h[i].conj()).re * 0.5;
    [c(1, 2), c(2, 0), c(0, 1)]
}

/// Small deterministic generator (splitmix64).
pub(crate) struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Equal-area directions on the sphere.
pub(crate) fn fibonacci(n: usize) -> Vec<P3> {
    let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    (0..n)
        .map(|i| {
            let z = 1.0 - (i as f64 + 0.5) * 2.0 / n as f64;
            let s = (1.0 - z * z).max(0.0).sqrt();
            let a = golden * i as f64;
            [s * a.cos(), s * a.sin(), z]
        })
        .collect()
}

/// Farthest conductor point from `c`.
pub(crate) fn extent(src: &dyn FieldSource, c: P3) -> f64 {
    src.elements()
        .iter()
        .map(|g| len(sub(g.centre, c)) + g.half_len)
        .fold(0.0, f64::max)
}

pub(crate) fn inside(p: P3, min: P3, max: P3) -> bool {
    (0..3).all(|k| p[k] >= min[k] && p[k] <= max[k])
}

/// Distance along unit `d` to the wall.
pub(crate) fn exit_distance(p: P3, d: P3, min: P3, max: P3) -> f64 {
    (0..3)
        .filter(|k| d[*k].abs() > 1e-12)
        .map(|k| {
            let wall = if d[k] > 0.0 { max[k] } else { min[k] };
            (wall - p[k]) / d[k]
        })
        .fold(f64::INFINITY, f64::min)
        .max(0.0)
}

pub(crate) fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Candidate directions for seeding.
const CANDIDATES: usize = 2400;
/// Same, while dragging.
const FEW: usize = 900;
/// Span of the power colour map, dB.
const SPAN_DB: f32 = 20.0;
/// Far radius for pattern samples, λ.
const FAR: f64 = 1000.0;
/// Budget points per path; E and H.
const PATH_COST: usize = 100;

/// ⟨S⟩ at many points, reusing its buffers.
#[derive(Default)]
struct Batch {
    pts: Vec<P3>,
    e: Vec<Phasor3>,
    h: Vec<Phasor3>,
    s: Vec<P3>,
    /// Points evaluated so far.
    count: usize,
}

impl Batch {
    /// `s[i]` = ½Re(E×(ηH)*) at `pts[i]`.
    ///
    /// False for a scalar-only emitter.
    fn run(&mut self, src: &dyn FieldSource) -> bool {
        let n = self.pts.len();
        let zero = [C64::new(0.0, 0.0); 3];
        self.e.resize(n, zero);
        self.h.resize(n, zero);
        self.count += n;
        if !src.fill_eh(&self.pts, &mut self.e, &mut self.h) {
            return false;
        }
        self.s.clear();
        let eh = self.e.iter().zip(&self.h);
        self.s.extend(eh.map(|(e, h)| mean_flow(e, h)));
        true
    }
}

/// Seed radius: just outside the conductors.
fn seed_radius(src: &dyn FieldSource, c: P3) -> f64 {
    (extent(src, c) + 0.3).max(0.5)
}

/// Directions with density ∝ outward flux.
///
/// Stratified resampling, fixed seed;
/// returns directions and the radius used.
fn seeds(src: &dyn FieldSource, c: P3, m: usize, tries: usize) -> (Vec<P3>, f64) {
    let r0 = seed_radius(src, c);
    let cand = fibonacci(tries);
    let mut at = Batch {
        pts: cand.iter().map(|d| add(c, *d, r0)).collect(),
        ..Default::default()
    };
    let w: Vec<f64> = if at.run(src) {
        let out = at.s.iter().zip(&cand).map(|(s, d)| dot(*s, *d).max(0.0));
        out.collect()
    } else {
        // scalar model: far |ψ|²
        let far = |d: &P3| src.scalar(add(c, *d, FAR)).norm_sqr();
        cand.iter().map(far).collect()
    };
    (resample(&cand, &w, m), r0)
}

/// Pick `m` of `cand` ∝ `w`, jittered.
fn resample(cand: &[P3], w: &[f64], m: usize) -> Vec<P3> {
    let total: f64 = w.iter().sum();
    if total <= 0.0 || !total.is_finite() || m == 0 {
        return Vec::new();
    }
    let mut rng = Rng(0x5EED_F10E);
    let start = rng.next();
    let cell = (4.0 * std::f64::consts::PI / cand.len() as f64).sqrt();
    let mut out = Vec::with_capacity(m);
    let (mut acc, mut i) = (0.0, 0);
    for k in 0..m {
        let u = (k as f64 + start) / m as f64 * total;
        while i + 1 < w.len() && acc + w[i] < u {
            acc += w[i];
            i += 1;
        }
        // jitter within the candidate's cell
        let d = cand[i];
        let a = [1.0, 0.0, 0.0];
        let b = if d[0].abs() > 0.8 { [0.0, 1.0, 0.0] } else { a };
        let t1 = unit(cross(d, b));
        let t2 = cross(d, t1);
        let (j1, j2) = (rng.next() - 0.5, rng.next() - 0.5);
        out.push(unit(add(add(d, t1, j1 * cell), t2, j2 * cell)));
    }
    out
}

pub(crate) fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Box and emitter for tracing.
#[derive(Clone, Copy)]
struct Bounds {
    min: P3,
    max: P3,
    c: P3,
}

/// Streamline vertex: point and |⟨S⟩|.
type Bead = (P3, f64);

/// One end of a streamline being traced.
struct Walk {
    /// Path it belongs to.
    path: usize,
    p: P3,
    /// Unit direction at `p`.
    dir: P3,
    /// Next step length, λ.
    h: f64,
    walked: f64,
    /// Points left before giving up.
    left: usize,
}

/// How far a walk may go.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// Against ⟨S⟩, toward the wires.
    In,
    /// Along ⟨S⟩, to the wall.
    Out,
}

/// Largest direction error per step.
const TOL: f64 = 5e-3;

/// Trace all seeds at once, one way.
///
/// Bogacki–Shampine 3(2): the last stage is
/// the next step's first and its colour.
fn walk(
    src: &dyn FieldSource,
    b: Bounds,
    way: Way,
    k: f64,
    mut live: Vec<Walk>,
    paths: &mut [Vec<Bead>],
    at: &mut Batch,
) {
    let sign = if way == Way::In { -1.0 } else { 1.0 };
    let diag = len(sub(b.max, b.min));
    let aim = |s: P3| {
        let l = len(s);
        let ok = l > 0.0 && l.is_finite();
        ok.then(|| s.map(|x| sign * x / l))
    };
    let mut mid: Vec<[P3; 2]> = Vec::new();
    while !live.is_empty() {
        at.pts.clear();
        at.pts
            .extend(live.iter().map(|w| add(w.p, w.dir, 0.5 * w.h)));
        at.run(src);
        mid.clear();
        mid.extend(live.iter().zip(&at.s).map(|(w, s)| {
            let k2 = aim(*s).unwrap_or(w.dir);
            [k2, k2]
        }));
        at.pts.clear();
        let third = live.iter().zip(&mid);
        at.pts
            .extend(third.map(|(w, m)| add(w.p, m[0], 0.75 * w.h)));
        at.run(src);
        for ((w, m), s) in live.iter().zip(&mut mid).zip(&at.s) {
            m[1] = aim(*s).unwrap_or(w.dir);
        }
        at.pts.clear();
        at.pts.extend(live.iter().zip(&mid).map(|(w, [k2, k3])| {
            let d = [0, 1, 2].map(|i| (2.0 * w.dir[i] + 3.0 * k2[i] + 4.0 * k3[i]) / 9.0);
            add(w.p, d, w.h)
        }));
        at.run(src);
        let mut i = 0;
        live.retain_mut(|w| {
            let (q, s, [k2, k3]) = (at.pts[i], at.s[i], mid[i]);
            i += 1;
            let Some(k4) = aim(s) else {
                return false;
            };
            // third minus second order, per length
            let err = len([0, 1, 2]
                .map(|j| -5.0 / 72.0 * w.dir[j] + k2[j] / 12.0 + k3[j] / 9.0 - 0.125 * k4[j]));
            let fit = 0.9 * (TOL * k / err.max(1e-9)).cbrt().clamp(0.3, 2.0);
            if err > 4.0 * TOL * k && w.h > 0.03 && w.left > 1 {
                // too coarse: again, shorter
                w.h *= fit;
                w.left -= 1;
                return true;
            }
            let path = &mut paths[w.path];
            if !inside(q, b.min, b.max) {
                if way == Way::Out {
                    let d = unit(sub(q, w.p));
                    let t = exit_distance(w.p, d, b.min, b.max).min(w.h);
                    path.push((add(w.p, d, t), len(s)));
                }
                return false;
            }
            if way == Way::In && (src.near_wire(q, 0.02) || len(sub(q, b.c)) < 0.04) {
                return false;
            }
            w.walked += w.h;
            w.left -= 1;
            (w.p, w.dir) = (q, k4);
            path.push((q, len(s)));
            // beads follow the colours too
            let longest = 0.14 + 0.12 * len(sub(q, b.c));
            w.h = (w.h * fit).clamp(0.02, longest.min(0.75) * k);
            w.left > 0 && w.walked < if way == Way::Out { 2.0 * diag } else { 1.8 }
        });
    }
}

/// Streamlines through `seeds`, wires to wall.
fn trace(
    src: &dyn FieldSource,
    seeds: &[P3],
    r0: f64,
    b: Bounds,
    coarse: bool,
    at: &mut Batch,
) -> Vec<Vec<Bead>> {
    let k = if coarse { 1.8 } else { 1.0 };
    let mut paths = vec![Vec::new(); seeds.len()];
    at.pts.clear();
    at.pts.extend_from_slice(seeds);
    if !at.run(src) {
        return paths;
    }
    let first = at.s.clone();
    let start = |way: Way| -> Vec<Walk> {
        let sign = if way == Way::In { -1.0 } else { 1.0 };
        let (h, left) = match way {
            Way::In => ((r0 / 12.0).clamp(0.02, 0.15) * k, 14),
            Way::Out => ((0.06 + 0.07 * r0).min(0.45) * k, 400),
        };
        let seeds = seeds.iter().zip(&first).enumerate();
        seeds
            .filter(|(_, (p, s))| inside(**p, b.min, b.max) && len(**s) > 0.0)
            .map(|(path, (p, s))| Walk {
                path,
                p: *p,
                dir: unit(*s).map(|x| sign * x),
                h,
                walked: 0.0,
                left,
            })
            .collect()
    };
    walk(src, b, Way::In, k, start(Way::In), &mut paths, at);
    for (path, (p, s)) in paths.iter_mut().zip(seeds.iter().zip(&first)) {
        path.reverse();
        path.push((*p, len(*s)));
    }
    walk(src, b, Way::Out, k, start(Way::Out), &mut paths, at);
    paths
}

/// Straight ray from the centre, scalar case.
fn ray(src: &dyn FieldSource, d: P3, b: Bounds) -> Vec<Bead> {
    let p0 = add(b.c, d, 0.12);
    if !inside(p0, b.min, b.max) {
        return Vec::new();
    }
    let t = exit_distance(b.c, d, b.min, b.max);
    [p0, add(b.c, d, t)]
        .map(|p| (p, src.scalar(p).norm_sqr()))
        .to_vec()
}

/// How packets are coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colouring {
    /// |S|·r², dB.
    Power,
    /// One accent colour.
    Accent,
}

/// Streamlines, vertices end to end.
#[derive(Default)]
struct Lines {
    pts: Vec<V3>,
    /// Arc length from path start.
    arc: Vec<f32>,
    /// Colour position 0…1 per vertex.
    val: Vec<f32>,
    /// Vertex ranges, one per path.
    paths: Vec<(u32, u32)>,
}

impl Lines {
    fn store(&mut self, path: &[Bead], c: P3) {
        if path.len() < 2 {
            return;
        }
        let a = self.pts.len() as u32;
        let mut s = 0.0f32;
        for (i, (p, power)) in path.iter().enumerate() {
            if i > 0 {
                s += len(sub(*p, path[i - 1].0)) as f32;
            }
            let r2 = dot(sub(*p, c), sub(*p, c));
            self.pts.push(V3::from_f64(*p));
            self.arc.push(s);
            self.val.push((power * r2) as f32);
        }
        self.paths.push((a, self.pts.len() as u32));
    }

    /// |S|r² to dB colour positions.
    ///
    /// Reference: values where paths end.
    fn normalise(&mut self) {
        let mut v: Vec<f32> = self
            .paths
            .iter()
            .map(|&(_, b)| self.val[b as usize - 1])
            .filter(|x| *x > 0.0)
            .collect();
        if v.is_empty() {
            return;
        }
        let at = (0.95 * (v.len() - 1) as f32) as usize;
        let top = *v.select_nth_unstable_by(at, f32::total_cmp).1;
        for x in &mut self.val {
            let db = 10.0 * (x.max(1e-30) / top).log10();
            *x = (1.0 + db / SPAN_DB).clamp(0.0, 1.0);
        }
    }

    /// Length of a path, λ.
    #[inline]
    fn length(&self, path: usize) -> f32 {
        self.arc[self.paths[path].1 as usize - 1]
    }

    /// Point and colour at arc `s`.
    fn at(&self, path: usize, s: f32) -> (V3, f32) {
        let (a, b) = self.paths[path];
        let (a, b) = (a as usize, b as usize);
        let arc = &self.arc[a..b];
        let i = arc.partition_point(|x| *x <= s).clamp(1, arc.len() - 1);
        let (s0, s1) = (arc[i - 1], arc[i]);
        let f = if s1 > s0 { (s - s0) / (s1 - s0) } else { 0.0 };
        let f = f.clamp(0.0, 1.0);
        let p = self.pts[a + i - 1].lerp(self.pts[a + i], f);
        let v = self.val[a + i - 1] + (self.val[a + i] - self.val[a + i - 1]) * f;
        (p, v)
    }
}

/// Seeds not yet traced.
struct Job {
    seeds: Vec<P3>,
    done: usize,
    lines: Lines,
    at: Batch,
}

pub struct Flow {
    on: bool,
    /// Target packet count.
    pub count: usize,
    pub trails: bool,
    pub lines: bool,
    pub colouring: Colouring,
    // caches below
    lines_now: Lines,
    /// Finer set still being traced.
    next: Option<Job>,
    /// Rebuilt this frame: refine later.
    fresh: bool,
    /// Path index and arc offset.
    packets: Vec<(u32, f32)>,
    scalar_only: bool,
    r0: f64,
    /// Theme seen last frame.
    pal: Palette,
}

impl Default for Flow {
    fn default() -> Self {
        Self {
            on: false,
            count: 1500,
            trails: true,
            lines: false,
            colouring: Colouring::Power,
            lines_now: Lines::default(),
            next: None,
            fresh: false,
            packets: Vec::new(),
            scalar_only: false,
            r0: 0.5,
            pal: Palette::new(true),
        }
    }
}

impl Flow {
    fn streamlines(&self) -> usize {
        (self.count / 4).clamp(150, 420)
    }

    fn bounds(ctx: &LayerCtx) -> Bounds {
        Bounds {
            min: ctx.min,
            max: ctx.max,
            c: ctx.emitter,
        }
    }

    /// Trace `m` streamlines now.
    fn build(&mut self, ctx: &LayerCtx, m: usize, tries: usize, coarse: bool) {
        let (src, c) = (ctx.source, ctx.emitter);
        let b = Self::bounds(ctx);
        let (dirs, r0) = seeds(src, c, m, tries);
        self.r0 = r0;
        let mut lines = Lines::default();
        if self.scalar_only {
            for d in dirs {
                lines.store(&ray(src, d, b), c);
            }
        } else {
            let from: Vec<P3> = dirs.iter().map(|d| add(c, *d, r0)).collect();
            let mut at = Batch::default();
            for path in trace(src, &from, r0, b, coarse, &mut at) {
                lines.store(&path, c);
            }
            ctx.spend(3 * (at.count + tries) / 2);
        }
        self.show(lines);
    }

    /// Put finished streamlines on screen.
    fn show(&mut self, mut lines: Lines) {
        lines.normalise();
        self.lines_now = lines;
        self.place_packets();
    }

    /// Trace more of the finer set.
    fn refine(&mut self, ctx: &LayerCtx) {
        let Some(mut job) = self.next.take() else {
            return;
        };
        let room = (ctx.points_left() / PATH_COST).min(job.seeds.len() - job.done);
        if room > 0 {
            let before = job.at.count;
            let some = &job.seeds[job.done..job.done + room];
            let b = Self::bounds(ctx);
            for path in trace(ctx.source, some, self.r0, b, false, &mut job.at) {
                job.lines.store(&path, ctx.emitter);
            }
            job.done += room;
            ctx.spend(3 * (job.at.count - before) / 2);
        }
        if job.done == job.seeds.len() {
            self.show(job.lines);
        } else {
            self.next = Some(job);
        }
    }

    fn colour(&self, pal: &Palette, v: f32) -> Color32 {
        match self.colouring {
            Colouring::Power => pal.level(v),
            Colouring::Accent => pal.fwd,
        }
    }

    /// Packets ∝ path length: equal flux.
    fn place_packets(&mut self) {
        self.packets.clear();
        let lines = &self.lines_now;
        let total: f32 = (0..lines.paths.len()).map(|i| lines.length(i)).sum();
        if total <= 0.0 {
            return;
        }
        let step = total / self.count as f32;
        let mut rng = Rng(0xF10_u64);
        for i in 0..lines.paths.len() {
            let l = lines.length(i);
            let want = l / step + rng.next() as f32;
            for _ in 0..want as usize {
                self.packets.push((i as u32, rng.next() as f32 * l));
            }
        }
    }
}

impl Layer for Flow {
    fn name(&self) -> &'static str {
        "Power flow"
    }

    fn enabled(&self) -> bool {
        self.on
    }

    fn set_enabled(&mut self, on: bool) {
        self.on = on;
    }

    fn controls(&mut self, ui: &mut Ui, ctx: &LayerCtx) -> bool {
        let before = self.count;
        ui.label(
            RichText::new("Energy packets along time-average S; they move at c (1 λ per period).")
                .weak()
                .small(),
        );
        ui.horizontal(|ui| {
            ui.label("packets");
            for n in [600, 1500, 3000] {
                ui.selectable_value(&mut self.count, n, n.to_string());
            }
        });
        ui.horizontal(|ui| {
            ui.label("colour");
            ui.selectable_value(&mut self.colouring, Colouring::Power, "|S|·r²");
            ui.selectable_value(&mut self.colouring, Colouring::Accent, "plain");
        });
        ui.checkbox(&mut self.trails, "Trails");
        ui.checkbox(&mut self.lines, "Streamlines")
            .on_hover_text("Bent near the emitter, radial far away");
        if ctx.source.eh(ctx.emitter).is_none() {
            ui.label(
                RichText::new("Isotropic: no S; radial rays weighted by the scalar pattern.")
                    .weak()
                    .small(),
            );
        }
        self.count != before
    }

    fn rebuild(&mut self, ctx: &LayerCtx) {
        self.scalar_only = ctx
            .source
            .eh(add(ctx.emitter, [0.3, 0.2, 0.9], 1.0))
            .is_none();
        self.next = None;
        self.fresh = true;
        let m = self.streamlines();
        // a full set fits one frame
        let whole = CANDIDATES + m * PATH_COST <= ctx.points_per_frame();
        if whole || self.scalar_only {
            self.build(ctx, m, CANDIDATES, false);
            return;
        }
        // sketch now, full set over frames
        self.build(ctx, 100, FEW, true);
        self.next = Some(Job {
            seeds: Vec::new(),
            done: 0,
            lines: Lines::default(),
            at: Batch::default(),
        });
    }

    fn frame(&mut self, ui: &Ui, ctx: &LayerCtx, _t: f64) {
        self.pal = ctx.pal;
        // mid-drag every frame is fresh
        if std::mem::take(&mut self.fresh) || self.next.is_none() {
            if self.next.is_some() {
                ui.ctx().request_repaint();
            }
            return;
        }
        let m = self.streamlines();
        // others first: seeds need a fair share
        let share = CANDIDATES.min(ctx.points_per_frame());
        if ctx.points_left() < share / 2 {
            ui.ctx().request_repaint();
            return;
        }
        if let Some(job) = self.next.as_mut().filter(|j| j.seeds.is_empty()) {
            // first the seeds, a step alone
            let (dirs, r0) = seeds(ctx.source, ctx.emitter, m, CANDIDATES);
            job.seeds = dirs.iter().map(|d| add(ctx.emitter, *d, r0)).collect();
            ctx.spend(3 * CANDIDATES / 2);
            if job.seeds.is_empty() {
                self.next = None;
                return;
            }
        }
        self.refine(ctx);
        if self.next.is_some() {
            ui.ctx().request_repaint();
        }
    }

    fn draw(&self, scene: &mut Scene, ctx: &LayerCtx, t: f64) {
        let pal = &ctx.pal;
        let lines = &self.lines_now;
        if self.lines {
            let every = (lines.paths.len() / 160).max(1);
            let ink = Palette::fade(pal.weak, if pal.dark { 0.3 } else { 0.4 });
            for &(a, b) in lines.paths.iter().step_by(every) {
                scene.polyline(&lines.pts[a as usize..b as usize], 0.9, ink);
            }
        }
        // colours looked up, not mixed
        let ramp: [Color32; 65] = std::array::from_fn(|i| self.colour(pal, i as f32 / 64.0));
        // c = 1 λ per period
        let shift = t.rem_euclid(1.0e4) as f32;
        for &(path, off) in &self.packets {
            let path = path as usize;
            let l = lines.length(path);
            let s = (off + shift).rem_euclid(l);
            let fade = smooth(0.0, 0.35, s) * smooth(0.0, 0.6, l - s);
            if fade < 0.02 {
                continue;
            }
            let (p, v) = lines.at(path, s);
            let c = ramp[((v * 64.0) as usize).min(64)];
            if self.trails && s > 0.3 {
                let (q, _) = lines.at(path, s - 0.3);
                scene.line(q, p, 1.6, Palette::fade(c, 0.4 * fade));
            }
            let c = Palette::fade(c, fade);
            if pal.dark {
                scene.spark(p, 2.0, c);
            } else {
                scene.point(p, 2.0, c);
            }
        }
    }

    fn colour_bar(&self) -> Option<ColourBar> {
        if self.colouring != Colouring::Power || self.lines_now.paths.is_empty() {
            return None;
        }
        let pal = &self.pal;
        Some(ColourBar {
            title: if self.scalar_only {
                "packets |ψ|²·r²".into()
            } else {
                "packets |S|·r²".into()
            },
            lo: format!("−{SPAN_DB} dB"),
            hi: "max".into(),
            mid: None,
            stops: (0..9).map(|i| pal.level(i as f32 / 8.0)).collect(),
        })
    }

    fn readout(&self, _ctx: &LayerCtx) -> Vec<(String, String)> {
        let seeding = if self.scalar_only {
            "radial, ∝ |ψ|² far".to_owned()
        } else {
            format!("∝ outward S at r = {} λ", lab_ui::fmt::fixed(self.r0, 2))
        };
        vec![
            (
                "Power flow".into(),
                format!(
                    "{} packets, {} paths",
                    self.packets.len(),
                    self.lines_now.paths.len()
                ),
            ),
            ("Packet seeding".into(), seeding),
        ]
    }

    fn caption(&self) -> Option<String> {
        Some(if self.scalar_only {
            "radial packets at c (scalar model)".into()
        } else {
            "packets along time-avg S, at c".into()
        })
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

    fn ctx_for<'a>(src: &'a dyn FieldSource, cam: &'a Camera, half: f64) -> LayerCtx<'a> {
        LayerCtx {
            source: src,
            half,
            min: [-half; 3],
            max: [half; 3],
            wavelength_m: 1.0,
            pal: Palette::new(true),
            generation: 1,
            camera: cam,
            emitter: [0.0; 3],
            interacting: false,
            beam: None,
            budget: std::cell::Cell::new(LayerCtx::BUDGET),
        }
    }

    /// Unit direction where each path ends.
    fn ends(f: &Flow) -> Vec<P3> {
        let l = &f.lines_now;
        l.paths
            .iter()
            .map(|&(_, b)| unit(l.pts[b as usize - 1].to_f64()))
            .collect()
    }

    /// Rebuild and run every later frame.
    fn settle(f: &mut Flow, ctx: &LayerCtx) {
        f.rebuild(ctx);
        let egui = egui::Context::default();
        for _ in 0..200 {
            ctx.budget.set(LayerCtx::BUDGET);
            egui.run_ui(Default::default(), |ui| f.frame(ui, ctx, 0.0))
                .drop_without_applying_deltas();
            if f.next.is_none() {
                return;
            }
        }
        panic!("never finished");
    }

    #[test]
    fn seeding_follows_the_flux() {
        // Hertzian: S·r̂ ∝ sin²θ at any r
        let src = make_source(&Antenna::single(Element::Hertzian), &Pose::default());
        let (d, _) = seeds(src.as_ref(), [0.0; 3], 600, CANDIDATES);
        assert_eq!(d.len(), 600);
        let frac = d.iter().filter(|v| v[2].abs() < 0.5).count() as f64 / 600.0;
        // ∫(1−u²) over |u|<½ ÷ 4/3
        assert!((frac - 0.6875).abs() < 0.03, "{frac}");
        // no seeds near the axis nulls
        assert!(d.iter().all(|v| v[2].abs() < 0.995));
    }

    #[test]
    fn dipole_streamline_is_meridional_and_radial() {
        let src = make_source(
            &Antenna::single(Element::Dipole { len_wl: 0.5 }),
            &Pose::default(),
        );
        let b = Bounds {
            min: [-6.0; 3],
            max: [6.0; 3],
            c: [0.0; 3],
        };
        let phi = 0.7f64;
        let th = 1.0f64;
        let r0 = 0.55;
        let d = [th.sin() * phi.cos(), th.sin() * phi.sin(), th.cos()];
        let seed = [add([0.0; 3], d, r0)];
        let path = trace(src.as_ref(), &seed, r0, b, false, &mut Batch::default());
        let path: Vec<P3> = path[0].iter().map(|b| b.0).collect();
        assert!(path.len() > 10);
        for p in &path {
            let rho = p[0].hypot(p[1]);
            if rho > 1e-3 {
                let a = p[1].atan2(p[0]);
                assert!((a - phi).abs() < 1e-6, "left meridian: {a}");
            }
        }
        // last leg points away from the centre
        let n = path.len();
        let leg = unit(sub(path[n - 1], path[n - 3]));
        let r = unit(path[n - 1]);
        assert!(dot(leg, r) > 0.9995, "{}", dot(leg, r));
        assert!(len(path[n - 1]) > 5.9);
    }

    #[test]
    fn traced_paths_match_tiny_steps() {
        // plain RK4 at 0.01 λ as reference
        let src = make_source(&row(4, 0.5, -70.0), &Pose::default());
        let src = src.as_ref();
        let b = Bounds {
            min: [-5.0; 3],
            max: [5.0; 3],
            c: [0.0; 3],
        };
        let r0 = seed_radius(src, b.c);
        let (dirs, _) = seeds(src, b.c, 24, FEW);
        let from: Vec<P3> = dirs.iter().map(|d| add(b.c, *d, r0)).collect();
        let mut at = Batch::default();
        let paths = trace(src, &from, r0, b, false, &mut at);
        let dir = |p: P3| {
            let [e, h] = src.eh(p).unwrap();
            unit(mean_flow(&e, &h))
        };
        let mut worst = 0.0f64;
        for (seed, path) in from.iter().zip(&paths) {
            let h = 0.01;
            let mut p = *seed;
            while inside(p, b.min, b.max) {
                let k1 = dir(p);
                let k2 = dir(add(p, k1, 0.5 * h));
                let k3 = dir(add(p, k2, 0.5 * h));
                let k4 = dir(add(p, k3, h));
                p = [0, 1, 2].map(|i| p[i] + h / 6.0 * (k1[i] + 2.0 * (k2[i] + k3[i]) + k4[i]));
            }
            worst = worst.max(len(sub(p, path[path.len() - 1].0)));
        }
        let per_path = at.count / from.len();
        println!("worst end {worst:.3} λ, {per_path} points per path");
        assert!(worst < 0.05, "{worst}");
        assert!(per_path < 90, "{per_path}");
    }

    #[test]
    fn steered_beam_and_cardioid_null() {
        let cam = Camera::new(V3::ZERO, 0.0, 0.3, 10.0);
        // 8 dipoles: cone, cos γ = ½
        let src = make_source(&row(8, 0.5, -90.0), &Pose::default());
        let mut f = Flow::default();
        settle(&mut f, &ctx_for(src.as_ref(), &cam, 10.0));
        let e = ends(&f);
        let hit = e.iter().filter(|v| (v[0] - 0.5).abs() < 0.2).count();
        assert!(hit as f64 > 0.75 * e.len() as f64, "{hit}/{}", e.len());
        // cardioid: nothing toward −x
        let src = make_source(&row(2, 0.25, -90.0), &Pose::default());
        settle(&mut f, &ctx_for(src.as_ref(), &cam, 6.0));
        let e = ends(&f);
        let back = e.iter().filter(|v| v[0] < -0.87).count();
        assert!(back as f64 <= 0.01 * e.len() as f64, "{back}/{}", e.len());
        let fwd = e.iter().filter(|v| v[0] > 0.5).count();
        assert!(fwd > 4 * e.iter().filter(|v| v[0] < -0.5).count());
        assert!(f.packets.len() > 1000);
    }

    #[test]
    fn isotropic_gets_radial_rays() {
        let cam = Camera::new(V3::ZERO, 0.0, 0.3, 10.0);
        let src = make_source(&Antenna::single(Element::Isotropic), &Pose::default());
        let mut f = Flow::default();
        f.rebuild(&ctx_for(src.as_ref(), &cam, 3.0));
        assert!(f.scalar_only);
        assert!(!f.lines_now.paths.is_empty());
        assert!(f.lines_now.paths.iter().all(|&(a, b)| b - a == 2));
    }

    #[test]
    fn packets_move_at_c() {
        let mut f = Flow {
            lines_now: Lines {
                pts: vec![V3::ZERO, V3::X * 3.0],
                arc: vec![0.0, 3.0],
                val: vec![1.0, 1.0],
                paths: vec![(0, 2)],
            },
            ..Default::default()
        };
        f.packets = vec![(0, 0.5)];
        let (p, _) = f.lines_now.at(0, 0.5 + 1.25);
        assert!((p.x - 1.75).abs() < 1e-5);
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
    fn flow_rebuild_and_draw_time() {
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
        let ctx = LayerCtx {
            source: src.as_ref(),
            half: 5.0,
            min: [-5.0; 3],
            max: [5.0; 3],
            wavelength_m: 1.0,
            pal: Palette::new(true),
            generation: 1,
            camera: &cam,
            emitter: [0.0; 3],
            interacting: false,
            beam: None,
            budget: std::cell::Cell::new(LayerCtx::BUDGET),
        };
        let mut f = Flow::default();
        let t0 = std::time::Instant::now();
        f.rebuild(&ctx);
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        let mut scene = Scene::new(cam);
        let t1 = std::time::Instant::now();
        f.draw(&mut scene, &ctx, 0.3);
        let draw = t1.elapsed().as_secs_f64() * 1e3;
        println!(
            "flow rebuild {ms:.0} ms ({} paths, {} pts), draw {draw:.2} ms, {} items",
            f.lines_now.paths.len(),
            f.lines_now.pts.len(),
            scene.len()
        );
    }
}
