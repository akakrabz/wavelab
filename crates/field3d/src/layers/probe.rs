//! Probe: field numbers at one point.
//!
//! Phasors cached on rebuild; frames
//! only rotate them by e^{jωt}.

use egui::{
    pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Shape as EShape, Slider, Stroke,
    StrokeKind, Ui,
};
use lab_ui::scene3d::{arrow, seg_line, sphere, Scene, V3};
use lab_ui::{fmt, Palette};
use rf_core::{C64, ETA0};
use std::f64::consts::TAU;

use super::{Layer, LayerCtx};
use crate::model::{FieldSource, Phasor3, Shape};

type R3 = [f64; 3];

fn dot(a: R3, b: R3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: R3, b: R3) -> R3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: R3) -> f64 {
    dot(a, a).sqrt()
}

fn add(a: R3, b: R3) -> R3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: R3, b: R3) -> R3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: R3, k: f64) -> R3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn unit(a: R3) -> Option<R3> {
    let n = norm(a);
    (n > 1e-12).then(|| scale(a, 1.0 / n))
}

fn re(v: &Phasor3) -> R3 {
    v.map(|c| c.re)
}

fn im(v: &Phasor3) -> R3 {
    v.map(|c| c.im)
}

fn cmag(v: &Phasor3) -> f64 {
    v.iter().map(|c| c.norm_sqr()).sum::<f64>().sqrt()
}

/// Re{v·e^{jφ}}: the instantaneous vector.
fn at_phase(v: &Phasor3, phase: f64) -> R3 {
    let (s, c) = phase.sin_cos();
    sub(scale(re(v), c), scale(im(v), s))
}

/// Angle between two lines, 0–90°.
fn axis_angle(a: R3, b: R3) -> f64 {
    match (unit(a), unit(b)) {
        (Some(a), Some(b)) => dot(a, b).abs().min(1.0).acos().to_degrees(),
        _ => 0.0,
    }
}

/// Part of `v` across unit `n`.
fn transverse(v: &Phasor3, n: R3) -> Phasor3 {
    let along: C64 = (0..3).map(|k| v[k] * n[k]).sum();
    [0, 1, 2].map(|k| v[k] - along * n[k])
}

/// Semi-major and semi-minor axis vectors.
fn ellipse(v: &Phasor3) -> (R3, R3) {
    let (a, b) = (re(v), im(v));
    // rotate phase until parts are orthogonal
    let tau = 0.5 * (-2.0 * dot(a, b)).atan2(dot(a, a) - dot(b, b));
    let (s, c) = tau.sin_cos();
    let p = sub(scale(a, c), scale(b, s));
    let q = add(scale(a, s), scale(b, c));
    if norm(p) >= norm(q) {
        (p, q)
    } else {
        (q, p)
    }
}

/// Field region by the tab's thresholds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Reactive,
    Radiating,
    Far,
}

/// Reactive limit: max(λ/2π, 0.62√(D³/λ)).
pub fn reactive_limit(d: f64) -> f64 {
    (1.0 / TAU).max(0.62 * (d * d * d).sqrt())
}

/// Fraunhofer distance 2D²/λ.
pub fn fraunhofer(d: f64) -> f64 {
    2.0 * d * d
}

pub fn region(r: f64, d: f64) -> Region {
    if r < reactive_limit(d) {
        Region::Reactive
    } else if r < fraunhofer(d) {
        Region::Radiating
    } else {
        Region::Far
    }
}

/// Polarisation of a phasor vector.
#[derive(Clone, Copy, Debug)]
pub struct Polar {
    /// Major over minor; infinite if linear.
    pub ar: f64,
    /// Major axis from the reference, 0–90°.
    pub tilt_deg: f64,
    /// +1 right-hand, −1 left-hand about `k`.
    pub sense: f64,
}

impl Polar {
    pub fn of(v: &Phasor3, k: R3, reference: R3) -> Self {
        let (major, minor) = ellipse(v);
        let (ma, mi) = (norm(major), norm(minor));
        let ar = if mi > 1e-12 * ma {
            ma / mi
        } else {
            f64::INFINITY
        };
        // IEEE: (Im×Re)·k > 0 is right-hand
        let turn = dot(cross(im(v), re(v)), k);
        Self {
            ar,
            tilt_deg: axis_angle(major, reference),
            sense: turn.signum(),
        }
    }

    pub fn ar_db(&self) -> f64 {
        20.0 * self.ar.log10()
    }

    pub fn words(&self) -> String {
        let db = self.ar_db();
        let tilt = format!("tilt {}°", fmt::fixed(self.tilt_deg, 0));
        let hand = if self.sense > 0.0 { "RH" } else { "LH" };
        if db > 40.0 {
            format!("linear, AR > 40 dB, {tilt}")
        } else if db < 0.5 {
            format!("circular {hand}, AR {} dB", fmt::fixed(db, 2))
        } else {
            format!("elliptical {hand}, AR {} dB, {tilt}", fmt::fixed(db, 1))
        }
    }
}

/// Derived from E, ηH at one point.
#[derive(Clone, Copy, Debug)]
pub struct Analysis {
    pub e_mag: f64,
    pub h_mag: f64,
    /// |E|/|H| in ohms.
    pub z_ohm: f64,
    /// Angle between E and H, 0–90°.
    pub angle_eh_deg: f64,
    /// Angle of E×H*, 0–90°.
    pub phase_deg: f64,
    pub polar: Polar,
    /// Part across r̂ only.
    pub polar_t: Polar,
    /// η₀·<S> = ½Re{E×(ηH)*}.
    pub s: R3,
    /// <S> from r̂, degrees.
    pub off_radial_deg: f64,
}

