//! Steady pressure maps and beam cuts.
//!
//! Element-to-pixel transfers are cached.

use std::f64::consts::TAU;
use std::fmt::Write as _;

use egui::{
    pos2, vec2, Align2, Color32, ColorImage, CursorIcon, FontId, Mesh, Pos2, Rect, Response, Sense,
    Shape, Slider, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, UiBuilder,
};
use lab_ui::plot::tick_label;
use lab_ui::{fmt, Palette, Plot};
use sonic_core::{norm, piston, spl_db, Beam, Drive, Law, Layout, Medium, Scan, V3};

use super::{num, on, View, ViewCtx};
use crate::panels::{self, level_db, level_unit, mm};
use crate::setup::Config;

/// Element × cell products per map update.
const BUDGET: usize = 3_000_000;
/// Same, when transfers change every frame.
const BUDGET_DRAG: usize = 700_000;
/// IRPA 1984 public guideline, 25–100 kHz.
const PUBLIC_DB: f64 = 100.0;
/// Uniform row's first side lobe.
const ROW_LOBE_DB: f64 = -13.3;

// ---- fast element model ----

/// Table lookup with linear interpolation.
fn lerp(t: &[f32], x: f32) -> f32 {
    let i = (x as usize).min(t.len() - 2);
    let f = (x - i as f32).min(1.0);
    t[i] + f * (t[i + 1] - t[i])
}

/// `Beam::transfer` in f32 with tables.
struct Kernel {
    xy: Vec<[f32; 2]>,
    /// Waves per metre.
    waves: f32,
    /// Absorption, Np/m.
    alpha: f32,
    /// Piston directivity against sin²θ.
    shape: Vec<f32>,
    /// e^(−x), 64 steps per neper.
    fade: Vec<f32>,
    /// Cosine and sine over one turn.
    turn: Vec<[f32; 2]>,
}

impl Kernel {
    fn new(beam: &Beam) -> Self {
        let n = 1024 * (1 + (beam.ka / 8.0) as usize).min(16);
        Self {
            xy: beam
                .elements
                .iter()
                .map(|p| [p[0] as f32, p[1] as f32])
                .collect(),
            waves: (beam.k / TAU) as f32,
            alpha: beam.alpha as f32,
            shape: (0..=n)
                .map(|i| piston(beam.ka * (i as f64 / n as f64).sqrt()) as f32)
                .collect(),
            fade: (0..=1024).map(|i| (-i as f32 / 64.0).exp()).collect(),
            turn: (0..=1024)
                .map(|i| {
                    let a = i as f32 / 1024.0 * std::f32::consts::TAU;
                    [a.cos(), a.sin()]
                })
                .collect(),
        }
    }

    /// Unit phasor at `t` turns.
    #[inline]
    fn phasor(&self, t: f32) -> [f32; 2] {
        let f = t - (t as i32) as f32;
        let x = if f < 0.0 { f + 1.0 } else { f } * 1024.0;
        let i = (x as usize).min(1023);
        let f = x - i as f32;
        let (a, b) = (self.turn[i], self.turn[i + 1]);
        [a[0] + f * (b[0] - a[0]), a[1] + f * (b[1] - a[1])]
    }

    /// Transfer times e^(j2π·`turns`).
    #[inline]
    fn transfer(&self, n: usize, p: [f32; 3], turns: f32) -> [f32; 2] {
        let [x, y] = self.xy[n];
        let (dx, dy) = (p[0] - x, p[1] - y);
        let s2 = dx * dx + dy * dy;
        let r = (s2 + p[2] * p[2]).sqrt().max(1e-6);
        let inv = 1.0 / r;
        let last = (self.shape.len() - 1) as f32;
        let g = lerp(&self.shape, s2 * inv * inv * last)
            * lerp(&self.fade, self.alpha * r * 64.0)
            * inv;
        let [c, s] = self.phasor(turns - r * self.waves);
        [g * c, g * s]
    }

    /// Pressure amplitude under these weights.
    fn level(&self, w: &[[f32; 2]], p: V3) -> f64 {
        let p = p.map(|v| v as f32);
        let (mut re, mut im) = (0.0, 0.0);
        for (n, w) in w.iter().enumerate() {
            let t = self.transfer(n, p, 0.0);
            re += w[0] * t[0] - w[1] * t[1];
            im += w[0] * t[1] + w[1] * t[0];
        }
        re.hypot(im) as f64
    }

    /// Pressure if all arrived in phase.
    fn limit(&self, w: &[[f32; 2]], p: V3) -> f64 {
        let p = p.map(|v| v as f32);
        w.iter()
            .enumerate()
            .map(|(n, w)| {
                let t = self.transfer(n, p, 0.0);
                (w[0].hypot(w[1]) * t[0].hypot(t[1])) as f64
            })
            .sum()
    }
}

/// Cached transfers, four elements per entry.
#[derive(Default)]
struct Bank {
    cells: usize,
    /// re × 4 then im × 4.
    t: Vec<[f32; 8]>,
}

impl Bank {
    fn build(&mut self, elements: usize, cells: usize, f: impl Fn(usize, usize) -> [f32; 2]) {
        self.cells = cells;
        self.t.clear();
        self.t.reserve(elements.div_ceil(4) * cells);
        for g in 0..elements.div_ceil(4) {
            for c in 0..cells {
                let mut e = [0.0; 8];
                for k in 0..4 {
                    let n = 4 * g + k;
                    if n < elements {
                        let t = f(n, c);
                        e[k] = t[0];
                        e[k + 4] = t[1];
                    }
                }
                self.t.push(e);
            }
        }
    }

    /// Weighted sum over elements, every cell.
    fn sum(&self, w: &[[f32; 2]], re: &mut Vec<f32>, im: &mut Vec<f32>) {
        re.clear();
        im.clear();
        re.resize(self.cells, 0.0);
        im.resize(self.cells, 0.0);
        if self.cells == 0 {
            return;
        }
        for (w, t) in w.chunks(4).zip(self.t.chunks_exact(self.cells)) {
            let mut a = [0.0f32; 4];
            let mut b = [0.0f32; 4];
            for (k, w) in w.iter().enumerate() {
                (a[k], b[k]) = (w[0], w[1]);
            }
            if a == [0.0; 4] && b == [0.0; 4] {
                continue;
            }
            for ((re, im), t) in re.iter_mut().zip(im.iter_mut()).zip(t) {
                let [r0, r1, r2, r3, i0, i1, i2, i3] = *t;
                *re += (a[0] * r0 - b[0] * i0 + a[1] * r1 - b[1] * i1)
                    + (a[2] * r2 - b[2] * i2 + a[3] * r3 - b[3] * i3);
                *im += (a[0] * i0 + b[0] * r0 + a[1] * i1 + b[1] * r1)
                    + (a[2] * i2 + b[2] * r2 + a[3] * i3 + b[3] * r3);
            }
        }
    }

    /// Sum of magnitudes: all in phase.
    fn limit(&self, w: &[[f32; 2]]) -> Vec<f32> {
        let mut out = vec![0.0; self.cells];
        if self.cells == 0 {
            return out;
        }
        for (w, t) in w.chunks(4).zip(self.t.chunks_exact(self.cells)) {
            for (k, w) in w.iter().enumerate() {
                let a = w[0].hypot(w[1]);
                for (o, t) in out.iter_mut().zip(t) {
                    *o += a * (t[k] * t[k] + t[k + 4] * t[k + 4]).sqrt();
                }
            }
        }
        out
    }
}

// ---- smooth enlargement ----

/// Catmull–Rom weights, coarse to fine axis.
#[derive(Default)]
struct Spline {
    from: usize,
    /// First of four padded samples; weights.
    at: Vec<(usize, [f32; 4])>,
}

impl Spline {
    fn set(&mut self, from: usize, to: usize) {
        if self.from == from && self.at.len() == to {
            return;
        }
        self.from = from;
        self.at = (0..to)
            .map(|i| {
                let u = (i as f32 + 0.5) * from as f32 / to as f32 - 0.5;
                let b = u.floor().clamp(0.0, from as f32 - 2.0);
                let t = u - b;
                let (t2, t3) = (t * t, t * t * t);
                let w = [
                    0.5 * (-t + 2.0 * t2 - t3),
                    0.5 * (2.0 - 5.0 * t2 + 3.0 * t3),
                    0.5 * (t + 4.0 * t2 - 3.0 * t3),
                    0.5 * (t3 - t2),
                ];
                // padding shifts indices by one
                (b as usize, w)
            })
            .collect();
    }
}

/// Enlarge `src` (rows of `sx.from`).
fn enlarge(src: &[f32], sx: &Spline, sy: &Spline, tmp: &mut Vec<f32>, out: &mut Vec<f32>) {
    let (n, m, w) = (sx.from, sy.from, sx.at.len());
    tmp.clear();
    tmp.resize((m + 2) * w, 0.0);
    let mut pad = vec![0.0; n + 2];
    for (row, dst) in src.chunks_exact(n).zip(tmp[w..].chunks_exact_mut(w)) {
        pad[1..=n].copy_from_slice(row);
        // straight-line continuation at the edges
        pad[0] = 2.0 * row[0] - row[1];
        pad[n + 1] = 2.0 * row[n - 1] - row[n - 2];
        for (d, (b, k)) in dst.iter_mut().zip(&sx.at) {
            let p = &pad[*b..*b + 4];
            *d = p[0] * k[0] + p[1] * k[1] + p[2] * k[2] + p[3] * k[3];
        }
    }
    for i in 0..w {
        tmp[i] = 2.0 * tmp[w + i] - tmp[2 * w + i];
        tmp[(m + 1) * w + i] = 2.0 * tmp[m * w + i] - tmp[(m - 1) * w + i];
    }
    out.clear();
    out.reserve(w * sy.at.len());
    for (b, k) in &sy.at {
        let row = |i: usize| &tmp[(b + i) * w..(b + i + 1) * w];
        let (r0, r1, r2, r3) = (row(0), row(1), row(2), row(3));
        out.extend(
            r0.iter()
                .zip(r1)
                .zip(r2.iter().zip(r3))
                .map(|((a, b), (c, d))| a * k[0] + b * k[1] + c * k[2] + d * k[3]),
        );
    }
}

// ---- one map ----

/// Rectangle in x–z or x–y.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plane {
    /// True: x–z at this y.
    side: bool,
    /// The fixed coordinate.
    level: f64,
    a: (f64, f64),
    b: (f64, f64),
}

impl Plane {
    fn size(&self) -> [f64; 2] {
        [self.a.1 - self.a.0, self.b.1 - self.b.0]
    }
}

/// One picture alone in the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Solo {
    Map,
    Plane,
    Face,
    Pattern,
    Along,
}

