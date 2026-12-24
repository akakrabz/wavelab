//! Beam figures measured on the computed field.

use std::f64::consts::{FRAC_PI_2, PI};

use crate::{
    db, norm, spl_db, sub, unit, ArraySpec, Beam, Drive, Law, Layout, Medium, Propagator, V3,
};

/// Half amplitude, −6.02 dB.
pub const HALF: f64 = 0.5;

/// Peak and level crossings along a line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Span {
    /// Offset of the nearest maximum, metres.
    pub peak: f64,
    /// Pressure amplitude there, Pa.
    pub amp: f64,
    /// Crossings; None: beyond the search.
    pub lo: Option<f64>,
    pub hi: Option<f64>,
}

impl Span {
    pub fn width(&self) -> Option<f64> {
        Some(self.hi? - self.lo?)
    }
}

fn along(from: V3, dir: V3, s: f64) -> V3 {
    std::array::from_fn(|c| from[c] + s * dir[c])
}

/// Golden-section maximum between a and b.
fn golden(f: &impl Fn(f64) -> f64, mut a: f64, mut b: f64) -> (f64, f64) {
    const G: f64 = 0.618_033_988_749_895;
    let (mut x, mut y) = (b - G * (b - a), a + G * (b - a));
    let (mut fx, mut fy) = (f(x), f(y));
    for _ in 0..24 {
        if fx > fy {
            (b, y, fy) = (y, x, fx);
            x = b - G * (b - a);
            fx = f(x);
        } else {
            (a, x, fx) = (x, y, fy);
            y = a + G * (b - a);
            fy = f(y);
        }
    }
    if fx > fy {
        (x, fx)
    } else {
        (y, fy)
    }
}

/// Walk uphill from 0 to a maximum.
fn climb(f: &impl Fn(f64) -> f64, step: f64, reach: f64) -> (f64, f64) {
    let (here, up, down) = (f(0.0), f(step), f(-step));
    let dir = match (up > here, down > here) {
        (false, false) => return golden(f, -step, step),
        (true, false) => step,
        (false, true) => -step,
        _ if up >= down => step,
        _ => -step,
    };
    let (mut s, mut best) = (dir, up.max(down));
    while s.abs() < reach {
        let next = f(s + dir);
        if next <= best {
            break;
        }
        (s, best) = (s + dir, next);
    }
    golden(f, s - step, s + step)
}

/// Amplitude, zero next to the array.
///
/// The simple model fails there.
fn level(beam: &Beam, p: V3) -> Option<f64> {
    (p[2] > 0.25 * beam.wavelength()).then(|| beam.pressure(p).norm())
}

/// Nearest maximum and its `ratio` crossings.
///
/// `dir` is a unit vector.
pub fn span(beam: &Beam, from: V3, dir: V3, ratio: f64, reach: f64) -> Span {
    let step = beam.wavelength() / 12.0;
    let f = |s: f64| level(beam, along(from, dir, s)).unwrap_or(0.0);
    let (peak, amp) = climb(&f, step, reach);
    let want = ratio * amp;
    let side = |sign: f64| {
        // steps grow with distance
        let (mut inner, mut stride) = (0.0, step);
        while inner < reach {
            let outer = inner + stride;
            let here = level(beam, along(from, dir, peak + sign * outer))?;
            if here <= want {
                let (mut a, mut b) = (inner, outer);
                for _ in 0..24 {
                    let m = 0.5 * (a + b);
                    if f(peak + sign * m) > want {
                        a = m;
                    } else {
                        b = m;
                    }
                }
                return Some(peak + sign * 0.5 * (a + b));
            }
            inner = outer;
            stride = (0.1 * inner).clamp(step, 6.0 * step);
        }
        None
    };
    Span {
        peak,
        amp,
        lo: side(-1.0),
        hi: side(1.0),
    }
}

/// Pressure maximum nearest to a point.
///
/// Climbs along x, y and the beam.
pub fn peak_near(beam: &Beam, from: V3, axis: V3) -> (V3, f64) {
    let lam = beam.wavelength();
    let (mut p, mut amp) = (from, 0.0);
    for round in 0..4 {
        let before = p;
        let step = lam / if round == 0 { 12.0 } else { 40.0 };
        for dir in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], axis] {
            let f = |s: f64| level(beam, along(p, dir, s)).unwrap_or(0.0);
            let (s, a) = climb(&f, step, 20.0 * lam);
            (p, amp) = (along(p, dir, s), a);
        }
        if norm(sub(p, before)) < 1e-3 * lam {
            break;
        }
    }
    (p, amp)
}