/// Analyse fields; `rhat` outward, `axis` wire.
pub fn analyse(e: &Phasor3, h: &Phasor3, rhat: R3, axis: R3) -> Analysis {
    let e_mag = cmag(e);
    let h_mag = cmag(h);
    let hc = h.map(|c| c.conj());
    // complex Poynting, times η₀
    let sc: Phasor3 = [
        0.5 * (e[1] * hc[2] - e[2] * hc[1]),
        0.5 * (e[2] * hc[0] - e[0] * hc[2]),
        0.5 * (e[0] * hc[1] - e[1] * hc[0]),
    ];
    let (s, q) = (re(&sc), im(&sc));
    let eh: C64 = (0..3).map(|k| e[k] * hc[k]).sum();
    let angle_eh_deg = if e_mag * h_mag > 0.0 {
        (eh.norm() / (e_mag * h_mag)).min(1.0).acos().to_degrees()
    } else {
        0.0
    };
    let phase_deg = norm(q).atan2(norm(s)).to_degrees();
    let off_radial_deg = match unit(s) {
        Some(u) => dot(u, rhat).clamp(-1.0, 1.0).acos().to_degrees(),
        None => 0.0,
    };
    // wire axis seen across the ray
    let along = sub(axis, scale(rhat, dot(axis, rhat)));
    let reference = unit(along).unwrap_or([0.0, 0.0, 1.0]);
    let k = unit(s).unwrap_or(rhat);
    Analysis {
        e_mag,
        h_mag,
        z_ohm: if h_mag > 0.0 {
            ETA0 * e_mag / h_mag
        } else {
            f64::INFINITY
        },
        angle_eh_deg,
        phase_deg,
        polar: Polar::of(e, k, reference),
        polar_t: Polar::of(&transverse(e, rhat), rhat, reference),
        s,
        off_radial_deg,
    }
}

/// Far-field |E|·r toward unit `u`.
fn far_amp(src: &dyn FieldSource, c: R3, u: R3) -> f64 {
    const R: f64 = 1e4;
    src.scalar(add(c, scale(u, R))).norm() * R
}

fn dir(th: f64, ph: f64) -> R3 {
    let (st, ct) = th.sin_cos();
    let (sp, cp) = ph.sin_cos();
    [st * cp, st * sp, ct]
}

/// Main beam direction and its |E|·r.
fn scan_beam(src: &dyn FieldSource, c: R3) -> (R3, f64) {
    let mut best = (0.0, 0.0, -1.0);
    let (nt, np) = (90, 120);
    for i in 0..=nt {
        let th = std::f64::consts::PI * i as f64 / nt as f64;
        for j in 0..np {
            let ph = TAU * j as f64 / np as f64;
            let f = far_amp(src, c, dir(th, ph));
            if f > best.2 * (1.0 + 1e-9) {
                best = (th, ph, f);
            }
        }
    }
    // refine on a finer grid
    let step = std::f64::consts::PI / nt as f64;
    let (t0, p0) = (best.0, best.1);
    for i in -8..=8 {
        for j in -8..=8 {
            let th = (t0 + step * i as f64 / 8.0).clamp(0.0, std::f64::consts::PI);
            let ph = p0 + 1.5 * step * j as f64 / 8.0;
            let f = far_amp(src, c, dir(th, ph));
            if f > best.2 * (1.0 + 1e-9) {
                best = (th, ph, f);
            }
        }
    }
    (dir(best.0, best.1), best.2.max(1e-30))
}

/// Largest emitter dimension D, wavelengths.
fn size_wl(src: &dyn FieldSource) -> f64 {
    let mut ends = Vec::new();
    for g in src.elements() {
        ends.push(add(g.centre, scale(g.axis, g.half_len)));
        ends.push(sub(g.centre, scale(g.axis, g.half_len)));
    }
    let mut d: f64 = 0.0;
    for a in &ends {
        for b in &ends {
            d = d.max(norm(sub(*a, *b)));
        }
    }
    d
}

/// Distance from `c` along `u` to walls.
fn exit_distance(c: R3, u: R3, min: R3, max: R3) -> f64 {
    let mut t = f64::INFINITY;
    for i in 0..3 {
        if u[i] > 1e-12 {
            t = t.min((max[i] - c[i]) / u[i]);
        } else if u[i] < -1e-12 {
            t = t.min((min[i] - c[i]) / u[i]);
        }
    }
    t.max(0.0)
}

/// One sample along the ray.
#[derive(Clone, Copy, Debug)]
struct Sample {
    r: f64,
    /// |E|·r over beam far value.
    er: f64,
    /// Wave impedance, ohms; NaN if scalar.
    z: f64,
}

/// Cached reading at the probe.
#[derive(Clone, Copy, Debug)]
enum Reading {
    None,
    /// On a conductor: undefined.
    Wire,
    Scalar(C64),
    Vector {
        e: Phasor3,
        h: Phasor3,
        a: Analysis,
    },
}

/// Inset size in pixels.
const INSET: [f32; 2] = [262.0, 190.0];

pub struct Probe {
    on: bool,
    /// From the emitter centre, wavelengths.
    pub offset: Option<R3>,
    pub inset: bool,
    // caches below
    at: R3,
    centre: R3,
    r: f64,
    rhat: R3,
    reading: Reading,
    beam: R3,
    beam_amp: f64,
    /// Far |E|·r toward the probe.
    dir_amp: f64,
    size: f64,
    axis: R3,
    /// Middle element centre and shape.
    wire: Option<(R3, Shape)>,
    profile: Vec<Sample>,
    beam_gen: Option<u64>,
    wavelength_m: f64,
    half: f64,
}

impl Default for Probe {
    fn default() -> Self {
        Self {
            on: false,
            offset: None,
            inset: true,
            at: [0.0; 3],
            centre: [0.0; 3],
            r: 0.0,
            rhat: [1.0, 0.0, 0.0],
            reading: Reading::None,
            beam: [1.0, 0.0, 0.0],
            beam_amp: 1.0,
            dir_amp: 1.0,
            size: 0.0,
            axis: [0.0, 0.0, 1.0],
            wire: None,
            profile: Vec::new(),
            beam_gen: None,
            wavelength_m: 1.0,
            half: 4.0,
        }
    }
}