impl Solo {
    const ALL: [(Solo, &'static str); 5] = [
        (Solo::Map, "map"),
        (Solo::Plane, "plane"),
        (Solo::Face, "array"),
        (Solo::Pattern, "pattern"),
        (Solo::Along, "along"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    /// Instantaneous pressure, animated.
    #[default]
    Wave,
    /// dB below the focus.
    Relative,
    /// Absolute dB.
    Absolute,
}

/// How values become colours.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Paint {
    /// Full colour at ±`top` pascal.
    Wave { top: f32, cycles: f64 },
    /// `top` at one end, `range` dB.
    Level { top: f32, range: f32 },
}

/// Pressure on a plane, with texture.
///
/// Side views cache p·e^(jkz): smooth, few cells.
/// Beam tilt comes off before enlarging.
#[derive(Default)]
struct Sheet {
    built: Option<(u64, Plane)>,
    /// Element × cell products allowed.
    budget: usize,
    /// Cells per wavelength, fewest axis.
    density: f64,
    bank: Bank,
    drawn_gen: Option<u64>,
    /// Removed before enlarging, cycles per metre.
    tilt: [f64; 2],
    sx: Spline,
    sy: Spline,
    re: Vec<f32>,
    im: Vec<f32>,
    tmp: Vec<f32>,
    fine_re: Vec<f32>,
    fine_im: Vec<f32>,
    /// |p|², fine grid.
    power: Vec<f32>,
    painted: Option<(Paint, u64, u64)>,
    texture: Option<TextureHandle>,
}

impl Sheet {
    /// Refresh whatever is out of date.
    fn update(
        &mut self,
        k: &Kernel,
        w: &[[f32; 2]],
        ctx: &ViewCtx,
        plane: Plane,
        texels: [usize; 2],
    ) {
        let key = (ctx.geometry_gen, plane);
        let detail = ctx.pal.look.detail.clamp(1.0, 2.0);
        let full = (BUDGET as f32 * detail * detail) as usize;
        let refine = self.budget != full && !ctx.interacting;
        if self.built != Some(key) || refine {
            self.budget = if ctx.interacting { BUDGET_DRAG } else { full };
            self.build(k, plane, detail as f64);
            self.built = Some(key);
            self.drawn_gen = None;
        }
        if self.sx.at.len() != texels[0] || self.sy.at.len() != texels[1] {
            self.sx.set(self.sx.from, texels[0]);
            self.sy.set(self.sy.from, texels[1]);
            self.drawn_gen = None;
        }
        if self.drawn_gen != Some(ctx.drive_gen) {
            self.bank.sum(w, &mut self.re, &mut self.im);
            self.level_out(&plane, &ctx.solved.law, k.waves as f64);
            enlarge(
                &self.re,
                &self.sx,
                &self.sy,
                &mut self.tmp,
                &mut self.fine_re,
            );
            enlarge(
                &self.im,
                &self.sx,
                &self.sy,
                &mut self.tmp,
                &mut self.fine_im,
            );
            self.power.clear();
            self.power.extend(
                self.fine_re
                    .iter()
                    .zip(&self.fine_im)
                    .map(|(a, b)| a * a + b * b),
            );
            self.drawn_gen = Some(ctx.drive_gen);
            self.painted = None;
        }
    }

    /// Take beam tilt out of the cells.
    fn level_out(&mut self, plane: &Plane, law: &Law, waves: f64) {
        let u = panels::heading(law);
        let up = (1.0 - u[0] * u[0] - u[1] * u[1]).max(0.0).sqrt();
        // side cells already lost e^(−jkz)
        self.tilt = if plane.side {
            [u[0] * waves, (up - 1.0) * waves]
        } else {
            [u[0] * waves, u[1] * waves]
        };
        if self.tilt == [0.0; 2] {
            return;
        }
        let (nx, ny) = (self.sx.from, self.sy.from);
        let turn = |n: usize, r: (f64, f64), rate: f64| -> Vec<[f32; 2]> {
            (0..n)
                .map(|i| {
                    let x = r.0 + (i as f64 + 0.5) / n as f64 * (r.1 - r.0);
                    let (s, c) = (TAU * rate * x).sin_cos();
                    [c as f32, s as f32]
                })
                .collect()
        };
        let col = turn(nx, plane.a, self.tilt[0]);
        let row = turn(ny, plane.b, self.tilt[1]);
        let rows = self
            .re
            .chunks_exact_mut(nx)
            .zip(self.im.chunks_exact_mut(nx));
        for ((re, im), b) in rows.zip(&row) {
            for ((re, im), a) in re.iter_mut().zip(im).zip(&col) {
                let c = a[0] * b[0] - a[1] * b[1];
                let s = a[0] * b[1] + a[1] * b[0];
                (*re, *im) = (*re * c - *im * s, *re * s + *im * c);
            }
        }
    }

    /// `detail`: cells per usual cell.
    fn build(&mut self, k: &Kernel, plane: Plane, detail: f64) {
        let n = k.xy.len();
        let [w, h] = plane.size();
        let waves = k.waves as f64;
        // cells per wavelength when affordable
        let want = if plane.side { [5.6, 4.2] } else { [3.8, 3.8] };
        let want = want.map(|x| x * detail);
        let mut nx = (want[0] * w * waves).max(72.0);
        let mut ny = (want[1] * h * waves).max(72.0);
        let share = if plane.side { 0.8 } else { 0.2 };
        let now = share * self.budget as f64 / n.max(1) as f64;
        let cut = (now / (nx * ny)).sqrt().min(1.0);
        nx = (nx * cut).max(8.0);
        ny = (ny * cut).max(8.0);
        self.density = (nx / (w * waves)).min(ny / (h * waves));
        let (nx, ny) = (nx as usize, ny as usize);
        let at = |i: usize, n: usize, r: (f64, f64)| {
            (r.0 + (i as f64 + 0.5) / n as f64 * (r.1 - r.0)) as f32
        };
        let xs: Vec<f32> = (0..nx).map(|i| at(i, nx, plane.a)).collect();
        let ys: Vec<f32> = (0..ny).map(|i| at(i, ny, plane.b)).collect();
        let level = plane.level as f32;
        self.bank.build(n, nx * ny, |e, c| {
            let (a, b) = (xs[c % nx], ys[c / nx]);
            if plane.side {
                k.transfer(e, [a, level, b], b * k.waves)
            } else {
                k.transfer(e, [a, b, level], 0.0)
            }
        });
        let (fx, fy) = (self.sx.at.len(), self.sy.at.len());
        self.sx.set(nx, fx);
        self.sy.set(ny, fy);
    }

    fn cell(&self, plane: &Plane, i: usize, j: usize) -> (f64, f64) {
        let f = |i: usize, n: usize, r: (f64, f64)| r.0 + (i as f64 + 0.5) / n as f64 * (r.1 - r.0);
        (
            f(i, self.sx.at.len(), plane.a),
            f(j, self.sy.at.len(), plane.b),
        )
    }

    fn paint(&mut self, ui: &Ui, name: &str, pal: &Palette, waves: f64, how: Paint) {
        let key = (how, pal.key(), self.drawn_gen.unwrap_or(0));
        if self.painted == Some(key) && self.texture.is_some() {
            return;
        }
        let Some((_, plane)) = self.built else {
            return;
        };
        let (nx, ny) = (self.sx.at.len(), self.sy.at.len());
        let mut px: Vec<Color32> = Vec::with_capacity(nx * ny);
        match how {
            Paint::Wave { top, cycles } => {
                let lut: Vec<Color32> = (0..256)
                    .map(|i| pal.diverging((i as f32 - 128.0) / 127.0))
                    .collect();
                let gain = 127.0 / top.max(1e-30);
                let rate = self.tilt[1] + if plane.side { waves } else { 0.0 };
                let col: Vec<[f32; 2]> = (0..nx)
                    .map(|i| {
                        let x = self.cell(&plane, i, 0).0;
                        let (s, c) = (-TAU * self.tilt[0] * x).sin_cos();
                        [c as f32, s as f32]
                    })
                    .collect();
                for (j, (re, im)) in self
                    .fine_re
                    .chunks_exact(nx)
                    .zip(self.fine_im.chunks_exact(nx))
                    .enumerate()
                {
                    // the carriers return here
                    let z = self.cell(&plane, 0, j).1;
                    let (s, c) = (TAU * (cycles - rate * z)).sin_cos();
                    let (s, c) = (s as f32 * gain, c as f32 * gain);
                    px.extend(re.iter().zip(im).zip(&col).map(|((re, im), a)| {
                        let v = re * (c * a[0] - s * a[1]) - im * (s * a[0] + c * a[1]);
                        lut[((v + 128.5) as i32).clamp(0, 255) as usize]
                    }));
                }
            }
            Paint::Level { top, range } => {
                // float bits index the logarithm
                let step = 1u32 << 17;
                let zero = 1.0f32.to_bits();
                let n = (range / 3.0103 * 64.0) as u32 + 64;
                let base = zero - n * step;
                let lut: Vec<Color32> = (0..=n)
                    .map(|i| {
                        let v = f32::from_bits(base + i * step + step / 2);
                        let db = 10.0 * v.log10();
                        if db < -range {
                            pal.bg
                        } else {
                            pal.level(1.0 + db / range)
                        }
                    })
                    .collect();
                let gain = 1.0 / (top * top).max(1e-30);
                px.extend(self.power.iter().map(|p| {
                    let bits = (p * gain).min(1.0).to_bits();
                    lut[(bits.saturating_sub(base) >> 17) as usize]
                }));
            }
        }
        if px.len() != nx * ny {
            return;
        }
        let img = ColorImage::new([nx, ny], px);
        match &mut self.texture {
            Some(t) => t.set(img, TextureOptions::LINEAR),
            None => {
                self.texture = Some(ui.ctx().load_texture(name, img, TextureOptions::LINEAR));
            }
        }
        self.painted = Some(key);
    }

    /// Texture onto the plot's data area.
    fn show(&self, plot: &Plot, scale: f64) {
        let (Some(t), Some((_, p))) = (&self.texture, self.built) else {
            return;
        };
        let rect = Rect::from_min_max(
            plot.pos(p.a.0 * scale, p.b.1 * scale),
            plot.pos(p.a.1 * scale, p.b.0 * scale),
        );
        // row 0 is the lowest
        let uv = Rect::from_min_max(pos2(0.0, 1.0), pos2(1.0, 0.0));
        plot.clipped().image(t.id(), rect, uv, Color32::WHITE);
    }

    /// Fine cells within `reach` of a point.
    fn window(&self, plane: &Plane, at: [f64; 2], reach: f64) -> Vec<(usize, usize)> {
        let (nx, ny) = (self.sx.at.len(), self.sy.at.len());
        let span = |n: usize, r: (f64, f64), c: f64| {
            let to = |v: f64| ((v - r.0) / (r.1 - r.0) * n as f64).clamp(0.0, n as f64) as usize;
            to(c - reach)..(to(c + reach) + 1).min(n)
        };
        let mut out = Vec::new();
        for j in span(ny, plane.b, at[1]) {
            for i in span(nx, plane.a, at[0]) {
                let (a, b) = self.cell(plane, i, j);
                if (a - at[0]).hypot(b - at[1]) <= reach {
                    out.push((j, i));
                }
            }
        }
        out
    }

    /// Outline of |p| > `level` around points.
    ///
    /// Only regions reached from the points.
    fn outline(&self, seeds: &[[f64; 2]], reach: f64, level: f64) -> Vec<[(f64, f64); 2]> {
        let Some((_, plane)) = self.built else {
            return Vec::new();
        };
        let (nx, ny) = (self.sx.at.len(), self.sy.at.len());
        let cut = (level * level) as f32;
        let mut seen = vec![false; nx * ny];
        let mut todo = Vec::new();
        for s in seeds {
            for (j, i) in self.window(&plane, *s, reach) {
                let c = j * nx + i;
                if self.power[c] > cut && !seen[c] {
                    seen[c] = true;
                    todo.push(c);
                }
            }
        }
        let mut inside = Vec::new();
        while let Some(c) = todo.pop() {
            inside.push(c);
            let (i, j) = (c % nx, c / nx);
            let mut visit = |c: usize| {
                if self.power[c] > cut && !seen[c] {
                    seen[c] = true;
                    todo.push(c);
                }
            };
            if i > 0 {
                visit(c - 1);
            }
            if i + 1 < nx {
                visit(c + 1);
            }
            if j > 0 {
                visit(c - nx);
            }
            if j + 1 < ny {
                visit(c + nx);
            }
        }
        // squares touching the region, each once
        let mut done = vec![false; nx * ny];
        let mut out = Vec::new();
        for c in inside {
            let (i, j) = (c % nx, c / nx);
            for (i, j) in [
                (i, j),
                (i.wrapping_sub(1), j),
                (i, j.wrapping_sub(1)),
                (i.wrapping_sub(1), j.wrapping_sub(1)),
            ] {
                if i >= nx - 1 || j >= ny - 1 || std::mem::replace(&mut done[j * nx + i], true) {
                    continue;
                }
                self.square(&plane, i, j, level, &mut out);
            }
        }
        out
    }

    /// Marching square between four cells.
    fn square(
        &self,
        plane: &Plane,
        i: usize,
        j: usize,
        level: f64,
        out: &mut Vec<[(f64, f64); 2]>,
    ) {
        let nx = self.sx.at.len();
        let at = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
        let v = at.map(|(i, j)| (self.power[j * nx + i] as f64).sqrt() - level);
        let p = at.map(|(i, j)| self.cell(plane, i, j));
        let mut hits = Vec::with_capacity(4);
        for e in 0..4 {
            let f = (e + 1) % 4;
            if (v[e] > 0.0) != (v[f] > 0.0) {
                let t = v[e] / (v[e] - v[f]);
                hits.push((
                    p[e].0 + t * (p[f].0 - p[e].0),
                    p[e].1 + t * (p[f].1 - p[e].1),
                ));
            }
        }
        for pair in hits.chunks_exact(2) {
            out.push([pair[0], pair[1]]);
        }
    }
}

// ---- level against angle ----

/// Where a cut is taken.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Aim {
    /// Radius of the arc in x–z.
    r: f64,
    /// Its fixed y.
    y: f64,
    /// Far away instead, at this y cosine.
    far: Option<f64>,
}

impl Aim {
    fn new(at: V3, far: bool) -> Self {
        Self {
            r: at[0].hypot(at[2]),
            y: at[1],
            far: far.then(|| at[1] / norm(at).max(1e-9)),
        }
    }
}

/// Cut through the beam in x–z.
#[derive(Default)]
struct Cut {
    key: Option<(u64, Aim)>,
    /// Radians from the array axis.
    angles: Vec<f64>,
    bank: Bank,
    summed: Option<u64>,
    /// Pressure relative to the wanted beam.
    db: Vec<f64>,
    /// All elements in phase, same scale.
    limit_db: Vec<f64>,
    peak: usize,
    beam: Option<f64>,
    /// Worst index outside the main lobe.
    worst: Option<usize>,
}

const CUT_POINTS: usize = 721;

impl Cut {
    /// `beam`: wanted angle; none: strongest.
    fn update(&mut self, k: &Kernel, w: &[[f32; 2]], ctx: &ViewCtx, aim: Aim, beam: Option<f64>) {
        let key = (ctx.geometry_gen, aim);
        if self.key != Some(key) {
            let half = std::f64::consts::FRAC_PI_2;
            self.angles = (0..CUT_POINTS)
                .map(|i| half * (2.0 * i as f64 / (CUT_POINTS - 1) as f64 - 1.0))
                .collect();
            let dir: Vec<[f32; 2]> = self
                .angles
                .iter()
                .map(|a| [a.sin() as f32, a.cos().max(0.0) as f32])
                .collect();
            let (r, y) = (aim.r as f32, aim.y as f32);
            let last = (k.shape.len() - 1) as f32;
            self.bank.build(k.xy.len(), CUT_POINTS, |e, c| {
                let [s, z] = dir[c];
                if let Some(v) = aim.far {
                    let (v, flat) = (v as f32, (1.0 - v * v).max(0.0).sqrt() as f32);
                    let u = flat * s;
                    let g = lerp(&k.shape, (u * u + v * v) * last);
                    let [x, y] = k.xy[e];
                    let [c, s] = k.phasor((x * u + y * v) * k.waves);
                    [g * c, g * s]
                } else {
                    k.transfer(e, [r * s, y, r * z], 0.0)
                }
            });
            self.key = Some(key);
            self.summed = None;
        }
        if self.summed != Some(ctx.drive_gen) {
            let (mut re, mut im) = (Vec::new(), Vec::new());
            self.bank.sum(w, &mut re, &mut im);
            let p: Vec<f64> = re
                .iter()
                .zip(&im)
                .map(|(a, b)| a.hypot(*b) as f64)
                .collect();
            self.beam = beam;
            (self.peak, self.worst) = main_and_side(&p, self.start());
            let top = p[self.peak].max(1e-30);
            let db = |v: f64| 20.0 * (v / top).max(1e-6).log10();
            self.db = p.iter().map(|v| db(*v)).collect();
            self.limit_db = self.bank.limit(w).iter().map(|v| db(*v as f64)).collect();
            self.summed = Some(ctx.drive_gen);
        }
    }