/// Directional cut through the array axis.
#[derive(Clone, Debug, Default)]
pub struct Cut {
    /// Azimuth of the cut plane, rad.
    pub phi: f64,
    /// Arc radius; None: far field.
    pub range: Option<f64>,
    /// Signed angle from the axis, rad.
    pub theta: Vec<f64>,
    /// Pa on an arc, else Pa·m.
    pub amp: Vec<f64>,
}

/// One local maximum of a pattern.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lobe {
    /// Signed angle from the axis, rad.
    pub theta: f64,
    pub amp: f64,
    /// Relative to the main lobe.
    pub db: f64,
}

/// Level towards `u`, arc or far.
fn towards(beam: &Beam, u: V3, range: Option<f64>) -> f64 {
    let u = [u[0], u[1], u[2].max(0.0)];
    match range {
        Some(r) => beam.pressure(u.map(|x| x * r)).norm(),
        None => beam.far(u).norm(),
    }
}

/// End angle of a cut.
///
/// Arcs stop λ/2 above the array.
fn cut_end(beam: &Beam, range: Option<f64>) -> f64 {
    match range {
        Some(r) => (0.5 * beam.wavelength() / r).min(1.0).acos(),
        None => FRAC_PI_2,
    }
}

/// Pattern in the plane at azimuth `phi`.
pub fn cut(beam: &Beam, phi: f64, range: Option<f64>, n: usize) -> Cut {
    let end = cut_end(beam, range);
    let n = n.max(3);
    let theta: Vec<f64> = (0..n)
        .map(|i| end * (2.0 * i as f64 / (n - 1) as f64 - 1.0))
        .collect();
    let amp = theta
        .iter()
        .map(|t| towards(beam, unit(*t, phi), range))
        .collect();
    Cut {
        phi,
        range,
        theta,
        amp,
    }
}

/// Points that resolve every lobe.
pub fn cut_points(beam: &Beam) -> usize {
    let lobes = 2.0 * beam.aperture() / beam.wavelength();
    ((8.0 * lobes) as usize).clamp(90, 2000) | 1
}

/// Local maxima of a cut, loudest first.
pub fn lobes(beam: &Beam, cut: &Cut) -> Vec<Lobe> {
    let (t, a) = (&cut.theta, &cut.amp);
    let last = a.len().saturating_sub(1);
    let f = |x: f64| towards(beam, unit(x, cut.phi), cut.range);
    let mut out: Vec<Lobe> = (0..a.len())
        .filter(|&i| (i == 0 || a[i] >= a[i - 1]) && (i == last || a[i] > a[i + 1]))
        .map(|i| {
            let (theta, amp) = golden(&f, t[i.saturating_sub(1)], t[(i + 1).min(last)]);
            Lobe {
                theta,
                amp,
                db: 0.0,
            }
        })
        .collect();
    out.sort_by(|p, q| q.amp.total_cmp(&p.amp));
    let top = out.first().map_or(1.0, |l| l.amp);
    for l in &mut out {
        l.db = db(l.amp / top);
    }
    out
}

/// What the array does, measured.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// Target, or the natural focus without one.
    pub at: V3,
    /// Pressure amplitude there, Pa.
    pub amp: f64,
    /// dB SPL, rms re 20 µPa.
    pub spl: f64,
    /// Pressure over one average element's.
    pub gain: f64,
    /// Share of the perfect in-phase sum.
    pub efficiency: f64,
    /// Nearest pressure maximum.
    ///
    /// Often before the target; traps: the wall.
    pub peak: V3,
    pub peak_amp: f64,
    /// −6 dB spans through the target.
    pub width_x: Span,
    pub width_y: Span,
    /// The same along the beam.
    pub depth: Span,
    /// Arc or far cut through the beam.
    pub cut: Cut,
    pub main: Lobe,
    /// Loudest other lobe in the cut.
    pub side: Option<Lobe>,
}

/// Distance of a flat array's last maximum.
pub fn natural_focus(beam: &Beam) -> f64 {
    (beam.aperture().powi(2) / (4.0 * beam.wavelength())).max(beam.wavelength())
}