impl Probe {
    /// Beam and geometry; once per source.
    fn survey(&mut self, ctx: &LayerCtx) {
        if self.beam_gen == Some(ctx.generation) {
            return;
        }
        let src = ctx.source;
        // the pattern solver knows it already
        let (beam, amp) = match ctx.beam {
            Some(u) => (u, far_amp(src, ctx.emitter, u).max(1e-30)),
            None => scan_beam(src, ctx.emitter),
        };
        self.beam = beam;
        self.beam_amp = amp;
        self.size = size_wl(src);
        let els = src.elements();
        self.axis = els.first().map_or([0.0, 0.0, 1.0], |g| g.axis);
        self.wire = els
            .iter()
            .min_by(|a, b| {
                let da = norm(sub(a.centre, ctx.emitter));
                let db = norm(sub(b.centre, ctx.emitter));
                da.total_cmp(&db)
            })
            .map(|g| (g.centre, g.shape));
        self.beam_gen = Some(ctx.generation);
    }

    /// Unit vector across the wire, beamward.
    fn broadside(&self) -> R3 {
        let a = self.axis;
        let across = sub(self.beam, scale(a, dot(self.beam, a)));
        unit(across)
            .or_else(|| unit(cross(a, [0.0, 0.0, 1.0])))
            .or_else(|| unit(cross(a, [1.0, 0.0, 0.0])))
            .unwrap_or([1.0, 0.0, 0.0])
    }

    fn preset_beam(&self, dist: f64) -> R3 {
        scale(self.beam, dist)
    }

    fn preset_wire(&self, emitter: R3) -> R3 {
        let side = scale(self.broadside(), 0.1);
        match self.wire {
            Some((c, _)) => add(sub(c, emitter), side),
            None => side,
        }
    }

    fn reading_at(ctx: &LayerCtx, p: R3, rhat: R3, axis: R3) -> Reading {
        if ctx.source.near_wire(p, 0.01) {
            return Reading::Wire;
        }
        match ctx.source.eh(p) {
            Some([e, h]) => Reading::Vector {
                e,
                h,
                a: analyse(&e, &h, rhat, axis),
            },
            None => Reading::Scalar(ctx.source.scalar(p)),
        }
    }

    fn build_profile(&mut self, ctx: &LayerCtx) {
        self.profile.clear();
        let u = self.rhat;
        let end = exit_distance(self.centre, u, ctx.min, ctx.max);
        let start = 0.05;
        if end < 2.0 * start {
            return;
        }
        let n = if ctx.interacting { 48 } else { 120 };
        let (l0, l1) = (start.ln(), end.ln());
        for i in 0..n {
            let r = (l0 + (l1 - l0) * i as f64 / (n - 1) as f64).exp();
            let p = add(self.centre, scale(u, r));
            if ctx.source.near_wire(p, 0.01) {
                continue;
            }
            let s = match ctx.source.eh(p) {
                Some([e, h]) => {
                    let (em, hm) = (cmag(&e), cmag(&h));
                    Sample {
                        r,
                        er: em * r / self.beam_amp,
                        z: if hm > 0.0 { ETA0 * em / hm } else { f64::NAN },
                    }
                }
                None => Sample {
                    r,
                    er: ctx.source.scalar(p).norm() * r / self.beam_amp,
                    z: f64::NAN,
                },
            };
            if s.er.is_finite() && s.er > 0.0 {
                self.profile.push(s);
            }
        }
    }

    fn region_words(&self) -> String {
        let kr = TAU * self.r;
        match region(self.r, self.size) {
            Region::Reactive => "reactive near field".into(),
            Region::Radiating => "radiating near field (Fresnel)".into(),
            Region::Far if kr < 10.0 => "far field by 2D²/λ, but kr < 10".into(),
            Region::Far => "far field".into(),
        }
    }

    /// Arrow length in wavelengths.
    fn arrow_len(&self) -> f64 {
        (0.3 * self.half).clamp(0.8, 2.0)
    }

    fn db(x: f64) -> String {
        // below −180 dB is numerical dust
        if x > 1e-9 {
            format!("{} dB", fmt::fixed(20.0 * x.log10(), 1))
        } else {
            "−∞ dB".into()
        }
    }

    /// Readout rows for a vector field.
    fn vector_rows(&self, a: &Analysis, rows: &mut Vec<(String, String)>) {
        let far = self.beam_amp / self.r.max(1e-9);
        let clean = |x: f64| if x > 1e-9 * far { x } else { 0.0 };
        rows.push((
            "|E|".into(),
            format!(
                "{} · {} re beam far field",
                fmt::sig(clean(a.e_mag), 3),
                Self::db(a.e_mag / far)
            ),
        ));
        rows.push((
            "|η₀H|".into(),
            format!(
                "{} · {}",
                fmt::sig(clean(a.h_mag), 3),
                Self::db(a.h_mag / far)
            ),
        ));
        let lean = if a.z_ohm > 1.05 * ETA0 {
            " · E-dominated"
        } else if a.z_ohm < 0.95 * ETA0 {
            " · H-dominated"
        } else {
            ""
        };
        rows.push((
            "|E|/|H|".into(),
            format!("{} Ω (η₀ = 376.73){lean}", fmt::sig(a.z_ohm, 4)),
        ));
        rows.push((
            "E–H angle".into(),
            format!("{}°", fmt::fixed(a.angle_eh_deg, 1)),
        ));
        let what = if a.phase_deg < 10.0 {
            "power flows"
        } else if a.phase_deg > 60.0 {
            "energy mostly sloshes"
        } else {
            "part flows, part sloshes"
        };
        rows.push((
            "E–H phase".into(),
            format!("{}° · {what}", fmt::fixed(a.phase_deg, 1)),
        ));
        rows.push(("Polarisation".into(), a.polar.words()));
        let (full, across) = (a.polar.ar_db() > 40.0, a.polar_t.ar_db() > 40.0);
        if full != across {
            rows.push(("  across r̂ only".into(), a.polar_t.words()));
        }
        rows.push((
            "η₀|<S>|".into(),
            format!(
                "{} · {}° off radial",
                fmt::sig(norm(a.s), 3),
                fmt::fixed(a.off_radial_deg, 1)
            ),
        ));
        let sr2 = if self.dir_amp > 1e-3 * self.beam_amp {
            let far = 0.5 * self.dir_amp * self.dir_amp;
            format!(
                "{} × far value here",
                fmt::sig(norm(a.s) * self.r * self.r / far, 3)
            )
        } else {
            "far-field null this way".into()
        };
        rows.push(("|<S>|·r²".into(), sr2));
    }
}