    /// Index of the wanted angle.
    fn start(&self) -> Option<usize> {
        let u = self.beam? / std::f64::consts::PI + 0.5;
        Some((u * (CUT_POINTS - 1) as f64).round().max(0.0) as usize)
    }

    /// Worst lobe under other weights, dB.
    fn worst_with(&self, w: &[[f32; 2]]) -> Option<f64> {
        let (mut re, mut im) = (Vec::new(), Vec::new());
        self.bank.sum(w, &mut re, &mut im);
        let p: Vec<f64> = re
            .iter()
            .zip(&im)
            .map(|(a, b)| a.hypot(*b) as f64)
            .collect();
        let (peak, side) = main_and_side(&p, self.start());
        side.map(|i| 20.0 * (p[i] / p[peak]).log10())
    }

    /// Degrees and level nearest to `deg`.
    fn at(&self, deg: f64) -> Option<(f64, f64)> {
        let u = (deg / 180.0 + 0.5) * (CUT_POINTS - 1) as f64;
        let i = (u.round().max(0.0) as usize).min(CUT_POINTS - 1);
        Some((self.angles.get(i)?.to_degrees(), *self.db.get(i)?))
    }

    /// Full width at half pressure, radians.
    fn width(&self) -> Option<f64> {
        let edge = |step: isize| -> Option<f64> {
            let mut i = self.peak as isize;
            loop {
                let j = i + step;
                let (a, b) = (
                    self.db.get(i as usize)?,
                    self.db.get(usize::try_from(j).ok()?)?,
                );
                if *b < -6.0206 {
                    let t = (a + 6.0206) / (a - b);
                    let x = self.angles[i as usize];
                    return Some(x + t * (self.angles[j as usize] - x));
                }
                i = j;
            }
        };
        Some(edge(1)? - edge(-1)?)
    }
}

/// Beam index and best one outside.
///
/// Climbs from `start`; without one: strongest.
fn main_and_side(v: &[f64], start: Option<usize>) -> (usize, Option<usize>) {
    let best = |r: std::ops::Range<usize>| r.max_by(|a, b| v[*a].total_cmp(&v[*b]));
    let Some(mut peak) = start.filter(|s| *s < v.len()).or_else(|| best(0..v.len())) else {
        return (0, None);
    };
    while peak + 1 < v.len() && v[peak + 1] > v[peak] {
        peak += 1;
    }
    while peak > 0 && v[peak - 1] > v[peak] {
        peak -= 1;
    }
    let (mut lo, mut hi) = (peak, peak);
    while lo > 0 && v[lo - 1] <= v[lo] {
        lo -= 1;
    }
    while hi + 1 < v.len() && v[hi + 1] <= v[hi] {
        hi += 1;
    }
    let side = match (best(0..lo), best(hi + 1..v.len())) {
        (Some(a), Some(b)) => Some(if v[a] > v[b] { a } else { b }),
        (a, b) => a.or(b),
    };
    (peak, side)
}

// ---- figures of merit ----

/// Distances where |p| halves, from 0.
struct Span {
    peak_at: f64,
    peak: f64,
    lo: Option<f64>,
    hi: Option<f64>,
}

/// Climb to the peak, then walk down.
fn half_span(f: impl Fn(f64) -> f64, step: f64, lo: f64, hi: f64) -> Span {
    let (mut s, mut v) = (0.0, f(0.0));
    for dir in [step, -step] {
        loop {
            let t = s + dir;
            let u = f(t);
            if t < lo || t > hi || u <= v {
                break;
            }
            (s, v) = (t, u);
        }
    }
    let side = |dir: f64| {
        let (mut a, mut va) = (s, v);
        loop {
            let b = a + dir;
            if b < lo || b > hi {
                return None;
            }
            let vb = f(b);
            if vb < 0.5 * v {
                return Some(a + dir * (va - 0.5 * v) / (va - vb));
            }
            (a, va) = (b, vb);
        }
    };
    Span {
        peak_at: s,
        peak: v,
        lo: side(-step),
        hi: side(step),
    }
}

/// Numbers for the readout.
#[derive(Clone, Debug)]
struct Facts {
    /// Where the beam is judged.
    at: V3,
    /// True if the law has a target.
    focal: bool,
    /// Law puts a null on target.
    dark: bool,
    pa: f64,
    /// Strongest level near the target.
    near_pa: f64,
    /// Where that is, x from the target.
    beside: f64,
    /// Against one element, same distance.
    gain: f64,
    width: [Option<f64>; 2],
    angular_width: Option<f64>,
    /// −6 dB limits along the beam.
    depth: [Option<f64>; 2],
    side: Option<(f64, f64, bool)>,
    steer_db: f64,
    tilt: f64,
    /// Level change, worst lobe without steps.
    steps: Option<(f64, Option<f64>)>,
    /// Air: 100 dB SPL reaches this far.
    loud_to: Option<f64>,
}

/// y of the side view.
///
/// Follows raster lines; else fixed, so cached.
fn side_y(ctx: &ViewCtx) -> f64 {
    let law = match ctx.cfg.scan {
        Scan::Raster { .. } => &ctx.solved.law,
        _ => &ctx.cfg.law,
    };
    law.target().map_or(0.0, |p| p[1])
}

/// Where the beam is judged.
///
/// Without target: near-field end, below 60 λ.
fn aim(cfg: &Config, law: &Law, lambda: f64) -> V3 {
    law.target().unwrap_or_else(|| {
        let r = panels::near_field(cfg)
            .max(0.8 * cfg.spec.aperture())
            .min(60.0 * lambda)
            .max(3.0 * lambda);
        let u = panels::heading(law);
        [
            u[0] * r,
            u[1] * r,
            r * (1.0 - u[0] * u[0] - u[1] * u[1]).max(0.0).sqrt(),
        ]
    })
}

fn f32_weights(beam: &Beam) -> Vec<[f32; 2]> {
    beam.weights
        .iter()
        .map(|w| [w.re as f32, w.im as f32])
        .collect()
}

/// Laws that put a null on target.
fn is_dark(law: &Law) -> bool {
    match *law {
        Law::Twin { .. } | Law::Bottle { .. } => true,
        Law::Vortex { charge, .. } => charge != 0,
        _ => false,
    }
}

/// Points the law serves.
fn foci(law: &Law) -> Vec<V3> {
    match *law {
        Law::TwoFoci { a, b } => vec![a, b],
        _ => law.target().into_iter().collect(),
    }
}

/// Expected −6 dB spot width.
fn spot(cfg: &Config, at: V3, lambda: f64) -> f64 {
    let [x, y] = panels::board(cfg);
    1.2 * lambda * (norm(at) / x.max(y)).max(0.4)
}

// ---- the view ----

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Pane {
    /// Target plane, or pattern.
    #[default]
    First,
    /// Array face, or along the beam.
    Second,
}

pub struct BeamView {
    /// Point the user aimed at.
    pub request: Option<V3>,
    /// Element the user clicked.
    pub toggle: Option<usize>,
    mode: Mode,
    range_db: f32,
    contrast: f32,
    /// Map only the neighbourhood of focus.
    close_up: bool,
    outline: bool,
    directions: bool,
    near_line: bool,
    far_cut: bool,
    /// Face seen from the wiring side.
    back: bool,
    side_pane: Pane,
    low_pane: Pane,
    /// One picture fills the view.
    solo: Option<Solo>,
    /// Map height, metres; none: automatic.
    reach: Option<f64>,
    /// Pascal at full colour; none: automatic.
    full: Option<f64>,
    /// Wave scale as ±1, not pascal.
    unitless: bool,
    kernel: Option<(u64, Kernel)>,
    weights: Vec<[f32; 2]>,
    main: Sheet,
    flat: Sheet,
    cut: Cut,
    /// Distance and pressure along the beam.
    profile: Vec<(f64, f64)>,
    contour: Vec<[(f64, f64); 2]>,
    spot_contour: Vec<[(f64, f64); 2]>,
    facts: Option<Facts>,
    solved: Option<(u64, Option<Plane>, bool)>,
    dragging: bool,
    /// Main frame aspect, height over width.
    aspect: f64,
}

impl Default for BeamView {
    fn default() -> Self {
        Self {
            request: None,
            toggle: None,
            mode: Mode::Wave,
            range_db: 40.0,
            contrast: 2.0,
            close_up: false,
            outline: true,
            directions: true,
            near_line: true,
            far_cut: false,
            back: false,
            side_pane: Pane::First,
            low_pane: Pane::First,
            solo: None,
            reach: None,
            full: None,
            unitless: false,
            kernel: None,
            weights: Vec::new(),
            main: Sheet::default(),
            flat: Sheet::default(),
            cut: Cut::default(),
            profile: Vec::new(),
            contour: Vec::new(),
            spot_contour: Vec::new(),
            facts: None,
            solved: None,
            dragging: false,
            aspect: 1.0,
        }
    }
}

impl BeamView {
    /// Carry out clicks made in the view.
    pub fn apply(&mut self, cfg: &mut Config) {
        if let Some(p) = self.request.take() {
            cfg.law = match cfg.law {
                // flat has no aim: start focusing
                Law::Flat => Law::Focus { at: p },
                law => law.aimed_at(p),
            };
        }
        if let Some(i) = self.toggle.take() {
            match cfg.dead.iter().position(|d| *d == i) {
                Some(k) => {
                    cfg.dead.swap_remove(k);
                }
                None => cfg.dead.push(i),
            }
            cfg.dead.sort_unstable();
        }
    }

    /// Planes for the two maps.
    fn planes(&self, ctx: &ViewCtx) -> (Plane, Plane) {
        let (cfg, lambda) = (ctx.cfg, ctx.solved.wavelength);
        let still = aim(cfg, &cfg.law, lambda);
        let y = side_y(ctx);
        let [bx, by] = panels::board(cfg);
        // farthest places the target visits
        let mut far = [0.5 * bx, 0.5 * by, still[2]];
        let mut points = foci(&cfg.law);
        points.push(still);
        if cfg.scan != Scan::Off {
            for i in 0..48 {
                let p = cfg.law.aimed_at(cfg.scan.at(still, i as f64 / 48.0));
                points.extend(foci(&p));
            }
        }
        for p in &points {
            far = [
                far[0].max(1.05 * p[0].abs()),
                far[1].max(1.05 * p[1].abs()),
                far[2].max(p[2]),
            ];
        }
        let main = if self.close_up && cfg.law.target().is_some() {
            let f = (still[2] / bx.max(by)).max(0.5);
            let half = nice_up((4.5 * lambda * f * f).max(2.0 * spot(cfg, still, lambda)));
            let wide = half / self.aspect;
            let low = (still[2] - half).max(0.0);
            Plane {
                side: true,
                level: y,
                a: (still[0] - wide, still[0] + wide),
                b: (low, low + 2.0 * half),
            }
        } else {
            let h = nice_up(
                (1.6 * far[2])
                    .max(2.25 * far[0] * self.aspect)
                    .max(4.0 * lambda),
            );
            let h = self.reach.unwrap_or(h);
            // strip below holds the elements
            let half = 0.5 * h * (1.0 + STRIP) / self.aspect;
            Plane {
                side: true,
                level: y,
                a: (-half, half),
                b: (0.0, h),
            }
        };
        let half = nice_up((1.12 * far[0].max(far[1])).max(1.5 * lambda));
        let flat = Plane {
            side: false,
            level: still[2].max(0.05 * lambda),
            a: (-half, half),
            b: (-half, half),
        };
        (main, flat)
    }