pub fn report(beam: &Beam, law: &Law) -> Report {
    let dir = law.direction();
    let at = law
        .target()
        .unwrap_or_else(|| along([0.0; 3], dir, natural_focus(beam)));
    let amp = beam.pressure(at).norm();
    let whole = beam.coherent(at).max(1e-30);
    let on = beam.weights.iter().filter(|w| w.norm_sqr() > 0.0).count();
    let (peak, peak_amp) = peak_near(beam, at, dir);
    let lam = beam.wavelength();
    let (wide, deep) = (40.0 * lam, (3.0 * norm(at)).max(60.0 * lam));
    let range = law.target().map(norm);
    let cut = cut(beam, dir[1].atan2(dir[0]), range, cut_points(beam));
    let found = lobes(beam, &cut);
    Report {
        at,
        amp,
        spl: spl_db(amp),
        gain: amp * on as f64 / whole,
        efficiency: amp / whole,
        peak,
        peak_amp,
        width_x: span(beam, at, [1.0, 0.0, 0.0], HALF, wide),
        width_y: span(beam, at, [0.0, 1.0, 0.0], HALF, wide),
        depth: span(beam, at, dir, HALF, deep),
        cut,
        main: found.first().copied().unwrap_or_default(),
        side: found.get(1).copied(),
    }
}

/// Loudest lobe anywhere but the main one.
///
/// Whole hemisphere: direction and dB.
pub fn loudest_side_lobe(beam: &Beam, range: Option<f64>) -> Option<(V3, f64)> {
    let lam = beam.wavelength();
    let n = ((6.0 * beam.aperture() / lam) as usize).clamp(31, 181) | 1;
    let end = cut_end(beam, range).sin();
    // direction cosines on a square grid
    let axis = |i: usize| end * (2.0 * i as f64 / (n - 1) as f64 - 1.0);
    let lift = |u: f64, v: f64| {
        let inside = u.hypot(v) <= end + 1e-12;
        inside.then(|| [u, v, (1.0 - u * u - v * v).max(0.0).sqrt()])
    };
    let dirs: Vec<(usize, V3)> = (0..n * n)
        .filter_map(|i| Some((i, lift(axis(i % n), axis(i / n))?)))
        .collect();
    let mut map = vec![0.0f32; n * n];
    if let Some(r) = range {
        let (mut prop, mut out) = (Propagator::default(), Vec::new());
        // small batches bound the memory
        for part in dirs.chunks(4096) {
            let pts: Vec<V3> = part.iter().map(|(_, u)| u.map(|x| x * r)).collect();
            prop.set_points(beam, &pts);
            prop.sum_abs(&beam.weights, &mut out);
            for ((i, _), a) in part.iter().zip(&out) {
                map[*i] = *a;
            }
        }
    } else {
        for (i, u) in &dirs {
            map[*i] = beam.far(*u).norm() as f32;
        }
    }
    let top = |i: usize| {
        let (x, y) = (i % n, i / n);
        let near = |c: usize| c.saturating_sub(1)..=(c + 1).min(n - 1);
        map[i] > 0.0 && near(y).all(|b| near(x).all(|a| map[b * n + a] <= map[i]))
    };
    let mut peaks: Vec<usize> = (0..n * n).filter(|&i| top(i)).collect();
    peaks.sort_by(|&a, &b| map[b].total_cmp(&map[a]));
    let cell = 2.0 * end / (n - 1) as f64;
    let look = |c: [f64; 2]| lift(c[0], c[1]).map_or(0.0, |u| towards(beam, u, range));
    let refine = |i: usize| {
        let mut c = [axis(i % n), axis(i / n)];
        let mut best = look(c);
        for d in [0, 1, 0, 1] {
            let moved = |s: f64| {
                let mut q = c;
                q[d] += s;
                q
            };
            let (s, a) = golden(&|s| look(moved(s)), -cell, cell);
            if a > best {
                (c, best) = (moved(s), a);
            }
        }
        (c, best)
    };
    let mut found: Vec<([f64; 2], f64)> = peaks.iter().take(12).map(|&i| refine(i)).collect();
    // refining can swap near-equal lobes
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (main, loud) = *found.first()?;
    let apart = 0.6 * lam / beam.aperture();
    let (c, a) = *found
        .iter()
        .find(|(c, _)| (c[0] - main[0]).hypot(c[1] - main[1]) > apart)?;
    Some((lift(c[0], c[1])?, db(a / loud)))
}

/// A repeat of the main beam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GratingLobe {
    /// Unit vector.
    pub dir: V3,
    /// Relative to the main beam.
    pub db: f64,
}