/// Small 2-D plot frame with log x.
struct Axes {
    rect: Rect,
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
}

impl Axes {
    fn pos(&self, r: f64, y: f64) -> Pos2 {
        let tx = ((r.log10() - self.x0) / (self.x1 - self.x0)).clamp(0.0, 1.0) as f32;
        let ty = ((y - self.y0) / (self.y1 - self.y0)).clamp(0.0, 1.0) as f32;
        pos2(
            self.rect.left() + tx * self.rect.width(),
            self.rect.bottom() - ty * self.rect.height(),
        )
    }

    fn x(&self, r: f64) -> f32 {
        self.pos(r, self.y0).x
    }
}

fn text(p: &Painter, at: Pos2, s: &str, size: f32, c: Color32, anchor: Align2) {
    p.text(at, anchor, s, FontId::proportional(size), c);
}

/// Curve name away from its far end.
fn name_tag(p: &Painter, rect: Rect, end_high: bool, s: &str, c: Color32) {
    let (y, a) = if end_high {
        (rect.bottom() - 1.0, Align2::RIGHT_BOTTOM)
    } else {
        (rect.top() + 1.0, Align2::RIGHT_TOP)
    };
    text(p, pos2(rect.right() - 2.0, y), s, 10.0, c, a);
}

/// Short dashes between two points.
fn dashed(p: &Painter, a: Pos2, b: Pos2, c: Color32) {
    let n = ((b - a).length() / 5.0).max(1.0) as usize;
    for i in (0..n).step_by(2) {
        let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
        p.line_segment([a + (b - a) * t0, a + (b - a) * t1], Stroke::new(1.0, c));
    }
}