    /// Recompute what the drive change touched.
    fn solve(&mut self, ctx: &ViewCtx, texels: [[usize; 2]; 2]) {
        if self.kernel.as_ref().is_none_or(|k| k.0 != ctx.geometry_gen) {
            self.kernel = Some((ctx.geometry_gen, Kernel::new(&ctx.solved.beam)));
        }
        let (main, flat) = match (self.dragging, self.main.built, self.flat.built) {
            // a moving map would run away
            (true, Some((_, m)), Some((_, f))) => {
                let (n, g) = self.planes(ctx);
                (
                    Plane {
                        level: n.level,
                        ..m
                    },
                    Plane {
                        level: g.level,
                        ..f
                    },
                )
            }
            _ => self.planes(ctx),
        };
        let Some((_, k)) = &self.kernel else {
            return;
        };
        let sol = ctx.solved;
        self.weights = f32_weights(&sol.beam);
        let w = &self.weights;
        self.main.update(k, w, ctx, main, texels[0]);
        if texels[1][0] > 0 {
            self.flat.update(k, w, ctx, flat, texels[1]);
        }

        let lambda = sol.wavelength;
        let now = aim(ctx.cfg, &sol.law, lambda);
        let far = self.far_cut || ctx.cfg.law.target().is_none();
        let beam = (!is_dark(&sol.law)).then(|| now[0].atan2(now[2]));
        self.cut.update(k, w, ctx, Aim::new(now, far), beam);

        let key = (ctx.drive_gen, Some(main), far);
        if self.solved == Some(key) {
            return;
        }
        self.solved = Some(key);
        let facts = facts(k, w, &self.cut, ctx);

        // half the best level near the target
        let points = foci(&sol.law);
        let reach = 0.9 * spot(ctx.cfg, facts.at, lambda);
        self.contour.clear();
        self.spot_contour.clear();
        if !points.is_empty() {
            let on = |side: bool, level: f64| -> Vec<[f64; 2]> {
                points
                    .iter()
                    .filter(|p| {
                        let off = if side { p[1] } else { p[2] } - level;
                        off.abs() < reach
                    })
                    .map(|p| if side { [p[0], p[2]] } else { [p[0], p[1]] })
                    .collect()
            };
            let seeds = on(true, main.level);
            self.contour = self.main.outline(&seeds, reach, 0.5 * facts.near_pa);
            let seeds = on(false, flat.level);
            self.spot_contour = self.flat.outline(&seeds, reach, 0.5 * facts.near_pa);
        }

        // along the ray through the target
        let r = norm(facts.at).max(1e-6);
        let u = facts.at.map(|v| v / r);
        let end = 2.2 * r;
        let start = (0.5 * lambda).min(0.05 * r);
        let n = 240;
        self.profile = (0..=n)
            .map(|i| {
                let s = start + (end - start) * i as f64 / n as f64;
                let p = u.map(|v| v * s);
                (s, k.level(w, [p[0] + facts.beside, p[1], p[2]]))
            })
            .collect();
        self.facts = Some(facts);
    }
}

/// Element strip under the map, relative height.
const STRIP: f64 = 0.055;

fn facts(k: &Kernel, w: &[[f32; 2]], cut: &Cut, ctx: &ViewCtx) -> Facts {
    let (cfg, sol) = (ctx.cfg, ctx.solved);
    let lambda = sol.wavelength;
    let at = aim(cfg, &sol.law, lambda);
    let focal = sol.law.target().is_some();
    let dark = is_dark(&sol.law);
    let r = norm(at).max(1e-6);
    let u = at.map(|v| v / r);
    let pa = k.level(w, at);
    let size = spot(cfg, at, lambda);
    let reach = 40.0 * size;
    let step = size / 14.0;
    let along = |i: usize| {
        half_span(
            |s| {
                let mut p = at;
                p[i] += s;
                k.level(w, p)
            },
            step,
            -reach,
            reach,
        )
    };
    let (sx, sy) = (along(0), along(1));
    let slope = (r / cfg.spec.aperture()).max(0.4);
    let dz = (7.0 * lambda * slope * slope / 40.0).min(r / 30.0);
    let sz = half_span(
        |s| k.level(w, u.map(|v| v * (r + s))),
        dz,
        -r + 0.5 * lambda.min(r),
        6.0 * r,
    );
    let wide = |s: &Span| Some(s.hi? - s.lo?);
    let one = k.transfer(0, [k.xy[0][0], k.xy[0][1], r as f32], 0.0);
    let one = cfg.spec.source_pa_m * one[0].hypot(one[1]) as f64;

    // close focusing shifts grating lobes
    let blur = 0.07 + 0.15 * (cfg.spec.aperture() / r).min(1.0);
    // several wanted lobes: none is worst
    let single = !dark && foci(&sol.law).len() < 2;
    let side = cut.worst.filter(|_| single).map(|i| {
        let a = cut.angles[i];
        let near = grating(ctx).iter().any(|g| (g.1 - a).abs() < blur);
        (cut.db[i], a, near)
    });
    let steps = (cfg.phase_steps > 1).then(|| {
        let exact = sol.law.drive(&sol.beam.elements, sol.beam.k);
        let exact = Drive {
            amp: sol.drive.amp.clone(),
            ..exact
        };
        let e = f32_weights(&Beam::new(&cfg.spec, &cfg.medium, &exact));
        // null laws: compare at the bright side
        let place = if dark {
            let mut p = at;
            p[0] += sx.peak_at;
            p
        } else {
            at
        };
        let change = 20.0 * (k.level(w, place) / k.level(&e, place).max(1e-30)).log10();
        (change, cut.worst_with(&e).filter(|_| single))
    });
    Facts {
        at,
        focal,
        dark,
        pa,
        beside: if dark { sx.peak_at } else { 0.0 },
        near_pa: if dark { sx.peak.max(sy.peak) } else { pa },
        gain: pa / one.max(1e-30),
        width: if dark {
            [None; 2]
        } else {
            [wide(&sx), wide(&sy)]
        },
        angular_width: cut.width(),
        depth: [sz.lo.map(|s| s + r), sz.hi.map(|s| s + r)],
        side,
        steer_db: 20.0 * (k.limit(w, at) / k.limit(w, [0.0, 0.0, r]).max(1e-30)).log10(),
        tilt: at[0].hypot(at[1]).atan2(at[2]),
        steps,
        loud_to: matches!(cfg.medium, Medium::Air { .. })
            .then(|| {
                // inwards from 100 m
                (0..100)
                    .map(|i| 100.0 / 1.08f64.powi(i))
                    .find(|s| spl_db(k.level(w, u.map(|v| v * s))) > PUBLIC_DB)
            })
            .flatten(),
    }
}

/// Grating lobes in the x–z cut.
///
/// Number and angle; main beam is 0.
fn grating(ctx: &ViewCtx) -> Vec<(i32, f64)> {
    let s = &ctx.cfg.spec;
    let u0 = panels::heading(&ctx.solved.law);
    let pitch = live_pitch(ctx.cfg);
    let mut list: Vec<f64> = panels::lobes(&s.layout, pitch, ctx.solved.wavelength, u0)
        .iter()
        .filter(|l| (l.u[1] - u0[1]).abs() < 1e-9)
        .map(|l| l.u[0])
        .collect();
    list.sort_by(f64::total_cmp);
    let below = list.iter().filter(|u| **u < u0[0]).count() as i32;
    // tilt inside the plane y = const
    let flat = (1.0 - u0[1] * u0[1]).max(1e-9).sqrt();
    list.iter()
        .enumerate()
        .map(|(i, u)| {
            let i = i as i32;
            let order = if i < below { i - below } else { i - below + 1 };
            (order, (u / flat).clamp(-1.0, 1.0).asin())
        })
        .collect()
}

/// Pitch of a line's working elements.
///
/// Wider when silence is regular, e.g. every other.
fn live_pitch(cfg: &Config) -> f64 {
    let s = &cfg.spec;
    let Layout::Line { n } = s.layout else {
        return s.pitch;
    };
    let live: Vec<usize> = (0..n).filter(|i| !cfg.dead.contains(i)).collect();
    let gcd = |mut a: usize, mut b: usize| {
        while b > 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let gap = live.windows(2).fold(0, |g, w| gcd(g, w[1] - w[0]));
    s.pitch * gap.max(1) as f64
}

/// Next round number up.
fn nice_up(x: f64) -> f64 {
    let mag = 10f64.powf(x.max(1e-12).log10().floor());
    for m in [1.0, 1.2, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0] {
        if m * mag >= x * 0.999 {
            return m * mag;
        }
    }
    10.0 * mag
}

/// Axis factor and unit for a span.
fn unit(span: f64) -> (f64, &'static str) {
    if span < 0.6 {
        (1e3, "mm")
    } else if span < 5.0 {
        (1e2, "cm")
    } else {
        (1.0, "m")
    }
}

// ---- drawing ----

/// Where each picture goes.
struct Places {
    main: Rect,
    flat: Option<Rect>,
    face: Option<Rect>,
    cut: Option<Rect>,
    profile: Option<Rect>,
    /// Tab strips, small windows only.
    side_tabs: Option<Rect>,
    low_tabs: Option<Rect>,
}

const HEAD: f32 = 18.0;

impl Places {
    /// Only this picture; the map is always solved.
    fn alone(all: Rect, solo: Solo) -> Self {
        let one = |s: Solo| (s == solo).then_some(all);
        Self {
            main: all,
            flat: one(Solo::Plane),
            face: one(Solo::Face),
            cut: one(Solo::Pattern),
            profile: one(Solo::Along),
            side_tabs: None,
            low_tabs: None,
        }
    }

    fn new(all: Rect, side: Pane, low: Pane) -> Self {
        let gap = 6.0;
        let (w, h) = (all.width(), all.height());
        let right = (0.36 * w).clamp(170.0, 360.0);
        let bottom = (0.3 * h).clamp(140.0, 260.0);
        let x = all.right() - right;
        let y = all.bottom() - bottom;
        let main = Rect::from_min_max(all.min, pos2(x - gap, y - gap));
        let column = Rect::from_min_max(pos2(x, all.top()), pos2(all.right(), y - gap));
        let one = |on: bool, r: Rect| on.then_some(r);
        if w >= 690.0 && h >= 600.0 {
            let (a, b) = column.split_top_bottom_at_y(column.center().y);
            Self {
                main,
                flat: Some(a),
                face: Some(b),
                cut: Some(Rect::from_min_max(
                    pos2(all.left(), y),
                    pos2(x - gap, all.bottom()),
                )),
                profile: Some(Rect::from_min_max(pos2(x, y), all.max)),
                side_tabs: None,
                low_tabs: None,
            }
        } else {
            let mid = column.center().y;
            let stacked = column.height() >= 330.0;
            let (tabs, body) = column.split_top_bottom_at_y(column.top() + 20.0);
            let (above, below) = column.split_top_bottom_at_y(mid);
            let strip = Rect::from_min_max(pos2(all.left(), y), pos2(all.right(), y + 20.0));
            let wide = Rect::from_min_max(pos2(all.left(), y + 20.0), all.max);
            Self {
                main,
                flat: if stacked {
                    Some(above)
                } else {
                    one(side == Pane::First, body)
                },
                face: if stacked {
                    Some(below)
                } else {
                    one(side == Pane::Second, body)
                },
                cut: one(low == Pane::First, wide),
                profile: one(low == Pane::Second, wide),
                side_tabs: (!stacked).then_some(tabs),
                low_tabs: Some(strip),
            }
        }
    }
}

/// Data area below a heading line.
fn frame_in(pane: Rect, left: f32, right: f32) -> Rect {
    Rect::from_min_max(
        pos2(pane.left() + left, pane.top() + HEAD),
        pos2(pane.right() - right, pane.bottom() - 34.0),
    )
}

/// Largest square, top centre.
fn square_in(r: Rect) -> Rect {
    let s = r.width().min(r.height()).max(10.0);
    Rect::from_min_size(pos2(r.center().x - 0.5 * s, r.top()), vec2(s, s))
}

///
/// Quiet pictures name only the vertical axis.
fn head(plot: &Plot, text: &str, axis: &str) {
    if plot.pal.look.quiet {
        plot.painter().text(
            plot.frame.left_top() + vec2(-30.0, -5.0),
            Align2::LEFT_BOTTOM,
            axis,
            FontId::proportional(11.0),
            plot.pal.ink,
        );
        return;
    }
    plot.painter().text(
        plot.frame.left_top() + vec2(0.0, -4.0),
        Align2::LEFT_BOTTOM,
        text,
        FontId::proportional(12.0),
        plot.pal.ink,
    );
}

fn tabs(ui: &mut Ui, rect: Rect, id: &str, now: &mut Pane, names: [&str; 2]) {
    let mut ui = ui.new_child(UiBuilder::new().id_salt(id).max_rect(rect));
    ui.horizontal(|ui| {
        ui.selectable_value(now, Pane::First, names[0]);
        ui.selectable_value(now, Pane::Second, names[1]);
    });
}

/// Colours along a rectangle, as mesh.
fn gradient(r: Rect, upright: bool, color: impl Fn(f32) -> Color32) -> Shape {
    let n = 48u32;
    let mut mesh = Mesh::default();
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let c = color(t);
        let (a, b) = if upright {
            let y = r.bottom() - t * r.height();
            (pos2(r.left(), y), pos2(r.right(), y))
        } else {
            let x = r.left() + t * r.width();
            (pos2(x, r.top()), pos2(x, r.bottom()))
        };
        mesh.colored_vertex(a, c);
        mesh.colored_vertex(b, c);
        if i < n {
            let a = 2 * i;
            mesh.add_triangle(a, a + 1, a + 2);
            mesh.add_triangle(a + 1, a + 3, a + 2);
        }
    }
    Shape::mesh(mesh)
}

/// Vertical colour scale beside a plot.
fn scale_bar(plot: &Plot, color: impl Fn(f32) -> Color32, ticks: &[(f32, String)]) {
    let r = Rect::from_min_size(
        plot.frame.right_top() + vec2(6.0, 0.0),
        vec2(8.0, plot.frame.height()),
    );
    let p = plot.painter();
    p.add(gradient(r, true, color));
    p.rect_stroke(
        r,
        0.0,
        Stroke::new(1.0, plot.pal.frame),
        StrokeKind::Outside,
    );
    for (t, text) in ticks {
        // end labels stay inside
        let y = (r.bottom() - t * r.height()).clamp(r.top() + 6.0, r.bottom() - 6.0);
        p.text(
            pos2(r.right() + 4.0, y),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(10.5),
            plot.pal.weak,
        );
    }
}

/// Ticks of a dB scale.
fn db_ticks(top: f64, range: f64) -> Vec<(f32, String)> {
    let step = if range > 45.0 { 20.0 } else { 10.0 };
    (0..)
        .map(|i| i as f64 * step)
        .take_while(|d| *d <= range + 0.1)
        .map(|d| (1.0 - (d / range) as f32, fmt::fixed(top - d, 0)))
        .collect()
}

/// Colour of a phase, full turn 0…1.
///
/// Constant lightness: no phase looks stronger.
fn cyclic(t: f64, pal: &Palette) -> Color32 {
    let (l, c) = if pal.dark {
        (0.75, 0.125)
    } else {
        (0.68, 0.14)
    };
    let h = TAU * (t + 0.08);
    let (a, b) = (c * h.cos(), c * h.sin());
    // OKLab to linear sRGB
    let lp = (l + 0.396_337_8 * a + 0.215_803_8 * b).powi(3);
    let mp = (l - 0.105_561_3 * a - 0.063_854_2 * b).powi(3);
    let sp = (l - 0.089_484_2 * a - 1.291_485_5 * b).powi(3);
    let rgb = [
        4.076_741_7 * lp - 3.307_711_6 * mp + 0.230_969_9 * sp,
        -1.268_438 * lp + 2.609_757_4 * mp - 0.341_319_4 * sp,
        -0.004_196 * lp - 0.703_418_6 * mp + 1.707_614_7 * sp,
    ];
    let g = rgb.map(|v: f64| {
        let v = v.clamp(0.0, 1.0);
        let v = if v <= 0.003_130_8 {
            12.92 * v
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        };
        (255.0 * v).round() as u8
    });
    Color32::from_rgb(g[0], g[1], g[2])
}

/// Cross with a halo.
fn cross(p: &egui::Painter, at: Pos2, r: f32, pal: &Palette) {
    for s in [
        Stroke::new(4.0, Palette::fade(pal.bg, 0.8)),
        Stroke::new(1.8, pal.mark),
    ] {
        p.line_segment([at - vec2(r, 0.0), at + vec2(r, 0.0)], s);
        p.line_segment([at - vec2(0.0, r), at + vec2(0.0, r)], s);
    }
}

fn contour_lines(plot: &Plot, f: f64, lines: &[[(f64, f64); 2]]) {
    let p = plot.clipped();
    for s in [
        Stroke::new(3.2, Palette::fade(plot.pal.bg, 0.55)),
        Stroke::new(1.4, plot.pal.ink),
    ] {
        for [a, b] in lines {
            p.line_segment([plot.pos(a.0 * f, a.1 * f), plot.pos(b.0 * f, b.1 * f)], s);
        }
    }
}

/// Texels for a picture of this size.
///
/// `detail`: pixels per usual pixel.
fn texels(size: egui::Vec2, waves_high: f64, detail: f32) -> [usize; 2] {
    let size = size * detail;
    let w = (size.x / 1.6).clamp(16.0, 640.0 * detail);
    let least = (size.y / 1.6).max(16.0);
    // fine waves need rows
    let h = (4.5 * waves_high as f32).clamp(least, size.y.max(least));
    [w as usize, h.min(900.0 * detail) as usize]
}

/// Delay equal to a phase lead.
///
/// Always within one period.
fn delay_s(phase: f64, freq_hz: f64) -> f64 {
    (-phase).rem_euclid(TAU) / (TAU * freq_hz)
}

/// Phase as a whole number of steps.
fn step_of(phase: f64, steps: usize) -> usize {
    (phase / TAU * steps as f64).round() as usize % steps
}

/// Drive per element, comma separated.
pub fn drive_table(cfg: &Config, drive: &Drive) -> String {
    let steps = cfg.phase_steps;
    let mut out = String::from("index,x_mm,y_mm,amplitude,phase_lead_deg,delay_us");
    if steps > 1 {
        let _ = write!(out, ",phase_step_of_{steps}");
    }
    out.push('\n');
    for (i, p) in cfg.spec.positions().iter().enumerate() {
        let ph = drive.phase[i];
        let _ = write!(
            out,
            "{i},{:.4},{:.4},{:.3},{:.2},{:.4}",
            // adding 0.0 drops a minus zero
            p[0] * 1e3 + 0.0,
            p[1] * 1e3 + 0.0,
            drive.amp[i],
            ph.to_degrees(),
            delay_s(ph, cfg.spec.freq_hz) * 1e6,
        );
        if steps > 1 {
            let _ = write!(out, ",{}", step_of(ph, steps));
        }
        out.push('\n');
    }
    out
}

impl BeamView {
    /// Full-colour pressure of the maps.
    fn top(&self, ctx: &ViewCtx) -> f64 {
        if let Some(p) = self.full {
            return p;
        }
        let f = self.facts.as_ref();
        let p = f.map_or(1.0, |f| if f.focal { f.near_pa } else { 1.2 * f.pa });
        let p = p.max(1e-12);
        if self.mode == Mode::Absolute {
            // whole 5 dB: steady during scans
            let db = level_db(&ctx.cfg.medium, p);
            p * 10f64.powf(((db / 5.0).ceil() * 5.0 - db) / 20.0)
        } else {
            p
        }
    }