/// Shifts of the direction cosines between repeats.
fn lattice(spec: &ArraySpec, medium: &Medium) -> Vec<[f64; 2]> {
    let g = medium.wavelength(spec.freq_hz) / spec.spacing();
    // orders covering ±2, the lowest dozen
    let top = (2.0 / g).ceil().min(11.0) as i32 + 1;
    let (tx, ty, hex) = match spec.layout {
        Layout::Line { n } => (n > 1, false, false),
        Layout::Grid { nx, ny } => (nx > 1, ny > 1, false),
        Layout::Hex { rings } => (rings > 0, rings > 0, true),
        Layout::Spiral { .. } => (false, false, false),
    };
    let orders = |on: bool| if on { -top..=top } else { 0..=0 };
    orders(tx)
        .flat_map(|m| orders(ty).map(move |n| (m, n)))
        .filter(|mn| *mn != (0, 0))
        .map(|(m, n)| {
            let (m, n) = (m as f64, n as f64);
            if hex {
                [g * m, g * (2.0 * n - m) / 3f64.sqrt()]
            } else {
                [g * m, g * n]
            }
        })
        .collect()
}

/// Grating lobes when steered, loudest first.
///
/// sin θ + mλ/d, times element directivity.
pub fn grating_lobes(spec: &ArraySpec, medium: &Medium, theta: f64, phi: f64) -> Vec<GratingLobe> {
    let ka = 2.0 * PI * spec.radius / medium.wavelength(spec.freq_hz);
    let main = unit(theta, phi);
    let own = crate::piston(ka * theta.sin()).abs().max(1e-30);
    let mut out: Vec<GratingLobe> = lattice(spec, medium)
        .into_iter()
        .filter_map(|[du, dv]| {
            let (u, v) = (main[0] + du, main[1] + dv);
            let s = u.hypot(v);
            (s <= 1.0).then(|| GratingLobe {
                dir: [u, v, (1.0 - s * s).max(0.0).sqrt()],
                db: db(crate::piston(ka * s).abs() / own),
            })
        })
        .collect();
    out.sort_by(|a, b| b.db.total_cmp(&a.db));
    out
}

/// Loudest grating lobe over all azimuths.
pub fn worst_grating(spec: &ArraySpec, medium: &Medium, theta: f64) -> Option<GratingLobe> {
    // lattices repeat every 180°
    (0..36)
        .filter_map(|i| {
            let phi = PI * i as f64 / 36.0;
            grating_lobes(spec, medium, theta, phi).first().copied()
        })
        .max_by(|a, b| a.db.total_cmp(&b.db))
}

/// Largest steer keeping grating lobes below.
///
/// `limit_db`: relative to the main beam.
pub fn usable_angle(spec: &ArraySpec, medium: &Medium, limit_db: f64) -> f64 {
    let bad = |t: f64| worst_grating(spec, medium, t).is_some_and(|g| g.db > limit_db);
    let step = 1f64.to_radians();
    let Some(first) = (0..90).find(|i| bad(*i as f64 * step)) else {
        return FRAC_PI_2;
    };
    if first == 0 {
        return 0.0;
    }
    let (mut a, mut b) = ((first - 1) as f64 * step, first as f64 * step);
    for _ in 0..12 {
        let m = 0.5 * (a + b);
        if bad(m) {
            b = m;
        } else {
            a = m;
        }
    }
    a
}

/// When steering lets a grating lobe in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Onset {
    /// Not at any angle.
    Never,
    /// Even straight ahead.
    Always,
    /// Beyond this angle, worst azimuth, rad.
    Above(f64),
}

/// sin θ = shift − 1.
///
/// Shift: λ/d; hexagonal 1.1547·λ/d.
pub fn grating_onset(spec: &ArraySpec, medium: &Medium) -> Onset {
    let shift = lattice(spec, medium)
        .iter()
        .map(|s| s[0].hypot(s[1]))
        .fold(f64::MAX, f64::min);
    match shift {
        s if s >= 2.0 => Onset::Never,
        s if s <= 1.0 => Onset::Always,
        s => Onset::Above((s - 1.0).asin()),
    }
}

/// Array focused at a point.
pub fn focused(spec: &ArraySpec, medium: &Medium, at: V3) -> Beam {
    focused_with(spec, medium, at, |d| d)
}

fn focused_with(
    spec: &ArraySpec,
    medium: &Medium,
    at: V3,
    change: impl FnOnce(Drive) -> Drive,
) -> Beam {
    let k = 2.0 * PI / medium.wavelength(spec.freq_hz);
    let drive = change(Law::Focus { at }.drive(&spec.positions(), k));
    Beam::new(spec, medium, &drive)
}

/// Focus pressure against straight ahead, dB.
///
/// Same distance; negative is weaker.
pub fn steering_loss_db(spec: &ArraySpec, medium: &Medium, at: V3) -> f64 {
    let p = |t: V3| focused(spec, medium, t).pressure(t).norm();
    db(p(at) / p([0.0, 0.0, norm(at)]))
}