impl Probe {
    /// Inset: |E|·r and |E|/|H| along the ray.
    fn paint_inset(&self, p: &Painter, vp: Rect, pal: &Palette) {
        let w = (0.42 * vp.width())
            .clamp(200.0, INSET[0])
            .min(vp.width() - 20.0);
        let h = (0.3 * vp.height()).clamp(150.0, INSET[1]);
        // narrow views: inset would hide the scene
        if self.profile.len() < 4 || vp.width() < 430.0 || vp.height() < 380.0 {
            return;
        }
        // lift above the gizmo if narrow
        let lift = if vp.left() + 10.0 + w > vp.right() - 92.0 {
            98.0
        } else {
            36.0
        };
        let outer = Rect::from_min_size(pos2(vp.left() + 10.0, vp.bottom() - lift - h), vec2(w, h));
        let back = if pal.dark {
            Color32::from_rgb(16, 18, 24)
        } else {
            Color32::from_rgb(250, 250, 248)
        };
        p.rect_filled(outer, 5.0, back);
        p.rect_stroke(
            outer,
            5.0,
            Stroke::new(1.0, Palette::fade(pal.frame, 0.7)),
            StrokeKind::Inside,
        );
        text(
            p,
            outer.left_top() + vec2(7.0, 5.0),
            "along the ray",
            10.5,
            pal.weak,
            Align2::LEFT_TOP,
        );
        let first = self.profile[0].r;
        let last = self.profile[self.profile.len() - 1].r;
        let vector = self.profile.iter().any(|s| s.z.is_finite());
        let (l, r) = (outer.left() + 34.0, outer.right() - 9.0);
        let (top, bottom) = (outer.top() + 22.0, outer.bottom() - 17.0);
        let mid = 0.5 * (top + bottom);
        let r1 = if vector {
            Rect::from_x_y_ranges(l..=r, top..=mid - 5.0)
        } else {
            Rect::from_x_y_ranges(l..=r, top..=bottom)
        };
        let r2 = Rect::from_x_y_ranges(l..=r, mid + 7.0..=bottom);
        let panels: Vec<Rect> = if vector { vec![r1, r2] } else { vec![r1] };
        let grid = Stroke::new(1.0, Palette::fade(pal.frame, 0.35));
        // top: |E|·r in dB re beam
        let dbs: Vec<f64> = self.profile.iter().map(|s| 20.0 * s.er.log10()).collect();
        let hi = dbs.iter().cloned().fold(f64::MIN, f64::max).min(60.0);
        let lo = dbs.iter().cloned().fold(f64::MAX, f64::min).max(hi - 60.0);
        let (lo, hi) = pad_range(lo, hi, 20.0);
        let (x0, x1) = (first.log10(), last.log10());
        let a1 = Axes {
            rect: r1,
            x0,
            x1,
            y0: lo,
            y1: hi,
        };
        // decade grid and region limit
        for dec in [0.1, 1.0, 10.0] {
            if dec >= first && dec <= last {
                let x = a1.x(dec);
                for q in &panels {
                    p.line_segment([pos2(x, q.top()), pos2(x, q.bottom())], grid);
                }
                let s = format!("{} λ", fmt::automatic(|| fmt::sig(dec, 1)));
                text(
                    p,
                    pos2(x, bottom + 2.0),
                    &s,
                    9.5,
                    pal.weak,
                    Align2::CENTER_TOP,
                );
            }
        }
        let lim = reactive_limit(self.size);
        if lim > first && lim < last {
            let x = a1.x(lim);
            let c = Palette::fade(pal.bwd, 0.7);
            for q in &panels {
                dashed(p, pos2(x, q.top()), pos2(x, q.bottom()), c);
            }
            let s = if self.size < 0.2 {
                "λ/2π"
            } else {
                "reactive"
            };
            // the curve climbs: free corner differs
            let (y, a) = if lim < 1.0 {
                (r1.top() + 1.0, Align2::RIGHT_TOP)
            } else {
                (r1.bottom() - 13.0, Align2::RIGHT_BOTTOM)
            };
            text(p, pos2(x - 2.0, y), s, 9.0, pal.bwd, a);
        }
        for (y, a) in [(hi, Align2::RIGHT_TOP), (lo, Align2::RIGHT_BOTTOM)] {
            let at = pos2(l - 3.0, a1.pos(first, y).y);
            text(p, at, &fmt::fixed(y, 0), 9.0, pal.weak, a);
        }
        text(
            p,
            pos2(l - 3.0, r1.center().y),
            "dB",
            9.0,
            pal.weak,
            Align2::RIGHT_CENTER,
        );
        if lo < 0.0 && hi > 0.0 {
            let y = a1.pos(first, 0.0).y;
            p.line_segment([pos2(l, y), pos2(r, y)], grid);
        }
        let pts: Vec<Pos2> = self
            .profile
            .iter()
            .zip(&dbs)
            .map(|(s, db)| a1.pos(s.r, *db))
            .collect();
        p.add(EShape::line(pts, Stroke::new(1.6, pal.e)));
        let name = if vector { "|E|·r" } else { "|ψ|·r" };
        let high = *dbs.last().unwrap_or(&0.0) > 0.5 * (lo + hi);
        name_tag(p, r1, high, name, pal.e);
        // slope guides: |E| ∝ 1/r³, 1/r², 1/r
        if vector {
            for (from, to, slope, name) in [
                (0.05, 0.09f64, -40.0, "1/r³"),
                (0.25, 0.5, -20.0, "1/r²"),
                (2.0, 6.0, 0.0, "1/r"),
            ] {
                let to = to.min(last);
                let Some(i) = self.profile.iter().position(|s| s.r >= from) else {
                    continue;
                };
                let r0 = self.profile[i].r;
                if to < 1.6 * r0 {
                    continue;
                }
                let base = dbs[i] + 0.12 * (hi - lo);
                let end = base + slope * (to / r0).log10();
                let (pa, pb) = (a1.pos(r0, base), a1.pos(to, end));
                p.line_segment([pa, pb], Stroke::new(1.0, pal.weak));
                text(p, pa, name, 9.0, pal.weak, Align2::LEFT_BOTTOM);
            }
        }
        // bottom: wave impedance, log scale
        if vector {
            let zs = self
                .profile
                .iter()
                .map(|s| s.z)
                .filter(|z| z.is_finite() && *z > 0.0);
            let (zlo, zhi) = zs.fold((ETA0, ETA0), |(a, b), z| (a.min(z), b.max(z)));
            let (y0, y1) = pad_range(zlo.max(1.0).log10(), zhi.min(1e5).log10(), 0.6);
            let a2 = Axes {
                rect: r2,
                x0,
                x1,
                y0,
                y1,
            };
            let ye = a2.pos(first, ETA0.log10()).y;
            dashed(p, pos2(l, ye), pos2(r, ye), pal.weak);
            text(
                p,
                pos2(l - 3.0, ye),
                "η₀",
                9.5,
                pal.weak,
                Align2::RIGHT_CENTER,
            );
            for (y, a) in [(y1, Align2::RIGHT_TOP), (y0, Align2::RIGHT_BOTTOM)] {
                let at = pos2(l - 3.0, a2.pos(first, y).y);
                // skip labels that crowd η₀
                if (at.y - ye).abs() > 10.0 {
                    text(
                        p,
                        at,
                        &fmt::automatic(|| fmt::sig(10f64.powf(y), 2)),
                        9.0,
                        pal.weak,
                        a,
                    );
                }
            }
            let mut run: Vec<Pos2> = Vec::new();
            for s in &self.profile {
                if s.z.is_finite() && s.z > 0.0 {
                    run.push(a2.pos(s.r, s.z.log10()));
                } else if !run.is_empty() {
                    p.add(EShape::line(
                        std::mem::take(&mut run),
                        Stroke::new(1.6, pal.h),
                    ));
                }
            }
            p.add(EShape::line(run, Stroke::new(1.6, pal.h)));
            let up = a2.pos(last, ETA0.log10()).y < r2.center().y;
            name_tag(p, r2, up, "|E|/|H|, Ω", pal.h);
        }
        // probe marker
        if self.r >= first && self.r <= last {
            let x = a1.x(self.r);
            let bot = panels.last().map_or(r1.bottom(), |q| q.bottom());
            p.line_segment(
                [pos2(x, r1.top()), pos2(x, bot)],
                Stroke::new(1.4, pal.mark),
            );
            let (at, a) = if x > outer.left() + 110.0 {
                (pos2(x, r1.top() - 2.0), Align2::CENTER_BOTTOM)
            } else {
                (pos2(x + 3.0, r1.top()), Align2::LEFT_TOP)
            };
            text(p, at, "probe", 9.5, pal.mark, a);
        }
    }
}

/// Grow a range to at least `span`.
fn pad_range(lo: f64, hi: f64, span: f64) -> (f64, f64) {
    let (lo, hi) = if lo.is_finite() && hi.is_finite() && hi >= lo {
        (lo, hi)
    } else {
        (0.0, span)
    };
    if hi - lo >= span {
        return (lo - 0.05 * (hi - lo), hi + 0.05 * (hi - lo));
    }
    let m = 0.5 * (lo + hi);
    (m - 0.5 * span, m + 0.5 * span)
}

