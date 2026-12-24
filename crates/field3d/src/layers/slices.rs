//! Animated field on an axis-aligned plane.
//!
//! Phasors cached per rebuild; frames
//! only rotate them by e^{jωt}.

use egui::{Color32, ColorImage, ComboBox, Slider, TextureHandle, TextureOptions, Ui};
use lab_ui::scene3d::{seg_line, ColourBar, Scene, V3};
use lab_ui::theme::mix;
use lab_ui::Palette;
use rf_core::C64;
use std::f64::consts::TAU;
use std::sync::Arc;

use super::{Layer, LayerCtx};
use crate::model::{segment_distance, ElementGeom, Phasor3};

/// Normal of the plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Normal {
    X,
    Y,
    Z,
}

impl Normal {
    pub(crate) fn index(self) -> usize {
        self as usize
    }

    pub(crate) fn plane_name(self) -> &'static str {
        match self {
            Normal::X => "y–z",
            Normal::Y => "x–z",
            Normal::Z => "x–y",
        }
    }

    /// In-plane axes: across, then up.
    pub(crate) fn spans(self) -> (usize, usize) {
        match self {
            Normal::X => (1, 2),
            Normal::Y => (0, 2),
            Normal::Z => (0, 1),
        }
    }
}

/// What the plane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quantity {
    /// Instantaneous E component.
    E(usize),
    /// Instantaneous ηH component.
    H(usize),
    /// Peak |E| over a cycle.
    Amplitude,
    /// Time-average |S|, decibels.
    Power,
    /// Instantaneous energy density.
    Energy,
    /// Scalar spherical-wave model.
    Scalar,
}

/// Range of the dB scale.
const DB_RANGE: f32 = 40.0;

impl Quantity {
    const ALL: [Quantity; 10] = [
        Quantity::E(0),
        Quantity::E(1),
        Quantity::E(2),
        Quantity::H(0),
        Quantity::H(1),
        Quantity::H(2),
        Quantity::Amplitude,
        Quantity::Power,
        Quantity::Energy,
        Quantity::Scalar,
    ];

    fn name(self) -> String {
        const XYZ: [&str; 3] = ["x", "y", "z"];
        match self {
            Quantity::E(i) => format!("E{}", XYZ[i]),
            Quantity::H(i) => format!("ηH{}", XYZ[i]),
            Quantity::Amplitude => "|E| amplitude".into(),
            Quantity::Power => "<S> power, dB".into(),
            Quantity::Energy => "energy density".into(),
            Quantity::Scalar => "scalar wave".into(),
        }
    }

    fn animated(self) -> bool {
        !matches!(self, Quantity::Amplitude | Quantity::Power)
    }

    /// Takes both signs: diverging colours.
    fn signed(self) -> bool {
        !matches!(
            self,
            Quantity::Amplitude | Quantity::Power | Quantity::Energy
        )
    }
}

/// Colour lookup size.
const LUT: usize = 256;

/// Coarsest grid side while dragging.
const COARSE: usize = 48;

pub struct Slices {
    on: bool,
    pub normal: Normal,
    /// Offset from the emitter, wavelengths.
    pub offset: f64,
    pub quantity: Quantity,
    pub res: usize,
    pub opacity: f32,
    /// Weak field fades to clear.
    pub glow: bool,
    /// Multiply by distance r.
    pub compensate: bool,
    // caches below
    /// Samples on show.
    grid: Samples,
    /// Finer grid still being filled.
    next: Option<Samples>,
    /// Rebuilt this frame: refine later.
    fresh: bool,
    /// Plane coordinate along the normal.
    at: f64,
    half: f64,
    /// Fell back to the scalar model.
    scalar_only: bool,
    lut: Vec<Color32>,
    lut_key: Option<(u64, bool, u32, bool)>,
    texture: Option<TextureHandle>,
    /// Phase last painted.
    painted: Option<f64>,
    /// Image buffer, reused once uploaded.
    image: Arc<ColorImage>,
}

/// Phasors on an n×n grid.
///
/// `re`, `im`, `dc` scaled for the colours
/// once complete.
#[derive(Default)]
struct Samples {
    n: usize,
    /// Rows filled so far.
    rows: usize,
    re: Vec<f32>,
    im: Vec<f32>,
    /// Steady part, energy density only.
    dc: Vec<f32>,
    /// Pixels on a conductor.
    masked: Vec<u32>,
}