/// One steering angle of a scan.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScanPoint {
    pub theta: f64,
    /// Pressure at the target, Pa.
    pub amp: f64,
    /// Against straight ahead.
    pub loss_db: f64,
    /// Loudest other lobe, re this beam.
    pub lobe: Option<Lobe>,
}

/// Focus swept in x–z at one range.
pub fn scan_table(spec: &ArraySpec, medium: &Medium, range: f64, angles: &[f64]) -> Vec<ScanPoint> {
    let place = |t: f64| unit(t, 0.0).map(|c| c * range);
    let ahead = focused(spec, medium, place(0.0))
        .pressure(place(0.0))
        .norm();
    angles
        .iter()
        .map(|&theta| {
            let at = place(theta);
            let beam = focused(spec, medium, at);
            let amp = beam.pressure(at).norm();
            ScanPoint {
                theta,
                amp,
                loss_db: db(amp / ahead),
                lobe: other_lobe(&beam, at),
            }
        })
        .collect()
}

/// Loudest lobe that is not the target's.
fn other_lobe(beam: &Beam, at: V3) -> Option<Lobe> {
    let sin = at[0].hypot(at[1]) / norm(at).max(1e-12);
    let phi = at[1].atan2(at[0]);
    let cut = cut(beam, phi, Some(norm(at)), cut_points(beam));
    let near = |l: &Lobe| (l.theta.sin() - sin).abs();
    let all = lobes(beam, &cut);
    let main = *all.iter().min_by(|a, b| near(a).total_cmp(&near(b)))?;
    let other = all.iter().find(|l| **l != main)?;
    Some(Lobe {
        db: db(other.amp / main.amp),
        ..*other
    })
}

/// Cost of coarse phase steps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepEffect {
    /// Change at the target, measured.
    pub gain_db: f64,
    /// Loudest other lobe, measured.
    pub lobe_db: f64,
    /// The same with exact phases.
    pub lobe_exact_db: f64,
    /// Average estimate: 20·log₁₀ sinc(1/M).
    pub gain_estimate_db: f64,
    /// Rounding lobe estimate: −20·log₁₀ M.
    pub lobe_estimate_db: f64,
}

/// `steps` per cycle; 0 is continuous.
pub fn phase_steps(spec: &ArraySpec, medium: &Medium, at: V3, steps: usize) -> StepEffect {
    let exact = focused(spec, medium, at);
    let rough = focused_with(spec, medium, at, |d| d.quantized(steps));
    let lobe = |b: &Beam| other_lobe(b, at).map_or(f64::NEG_INFINITY, |l| l.db);
    let x = PI / steps.max(1) as f64;
    StepEffect {
        gain_db: db(rough.pressure(at).norm() / exact.pressure(at).norm()),
        lobe_db: lobe(&rough),
        lobe_exact_db: lobe(&exact),
        gain_estimate_db: if steps == 0 { 0.0 } else { db(x.sin() / x) },
        lobe_estimate_db: if steps == 0 {
            f64::NEG_INFINITY
        } else {
            -db(steps as f64)
        },
    }
}

/// Cost of element-to-element spread.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpreadEffect {
    /// Change at the target: mean and worst.
    pub gain_db: f64,
    pub worst_gain_db: f64,
    /// Loudest other lobe: mean and worst.
    pub lobe_db: f64,
    pub worst_lobe_db: f64,
    /// Estimate: e^(−σ²/2).
    pub gain_estimate_db: f64,
    /// Estimated average stray level.
    pub floor_estimate_db: f64,
}

/// Seeded trials of random phase and amplitude.
///
/// Spreads: phase in rad, amplitude relative.
pub fn random_spread(
    spec: &ArraySpec,
    medium: &Medium,
    at: V3,
    (phase_sd, amp_sd): (f64, f64),
    seed: u64,
    trials: usize,
) -> SpreadEffect {
    let exact = focused(spec, medium, at).pressure(at).norm();
    let n = trials.max(1);
    let s2 = phase_sd * phase_sd;
    // stray over main power, N elements
    let stray = (1.0 + amp_sd * amp_sd) * s2.exp() - 1.0;
    let floor = (stray / spec.layout.len().max(1) as f64).max(1e-30);
    let mut out = SpreadEffect {
        worst_lobe_db: f64::NEG_INFINITY,
        gain_estimate_db: db((-0.5 * s2).exp()),
        floor_estimate_db: 10.0 * floor.log10(),
        ..Default::default()
    };
    for i in 0..n as u64 {
        let one = seed.wrapping_mul(0x2545_f491_4f6c_dd1d).wrapping_add(i);
        let b = focused_with(spec, medium, at, |d| d.perturbed(phase_sd, amp_sd, one));
        let gain = db(b.pressure(at).norm() / exact);
        let lobe = other_lobe(&b, at).map_or(-300.0, |l| l.db);
        out.gain_db += gain / n as f64;
        out.lobe_db += lobe / n as f64;
        out.worst_gain_db = out.worst_gain_db.min(gain);
        out.worst_lobe_db = out.worst_lobe_db.max(lobe);
    }
    out
}