impl Probe {
    fn draw_items(&self, scene: &mut Scene, ctx: &LayerCtx, t: f64) {
        let pal = &ctx.pal;
        let p = V3::from_f64(self.at);
        let c = V3::from_f64(self.centre);
        let halo = Palette::fade(pal.bg, 0.75);
        seg_line(scene, c, p, 0.2, 1.3, Palette::fade(pal.mark, 0.8));
        if self.r > 0.15 {
            let text = format!("r = {} λ", fmt::fixed(self.r, 2));
            scene.label_ex(
                c.lerp(p, 0.5),
                text,
                11.0,
                pal.mark,
                Align2::LEFT_BOTTOM,
                Some(halo),
                true,
            );
        }
        let rad = (0.006 * self.half).max(0.03) as f32;
        scene.point(p, 9.0, Palette::fade(pal.mark, 0.25));
        sphere(scene, p, rad, pal.mark);
        let Reading::Vector { e, h, a } = &self.reading else {
            return;
        };
        let len = self.arrow_len();
        let peak = norm(ellipse(e).0).max(norm(ellipse(h).0));
        if peak <= 0.0 {
            return;
        }
        let k = len / peak;
        let phase = TAU * t;
        let tip = |v: R3| V3::from_f64(add(self.at, scale(v, k)));
        let r_arrow = (0.022 * len) as f32;
        // E ellipse over one period
        let pts: Vec<V3> = (0..=48)
            .map(|i| tip(at_phase(e, TAU * i as f64 / 48.0)))
            .collect();
        scene.polyline(&pts, 1.4, Palette::fade(pal.e, 0.75));
        for (v, col, name) in [(e, pal.e, "E"), (h, pal.h, "η₀H")] {
            let now = at_phase(v, phase);
            if norm(now) * k > 0.02 {
                let end = tip(now);
                arrow(scene, p, end, r_arrow, col);
                let lab = tip(scale(now, 1.0 + 0.12 * len / (norm(now) * k)));
                scene.label_ex(
                    lab,
                    name.into(),
                    12.0,
                    col,
                    Align2::CENTER_CENTER,
                    Some(halo),
                    true,
                );
            }
        }
        if let Some(u) = unit(a.s) {
            let end = V3::from_f64(add(self.at, scale(u, 0.85 * len)));
            arrow(scene, p, end, 1.3 * r_arrow, pal.fwd);
            let lab = V3::from_f64(add(self.at, scale(u, 0.85 * len + 0.18)));
            scene.label_ex(
                lab,
                "<S>".into(),
                12.0,
                pal.fwd,
                Align2::CENTER_CENTER,
                Some(halo),
                true,
            );
        }
    }
}