impl Samples {
    fn new(n: usize) -> Self {
        let size = n * n;
        Self {
            n,
            rows: 0,
            re: Vec::with_capacity(size),
            im: Vec::with_capacity(size),
            dc: Vec::new(),
            masked: Vec::new(),
        }
    }
}

impl Default for Slices {
    fn default() -> Self {
        Self {
            on: true,
            normal: Normal::Y,
            offset: 0.0,
            quantity: Quantity::E(2),
            res: 144,
            opacity: 0.9,
            glow: true,
            compensate: false,
            grid: Samples::default(),
            next: None,
            fresh: false,
            at: 0.0,
            half: 4.0,
            scalar_only: false,
            lut: Vec::new(),
            lut_key: None,
            texture: None,
            painted: None,
            image: Arc::default(),
        }
    }
}

impl Slices {
    /// Show this layer on a plane.
    pub fn set_enabled_plane(&mut self, normal: Normal) {
        self.on = true;
        self.normal = normal;
        self.offset = 0.0;
        self.painted = None;
    }

    /// World point of a pixel centre.
    fn point(&self, n: usize, col: usize, row: usize) -> [f64; 3] {
        let step = 2.0 * self.half / n as f64;
        let (a, b) = self.normal.spans();
        let mut p = [0.0; 3];
        p[self.normal.index()] = self.at;
        p[a] = -self.half + (col as f64 + 0.5) * step;
        // row 0 is the top
        p[b] = self.half - (row as f64 + 0.5) * step;
        p
    }

    fn effective(&self) -> Quantity {
        if self.scalar_only {
            Quantity::Scalar
        } else {
            self.quantity
        }
    }