    fn level_paint(&self, ctx: &ViewCtx) -> Paint {
        Paint::Level {
            top: self.top(ctx) as f32,
            range: self.range_db,
        }
    }

    fn level_bar(&self, plot: &Plot, ctx: &ViewCtx) {
        let top = match self.mode {
            Mode::Absolute => level_db(&ctx.cfg.medium, self.top(ctx)),
            _ => 0.0,
        };
        let pal = plot.pal;
        scale_bar(plot, |t| pal.level(t), &db_ticks(top, self.range_db as f64));
    }

    /// Side view: the main picture.
    fn draw_main(&mut self, ui: &Ui, ctx: &ViewCtx, frame: Rect) -> Response {
        let id = ui.scope_id().with("beam_main");
        let Some((_, plane)) = self.main.built else {
            return ui.interact(frame, id, Sense::hover());
        };
        let pal = ctx.pal;
        let [w, h] = plane.size();
        let (f, name) = unit(w.max(h));
        let strip = if self.close_up { 0.0 } else { STRIP * h };
        let low = plane.b.0 - strip;
        let plot = Plot::new(
            ui,
            frame,
            (plane.a.0 * f, plane.a.1 * f),
            (low * f, plane.b.1 * f),
        );
        plot.background();
        plot.x_axis(&format!("x, {name}"), tick_label);
        plot.y_axis("");
        let how = match self.mode {
            Mode::Wave => Paint::Wave {
                top: self.top(ctx) as f32 / self.contrast,
                cycles: ctx.t.rem_euclid(1.0),
            },
            _ => self.level_paint(ctx),
        };
        let waves = 1.0 / ctx.solved.wavelength;
        self.main.paint(ui, "ultrasound_side", &pal, waves, how);
        self.main.show(&plot, f);

        let y = fmt::place(plane.level * f, 3);
        let what = match self.mode {
            Mode::Wave => "Pressure now".to_owned(),
            Mode::Relative => "Level below the focus, dB".to_owned(),
            Mode::Absolute => format!("Level, {}", level_unit(&ctx.cfg.medium)),
        };
        head(
            &plot,
            &format!("{what}; side view z against x, y = {y} {name}"),
            &format!("z, {name}"),
        );
        if self.mode == Mode::Wave {
            let top = self.top(ctx) / self.contrast as f64;
            let (k, prefix) = fmt::si_scale(top);
            let text = fmt::automatic(|| fmt::sig(top / k, 2));
            let (high, text) = if self.unitless {
                ("+1".to_owned(), "1".to_owned())
            } else {
                (format!("{text} {prefix}Pa"), text)
            };
            scale_bar(
                &plot,
                |t| pal.diverging(2.0 * t - 1.0),
                &[(1.0, high), (0.5, "0".into()), (0.0, format!("−{text}"))],
            );
        } else {
            self.level_bar(&plot, ctx);
        }

        // elements sit below z = 0
        if strip > 0.0 {
            draw_row(&plot, ctx, plane.level, f, strip);
        }
        if self.directions {
            draw_directions(&plot, ctx, &plane, f);
        }
        if self.near_line {
            let n = panels::near_field(ctx.cfg);
            if n > plane.b.0 && n < plane.b.1 {
                plot.hline_dashed(n * f, Stroke::new(1.0, pal.weak));
                plot.boxed_text(
                    plot.pos(plane.a.0 * f, n * f) + vec2(6.0, -3.0),
                    Align2::LEFT_BOTTOM,
                    "near field ends",
                    pal.weak,
                );
            }
        }
        if self.outline {
            contour_lines(&plot, f, &self.contour);
        }
        draw_path(&plot, ctx, f, true);
        for a in foci(&ctx.solved.law) {
            let at = plot.pos(a[0] * f, a[2] * f);
            cross(plot.clipped(), at, 7.0, &pal);
        }
        if self.main.density < 1.6 {
            plot.boxed_text(
                frame.right_top() + vec2(-6.0, 5.0),
                Align2::RIGHT_TOP,
                "Too many waves to resolve: use close-up",
                pal.mark,
            );
        }
        plot.border();

        let r = ui
            .interact(frame, id, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Crosshair);
        // a raster's centre stays in its y
        let y = ctx.cfg.law.target().map_or(0.0, |p| p[1]);
        self.aim_with(ui, ctx, &plot, &r, y - plane.level, |q| {
            [
                (plot.x_at(q.x) / f).clamp(plane.a.0, plane.a.1),
                plane.level,
                (plot.y_at(q.y) / f).clamp(0.01 * h, plane.b.1),
            ]
        });
        r
    }

    /// Hover reading; press or drag aims.
    fn aim_with(
        &mut self,
        ui: &Ui,
        ctx: &ViewCtx,
        plot: &Plot,
        r: &Response,
        shift_y: f64,
        at: impl Fn(Pos2) -> V3,
    ) {
        if r.is_pointer_button_down_on() || r.clicked() {
            if let Some(q) = r.interact_pointer_pos() {
                let [x, y, z] = at(q);
                self.request = Some([x, y + shift_y, z]);
                ui.ctx().request_repaint();
            }
        }
        if let (Some(q), Some((_, k))) = (r.hover_pos(), &self.kernel) {
            let p = at(q);
            let pa = k.level(&self.weights, p);
            let m = &ctx.cfg.medium;
            let db = fmt::fixed(level_db(m, pa), 1);
            let text = if plot.frame.width() > 300.0 {
                format!(
                    "x {}, y {}, z {}: {db} {}, {}",
                    mm(p[0]),
                    mm(p[1]),
                    mm(p[2]),
                    level_unit(m),
                    fmt::si(pa, "Pa"),
                )
            } else {
                format!("{db} dB, {}", fmt::si(pa, "Pa"))
            };
            plot.boxed_text(
                plot.frame.left_top() + vec2(6.0, 5.0),
                Align2::LEFT_TOP,
                &text,
                plot.pal.ink,
            );
        }
    }

    /// What lands on the target plane.
    fn draw_flat(&mut self, ui: &Ui, ctx: &ViewCtx, frame: Rect) -> Response {
        let id = ui.scope_id().with("beam_flat");
        let Some((_, plane)) = self.flat.built else {
            return ui.interact(frame, id, Sense::hover());
        };
        let pal = ctx.pal;
        let (f, name) = unit(plane.size()[0]);
        let r = (plane.a.0 * f, plane.a.1 * f);
        let plot = Plot::new(ui, frame, r, r);
        plot.background();
        plot.x_axis(&format!("x, {name}"), tick_label);
        plot.y_axis("");
        let how = self.level_paint(ctx);
        self.flat.paint(ui, "ultrasound_plane", &pal, 0.0, how);
        self.flat.show(&plot, f);
        head(
            &plot,
            &format!("Plane z = {} {name}, dB", fmt::place(plane.level * f, 3)),
            &format!("y, {name}"),
        );
        self.level_bar(&plot, ctx);
        if self.directions {
            let s = &ctx.cfg.spec;
            let u0 = panels::heading(&ctx.solved.law);
            for l in panels::lobes(&s.layout, s.pitch, ctx.solved.wavelength, u0) {
                let c = (1.0 - l.u[0] * l.u[0] - l.u[1] * l.u[1]).max(1e-9).sqrt();
                let to = |u: f64| plane.level * u / c * f;
                let at = plot.pos(to(l.u[0]), to(l.u[1]));
                if frame.contains(at) {
                    plot.clipped()
                        .circle_stroke(at, 9.0, Stroke::new(1.3, pal.bwd));
                }
            }
        }
        if self.outline {
            contour_lines(&plot, f, &self.spot_contour);
        }
        draw_path(&plot, ctx, f, false);
        for a in foci(&ctx.solved.law) {
            cross(plot.clipped(), plot.pos(a[0] * f, a[1] * f), 5.0, &pal);
        }
        plot.border();
        let r = ui
            .interact(frame, id, Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Crosshair);
        self.aim_with(ui, ctx, &plot, &r, 0.0, |q| {
            [
                (plot.x_at(q.x) / f).clamp(plane.a.0, plane.a.1),
                (plot.y_at(q.y) / f).clamp(plane.b.0, plane.b.1),
                plane.level,
            ]
        });
        r
    }