impl Layer for Probe {
    fn name(&self) -> &'static str {
        "Probe"
    }

    fn enabled(&self) -> bool {
        self.on
    }

    fn set_enabled(&mut self, on: bool) {
        self.on = on;
    }

    fn controls(&mut self, ui: &mut Ui, ctx: &LayerCtx) -> bool {
        let small = |s: &str| egui::RichText::new(s).weak().small();
        ui.label(small(
            "E, η₀H and mean power flow <S> at one point; numbers in the Readout.",
        ));
        self.survey(ctx);
        let before = self.offset;
        let mut off = self.offset.unwrap_or_else(|| self.preset_beam(1.5));
        let h = ctx.half;
        for (i, name) in ["Δx", "Δy", "Δz"].iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(*name);
                ui.add(
                    Slider::new(&mut off[i], -2.0 * h..=2.0 * h)
                        .clamping(egui::SliderClamping::Edits)
                        .fixed_decimals(2)
                        .suffix(" λ"),
                )
                .on_hover_text("From the emitter centre");
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Beam, 3 λ")
                .on_hover_text("On the main beam, 3 λ out")
                .clicked()
            {
                off = self.preset_beam(3.0);
            }
            if ui
                .button("Next to wire")
                .on_hover_text("0.1 λ beside the middle element")
                .clicked()
            {
                off = self.preset_wire(ctx.emitter);
            }
            if ui
                .button("1 λ broadside")
                .on_hover_text("1 λ out, across the wire")
                .clicked()
            {
                off = scale(self.broadside(), 1.0);
            }
        });
        ui.checkbox(&mut self.inset, "Inset: along the ray")
            .on_hover_text("|E|·r and |E|/|H| from the emitter out; needs a wide view");
        if ctx.source.eh(ctx.emitter).is_none() {
            ui.label(small("Isotropic: scalar wave only, no E or H vectors."));
        }
        self.offset = Some(off);
        self.offset != before
    }

    fn rebuild(&mut self, ctx: &LayerCtx) {
        self.survey(ctx);
        self.half = ctx.half;
        self.wavelength_m = ctx.wavelength_m;
        let off = self.offset.unwrap_or_else(|| self.preset_beam(1.5));
        self.offset = Some(off);
        let c = ctx.emitter;
        let p = [0, 1, 2].map(|i| (c[i] + off[i]).clamp(ctx.min[i], ctx.max[i]));
        self.at = p;
        self.centre = c;
        let d = sub(p, c);
        self.r = norm(d);
        self.rhat = unit(d).unwrap_or(self.beam);
        self.dir_amp = far_amp(ctx.source, c, self.rhat);
        self.reading = Self::reading_at(ctx, p, self.rhat, self.axis);
        self.build_profile(ctx);
    }

    fn overlay(&self, painter: &Painter, ctx: &LayerCtx) {
        if self.inset && !matches!(self.reading, Reading::None) {
            self.paint_inset(painter, ctx.camera.viewport(), &ctx.pal);
        }
    }

    fn draw(&self, scene: &mut Scene, ctx: &LayerCtx, t: f64) {
        if matches!(self.reading, Reading::None) {
            return;
        }
        // win ties with slices through the probe
        let bias = scene.depth_bias;
        scene.depth_bias = bias + 0.25;
        self.draw_items(scene, ctx, t);
        scene.depth_bias = bias;
    }

    fn readout(&self, _ctx: &LayerCtx) -> Vec<(String, String)> {
        let mut rows = Vec::new();
        if matches!(self.reading, Reading::None) {
            return rows;
        }
        let kr = TAU * self.r;
        rows.push((
            "Probe r".into(),
            format!(
                "{} λ = {} · kr = {}",
                fmt::fixed(self.r, 3),
                fmt::metres(self.r * self.wavelength_m),
                fmt::fixed(kr, 2)
            ),
        ));
        rows.push(("Probe region".into(), self.region_words()));
        match &self.reading {
            Reading::None => {}
            Reading::Wire => rows.push(("Probe".into(), "on a conductor: field undefined".into())),
            Reading::Scalar(psi) => {
                rows.push(("|ψ|".into(), fmt::sig(psi.norm(), 4)));
                rows.push((
                    "∠ψ".into(),
                    format!("{}°", fmt::fixed(psi.arg().to_degrees(), 1)),
                ));
                rows.push(("|ψ|·r".into(), fmt::sig(psi.norm() * self.r, 4)));
                rows.push((
                    "No vectors".into(),
                    "isotropic: scalar model, so no E, H, S".into(),
                ));
            }
            Reading::Vector { a, .. } => self.vector_rows(a, &mut rows),
        }
        rows.push((
            "Probe units".into(),
            "far field: |E|·r = F(θ), r in λ".into(),
        ));
        rows
    }

    fn caption(&self) -> Option<String> {
        match &self.reading {
            Reading::Vector { a, .. } => {
                Some(format!("probe |E|/|H| = {} Ω", fmt::fixed(a.z_ohm, 0)))
            }
            Reading::Scalar(_) => Some(format!("probe r = {} λ", fmt::fixed(self.r, 2))),
            _ => None,
        }
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Pose;
    use crate::source::{make_source, ExactSource};
    use lab_ui::scene3d::Camera;
    use rf_core::{Antenna, ArrayAxis, Element, LinearArray, Taper};

    fn at(src: &ExactSource, p: R3) -> Analysis {
        let [e, h] = src.eh(p).unwrap();
        analyse(&e, &h, unit(p).unwrap(), [0.0, 0.0, 1.0])
    }

    #[test]
    fn hertzian_kr_one_is_eta_over_root2() {
        let src = ExactSource::new(&Antenna::single(Element::Hertzian), &Pose::default());
        let a = at(&src, [1.0 / TAU, 0.0, 0.0]);
        let want = ETA0 / 2f64.sqrt();
        assert!((a.z_ohm - want).abs() < 1e-6 * want, "{}", a.z_ohm);
        assert!((want - 266.4).abs() < 0.05);
        // E leads H by 45° there
        assert!((a.phase_deg - 45.0).abs() < 1e-6, "{}", a.phase_deg);
        assert!((a.angle_eh_deg - 90.0).abs() < 1e-6);
    }

    #[test]
    fn hertzian_far_field_is_plane_wave() {
        let src = ExactSource::new(&Antenna::single(Element::Hertzian), &Pose::default());
        let t = 60f64.to_radians();
        let r = 200.0;
        let p = [r * t.sin(), 0.0, r * t.cos()];
        let a = at(&src, p);
        assert!((a.z_ohm - ETA0).abs() < 1e-3 * ETA0, "{}", a.z_ohm);
        assert!((a.angle_eh_deg - 90.0).abs() < 0.1);
        assert!(a.off_radial_deg < 0.1, "E×H outward");
        assert!(a.phase_deg < 0.5);
        assert!(a.polar.ar_db() > 40.0, "linear far out");
        let [e, _] = src.eh(p).unwrap();
        let radial = (0..3).map(|k| e[k] * unit(p).unwrap()[k]).sum::<C64>();
        assert!(radial.norm() < 1e-2 * cmag(&e), "E ⟂ r̂");
    }

    #[test]
    fn reactive_field_sloshes_and_is_e_dominated() {
        let src = ExactSource::new(&Antenna::single(Element::Hertzian), &Pose::default());
        let a = at(&src, [0.1 / TAU, 0.0, 0.0]);
        assert!(a.phase_deg > 89.0, "{}", a.phase_deg);
        assert!(a.z_ohm > 5.0 * ETA0);
        // off broadside: E_r, E_θ in quadrature
        let b = at(&src, [0.15, 0.0, 0.15]);
        assert!(b.polar.ar_db() < 40.0, "elliptical near field");
    }

    #[test]
    fn half_wave_far_field_linear() {
        let ant = Antenna::single(Element::Dipole { len_wl: 0.5 });
        let src = ExactSource::new(&ant, &Pose::default());
        for th in [20f64, 50.0, 90.0, 130.0] {
            let t = th.to_radians();
            let a = at(&src, [80.0 * t.sin(), 30.0 * t.sin(), 80.0 * t.cos()]);
            assert!(a.polar_t.ar_db() > 40.0, "{th}");
            assert!(a.polar_t.tilt_deg < 0.5, "E along θ̂ at {th}");
        }
    }

    #[test]
    fn circular_sense_follows_ieee() {
        let one = C64::new(1.0, 0.0);
        let j = C64::new(0.0, 1.0);
        let z = C64::new(0.0, 0.0);
        // x̂ − jŷ toward +z: right-hand
        let p = Polar::of(&[one, -j, z], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        assert!(p.ar < 1.0001 && p.sense > 0.0);
        let p = Polar::of(&[one, j, z], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]);
        assert!(p.sense < 0.0);
        let p = Polar::of(&[one * 2.0, j, z], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]);
        assert!((p.ar - 2.0).abs() < 1e-9 && (p.tilt_deg - 90.0).abs() < 1e-9);
    }

    #[test]
    fn regions_match_tab_thresholds() {
        // Hertzian: D = 0
        assert_eq!(region(0.1, 0.0), Region::Reactive);
        assert_eq!(region(0.2, 0.0), Region::Far);
        // 8 half-wave array: D ≈ 3.54 λ
        let d = 3.5f64.hypot(0.5);
        assert!((reactive_limit(d) - 0.62 * d.powf(1.5)).abs() < 1e-12);
        assert_eq!(region(3.0, d), Region::Reactive);
        assert_eq!(region(10.0, d), Region::Radiating);
        assert_eq!(region(26.0, d), Region::Far);
    }

    fn ctx_for<'a>(src: &'a dyn FieldSource, cam: &'a Camera) -> LayerCtx<'a> {
        LayerCtx {
            source: src,
            half: 4.0,
            min: [-4.0; 3],
            max: [4.0; 3],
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

    #[test]
    fn beam_scan_and_far_amplitude() {
        let ant = Antenna {
            element: Element::Hertzian,
            array: LinearArray {
                n: 2,
                spacing_wl: 0.25,
                phase: -std::f64::consts::FRAC_PI_2,
                axis: ArrayAxis::X,
                taper: Taper::Uniform,
            },
        };
        let src = make_source(&ant, &Pose::default());
        let (beam, amp) = scan_beam(src.as_ref(), [0.0; 3]);
        assert!(beam[0] > 0.999, "cardioid beam +x: {beam:?}");
        // weights sum to one
        assert!((amp - 1.0).abs() < 1e-3);
        // scalar far value equals vector |E|·r
        let half = make_source(
            &Antenna::single(Element::Dipole { len_wl: 0.5 }),
            &Pose::default(),
        );
        let u = dir(1.0, 0.4);
        let [e, _] = half.eh(scale(u, 300.0)).unwrap();
        let f = far_amp(half.as_ref(), [0.0; 3], u);
        assert!((cmag(&e) * 300.0 - f).abs() < 1e-3 * f);
    }

    #[test]
    fn rebuild_readout_and_isotropic() {
        let cam = Camera::new(V3::ZERO, 0.0, 0.3, 10.0);
        let src = make_source(
            &Antenna::single(Element::Dipole { len_wl: 0.5 }),
            &Pose::default(),
        );
        let ctx = ctx_for(src.as_ref(), &cam);
        let mut p = Probe::default();
        p.rebuild(&ctx);
        assert!((p.r - 1.5).abs() < 1e-9 && p.rhat[0] > 0.999);
        assert!(p.profile.len() > 100);
        let rows = p.readout(&ctx);
        assert!(rows.iter().any(|(k, _)| k == "|E|/|H|"));
        // far along the ray: Z → η₀
        let last = p.profile.last().unwrap();
        assert!((last.z - ETA0).abs() < 0.05 * ETA0, "{}", last.z);
        let mut scene = Scene::new(cam);
        p.draw(&mut scene, &ctx, 0.2);
        assert!(!scene.is_empty());

        let iso = make_source(&Antenna::single(Element::Isotropic), &Pose::default());
        let ctx = ctx_for(iso.as_ref(), &cam);
        let mut q = Probe::default();
        q.rebuild(&ctx);
        let rows = q.readout(&ctx);
        assert!(rows.iter().any(|(k, _)| k == "|ψ|"));
        assert!(!rows.iter().any(|(k, _)| k == "|E|/|H|"));
        let psi_r = rows.iter().find(|(k, _)| k == "|ψ|·r").unwrap();
        assert_eq!(psi_r.1, "1.000");
    }

    #[test]
    fn presets_and_wire() {
        let cam = Camera::new(V3::ZERO, 0.0, 0.3, 10.0);
        let src = make_source(
            &Antenna::single(Element::Dipole { len_wl: 0.5 }),
            &Pose::default(),
        );
        let ctx = ctx_for(src.as_ref(), &cam);
        let mut p = Probe::default();
        p.survey(&ctx);
        let w = p.preset_wire(ctx.emitter);
        assert!((norm(w) - 0.1).abs() < 1e-9);
        // next to the wire: H-dominated
        p.offset = Some(w);
        p.rebuild(&ctx);
        let Reading::Vector { a, .. } = p.reading else {
            panic!("vector expected")
        };
        assert!(a.z_ohm < ETA0, "{}", a.z_ohm);
        // inside the wire: no numbers
        p.offset = Some([0.0, 0.0, 0.1]);
        p.rebuild(&ctx);
        assert!(matches!(p.reading, Reading::Wire));
    }

    #[test]
    fn helpers() {
        assert!(
            (exit_distance([0.0; 3], [1.0, 0.0, 0.0], [-4.0; 3], [4.0; 3]) - 4.0).abs() < 1e-12
        );
        let (lo, hi) = pad_range(-3.0, 3.0, 20.0);
        assert!((hi - lo - 20.0).abs() < 1e-12);
        let size = size_wl(
            make_source(
                &Antenna::single(Element::Dipole { len_wl: 0.5 }),
                &Pose::default(),
            )
            .as_ref(),
        );
        assert!((size - 0.5).abs() < 1e-12);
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
        let mut p = Probe::default();
        let t0 = std::time::Instant::now();
        p.rebuild(&ctx);
        let first = t0.elapsed().as_secs_f64() * 1e3;
        p.offset = Some([1.0, 1.0, 0.0]);
        let t1 = std::time::Instant::now();
        p.rebuild(&ctx);
        let again = t1.elapsed().as_secs_f64() * 1e3;
        let mut scene = Scene::new(cam);
        let t2 = std::time::Instant::now();
        p.draw(&mut scene, &ctx, 0.3);
        let frame = t2.elapsed().as_secs_f64() * 1e3;
        println!("probe first {first:.1} ms, move {again:.1} ms, draw {frame:.2} ms");
    }
}