    fn build_lut(&mut self, pal: &Palette) {
        let key = (
            pal.key(),
            self.glow,
            self.opacity.to_bits(),
            self.effective().signed(),
        );
        if self.lut_key == Some(key) {
            return;
        }
        self.lut_key = Some(key);
        // paused pictures need it too
        self.painted = None;
        let animated = key.3; // signed map
        let white = if pal.dark {
            Color32::from_rgb(255, 246, 225)
        } else {
            Color32::from_rgb(20, 20, 40)
        };
        self.lut = (0..LUT)
            .map(|i| {
                let x = i as f32 / (LUT - 1) as f32;
                let (m, base) = if animated {
                    let v = 2.0 * x - 1.0;
                    (v.abs(), if v < 0.0 { pal.e } else { pal.h })
                } else {
                    (x, pal.level(x))
                };
                let hot = ((m - 0.75) / 0.25).clamp(0.0, 1.0) * 0.45;
                let c = mix(base, white, if animated { hot } else { 0.0 });
                let (c, a) = if self.glow {
                    (c, self.opacity * (0.12 + 0.88 * m.powf(0.85)))
                } else {
                    let floor = if animated { pal.bg } else { pal.level(0.0) };
                    (mix(floor, c, if animated { m } else { 1.0 }), self.opacity)
                };
                Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0) as u8)
            })
            .collect();
    }

    /// Colour every pixel at `phase`.
    fn paint_image(&self, phase: f64, out: &mut ColorImage) {
        let g = &self.grid;
        let size = g.n * g.n;
        out.size = [g.n, g.n];
        out.source_size = egui::vec2(g.n as f32, g.n as f32);
        out.pixels.clear();
        let top = (LUT - 1) as f32;
        let lut = &self.lut[..LUT];
        // x in 0…1 to its colour
        let pick = |x: f32| lut[((x * top) as usize).min(LUT - 1)];
        let (re, im) = (&g.re[..size], &g.im[..size]);
        match self.effective() {
            // dB already mapped to 0…1
            Quantity::Power => out.pixels.extend(re.iter().map(|v| pick(*v))),
            Quantity::Amplitude => out.pixels.extend(re.iter().map(|v| pick(soft(*v)))),
            Quantity::Energy => {
                // energy pulses at 2ω
                let (s, c) = (2.0 * phase).sin_cos();
                let (s, c) = (s as f32, c as f32);
                let ac = re.iter().zip(im).map(|(a, b)| a * c - b * s);
                let u = g.dc.iter().zip(ac).map(|(dc, ac)| (dc + ac).max(0.0));
                out.pixels.extend(u.map(|u| pick(soft(u))));
            }
            _ => {
                // Re{V·e^{jωt}}, soft clipped
                let (s, c) = phase.sin_cos();
                let (s, c) = (s as f32, c as f32);
                let v = re.iter().zip(im).map(|(a, b)| a * c - b * s);
                out.pixels.extend(v.map(|v| pick(0.5 + 0.5 * soft(v))));
            }
        }
        for i in &g.masked {
            out.pixels[*i as usize] = Color32::TRANSPARENT;
        }
    }

    /// Grid side that suits one frame.
    fn coarse_side(&self, ctx: &LayerCtx) -> usize {
        let side = (ctx.points_per_frame() as f64).sqrt() as usize;
        if side >= self.res {
            self.res
        } else {
            side.min(self.res / 2).max(COARSE.min(self.res))
        }
    }

    /// Fill up to `rows` more rows.
    fn fill(&self, g: &mut Samples, ctx: &LayerCtx, rows: usize) {
        let n = g.n;
        let q = self.effective();
        let zero = C64::new(0.0, 0.0);
        let mut pts = vec![[0.0; 3]; n];
        let (mut e, mut h) = (vec![[zero; 3]; n], vec![[zero; 3]; n]);
        let src = ctx.source;
        let end = (g.rows + rows).min(n);
        for row in g.rows..end {
            for (col, p) in pts.iter_mut().enumerate() {
                *p = self.point(n, col, row);
            }
            match q {
                Quantity::E(_) | Quantity::Amplitude => src.fill_e(&pts, &mut e),
                Quantity::Scalar => false,
                _ => src.fill_eh(&pts, &mut e, &mut h),
            };
            for i in 0..n {
                let (v, dc) = match q {
                    Quantity::E(k) => (e[i][k], 0.0),
                    Quantity::H(k) => (h[i][k], 0.0),
                    Quantity::Amplitude => (C64::new(size(&e[i]), 0.0), 0.0),
                    Quantity::Power => (C64::new(power(&e[i], &h[i]), 0.0), 0.0),
                    Quantity::Energy => energy(&e[i], &h[i]),
                    Quantity::Scalar => (src.scalar(pts[i]), 0.0),
                };
                g.re.push(v.re as f32);
                g.im.push(v.im as f32);
                if q == Quantity::Energy {
                    g.dc.push(dc as f32);
                }
            }
        }
        ctx.spend((end - g.rows) * n);
        g.rows = end;
    }

    /// Mask wires, scale, put on show.
    fn finish(&mut self, mut g: Samples, ctx: &LayerCtx) {
        let n = g.n;
        let q = self.effective();
        let tol = 1.2 * 2.0 * self.half / n as f64;
        g.masked = self.wire_pixels(n, ctx.source.elements(), tol);
        for i in &g.masked {
            g.re[*i as usize] = 0.0;
            g.im[*i as usize] = 0.0;
        }
        if self.compensate {
            let squared = matches!(q, Quantity::Power | Quantity::Energy);
            for i in 0..n * n {
                let d = {
                    let p = self.point(n, i % n, i / n);
                    [0, 1, 2].map(|k| p[k] - ctx.emitter[k])
                };
                let r2 = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]) as f32;
                let k = if squared { r2 } else { r2.sqrt() };
                g.re[i] *= k;
                g.im[i] *= k;
                if let Some(dc) = g.dc.get_mut(i) {
                    *dc *= k;
                }
            }
        }
        if q == Quantity::Power {
            to_db(&mut g.re);
        } else {
            let k = 1.0 / brightness(&g).max(1e-30);
            for v in [&mut g.re, &mut g.im, &mut g.dc] {
                v.iter_mut().for_each(|x| *x *= k);
            }
        }
        self.grid = g;
        self.painted = None;
    }

    /// Pixels within `tol` of a wire.
    fn wire_pixels(&self, n: usize, wires: &[ElementGeom], tol: f64) -> Vec<u32> {
        let (a, b) = self.normal.spans();
        let step = 2.0 * self.half / n as f64;
        let mut hit = Vec::new();
        for g in wires {
            let end = |s: f64| [0, 1, 2].map(|k| g.centre[k] + s * g.half_len * g.axis[k]);
            let (p, q) = (end(-1.0), end(1.0));
            // pixel range of the wire's box
            let range = |k: usize| {
                let (lo, hi) = (p[k].min(q[k]) - tol, p[k].max(q[k]) + tol);
                let i = |x: f64| ((x + self.half) / step).clamp(0.0, n as f64);
                (i(lo).floor() as usize, i(hi).ceil() as usize)
            };
            let ((c0, c1), (v0, v1)) = (range(a), range(b));
            // row 0 is the top
            for row in n - v1..n - v0 {
                for col in c0..c1 {
                    if segment_distance(self.point(n, col, row), p, q) < tol {
                        hit.push((row * n + col) as u32);
                    }
                }
            }
        }
        hit.sort_unstable();
        hit.dedup();
        hit
    }

    fn caption_text(&self) -> String {
        const XYZ: [&str; 3] = ["x", "y", "z"];
        let q = self.effective();
        let what = match q {
            Quantity::Amplitude => "|E| peak".to_owned(),
            Quantity::Power => "<S> dB".to_owned(),
            Quantity::Energy => "energy density u(t)".to_owned(),
            Quantity::Scalar => "Re{ψ e^{jωt}}".to_owned(),
            _ => format!("Re{{{} e^{{jωt}}}}", q.name()),
        };
        format!(
            "{what} on {} = {} λ",
            XYZ[self.normal.index()],
            lab_ui::fmt::fixed(self.at, 2)
        )
    }
}