    /// The board, element by element.
    fn draw_face(&mut self, ui: &mut Ui, ctx: &ViewCtx, pane: Rect) {
        let pal = ctx.pal;
        let s = &ctx.cfg.spec;
        let e = &ctx.solved.beam.elements;
        let d = &ctx.solved.drive;
        let painter = ui.painter_at(pane);
        painter.text(
            pane.left_top() + vec2(2.0, HEAD - 4.0),
            Align2::LEFT_BOTTOM,
            if self.back {
                "Array from behind (wiring side)"
            } else {
                "Array from the front"
            },
            FontId::proportional(12.0),
            pal.ink,
        );
        let body = Rect::from_min_max(pane.min + vec2(2.0, HEAD), pane.max - vec2(2.0, 28.0));
        let mut half = [s.radius; 2];
        for p in e {
            half = [
                half[0].max(p[0].abs() + s.radius),
                half[1].max(p[1].abs() + s.radius),
            ];
        }
        let k = ((body.width() as f64 - 8.0) / (2.0 * half[0]))
            .min((body.height() as f64 - 8.0) / (2.0 * half[1]))
            .max(1e-9);
        let mirror = if self.back { -1.0 } else { 1.0 };
        let c = body.center();
        let at = |p: &V3| pos2(c.x + (mirror * p[0] * k) as f32, c.y - (p[1] * k) as f32);
        let board = Rect::from_center_size(
            c,
            vec2(
                (2.0 * half[0] * k) as f32 + 8.0,
                (2.0 * half[1] * k) as f32 + 8.0,
            ),
        );
        painter.rect(
            board,
            4.0,
            pal.bg,
            Stroke::new(1.0, pal.frame),
            StrokeKind::Inside,
        );

        let resp = ui.interact(pane, ui.scope_id().with("beam_face"), Sense::click());
        let radius = (s.radius * k) as f32;
        let hover = resp.hover_pos().and_then(|q| {
            (0..e.len())
                .map(|i| (i, at(&e[i]).distance(q)))
                .filter(|(_, d)| *d <= radius.max(5.0))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        });
        let ink = Color32::from_gray(18);
        for (i, p) in e.iter().enumerate() {
            let q = at(p);
            let r = radius.max(1.2);
            let amp = d.amp[i].clamp(0.0, 1.0) as f32;
            if amp <= 0.0 {
                let st = Stroke::new(1.2, pal.weak);
                painter.circle_stroke(q, r - 0.5, st);
                if r > 3.0 {
                    let v = 0.55 * r;
                    painter.line_segment([q - vec2(v, v), q + vec2(v, v)], st);
                    painter.line_segment([q - vec2(v, -v), q + vec2(v, -v)], st);
                }
                continue;
            }
            let color = cyclic(d.phase[i] / TAU, &pal);
            let color = lab_ui::theme::mix(pal.bg, color, 0.25 + 0.75 * amp);
            painter.circle_filled(q, r, color);
            if r >= 5.0 {
                // dial hand: phase lead, counter-clockwise
                let a = d.phase[i] as f32;
                let u = vec2(a.cos(), -a.sin());
                painter.line_segment(
                    [q + u * (0.6 * r), q + u * (0.95 * r)],
                    Stroke::new(1.6, ink),
                );
            }
            if r >= 9.0 {
                painter.text(
                    q,
                    Align2::CENTER_CENTER,
                    i.to_string(),
                    FontId::proportional((0.7 * r).clamp(8.0, 12.0)),
                    ink,
                );
            }
        }
        if let Some(i) = hover {
            let ring = Stroke::new(2.0, pal.mark);
            painter.circle_stroke(at(&e[i]), radius.max(4.0) + 1.5, ring);
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            if resp.clicked() {
                self.toggle = Some(i);
                ui.ctx().request_repaint();
            }
            let steps = ctx.cfg.phase_steps;
            resp.on_hover_ui_at_pointer(|ui| {
                ui.strong(format!("Element {i}"));
                ui.label(format!("x {}, y {}", mm(e[i][0]), mm(e[i][1])));
                if d.amp[i] <= 0.0 {
                    ui.weak("Off. Click: switch on");
                    return;
                }
                let lead = fmt::fixed(d.phase[i].to_degrees(), 1);
                ui.label(format!("Phase lead {lead}°"));
                let late = fmt::si(delay_s(d.phase[i], s.freq_hz), "s");
                ui.label(format!("Delay {late}"));
                if steps > 1 {
                    ui.label(format!("Step {} of {steps}", step_of(d.phase[i], steps)));
                }
                ui.weak("Click: switch off");
            });
        }

        // phase colour key
        let key = Rect::from_center_size(
            pos2(pane.center().x, pane.bottom() - 18.0),
            vec2(board.width().clamp(110.0, pane.width() - 4.0), 7.0),
        );
        painter.add(gradient(key, false, |t| cyclic(t as f64, &pal)));
        for (t, text, anchor) in [
            (0.0, "0°", Align2::LEFT_TOP),
            (0.5, "phase lead", Align2::CENTER_TOP),
            (1.0, "360°", Align2::RIGHT_TOP),
        ] {
            painter.text(
                pos2(key.left() + t * key.width(), key.bottom() + 1.0),
                anchor,
                text,
                FontId::proportional(10.5),
                pal.weak,
            );
        }
    }

    /// Level against angle.
    fn draw_cut(&self, ui: &Ui, ctx: &ViewCtx, frame: Rect) {
        let pal = ctx.pal;
        let c = &self.cut;
        // grating lobes can beat the beam
        let top = c.db.iter().copied().fold(0.0, f64::max) + 3.0;
        let plot = Plot::new(ui, frame, (-90.0, 90.0), (-40.0, top));
        let deg = |a: f64| a.to_degrees();
        plot.background();
        plot.x_axis("angle from the array axis, x–z plane", |v, s| {
            format!("{}°", tick_label(v, s))
        });
        plot.y_axis("");
        let title = match c.key {
            Some((_, Aim { r, far: None, .. })) => {
                format!("Beam pattern at {} range, dB", mm(r))
            }
            _ => "Beam pattern far away, dB".to_owned(),
        };
        head(&plot, &title, "dB");
        plot.hline_dashed(ROW_LOBE_DB, Stroke::new(1.0, pal.reference));
        plot.dashed(
            c.angles.iter().zip(&c.limit_db).map(|(a, v)| (deg(*a), *v)),
            Stroke::new(1.3, pal.reference),
        );
        for (order, a) in grating(ctx) {
            plot.vline_dashed(deg(a), Stroke::new(1.0, pal.bwd));
            plot.boxed_text(
                pos2(plot.x_px(deg(a)), frame.top() + 3.0),
                Align2::CENTER_TOP,
                &signed(order),
                pal.bwd,
            );
        }
        plot.line(
            c.angles.iter().zip(&c.db).map(|(a, v)| (deg(*a), *v)),
            Stroke::new(1.7, pal.e),
        );
        let marked = self.facts.as_ref().is_some_and(|f| f.side.is_some());
        if let Some(i) = c.worst.filter(|_| marked) {
            plot.dot(deg(c.angles[i]), c.db[i], 3.5, pal.mark);
        }
        plot.boxed_text(
            plot.pos(-88.0, ROW_LOBE_DB) + vec2(0.0, 3.0),
            Align2::LEFT_TOP,
            "−13 dB: even row",
            pal.weak,
        );
        if frame.width() > 330.0 {
            plot.painter().text(
                frame.right_top() + vec2(0.0, -4.0),
                Align2::RIGHT_BOTTOM,
                "dashed: all elements in phase",
                FontId::proportional(10.5),
                pal.weak,
            );
        }
        plot.border();
        let resp = ui.interact(frame, ui.scope_id().with("beam_cut"), Sense::hover());
        if let Some((a, v)) = resp.hover_pos().and_then(|q| c.at(plot.x_at(q.x))) {
            plot.vline(a, Stroke::new(1.0, pal.weak));
            plot.dot(a, v, 3.0, pal.ink);
            plot.boxed_text(
                frame.left_bottom() + vec2(6.0, -5.0),
                Align2::LEFT_BOTTOM,
                &format!("{}°: {} dB", fmt::fixed(a, 1), fmt::fixed(v, 1)),
                pal.ink,
            );
        }
    }

    /// Level along the beam.
    fn draw_profile(&self, ui: &Ui, ctx: &ViewCtx, frame: Rect) {
        let (Some(facts), Some(end)) = (&self.facts, self.profile.last()) else {
            return;
        };
        let pal = ctx.pal;
        let m = &ctx.cfg.medium;
        let (f, name) = unit(end.0);
        let top = self.profile.iter().map(|p| p.1).fold(1e-12, f64::max);
        let top = (level_db(m, top) / 5.0).ceil() * 5.0;
        let plot = Plot::new(ui, frame, (0.0, end.0 * f), (top - 35.0, top + 3.0));
        plot.background();
        plot.x_axis(&format!("distance, {name}"), tick_label);
        plot.y_axis("");
        let place = if facts.dark { " beside the null" } else { "" };
        let unit = level_unit(m);
        head(&plot, &format!("Along the beam{place}, {unit}"), unit);
        if facts.focal && !facts.dark {
            let lo = facts.depth[0].unwrap_or(0.0);
            let hi = facts.depth[1].unwrap_or(end.0);
            plot.shade(lo * f, hi * f, Palette::fade(pal.fwd, 0.16));
        }
        if self.near_line {
            let n = panels::near_field(ctx.cfg);
            plot.vline_dashed(n * f, Stroke::new(1.0, pal.weak));
        }
        if facts.focal {
            plot.vline(norm(facts.at) * f, Stroke::new(1.0, pal.mark));
        }
        plot.line(
            self.profile.iter().map(|p| (p.0 * f, level_db(m, p.1))),
            Stroke::new(1.7, pal.e),
        );
        plot.border();
        let resp = ui.interact(frame, ui.scope_id().with("beam_profile"), Sense::hover());
        if let Some(q) = resp.hover_pos() {
            let n = (self.profile.len() - 1) as f64;
            let start = self.profile[0].0;
            let t = (plot.x_at(q.x) / f - start) / (end.0 - start);
            let (s, p) = self.profile[(t * n).round().clamp(0.0, n) as usize];
            let db = level_db(m, p);
            plot.dot(s * f, db, 3.0, pal.ink);
            plot.boxed_text(
                frame.left_bottom() + vec2(6.0, -5.0),
                Align2::LEFT_BOTTOM,
                &format!("{}: {} dB", mm(s), fmt::fixed(db, 1)),
                pal.ink,
            );
        }
    }
}

/// Row nearest the plane, coloured by phase.
fn draw_row(plot: &Plot, ctx: &ViewCtx, y: f64, f: f64, strip: f64) {
    let s = &ctx.cfg.spec;
    let e = &ctx.solved.beam.elements;
    let d = &ctx.solved.drive;
    let near = e.iter().map(|p| (p[1] - y).abs()).fold(f64::MAX, f64::min);
    let all = matches!(s.layout, Layout::Spiral { .. });
    let p = plot.clipped();
    plot.hline(0.0, Stroke::new(1.0, ctx.pal.frame));
    for (i, q) in e.iter().enumerate() {
        if !all && (q[1] - y).abs() > near + 0.3 * s.pitch {
            continue;
        }
        let a = plot.pos((q[0] - s.radius) * f, 0.0);
        let b = plot.pos((q[0] + s.radius) * f, -0.7 * strip * f);
        let r = Rect::from_two_pos(a + vec2(0.4, 2.0), b - vec2(0.4, 0.0));
        if d.amp[i] > 0.0 {
            p.rect_filled(r, 1.0, cyclic(d.phase[i] / TAU, &ctx.pal));
        } else {
            let st = Stroke::new(1.0, ctx.pal.weak);
            p.rect_stroke(r, 1.0, st, StrokeKind::Inside);
        }
    }
}

/// Dashed rays: main beam, grating lobes.
fn draw_directions(plot: &Plot, ctx: &ViewCtx, plane: &Plane, f: f64) {
    let pal = ctx.pal;
    let u = panels::heading(&ctx.solved.law);
    let flat = (1.0 - u[1] * u[1]).max(1e-9).sqrt();
    let mut rays = vec![(0, (u[0] / flat).clamp(-1.0, 1.0).asin())];
    rays.extend(grating(ctx));
    for (order, a) in rays {
        let (s, c) = a.sin_cos();
        if c < 0.02 {
            continue;
        }
        let half = if s > 0.0 { plane.a.1 } else { -plane.a.0 };
        let out = (half / s.abs().max(1e-9)).min(plane.b.1 / c);
        let color = if order == 0 { pal.weak } else { pal.bwd };
        let to = plot.pos(out * s * f, out * c * f);
        plot.clipped().extend(Shape::dashed_line(
            &[plot.pos(0.0, 0.0), to],
            Stroke::new(1.2, color),
            6.0,
            5.0,
        ));
        if order != 0 {
            let at = plot.pos(0.93 * out * s * f, 0.93 * out * c * f);
            plot.boxed_text(at, Align2::CENTER_CENTER, &signed(order), color);
        }
    }
}

/// Path of a scanned target.
fn draw_path(plot: &Plot, ctx: &ViewCtx, f: f64, side: bool) {
    let cfg = ctx.cfg;
    let Some(c) = cfg.law.target().filter(|_| cfg.scan != Scan::Off) else {
        return;
    };
    let show = |s: f64| {
        let p = cfg.scan.at(c, s.clamp(0.0, 1.0 - 1e-9));
        (p[0] * f, if side { p[2] } else { p[1] } * f)
    };
    let pts: Vec<_> = match cfg.scan {
        Scan::Raster { lines, .. } => {
            // both ends of every line
            let n = lines.max(1);
            (0..n)
                .flat_map(|i| [i as f64 + 1e-6, i as f64 + 1.0 - 1e-6])
                .map(|u| show(u / n as f64))
                .collect()
        }
        _ => (0..=48).map(|i| show(i as f64 / 48.0)).collect(),
    };
    plot.line(pts, Stroke::new(1.0, Palette::fade(ctx.pal.mark, 0.6)));
}

fn signed(n: i32) -> String {
    if n > 0 {
        format!("+{n}")
    } else {
        n.to_string().replace('-', "−")
    }
}

/// Share of the fundamental's saturation pressure.
///
/// ρc³/(√2·π·β·f·F) · G/ln G, rms.
/// G = √(array area / spot area).
fn saturation(m: &Medium, f: &Facts, ctx: &ViewCtx) -> Option<f64> {
    let beta = match m {
        Medium::Air { .. } => 1.2,
        Medium::Water { .. } => 3.5,
        Medium::Tissue => 4.5,
        _ => return None,
    };
    let (wx, wy) = (f.width[0]?, f.width[1]?);
    let [x, y] = panels::board(ctx.cfg);
    let g = (x * y / (std::f64::consts::FRAC_PI_4 * wx * wy)).sqrt();
    if g < 1.5 {
        return None;
    }
    let c = m.c();
    let limit = m.rho() * c.powi(3)
        / (2f64.sqrt() * std::f64::consts::PI * beta * ctx.cfg.spec.freq_hz * norm(f.at))
        * g
        / g.ln();
    Some(f.pa / 2f64.sqrt() / limit)
}

impl View for BeamView {
    fn title(&self) -> &'static str {
        "Beam"
    }