/// Plane wave shock distance, metres.
///
/// ρc³/(βωp); linear theory needs far less.
pub fn shock_distance(medium: &Medium, freq_hz: f64, amp_pa: f64) -> Option<f64> {
    let w = 2.0 * PI * freq_hz;
    Some(medium.rho() * medium.c().powi(3) / (medium.beta()? * w * amp_pa.max(1e-12)))
}

/// Focal amplitude where nonlinearity saturates, Pa.
///
/// ρc³/(πβfF)·G/ln G, G = √(source/spot area).
pub fn focus_ceiling(medium: &Medium, freq_hz: f64, range: f64, gain: f64) -> Option<f64> {
    let g = gain.max(std::f64::consts::E);
    let base =
        medium.rho() * medium.c().powi(3) / (PI * medium.beta()? * freq_hz * range.max(1e-9));
    Some(base * g / g.ln())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 343.23 m/s, wavelength 8.581 mm.
    const DRY: Medium = Medium::Air {
        temp_c: 20.0,
        humidity: 0.0,
    };

    fn grid(n: usize, pitch: f64) -> ArraySpec {
        ArraySpec {
            layout: Layout::Grid { nx: n, ny: n },
            pitch,
            radius: (0.45 * pitch).min(4.5e-3),
            ..Default::default()
        }
    }

    fn axis(z: f64) -> V3 {
        [0.0, 0.0, z]
    }

    #[test]
    fn focal_width_and_shift_reference() {
        // NumPy sums: −6 dB width, axial peak
        for (n, z, width, peak) in [
            (8, 0.1, 14.33, 87.0),
            (8, 0.2, 26.68, 136.0),
            (8, 0.3, 39.43, 163.0),
            (16, 0.1, 8.78, 99.0),
            (16, 0.2, 14.32, 192.0),
        ] {
            let mut b = focused(&grid(n, 0.01), &DRY, axis(z));
            // reference used 50 % humidity
            b.alpha = 0.15177;
            let x = span(&b, axis(z), [1.0, 0.0, 0.0], HALF, 0.3);
            let w = 1e3 * x.width().unwrap();
            assert!((w - width).abs() < 0.02, "{n} {z}: {w}");
            assert!(x.peak.abs() < 1e-6);
            let (p, amp) = peak_near(&b, axis(z), [0.0, 0.0, 1.0]);
            assert!((1e3 * p[2] - peak).abs() < 1.0, "{n} {z}: {p:?}");
            assert!(amp >= b.pressure(axis(z)).norm());
        }
    }

    #[test]
    fn width_follows_lambda_f_over_d() {
        // square aperture, narrow cone: 1.207·λF/D
        let spec = grid(16, 0.01);
        for z in [0.6, 1.2] {
            let mut b = focused(&spec, &DRY, axis(z));
            // point sources: evenly lit aperture
            b.ka = 0.0;
            let want = 1.207 * b.wavelength() * z / 0.16;
            for dir in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
                let w = span(&b, axis(z), dir, HALF, 0.5).width().unwrap();
                assert!((w / want - 1.0).abs() < 0.015, "{z}: {w} {want}");
            }
        }
    }

    #[test]
    fn grating_directions() {
        // sin θ = sin θ₀ ± λ/d
        for (steer, lobe) in [
            (0.0f64, 59.10),
            (10.0, -43.19),
            (20.0, -31.07),
            (30.0, -20.98),
        ] {
            let all = grating_lobes(&grid(8, 0.01), &DRY, steer.to_radians(), 0.0);
            let got = all
                .iter()
                .filter(|g| g.dir[1].abs() < 1e-9)
                .map(|g| g.dir[0].asin().to_degrees())
                .any(|t| (t - lobe).abs() < 0.03);
            assert!(got, "{steer}: {all:?}");
        }
    }

    #[test]
    fn measured_lobes_sit_where_predicted() {
        let spec = grid(8, 0.01);
        for deg in [15.0f64, 25.0] {
            let law = Law::Steer {
                theta: deg.to_radians(),
                phi: 0.0,
            };
            let k = 2.0 * PI / DRY.wavelength(spec.freq_hz);
            let b = Beam::new(&spec, &DRY, &law.drive(&spec.positions(), k));
            let found = lobes(&b, &cut(&b, 0.0, None, cut_points(&b)));
            let want = grating_lobes(&spec, &DRY, deg.to_radians(), 0.0)[0];
            let near = |t: f64| found.iter().find(|l| (l.theta - t).abs() < 0.03);
            let main = near(deg.to_radians()).expect("main lobe");
            let grating = near(want.dir[0].asin()).expect("grating lobe");
            assert!((db(grating.amp / main.amp) - want.db).abs() < 0.5);
            // hemisphere search agrees
            let (u, level) = loudest_side_lobe(&b, None).unwrap();
            assert!(
                level <= 0.0 && level >= found[1].db - 0.01,
                "{level} at {u:?}, {found:?}"
            );
            assert!(u[2] > 0.0);
        }
    }

    #[test]
    fn worst_grating_levels() {
        // independent table: 10 mm pitch
        let sq = grid(8, 0.01);
        let hex = ArraySpec {
            layout: Layout::Hex { rings: 4 },
            ..sq
        };
        for (s, at, limits) in [
            (sq, [-11.0, -5.9, -1.9], [9.8, 17.2, 25.4]),
            (hex, [-16.8, -9.3, -4.1], [16.1, 22.5, 29.7]),
        ] {
            for (i, want) in at.into_iter().enumerate() {
                let g = worst_grating(&s, &DRY, (10.0 * i as f64).to_radians()).unwrap();
                assert!((g.db - want).abs() < 0.1, "{:?} {i}: {}", s.layout, g.db);
            }
            for (limit, want) in [-6.02, -3.01, 0.0].into_iter().zip(limits) {
                let t = usable_angle(&s, &DRY, limit).to_degrees();
                assert!((t - want).abs() < 0.15, "{:?} {limit}: {t}", s.layout);
            }
        }
        assert!(worst_grating(&grid(8, 4e-3), &DRY, 1.0).is_none());
    }

    #[test]
    fn grating_onset_angles() {
        assert_eq!(grating_onset(&grid(8, 0.01), &DRY), Onset::Always);
        assert_eq!(grating_onset(&grid(8, 4.29e-3), &DRY), Onset::Never);
        let Onset::Above(t) = grating_onset(&grid(8, 5e-3), &DRY) else {
            panic!()
        };
        assert!((t.to_degrees() - 45.7).abs() < 0.1);
        let hex = ArraySpec {
            layout: Layout::Hex { rings: 3 },
            ..grid(8, 6e-3)
        };
        let Onset::Above(t) = grating_onset(&hex, &DRY) else {
            panic!()
        };
        let want = (2.0 / 3f64.sqrt() * DRY.wavelength(40e3) / 6e-3 - 1.0).asin();
        assert!((t - want).abs() < 1e-9);
        let spiral = ArraySpec {
            layout: Layout::Spiral { n: 64 },
            ..ArraySpec::default()
        };
        assert_eq!(grating_onset(&spiral, &DRY), Onset::Never);
    }

    #[test]
    fn published_focal_plane_grating() {
        // PTB scan: maxima near 200 mm aside
        let b = focused(&grid(16, 0.01), &DRY, axis(0.2));
        let s = span(&b, [0.2, 0.0, 0.2], [1.0, 0.0, 0.0], HALF, 0.1);
        assert!((0.2 + s.peak - 0.206).abs() < 0.003, "{}", s.peak);
    }

    #[test]
    fn steering_loss_is_the_directivity() {
        let spec = ArraySpec::default();
        let b = focused(&spec, &DRY, axis(1.0));
        for deg in [10.0f64, 25.0, 40.0] {
            let at = unit(deg.to_radians(), 0.0).map(|c| c * 3.0);
            let got = steering_loss_db(&spec, &DRY, at);
            let want = db(crate::piston(b.ka * deg.to_radians().sin()));
            assert!((got - want).abs() < 0.1, "{deg}: {got} {want}");
        }
        let t = scan_table(&spec, &DRY, 0.15, &[0.0, 0.4]);
        assert_eq!(t[0].loss_db, 0.0);
        assert!(t[1].loss_db < -1.0 && t[1].lobe.is_some());
    }

    #[test]
    fn phase_steps_cost_the_sinc() {
        // mean over many targets
        let spec = grid(8, 0.01);
        for (steps, want) in [(4, -0.91), (8, -0.22), (16, -0.056)] {
            let n = 24;
            let mean = (0..n)
                .map(|i| {
                    let at = [
                        0.0013 * i as f64,
                        0.0007 * i as f64,
                        0.12 + 0.0011 * i as f64,
                    ];
                    phase_steps(&spec, &DRY, at, steps).gain_db
                })
                .sum::<f64>()
                / n as f64;
            assert!((mean / want - 1.0).abs() < 0.2, "{steps}: {mean}");
            let e = phase_steps(&spec, &DRY, axis(0.15), steps);
            assert!((e.gain_estimate_db - want).abs() < 0.006);
        }
        let none = phase_steps(&spec, &DRY, axis(0.15), 0);
        assert!(none.gain_db == 0.0 && none.lobe_db == none.lobe_exact_db);
    }

    #[test]
    fn random_spread_matches_statistics() {
        let sd = 14f64.to_radians();
        let e = random_spread(&grid(8, 0.01), &DRY, axis(0.15), (sd, 0.0), 1, 60);
        assert!((e.gain_estimate_db + 0.26).abs() < 0.005);
        assert!((e.gain_db - e.gain_estimate_db).abs() < 0.05, "{e:?}");
        assert!(e.worst_gain_db < e.gain_db && e.worst_lobe_db > e.lobe_db);
        let again = random_spread(&grid(8, 0.01), &DRY, axis(0.15), (sd, 0.0), 1, 60);
        assert_eq!(e, again);
    }

    #[test]
    fn report_on_the_default_array() {
        let (spec, at) = (ArraySpec::default(), [0.03, 0.0, 0.12]);
        let law = Law::Focus { at };
        let r = report(&focused(&spec, &DRY, at), &law);
        assert!((r.gain - 64.0).abs() < 1e-9 && (r.efficiency - 1.0).abs() < 1e-12);
        assert!((r.spl - spl_db(r.amp)).abs() < 1e-12 && r.peak_amp >= r.amp);
        assert!((r.main.theta - 0.25f64.atan()).abs() < 0.03, "{:?}", r.main);
        assert!(r.side.unwrap().db < 0.0);
        assert!(r.depth.width().unwrap() > r.width_x.width().unwrap());
        // no target: figures beyond the array
        let k = 2.0 * PI / DRY.wavelength(40e3);
        let flat = Beam::new(&spec, &DRY, &Law::Flat.drive(&spec.positions(), k));
        let r = report(&flat, &Law::Flat);
        assert!(r.at[2] > 0.2 && r.main.theta.abs() < 1e-6);
        // trap: silent target, loud wall
        let law = Law::Twin { at: axis(0.1) };
        let twin = Beam::new(&spec, &DRY, &law.drive(&spec.positions(), k));
        let r = report(&twin, &law);
        assert!(r.efficiency < 1e-9 && r.peak_amp > 400.0);
        assert!(r.peak[0].abs() > 3e-3);
    }

    #[test]
    fn nonlinear_limits() {
        // hand: 1.2041·343.23³/(1.2·2π·40e3·1700)
        let x = shock_distance(&DRY, 40e3, 1700.0).unwrap();
        assert!((x - 0.0950).abs() < 5e-4, "{x}");
        assert!(shock_distance(&Medium::Steel, 1e6, 1.0).is_none());
        // published: 27.4 kPa rms, G 182
        let p = focus_ceiling(&DRY, 40e3, 0.285, 182.0).unwrap() / 2f64.sqrt();
        assert!((p / 27.4e3 - 1.0).abs() < 0.03, "{p}");
    }

    #[test]
    #[ignore = "timing"]
    fn report_times() {
        let (spec, at) = (ArraySpec::default(), [0.03, 0.0, 0.12]);
        let b = focused(&spec, &DRY, at);
        let time = |name: &str, f: &dyn Fn()| {
            let best = (0..20)
                .map(|_| {
                    let t = std::time::Instant::now();
                    f();
                    t.elapsed().as_secs_f64() * 1e3
                })
                .fold(f64::MAX, f64::min);
            println!("{name}: {best:.2} ms");
        };
        time("report", &|| {
            std::hint::black_box(report(&b, &Law::Focus { at }));
        });
        time("loudest_side_lobe", &|| {
            std::hint::black_box(loudest_side_lobe(&b, Some(0.12)));
        });
        time("usable_angle", &|| {
            std::hint::black_box(usable_angle(&spec, &DRY, -6.0));
        });
        time("phase_steps", &|| {
            std::hint::black_box(phase_steps(&spec, &DRY, at, 16));
        });
    }
}