/// Smooth clip of ±∞ to ±1.
fn soft(v: f32) -> f32 {
    let v = 1.25 * v;
    v / (1.0 + v * v).sqrt()
}

/// |½Re(E × (ηH)*)|, i.e. η|<S>|.
fn power(e: &[C64; 3], h: &[C64; 3]) -> f64 {
    let hc = h.map(|c| c.conj());
    let s = [
        (e[1] * hc[2] - e[2] * hc[1]).re,
        (e[2] * hc[0] - e[0] * hc[2]).re,
        (e[0] * hc[1] - e[1] * hc[0]).re,
    ];
    0.5 * (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt()
}

/// u/ε = A + Re{B·e^{2jωt}}, gives (B,A).
///
/// u = ½ε|E(t)|² + ½μ|H(t)|².
fn energy(e: &[C64; 3], h: &[C64; 3]) -> (C64, f64) {
    let sq = |v: &[C64; 3]| v.iter().map(|c| c * c).sum::<C64>();
    let n2 = |v: &[C64; 3]| v.iter().map(|c| c.norm_sqr()).sum::<f64>();
    (0.25 * (sq(e) + sq(h)), 0.25 * (n2(e) + n2(h)))
}

/// Peak magnitude over a cycle.
fn size(v: &Phasor3) -> f64 {
    v.iter().map(|c| c.norm_sqr()).sum::<f64>().sqrt()
}

/// Power to 0…1 over `DB_RANGE` dB.
fn to_db(v: &mut [f32]) {
    let top = v.iter().copied().fold(0.0f32, f32::max).max(1e-30);
    for v in v {
        let db = 10.0 * (*v / top).max(1e-12).log10();
        *v = (1.0 + db / DB_RANGE).clamp(0.0, 1.0);
    }
}

/// 92nd percentile of the peak values.
fn brightness(g: &Samples) -> f32 {
    let mut skip = g.masked.iter().peekable();
    let mut mags = Vec::with_capacity(g.re.len());
    for (i, (re, im)) in g.re.iter().zip(&g.im).enumerate() {
        if skip.next_if(|m| **m as usize == i).is_some() {
            continue;
        }
        let ac = (re * re + im * im).sqrt();
        mags.push(ac + g.dc.get(i).copied().unwrap_or(0.0));
    }
    if mags.is_empty() {
        return 1.0;
    }
    let at = (0.92 * (mags.len() - 1) as f32) as usize;
    *mags.select_nth_unstable_by(at, f32::total_cmp).1
}

impl Layer for Slices {
    fn name(&self) -> &'static str {
        "Field slice"
    }

    fn enabled(&self) -> bool {
        self.on
    }

    fn set_enabled(&mut self, on: bool) {
        self.on = on;
    }

    fn controls(&mut self, ui: &mut Ui, ctx: &LayerCtx) -> bool {
        let before = (
            self.normal,
            self.quantity,
            self.res,
            self.offset,
            self.compensate,
        );
        ui.horizontal(|ui| {
            ui.label("plane");
            for (n, label) in [(Normal::X, "y–z"), (Normal::Y, "x–z"), (Normal::Z, "x–y")] {
                ui.selectable_value(&mut self.normal, n, label);
            }
        });
        ui.horizontal(|ui| {
            ui.label("offset");
            let h = ctx.half;
            ui.add(
                Slider::new(&mut self.offset, -2.0 * h..=2.0 * h)
                    .clamping(egui::SliderClamping::Edits)
                    .fixed_decimals(2)
                    .suffix(" λ"),
            )
            .on_hover_text("From the emitter centre, along the plane normal");
        });
        let vector = ctx.source.eh(ctx.emitter).is_some();
        ComboBox::from_id_salt("field3d_slice_q")
            .selected_text(self.quantity.name())
            .show_ui(ui, |ui| {
                for q in Quantity::ALL {
                    let ok = vector || q == Quantity::Scalar;
                    ui.add_enabled_ui(ok, |ui| {
                        ui.selectable_value(&mut self.quantity, q, q.name());
                    });
                }
            });
        if !vector {
            ui.label(
                egui::RichText::new("Isotropic sources: scalar model only.")
                    .weak()
                    .small(),
            );
        }
        ui.horizontal(|ui| {
            ui.label("detail");
            for (r, label) in [(96, "low"), (144, "mid"), (208, "high")] {
                ui.selectable_value(&mut self.res, r, label);
            }
        });
        ui.add(
            Slider::new(&mut self.opacity, 0.2..=1.0)
                .clamping(egui::SliderClamping::Edits)
                .text("opacity"),
        );
        ui.checkbox(&mut self.glow, "Weak field fades out");
        let squared = matches!(self.quantity, Quantity::Power | Quantity::Energy);
        let label = if squared {
            "× r² (undo 1/r²)"
        } else {
            "× r (undo 1/r)"
        };
        ui.checkbox(&mut self.compensate, label)
            .on_hover_text("Multiply by distance from the emitter");
        let after = (
            self.normal,
            self.quantity,
            self.res,
            self.offset,
            self.compensate,
        );
        if after != before {
            self.painted = None;
            return true;
        }
        false
    }

    fn rebuild(&mut self, ctx: &LayerCtx) {
        self.half = ctx.half;
        let k = self.normal.index();
        self.at = (ctx.emitter[k] + self.offset).clamp(ctx.min[k], ctx.max[k]);
        self.scalar_only = ctx.source.eh(ctx.emitter).is_none();
        // coarse now, full detail over frames
        let n = self.coarse_side(ctx);
        let mut g = Samples::new(n);
        self.fill(&mut g, ctx, n);
        self.finish(g, ctx);
        self.next = (n < self.res).then(|| Samples::new(self.res));
        self.fresh = true;
        self.lut_key = None;
    }

    fn frame(&mut self, ui: &Ui, ctx: &LayerCtx, t: f64) {
        // mid-drag every frame is fresh
        if let Some(mut g) = self.next.take() {
            if !std::mem::take(&mut self.fresh) {
                let rows = (ctx.points_left() / g.n).min(g.n);
                self.fill(&mut g, ctx, rows);
            }
            if g.rows == g.n {
                self.finish(g, ctx);
            } else {
                self.next = Some(g);
                ui.ctx().request_repaint();
            }
        }
        let n = self.grid.n;
        if n == 0 {
            return;
        }
        self.build_lut(&ctx.pal);
        let phase = if self.effective().animated() {
            TAU * t.rem_euclid(1.0)
        } else {
            0.0
        };
        if self.painted == Some(phase) && self.texture.is_some() {
            return;
        }
        // last upload done: same buffer again
        let mut img = std::mem::take(&mut self.image);
        if Arc::get_mut(&mut img).is_none() {
            img = Arc::default();
        }
        if let Some(img) = Arc::get_mut(&mut img) {
            self.paint_image(phase, img);
        }
        self.image = img.clone();
        let options = TextureOptions::LINEAR;
        match &mut self.texture {
            // same size: overwrite, no new storage
            Some(tex) if tex.size() == [n, n] => tex.set_partial([0, 0], img, options),
            Some(tex) => tex.set(img, options),
            None => {
                self.texture = Some(ui.ctx().load_texture("field3d_slice", img, options));
            }
        }
        self.painted = Some(phase);
    }

    fn draw(&self, scene: &mut Scene, ctx: &LayerCtx, _t: f64) {
        let Some(tex) = &self.texture else {
            return;
        };
        let (a, b) = self.normal.spans();
        let corner = |u: f64, v: f64| {
            let mut p = [0.0; 3];
            p[self.normal.index()] = self.at;
            p[a] = u * self.half;
            p[b] = v * self.half;
            V3::from_f64(p)
        };
        let c = [
            corner(-1.0, 1.0),
            corner(1.0, 1.0),
            corner(1.0, -1.0),
            corner(-1.0, -1.0),
        ];
        scene.textured_quad(tex.id(), c, Color32::WHITE, 18);
        let edge = Palette::fade(ctx.pal.weak, 0.6);
        for i in 0..4 {
            seg_line(scene, c[i], c[(i + 1) % 4], 0.5, 1.0, edge);
        }
    }

    fn colour_bar(&self) -> Option<ColourBar> {
        if self.lut.is_empty() {
            return None;
        }
        let q = self.effective();
        let stops = (0..17)
            .map(|i| {
                let c = self.lut[i * (LUT - 1) / 16];
                // show the colours at full strength
                let a = c.a().max(1) as f32 / 255.0;
                let f = |x: u8| (x as f32 / a).min(255.0) as u8;
                Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
            })
            .collect();
        let title = match q {
            Quantity::Amplitude => "|E| peak".to_owned(),
            Quantity::Power => "<S>".to_owned(),
            Quantity::Energy => "u(t)".to_owned(),
            Quantity::Scalar => "ψ (scalar)".to_owned(),
            _ => q.name(),
        };
        let (lo, hi, mid) = if q == Quantity::Power {
            ("−40 dB", "max", Some("−20".to_owned()))
        } else if q.signed() {
            ("−", "+", Some("0".to_owned()))
        } else {
            ("0", "high", None)
        };
        Some(ColourBar {
            title,
            lo: lo.into(),
            hi: hi.into(),
            mid,
            stops,
        })
    }

    fn readout(&self, _ctx: &LayerCtx) -> Vec<(String, String)> {
        let plane = format!("{} plane, {}² px", self.normal.plane_name(), self.res);
        let scale = match self.effective() {
            Quantity::Power => "dB below plane max",
            _ => "relative, soft clip",
        };
        vec![
            ("Slice".into(), plane),
            ("Colour scale".into(), scale.into()),
        ]
    }

    fn caption(&self) -> Option<String> {
        Some(self.caption_text())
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
    use rf_core::{Antenna, Element};

    #[test]
    fn rebuild_fills_and_masks_the_wire() {
        let src = make_source(
            &Antenna::single(Element::Dipole { len_wl: 0.5 }),
            &Pose::default(),
        );
        let cam = Camera::new(V3::ZERO, 0.0, 0.3, 10.0);
        let ctx = LayerCtx {
            source: src.as_ref(),
            half: 2.0,
            min: [-2.0; 3],
            max: [2.0; 3],
            wavelength_m: 1.0,
            pal: Palette::new(true),
            generation: 1,
            camera: &cam,
            emitter: [0.0; 3],
            interacting: false,
            beam: None,
            budget: std::cell::Cell::new(LayerCtx::BUDGET),
        };
        let mut s = Slices {
            res: 64,
            ..Default::default()
        };
        s.rebuild(&ctx);
        assert_eq!(s.grid.re.len(), 64 * 64);
        assert!(!s.grid.masked.is_empty(), "wire crosses the x–z plane");
        // same pixels as the point test
        let tol = 1.2 * 4.0 / 64.0;
        let slow: Vec<u32> = (0..64 * 64)
            .filter(|i| {
                let p = s.point(64, *i as usize % 64, *i as usize / 64);
                src.near_wire(p, tol)
            })
            .collect();
        assert_eq!(s.grid.masked, slow);
        s.build_lut(&ctx.pal);
        let mut img = ColorImage::default();
        s.paint_image(0.3, &mut img);
        assert_eq!(img.size, [64, 64]);
        // Ez even in x: mirrored pixels match
        let i = |c: usize, r: usize| img.pixels[r * 64 + c];
        assert_eq!(i(10, 20), i(53, 20));
    }

    #[test]
    fn energy_split_matches_direct() {
        let e = [C64::new(0.3, -0.2), C64::new(0.0, 0.5), C64::new(-0.1, 0.1)];
        let h = [C64::new(0.1, 0.4), C64::new(-0.2, 0.0), C64::new(0.2, 0.3)];
        let (b, a) = energy(&e, &h);
        for wt in [0.0, 0.4, 1.3, 2.9] {
            let rot = C64::from_polar(1.0, wt);
            let inst = |v: &[C64; 3]| v.iter().map(|c| (c * rot).re.powi(2)).sum::<f64>();
            let direct = 0.5 * (inst(&e) + inst(&h));
            let split = a + (b * C64::from_polar(1.0, 2.0 * wt)).re;
            assert!((direct - split).abs() < 1e-12);
        }
        // plane wave: ⟨S⟩ = |E|²/2η
        let e = [C64::new(2.0, 0.0), C64::new(0.0, 0.0), C64::new(0.0, 0.0)];
        let h = [C64::new(0.0, 0.0), C64::new(2.0, 0.0), C64::new(0.0, 0.0)];
        assert!((power(&e, &h) - 2.0).abs() < 1e-12);
    }

    #[test]
    fn power_slice_maps_decibels() {
        let src = make_source(
            &Antenna::single(Element::Dipole { len_wl: 0.5 }),
            &Pose::default(),
        );
        let cam = Camera::new(V3::ZERO, 0.0, 0.3, 10.0);
        let ctx = LayerCtx {
            source: src.as_ref(),
            half: 2.0,
            min: [-2.0; 3],
            max: [2.0; 3],
            wavelength_m: 1.0,
            pal: Palette::new(false),
            generation: 1,
            camera: &cam,
            emitter: [0.0; 3],
            interacting: false,
            beam: None,
            budget: std::cell::Cell::new(LayerCtx::BUDGET),
        };
        let mut s = Slices {
            res: 48,
            quantity: Quantity::Power,
            compensate: true,
            ..Default::default()
        };
        s.rebuild(&ctx);
        let top = s.grid.re.iter().cloned().fold(0.0, f32::max);
        assert!((top - 1.0).abs() < 1e-6);
        assert!(s.grid.re.iter().all(|v| (0.0..=1.0).contains(v)));
        // r²·S: broadside beats near-axis
        let px = |c: usize, r: usize| s.grid.re[r * 48 + c];
        assert!(px(2, 24) > px(26, 2));
        s.quantity = Quantity::Energy;
        s.rebuild(&ctx);
        s.build_lut(&ctx.pal);
        let mut img = ColorImage::default();
        s.paint_image(0.7, &mut img);
        assert_eq!((img.size, img.pixels.len()), ([48, 48], 48 * 48));
        assert!(s.grid.dc.iter().all(|v| *v >= 0.0));
    }

    #[test]
    fn soft_clip_is_bounded_and_odd() {
        assert_eq!(soft(0.0), 0.0);
        assert!(soft(1e9) <= 1.0 && soft(-1e9) >= -1.0);
        assert!((soft(0.5) + soft(-0.5)).abs() < 1e-7);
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
    fn rebuild_time_for_8_dipoles() {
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
        let cam = Camera::new(V3::ZERO, 0.0, 0.3, 10.0);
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
        let mut s = Slices::default();
        let t0 = std::time::Instant::now();
        s.rebuild(&ctx);
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        s.build_lut(&ctx.pal);
        let t1 = std::time::Instant::now();
        s.paint_image(0.2, &mut ColorImage::default());
        let frame = t1.elapsed().as_secs_f64() * 1e3;
        println!("slice rebuild {ms:.0} ms, frame image {frame:.2} ms");
    }
}