    fn about(&self) -> &'static str {
        "Pressure map, focus size, side lobes"
    }

    fn controls(&mut self, ui: &mut Ui, ctx: &ViewCtx) {
        ui.horizontal_wrapped(|ui| {
            for (mode, name, about) in [
                (Mode::Wave, "wave", "Pressure at this instant, slowed"),
                (Mode::Relative, "dB", "Steady level below the focus"),
                (Mode::Absolute, "absolute dB", "Steady level, real units"),
            ] {
                ui.selectable_value(&mut self.mode, mode, name)
                    .on_hover_text(about);
            }
        });
        if self.mode == Mode::Wave {
            ui.add(
                Slider::new(&mut self.contrast, 1.0..=20.0)
                    .logarithmic(true)
                    .fixed_decimals(1)
                    .text("contrast"),
            )
            .on_hover_text("Raise to see the weak waves");
        }
        ui.add(
            Slider::new(&mut self.range_db, 15.0..=60.0)
                .step_by(5.0)
                .suffix(" dB")
                .text("range"),
        );
        ui.horizontal_wrapped(|ui| {
            ui.weak("show");
            ui.selectable_value(&mut self.solo, None, "all");
            for (s, name) in Solo::ALL {
                ui.selectable_value(&mut self.solo, Some(s), name);
            }
        });
        ui.checkbox(&mut self.close_up, "Close-up of the focus");
        ui.checkbox(&mut self.outline, "−6 dB outline");
        ui.checkbox(&mut self.directions, "Beam and grating-lobe lines");
        ui.checkbox(&mut self.near_line, "Near-field end");
        if ctx.cfg.law.target().is_some() {
            ui.checkbox(&mut self.far_cut, "Pattern far away")
                .on_hover_text("Off: pattern at the target's range, where the beam is focused");
        }
        ui.checkbox(&mut self.back, "Array from behind")
            .on_hover_text("Mirrored, as when wiring the board");
        if ui
            .button("Copy drive table")
            .on_hover_text("CSV per element: position, amplitude, phase, delay")
            .clicked()
        {
            ui.ctx().copy_text(drive_table(ctx.cfg, &ctx.solved.drive));
        }
        let hint = "Drag on a map to aim; click an element to switch it.";
        ui.weak(egui::RichText::new(hint).small());
    }

    fn show(&mut self, ui: &mut Ui, ctx: &ViewCtx) {
        let all = ui.available_rect_before_wrap();
        ui.allocate_rect(all, Sense::hover());
        if all.width() < 120.0 || all.height() < 120.0 {
            return;
        }
        let places = match self.solo {
            Some(s) => Places::alone(all, s),
            None => Places::new(all, self.side_pane, self.low_pane),
        };
        if let Some(r) = places.side_tabs {
            let names = ["Target plane", "Array"];
            tabs(ui, r, "beam_side", &mut self.side_pane, names);
        }
        if let Some(r) = places.low_tabs {
            let names = ["Pattern", "Along the beam"];
            tabs(ui, r, "beam_low", &mut self.low_pane, names);
        }
        let main = frame_in(places.main, 34.0, 52.0);
        let flat = places.flat.map(|r| square_in(frame_in(r, 34.0, 34.0)));
        self.aspect = (main.height() / main.width().max(1.0)) as f64;
        let high = self.planes(ctx).0.size()[1] / ctx.solved.wavelength;
        let field = vec2(main.width(), main.height() / (1.0 + STRIP as f32));
        let detail = ctx.pal.look.detail;
        let sizes = [
            texels(field, high, detail),
            flat.map_or([0, 0], |r| texels(r.size(), 0.0, detail)),
        ];
        let before = self.solved;
        self.solve(ctx, sizes);
        if before != self.solved {
            // the readout was drawn earlier
            ui.ctx().request_repaint();
        }
        let mut held = false;
        if self.solo.is_none_or(|s| s == Solo::Map) {
            held = self.draw_main(ui, ctx, main).is_pointer_button_down_on();
        }
        if let Some(r) = flat {
            held |= self.draw_flat(ui, ctx, r).is_pointer_button_down_on();
        }
        self.dragging = held;
        if let Some(r) = places.face {
            self.draw_face(ui, ctx, r);
        }
        if let Some(r) = places.cut {
            self.draw_cut(ui, ctx, frame_in(r, 34.0, 8.0));
        }
        if let Some(r) = places.profile {
            self.draw_profile(ui, ctx, frame_in(r, 34.0, 8.0));
        }
    }

    fn readout(&self, ctx: &ViewCtx) -> Vec<(String, String)> {
        let Some(f) = &self.facts else {
            return Vec::new();
        };
        let m = &ctx.cfg.medium;
        let db = |v: f64| format!("{} dB", fmt::fixed(v, 1));
        let level = |pa: f64| format!("{} {}", fmt::fixed(level_db(m, pa), 1), level_unit(m));
        let mut out: Vec<(String, String)> = Vec::new();
        let mut row = |k: &str, v: String| out.push((k.to_owned(), v));
        let range = mm(norm(f.at));
        row(
            if f.focal {
                "Target range"
            } else {
                "Judged at range"
            },
            range,
        );
        if f.dark {
            row("Beside the null", level(f.near_pa));
            row("", format!("{} peak", fmt::si(f.near_pa, "Pa")));
            let quiet = f.pa < 1e-4 * f.near_pa;
            let at = if quiet { "silent".into() } else { level(f.pa) };
            row("At the target", at);
        } else {
            row("Level there", level(f.pa));
            row("", format!("{} peak", fmt::si(f.pa, "Pa")));
            let gain = db(20.0 * f.gain.max(1e-9).log10());
            row(
                "Over one element",
                format!("×{} ({gain})", fmt::automatic(|| fmt::sig(f.gain, 3))),
            );
            if f.focal {
                let w = |v: Option<f64>| v.map_or("not reached".into(), mm);
                row("−6 dB width in x", w(f.width[0]));
                row("−6 dB width in y", w(f.width[1]));
                let depth = match f.depth {
                    [Some(a), Some(b)] => {
                        format!("{} to {}", mm(a).trim_end_matches(" mm"), mm(b))
                    }
                    [Some(a), None] => format!("from {}", mm(a)),
                    [None, Some(b)] => format!("up to {}", mm(b)),
                    _ => "no limit".into(),
                };
                row("Depth of field", depth);
            } else if let Some(w) = f.angular_width {
                if let Some(a) = self.cut.angles.get(self.cut.peak) {
                    // quarter-degree steps
                    let a = fmt::fixed(a.to_degrees(), 2);
                    row("Pattern peak at", format!("{a}°"));
                }
                let w = fmt::fixed(w.to_degrees(), 1);
                row("−6 dB beam width", format!("{w}°"));
            }
        }
        if let Some((v, a, grating)) = f.side {
            let kind = if grating {
                "Grating lobe, x–z"
            } else {
                "Side lobe, x–z"
            };
            let a = fmt::fixed(a.to_degrees(), 0);
            row(kind, format!("{} at {a}°", db(v)));
        }
        let tilt = fmt::fixed(f.tilt.to_degrees(), 0);
        row(
            "Steering loss",
            format!("{} at {tilt}°", db(-f.steer_db + 0.0)),
        );
        if let Some((change, side)) = f.steps {
            let n = ctx.cfg.phase_steps;
            row(
                &format!("{n} phase steps"),
                format!("{} at target", db(change)),
            );
            if let Some(a) = side {
                row("Worst lobe if exact", db(a));
            }
        }
        if let Some(s) = saturation(m, f, ctx).filter(|s| *s > 0.1) {
            // the linear sum reads high here
            let tail = if s > 0.3 { ", reads high" } else { "" };
            row("Of saturation", format!("{:.0} %{tail}", 100.0 * s));
        }
        if let Some(s) = f.loud_to {
            row("Over 100 dB SPL to", format!("{} m", fmt::sig(s, 2)));
        }
        out
    }

    fn set(&mut self, key: &str, value: &str) {
        match (key, num(value), on(value)) {
            ("show", ..) => match value {
                "wave" => self.mode = Mode::Wave,
                "db" => self.mode = Mode::Relative,
                "spl" => self.mode = Mode::Absolute,
                _ => {}
            },
            ("pane", ..) => {
                self.solo = Solo::ALL.iter().find(|s| s.1 == value).map(|s| s.0);
            }
            ("range", Some(v), _) => self.range_db = v.clamp(15.0, 60.0) as f32,
            ("contrast", Some(v), _) => self.contrast = v.clamp(1.0, 20.0) as f32,
            // millimetres, as on the axes
            ("reach", Some(v), _) if v > 0.0 => self.reach = Some(v * 1e-3),
            ("full", Some(v), _) if v > 0.0 => {
                self.full = Some(v);
                self.contrast = 1.0;
            }
            ("bar", ..) => self.unitless = value == "rel",
            ("outline", _, Some(v)) => self.outline = v,
            ("rays", _, Some(v)) => self.directions = v,
            ("near", _, Some(v)) => self.near_line = v,
            _ => {}
        }
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::Setup;

    fn ctx<'a>(s: &'a Setup, interacting: bool) -> ViewCtx<'a> {
        ViewCtx {
            cfg: &s.cfg,
            solved: s.solved(),
            geometry_gen: s.geometry_gen,
            drive_gen: s.drive_gen,
            t: 0.0,
            playing: false,
            scan_phase: 0.0,
            pal: Palette::new(true),
            interacting,
        }
    }

    fn setup(cfg: Config) -> Setup {
        let mut s = Setup::default();
        s.cfg = cfg;
        s.solve();
        s
    }

    fn view(s: &Setup) -> BeamView {
        let mut v = BeamView::default();
        v.solve(&ctx(s, false), [[300, 300], [120, 120]]);
        v
    }

    fn focused(n: usize, z: f64) -> Config {
        let mut c = Config::default();
        c.spec.layout = Layout::Grid { nx: n, ny: n };
        c.spec.source_pa_m = 2.7;
        c.law = Law::Focus { at: [0.0, 0.0, z] };
        c
    }

    fn steered(c: &mut Config, deg: f64) {
        c.law = Law::Steer {
            theta: deg.to_radians(),
            phi: 0.0,
        };
    }

    fn medical() -> Config {
        let mut c = Config::default();
        panels::PARTS[2].fit(&mut c);
        c.spec.layout = Layout::Line { n: 64 };
        c.law = Law::Focus {
            at: [0.005, 0.0, 0.03],
        };
        c
    }

    /// 45° in steel: strongly tilted waves.
    fn weld() -> Config {
        let mut c = Config::default();
        panels::PARTS[3].fit(&mut c);
        c.spec.layout = Layout::Line { n: 64 };
        c.law = Law::Focus {
            at: [0.02, 0.0, 0.02],
        };
        c
    }

    #[test]
    fn tables_match_the_exact_model() {
        for cfg in [Config::default(), medical()] {
            let s = setup(cfg);
            let k = Kernel::new(&s.solved().beam);
            let w = f32_weights(&s.solved().beam);
            let at = s.solved().law.target().unwrap();
            let top = s.solved().beam.pressure(at).norm();
            for i in 0..200 {
                // scattered points over the map
                let (a, b) = ((i as f64 * 0.618).fract(), (i as f64 * 0.414).fract());
                let p = [
                    at[2] * (2.0 * a - 1.0),
                    0.1 * at[2],
                    at[2] * (0.1 + 1.7 * b),
                ];
                let e = s.solved().beam.pressure(p).norm();
                assert!((k.level(&w, p) - e).abs() < 2e-3 * top, "{p:?}");
            }
        }
    }

    #[test]
    fn few_cells_still_draw_the_true_field() {
        for (cfg, tol) in [
            // share of the peak, whole map
            (Config::default(), 0.03),
            (medical(), 0.04),
            (focused(16, 0.2), 0.07),
            (weld(), 0.06),
        ] {
            let s = setup(cfg);
            let v = view(&s);
            let at = s.solved().law.target().unwrap();
            let top = s.solved().beam.pressure(at).norm();
            for (sheet, low) in [(&v.main, 0.25), (&v.flat, -9.0)] {
                let (_, plane) = sheet.built.unwrap();
                let (nx, ny) = (sheet.sx.at.len(), sheet.sy.at.len());
                let mut worst = 0.0f64;
                for c in (0..nx * ny).step_by(37) {
                    let (a, b) = sheet.cell(&plane, c % nx, c / nx);
                    if b < low * at[2] {
                        continue;
                    }
                    let p = if plane.side {
                        [a, plane.level, b]
                    } else {
                        [a, b, plane.level]
                    };
                    let e = s.solved().beam.pressure(p).norm();
                    worst = worst.max(((sheet.power[c] as f64).sqrt() - e).abs() / top);
                }
                assert!(worst < tol, "side {}: {worst}", plane.side);
            }
        }
    }

    /// Independent sums: research file, section E.
    #[test]
    fn focus_matches_published_sums() {
        for (n, z, lossless, width) in [
            (8, 0.1, 1454.6, 14.33e-3),
            (8, 0.2, 824.2, 26.68e-3),
            (16, 0.2, 2904.9, 14.32e-3),
        ] {
            let mut c = focused(n, z);
            c.spec.freq_hz = 40e3 * c.medium.c() / 343.21;
            let s = setup(c);
            let v = view(&s);
            let f = v.facts.unwrap();
            // undo absorption along the axis
            let pa = f.pa * (s.solved().beam.alpha * z).exp();
            assert!((pa / lossless - 1.0).abs() < 0.01, "{n} {z}: {pa}");
            for w in f.width {
                assert!((w.unwrap() / width - 1.0).abs() < 0.01, "{w:?}");
            }
            // outline spans the same width
            let x = |g: fn(f64, f64) -> f64, from: f64| {
                v.spot_contour.iter().flatten().map(|p| p.0).fold(from, g)
            };
            let across = x(f64::max, -1.0) - x(f64::min, 1.0);
            assert!((across / width - 1.0).abs() < 0.03, "{across}");
        }
    }

    /// Research file, limits table.
    #[test]
    fn grating_lobes_match_the_table() {
        for (deg, level, at) in [(10.0, -5.9, -43.19), (20.0, -1.9, -31.07)] {
            let mut c = focused(8, 0.1);
            // more columns: lobes at full height
            c.spec.layout = Layout::Grid { nx: 20, ny: 1 };
            steered(&mut c, deg);
            let s = setup(c);
            let f = view(&s).facts.unwrap();
            let (db, a, is_grating) = f.side.unwrap();
            assert!(is_grating);
            assert!((db - level).abs() < 0.25, "{deg}: {db}");
            assert!((a.to_degrees() - at).abs() < 0.8, "{deg}: {a}");
        }
    }

    #[test]
    fn every_other_element_doubles_the_pitch() {
        // bat16: d = λ/2, then λ; beam at 30°
        let mut c = focused(8, 0.1);
        c.spec.layout = Layout::Line { n: 16 };
        c.spec.pitch = 4.29e-3;
        c.spec.radius = 1.3e-3;
        steered(&mut c, 30.0);
        assert!(grating(&ctx(&setup(c.clone()), false)).is_empty());
        c.dead = (0..16).filter(|i| i % 2 == 1).collect();
        let s = setup(c.clone());
        let list = grating(&ctx(&s, false));
        assert_eq!(list.len(), 1);
        // sin θ₋₁ = 0.5 − λ/(2d)
        let want = (0.5 - s.solved().wavelength / 8.58e-3).asin();
        assert!((list[0].1 - want).abs() < 1e-6);
        let f = view(&s).facts.unwrap();
        let (db, a, _) = f.side.unwrap();
        assert!(db.abs() < 0.3 && (a - want).abs() < 0.02, "{db} {a}");
        c.dead = vec![2, 3];
        assert_eq!(live_pitch(&c), 4.29e-3);
    }

    #[test]
    fn even_row_has_thirteen_db_side_lobes() {
        let mut c = medical();
        c.law = Law::Flat;
        let s = setup(c);
        let v = view(&s);
        let f = v.facts.as_ref().unwrap();
        assert!((f.side.unwrap().0 - ROW_LOBE_DB).abs() < 0.2);
        // −6 dB width 1.207 λ/W
        let w = 1.207 * s.solved().wavelength / (64.0 * s.cfg.spec.pitch);
        assert!((f.angular_width.unwrap() / w - 1.0).abs() < 0.02);
    }

    #[test]
    fn phase_steps_cost_what_theory_says() {
        // average loss sinc(1/M); one focus varies
        for (m, mean) in [(4, -0.91), (8, -0.22), (16, -0.056)] {
            let mut c = focused(16, 0.15);
            c.phase_steps = m;
            let s = setup(c);
            let (db, _) = view(&s).facts.unwrap().steps.unwrap();
            assert!((db - mean).abs() < 0.5 * mean.abs(), "{m}: {db}");
        }
    }

    #[test]
    fn drive_table_lists_every_element() {
        let mut c = Config {
            phase_steps: 16,
            dead: vec![5],
            ..Default::default()
        };
        c.law = Law::Focus {
            at: [0.01, 0.0, 0.1],
        };
        let s = setup(c);
        let t = drive_table(&s.cfg, &s.solved().drive);
        let rows: Vec<Vec<f64>> = t
            .lines()
            .skip(1)
            .map(|l| l.split(',').map(|v| v.parse().unwrap()).collect())
            .collect();
        assert_eq!(rows.len(), 64);
        assert_eq!(rows[5][3], 0.0);
        for r in &rows {
            // step, phase and delay agree
            assert!((r[6] * 22.5 - r[4]).abs() < 0.01, "{r:?}");
            assert!(((r[4] / 360.0 * 25.0 + r[5]) % 25.0).abs() < 0.01, "{r:?}");
            assert!((0.0..16.0).contains(&r[6]));
        }
    }

    #[test]
    fn null_laws_are_judged_beside_the_null() {
        let mut c = focused(8, 0.08);
        c.law = Law::Vortex {
            at: [0.0, 0.0, 0.08],
            charge: 1,
        };
        let s = setup(c);
        let v = view(&s);
        let f = v.facts.as_ref().unwrap();
        assert!(f.dark && f.pa < 1e-4 * f.near_pa && f.beside.abs() > 2e-3);
        assert!(f.side.is_none() && f.width == [None; 2]);
        // the profile passes through the ring
        let top = v.profile.iter().map(|p| p.1).fold(0.0, f64::max);
        assert!(top >= 0.95 * f.near_pa);
    }

    #[test]
    fn clicks_aim_and_switch() {
        let mut v = BeamView::default();
        let mut c = Config {
            law: Law::Flat,
            ..Default::default()
        };
        v.request = Some([0.01, 0.0, 0.2]);
        v.toggle = Some(7);
        v.apply(&mut c);
        assert_eq!(c.law.target(), Some([0.01, 0.0, 0.2]));
        assert_eq!(c.dead, vec![7]);
        v.toggle = Some(7);
        v.apply(&mut c);
        assert!(c.dead.is_empty() && v.request.is_none());
    }

    #[test]
    fn main_and_side_lobes_split_at_minima() {
        let v = [1.0, 3.0, 2.0, 5.0, 9.0, 4.0, 1.0, 2.0, 6.0, 5.0];
        assert_eq!(main_and_side(&v, None), (4, Some(8)));
        // aimed at the weaker lobe
        assert_eq!(main_and_side(&v, Some(9)), (8, Some(4)));
        assert_eq!(main_and_side(&[1.0, 2.0, 1.0], None), (1, None));
        assert_eq!(nice_up(0.161), 0.2);
        assert_eq!(nice_up(0.2), 0.2);
    }

    #[test]
    fn a_hurried_map_is_refined_later() {
        let mut c = focused(16, 0.2);
        c.spec.pitch = 5e-3;
        let s = setup(c);
        let mut v = BeamView::default();
        let size = [[200, 200], [80, 80]];
        v.solve(&ctx(&s, true), size);
        assert_eq!(v.main.budget, BUDGET_DRAG);
        let few = v.main.bank.cells;
        v.solve(&ctx(&s, false), size);
        assert!(v.main.budget == BUDGET && v.main.bank.cells > few);
    }

    #[test]
    #[ignore = "timing report, run by hand"]
    fn timings() {
        // own processor time: the machine is shared
        let cpu = || -> f64 {
            let s = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap();
            s.split(' ').next().unwrap().parse::<f64>().unwrap() * 1e-6
        };
        let best = |f: &mut dyn FnMut()| {
            (0..3)
                .map(|_| {
                    // clock ticks are coarse: many runs
                    let (t, mut n) = (cpu(), 0.0);
                    while cpu() - t < 40.0 {
                        f();
                        n += 1.0;
                    }
                    (cpu() - t) / n
                })
                .fold(f64::MAX, f64::min)
        };
        for (name, cfg) in [
            ("8x8", focused(8, 0.1)),
            ("16x16", focused(16, 0.2)),
            ("medical", medical()),
        ] {
            let s = setup(cfg);
            let c = ctx(&s, false);
            let mut v = BeamView::default();
            let size = [[245, 290], [130, 130]];
            println!("{name}");
            println!(
                "  first solve {:.2}",
                best(&mut || {
                    v = BeamView::default();
                    v.solve(&c, size)
                })
            );
            println!(
                "  kernel {:.2}",
                best(&mut || {
                    Kernel::new(&s.solved().beam);
                })
            );
            let k = Kernel::new(&s.solved().beam);
            let w = f32_weights(&s.solved().beam);
            let plane = v.main.built.unwrap().1;
            println!(
                "  main build {:.2}, {} cells",
                best(&mut || { v.main.build(&k, plane, 1.0) }),
                v.main.bank.cells
            );
            let (mut re, mut im) = (vec![], vec![]);
            println!(
                "  main sum {:.2}",
                best(&mut || v.main.bank.sum(&w, &mut re, &mut im))
            );
            v.main.drawn_gen = None;
            println!(
                "  main sum and enlarge {:.2}",
                best(&mut || {
                    v.main.drawn_gen = None;
                    v.main.update(&k, &w, &c, plane, size[0])
                })
            );
            println!(
                "  facts {:.2}",
                best(&mut || {
                    facts(&k, &w, &v.cut, &c);
                })
            );
            let flat = v.flat.built.unwrap().1;
            println!(
                "  plane sum and enlarge {:.2}, {} cells",
                best(&mut || {
                    v.flat.drawn_gen = None;
                    v.flat.update(&k, &w, &c, flat, size[1])
                }),
                v.flat.bank.cells
            );
            let (aim, _) = v.cut.key.map(|k| (k.1, 0)).unwrap();
            println!(
                "  cut {:.2}",
                best(&mut || {
                    v.cut.summed = None;
                    v.cut.update(&k, &w, &c, aim, Some(0.0))
                })
            );
            println!(
                "  outline {:.2}",
                best(&mut || {
                    let f = v.facts.as_ref().unwrap();
                    v.main
                        .outline(&[[f.at[0], f.at[2]]], 0.01 * f.at[2], 0.5 * f.pa);
                })
            );
            println!(
                "  drive change {:.2}",
                best(&mut || {
                    v.main.drawn_gen = None;
                    v.flat.drawn_gen = None;
                    v.cut.summed = None;
                    v.solved = None;
                    v.solve(&c, size)
                })
            );
        }
    }
}
