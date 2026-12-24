//! Controls and readout shared by the views.

use std::f64::consts::{PI, TAU};

use egui::{RichText, Slider, SliderClamping, Ui};
use lab_ui::fmt;
use sonic_core::{norm, piston, spl_db, Law, Layout, Medium, Scan, V3};

use crate::setup::{Config, Setup};

fn rows(ui: &mut Ui, id: &str, rows: &[(String, String)]) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing([8.0, 3.0])
        .show(ui, |ui| {
            for (k, v) in rows {
                ui.weak(k);
                ui.monospace(v);
                ui.end_row();
            }
        });
}

// ---- units ----

/// Hardware length: always millimetres below 1 m.
pub fn mm(m: f64) -> String {
    if m.abs() >= 1.0 {
        format!("{} m", fmt::sig(m, 3))
    } else {
        fmt::millimetres(m, 3)
    }
}

/// Plain numbers are millimetres.
fn parse_mm(text: &str) -> Option<f64> {
    let v = fmt::parse_si(text)?;
    if text.contains("cm") {
        return Some(v * 1e-2);
    }
    let unit = text.contains(|c: char| c.is_alphabetic());
    Some(if unit { v } else { v * 1e-3 })
}

fn parse_deg(text: &str) -> Option<f64> {
    fmt::parse_si(text.trim_end_matches('°')).map(f64::to_radians)
}

/// Pressure amplitude as a level.
///
/// dB SPL; outside air re 1 µPa.
pub fn level_db(medium: &Medium, pa: f64) -> f64 {
    match medium {
        Medium::Air { .. } => spl_db(pa),
        // 20 µPa → 1 µPa reference
        _ => spl_db(pa) + 20.0 * 20f64.log10(),
    }
}

pub fn level_unit(medium: &Medium) -> &'static str {
    match medium {
        Medium::Air { .. } => "dB SPL",
        _ => "dB re 1 µPa",
    }
}

/// Slider whose range never moves the value.
fn slide(v: &mut f64, lo: f64, hi: f64) -> Slider<'_> {
    let range = lo.min(*v)..=hi.max(*v);
    Slider::new(v, range).clamping(SliderClamping::Edits)
}

fn length<'a>(v: &'a mut f64, lo: f64, hi: f64, text: &str) -> Slider<'a> {
    slide(v, lo, hi)
        .custom_formatter(|v, _| fmt::automatic(|| mm(v)))
        .custom_parser(parse_mm)
        .text(text)
}

fn angle<'a>(v: &'a mut f64, lo: f64, hi: f64, text: &str) -> Slider<'a> {
    slide(v, lo, hi)
        .custom_formatter(|v, _| format!("{}°", fmt::fixed(v.to_degrees(), 1)))
        .custom_parser(parse_deg)
        .text(text)
}

// ---- grating lobes ----

/// One extra beam of a regular layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lobe {
    /// Order along x and y.
    pub order: (i32, i32),
    /// Direction cosines with x and y.
    pub u: [f64; 2],
}

/// Reciprocal lattice, cycles per metre.
fn lattice(layout: &Layout, pitch: f64) -> [Option<[f64; 2]>; 2] {
    let g = 1.0 / pitch;
    match *layout {
        Layout::Line { n } => [(n > 1).then_some([g, 0.0]), None],
        Layout::Grid { nx, ny } => [(nx > 1).then_some([g, 0.0]), (ny > 1).then_some([0.0, g])],
        Layout::Hex { rings } if rings > 0 => {
            let s = 1.0 / 3f64.sqrt();
            [Some([g, -g * s]), Some([0.0, 2.0 * g * s])]
        }
        _ => [None, None],
    }
}

/// Real grating lobes for one beam direction.
pub fn lobes(layout: &Layout, pitch: f64, lambda: f64, u0: [f64; 2]) -> Vec<Lobe> {
    let [a, b] = lattice(layout, pitch);
    let most = |g: Option<[f64; 2]>| {
        g.map_or(0, |g| {
            let step = lambda * g[0].hypot(g[1]);
            // ×1.2: hex axes are skew
            ((2.4 / step) as i32).min(12)
        })
    };
    let (ma, mb) = (most(a), most(b));
    let (a, b) = (a.unwrap_or_default(), b.unwrap_or_default());
    let mut out = Vec::new();
    for m in -ma..=ma {
        for n in -mb..=mb {
            let (fm, fn_) = (m as f64 * lambda, n as f64 * lambda);
            let u = [
                u0[0] + fm * a[0] + fn_ * b[0],
                u0[1] + fm * a[1] + fn_ * b[1],
            ];
            if (m, n) != (0, 0) && u[0].hypot(u[1]) < 1.0 {
                out.push(Lobe { order: (m, n), u });
            }
        }
    }
    out
}

/// Direction cosines of the law's beam.
pub fn heading(law: &Law) -> [f64; 2] {
    match *law {
        Law::Flat => [0.0; 2],
        Law::Steer { theta, phi } => [theta.sin() * phi.cos(), theta.sin() * phi.sin()],
        _ => {
            let at = law.target().unwrap_or([0.0, 0.0, 1.0]);
            let r = norm(at).max(1e-9);
            [at[0] / r, at[1] / r]
        }
    }
}

/// Beam directions met during a scan.
fn headings(c: &Config) -> Vec<[f64; 2]> {
    if c.scan == Scan::Off {
        return vec![heading(&c.law)];
    }
    let centre = c.law.target().unwrap_or_else(|| {
        let u = heading(&c.law);
        let w = (1.0 - u[0] * u[0] - u[1] * u[1]).max(0.0).sqrt();
        [0.1 * u[0], 0.1 * u[1], 0.1 * w]
    });
    (0..48)
        .map(|i| heading(&c.law.aimed_at(c.scan.at(centre, i as f64 / 48.0))))
        .collect()
}

/// Strongest grating lobe over the scan.
struct Worst {
    aim: [f64; 2],
    lobe: Lobe,
    /// Against the main beam.
    db: f64,
}

fn worst_lobe(c: &Config) -> Option<Worst> {
    let lambda = c.medium.wavelength(c.spec.freq_hz);
    let ka = TAU / lambda * c.spec.radius;
    let shape = |u: [f64; 2]| piston(ka * u[0].hypot(u[1])).abs().max(1e-6);
    let mut best: Option<Worst> = None;
    for aim in headings(c) {
        // nearest to broadside radiates most
        let near = lobes(&c.spec.layout, c.spec.pitch, lambda, aim)
            .into_iter()
            .min_by(|a, b| a.u[0].hypot(a.u[1]).total_cmp(&b.u[0].hypot(b.u[1])));
        if let Some(lobe) = near {
            let db = 20.0 * (shape(lobe.u) / shape(aim)).log10();
            if best.as_ref().is_none_or(|w| db > w.db + 1e-9) {
                best = Some(Worst { aim, lobe, db });
            }
        }
    }
    best
}

/// Shortest lattice step, as sin θ.
fn lobe_step(c: &Config, lambda: f64) -> Option<f64> {
    lattice(&c.spec.layout, c.spec.pitch)
        .iter()
        .flatten()
        .map(|g| lambda * g[0].hypot(g[1]))
        .min_by(f64::total_cmp)
}

/// Steering angle where a lobe reaches `db`.
///
/// Against the beam, worst azimuth, one way.
pub fn lobe_limit(c: &Config, db: f64) -> Option<f64> {
    let lambda = c.medium.wavelength(c.spec.freq_hz);
    let step = lobe_step(c, lambda)?;
    let ka = TAU / lambda * c.spec.radius;
    // beam at s puts lobe at λg−s
    let over = |s: f64| {
        let lobe = step - s;
        let level = piston(ka * lobe.min(1.0)).abs() / piston(ka * s).abs().max(1e-9);
        lobe < 1.0 && level >= 10f64.powf(db / 20.0)
    };
    // equal strength at s = λg/2
    let (mut lo, mut hi) = (0.0, 0.5 * step);
    if hi >= 1.0 {
        return None;
    }
    if over(lo) {
        return Some(0.0);
    }
    for _ in 0..24 {
        let mid = 0.5 * (lo + hi);
        if over(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Some(hi.asin())
}

/// Smallest centre distance between elements.
fn spacing(layout: &Layout, pitch: f64) -> f64 {
    match layout {
        Layout::Spiral { .. } => {
            let p = layout.positions(pitch);
            let mut least = f64::INFINITY;
            for (i, a) in p.iter().enumerate() {
                for b in &p[..i] {
                    least = least.min((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2));
                }
            }
            least.sqrt()
        }
        _ if layout.len() < 2 => f64::INFINITY,
        _ => pitch,
    }
}

// ---- array size ----

/// Extent along x and y, metres.
pub fn board(c: &Config) -> [f64; 2] {
    let d = c.spec.pitch;
    match c.spec.layout {
        Layout::Line { n } => [n as f64 * d, 2.0 * c.spec.radius],
        Layout::Grid { nx, ny } => [nx as f64 * d, ny as f64 * d],
        _ => [c.spec.aperture(); 2],
    }
}

/// Last on-axis maximum when undelayed.
///
/// D²/4λ; squares reach 1.36 times further.
pub fn near_field(c: &Config) -> f64 {
    let [x, y] = board(c);
    let (long, short) = (x.max(y), x.min(y));
    let square = match c.spec.layout {
        Layout::Line { .. } | Layout::Grid { .. } => (2.0 * short / long - 1.0).max(0.0),
        _ => 0.0,
    };
    let lambda = c.medium.wavelength(c.spec.freq_hz);
    long * long / (4.0 * lambda) * (1.0 + 0.36 * square * square)
}

// ---- keeping a set-up usable ----

/// Scale target and scan by `s`.
fn stretch(c: &mut Config, s: f64) {
    let by = |p: V3| p.map(|v| v * s);
    c.law = match c.law {
        Law::Flat | Law::Steer { .. } => c.law,
        Law::Focus { at } => Law::Focus { at: by(at) },
        Law::Twin { at } => Law::Twin { at: by(at) },
        Law::Vortex { at, charge } => Law::Vortex { at: by(at), charge },
        Law::Bottle { at } => Law::Bottle { at: by(at) },
        Law::TwoFoci { a, b } => Law::TwoFoci { a: by(a), b: by(b) },
    };
    c.scan = match c.scan {
        Scan::Circle { radius } => Scan::Circle { radius: radius * s },
        Scan::Raster {
            width,
            height,
            lines,
        } => Scan::Raster {
            width: width * s,
            height: height * s,
            lines,
        },
        other => other,
    };
}

/// Gas, liquid or solid.
fn class(m: &Medium) -> u8 {
    match m {
        Medium::Air { .. } => 0,
        Medium::Water { .. } | Medium::Tissue => 1,
        Medium::Steel | Medium::Aluminium => 2,
    }
}

/// Change medium; keep sizes in wavelengths.
///
/// Within a class only the medium changes.
pub fn set_medium(c: &mut Config, m: Medium) {
    let old = c.medium.wavelength(c.spec.freq_hz);
    let moved = class(&m) != class(&c.medium);
    c.medium = m;
    if !moved {
        return;
    }
    c.spec.freq_hz = match m {
        Medium::Air { .. } => 40e3,
        Medium::Water { .. } => 1e6,
        Medium::Tissue => 3e6,
        _ => 5e6,
    };
    let lambda = m.wavelength(c.spec.freq_hz);
    let s = lambda / old;
    c.spec.pitch *= s;
    c.spec.radius *= s;
    stretch(c, s);
    // usual surface pressure p₀: p·r = p₀·ka·a/2
    let p0 = if class(&m) == 0 { 360.0 } else { 0.5e6 };
    let a = c.spec.radius;
    let source = p0 * TAU / lambda * a * a / 2.0;
    let digit = 10f64.powf(source.log10().floor() - 1.0);
    c.spec.source_pa_m = (source / digit).round() * digit;
}

/// Output of common 10 mm parts.
///
/// Peak Pa·m per volt peak-to-peak, square drive.
/// Published values span 0.16 to 0.4.
const PA_M_PER_VPP: f64 = 0.17;

/// A transducer one can buy or build.
pub struct Part {
    pub name: &'static str,
    pub about: &'static str,
    freq_hz: f64,
    radius: f64,
    pitch: f64,
    source_pa_m: f64,
    medium: Medium,
    /// Smallest pitch the case allows.
    least_pitch: f64,
    /// Peak Pa·m per Vpp, if known.
    per_volt: Option<f64>,
}

const ROOM_AIR: Medium = Medium::Air {
    temp_c: 20.0,
    humidity: 0.5,
};

pub const PARTS: &[Part] = &[
    Part {
        name: "10 mm, 40 kHz (MA40S4S type)",
        about: "Case 9.9 ± 0.3 mm, so 10.5 mm pitch. \
                0.17 Pa·m per Vpp, typical of published arrays; \
                single parts can read twice that.",
        freq_hz: 40e3,
        radius: 4.5e-3,
        pitch: 10.5e-3,
        // 16 V peak to peak
        source_pa_m: 16.0 * PA_M_PER_VPP,
        medium: ROOM_AIR,
        least_pitch: 10.2e-3,
        per_volt: Some(PA_M_PER_VPP),
    },
    Part {
        name: "16 mm, 40 kHz",
        about: "About 117 dB SPL at 30 cm at full drive. Narrower beam, \
                but the wide pitch brings strong grating lobes in.",
        freq_hz: 40e3,
        radius: 7e-3,
        pitch: 16.5e-3,
        source_pa_m: 6.0,
        medium: ROOM_AIR,
        least_pitch: 16.2e-3,
        per_volt: None,
    },
    Part {
        name: "3 MHz probe element",
        about: "Half-wave pitch in soft tissue, as in sector scanners. \
                Output is a round number, about 0.5 MPa at the face.",
        freq_hz: 3e6,
        radius: 0.12e-3,
        pitch: 0.256e-3,
        source_pa_m: 50.0,
        medium: Medium::Tissue,
        least_pitch: 0.0,
        per_volt: None,
    },
    Part {
        name: "5 MHz NDT element",
        about: "Half-wave pitch for longitudinal waves in steel. \
                Output is a round number, about 0.5 MPa at the face.",
        freq_hz: 5e6,
        radius: 0.27e-3,
        pitch: 0.59e-3,
        source_pa_m: 100.0,
        medium: Medium::Steel,
        least_pitch: 0.0,
        per_volt: None,
    },
];

impl Part {
    /// Build the array from this transducer.
    pub fn fit(&self, c: &mut Config) {
        let s = self.pitch / c.spec.pitch;
        c.spec.freq_hz = self.freq_hz;
        c.spec.radius = self.radius;
        c.spec.pitch = self.pitch;
        c.spec.source_pa_m = self.source_pa_m;
        if self.medium.name() != c.medium.name() {
            c.medium = self.medium;
        }
        stretch(c, s);
    }

    fn fits(&self, c: &Config) -> bool {
        let near = |a: f64, b: f64| (a / b - 1.0).abs() < 1e-3;
        near(c.spec.freq_hz, self.freq_hz)
            && near(c.spec.radius, self.radius)
            && class(&c.medium) == class(&self.medium)
    }
}

// ---- panels ----

fn note(ui: &mut Ui, text: String) {
    ui.label(RichText::new(text).size(11.0).weak());
}

fn warn(ui: &mut Ui, text: String) {
    let c = ui.visuals().warn_fg_color;
    ui.label(RichText::new(text).size(11.0).color(c));
}

/// Layout, pitch, element size, frequency.
pub fn array(ui: &mut Ui, c: &mut Config) {
    let part = PARTS.iter().find(|p| p.fits(c));
    egui::ComboBox::from_id_salt("ultrasound_part")
        .selected_text(part.map_or("Own transducer", |p| p.name))
        .width(ui.available_width().min(236.0))
        .show_ui(ui, |ui| {
            for p in PARTS {
                let on = part.is_some_and(|q| q.name == p.name);
                if ui
                    .selectable_label(on, p.name)
                    .on_hover_text(p.about)
                    .clicked()
                {
                    p.fit(c);
                }
            }
        })
        .response
        .on_hover_text("Sets frequency, size, pitch, output and medium");

    let before = c.spec.layout;
    layout(ui, &mut c.spec.layout);
    if c.spec.layout != before {
        // old numbers mean other elements now
        c.dead.clear();
    }

    let lambda = c.medium.wavelength(c.spec.freq_hz);
    let s = &mut c.spec;
    let mega = s.freq_hz >= 1e6;
    ui.add(
        slide(&mut s.freq_hz, 20e3, 20e6)
            .logarithmic(true)
            .custom_formatter(|v, _| fmt::automatic(|| fmt::si(v, "Hz")))
            .custom_parser(move |t| {
                let v = fmt::parse_si(t)?;
                let unit = t.contains(|c: char| c.is_alphabetic());
                Some(
                    v * if unit {
                        1.0
                    } else if mega {
                        1e6
                    } else {
                        1e3
                    },
                )
            })
            .text("freq."),
    );
    let gap = s.pitch - 2.0 * s.radius;
    if ui
        .add(length(&mut s.pitch, 0.1 * lambda, 5.0 * lambda, "pitch").logarithmic(true))
        .on_hover_text("Centre-to-centre distance")
        .changed()
        && gap >= 0.0
    {
        // cans cannot overlap by a pitch change
        s.radius = s.radius.min(0.5 * s.pitch);
    }
    let mut across = 2.0 * s.radius;
    if ui
        .add(length(
            &mut across,
            0.05 * s.pitch,
            1.5 * s.pitch,
            "diameter",
        ))
        .on_hover_text("Radiating face, a little less than the can")
        .changed()
    {
        s.radius = 0.5 * across;
    }
    let part = PARTS.iter().find(|p| p.fits(c));
    let s = &mut c.spec;
    if let Some(per) = part.and_then(|p| p.per_volt) {
        let mut volts = s.source_pa_m / per;
        let set = ui
            .add(
                slide(&mut volts, 1.0, 20.0)
                    .suffix(" Vpp")
                    .max_decimals(1)
                    .text("drive"),
            )
            .on_hover_text(
                "Square wave, peak to peak; 20 Vpp is the usual limit. \
                 0.17 Pa·m per volt: published parts span 0.16 to 0.4.",
            );
        if set.changed() {
            s.source_pa_m = volts * per;
        }
    } else {
        ui.add(
            slide(&mut s.source_pa_m, 0.1, 1e4)
                .logarithmic(true)
                .custom_formatter(|v, _| fmt::automatic(|| fmt::si(v, "Pa")))
                .custom_parser(fmt::parse_si)
                .text("output at 1 m"),
        )
        .on_hover_text("One element on its axis, amplitude, absorption left out");
    }
    if let Medium::Air { .. } = c.medium {
        let db = fmt::fixed(spl_db(s.source_pa_m / 0.3), 0);
        note(ui, format!("One element: {db} dB SPL at 30 cm"));
    }
    if let Some(p) = part.filter(|p| s.pitch < p.least_pitch * 0.9999) {
        let least = fmt::automatic(|| mm(p.least_pitch));
        note(
            ui,
            format!("Case tolerance: below {least} pitch some may not fit."),
        );
    }

    let n = c.spec.layout.len();
    c.dead.retain(|i| *i < n);
    ui.horizontal(|ui| {
        ui.weak(format!("{} of {n} off", c.dead.len()));
        if ui
            .small_button("Break some")
            .on_hover_text("Switch off about 5 % more, spread out")
            .clicked()
        {
            break_some(&mut c.dead, n);
        }
        if ui
            .add_enabled(!c.dead.is_empty(), egui::Button::new("All on").small())
            .clicked()
        {
            c.dead.clear();
        }
    });
    // sentences read better without powers
    fmt::automatic(|| warnings(ui, c));
}

fn layout(ui: &mut Ui, l: &mut Layout) {
    let now = std::mem::discriminant(l);
    let n = l.len();
    let side = (n as f64).sqrt().round().clamp(2.0, 20.0) as usize;
    // 1 + 3r(r+1) nearest to n
    let rings = (((n as f64 - 1.0) / 3.0 + 0.25).sqrt() - 0.5).round();
    let rings = rings.clamp(1.0, 10.0) as usize;
    ui.horizontal_wrapped(|ui| {
        for (name, about, new) in [
            ("line", "One row along x", Layout::Line { n: n.min(128) }),
            (
                "grid",
                "Rows and columns",
                Layout::Grid { nx: side, ny: side },
            ),
            ("hex", "Densest packing", Layout::Hex { rings }),
            (
                "spiral",
                "Sunflower: trades grating lobes for a raised side-lobe floor",
                Layout::Spiral { n: n.min(256) },
            ),
        ] {
            let on = std::mem::discriminant(&new) == now;
            if ui.selectable_label(on, name).on_hover_text(about).clicked() && !on {
                *l = new;
            }
        }
    });
    match l {
        Layout::Line { n } => {
            ui.add(Slider::new(n, 1..=128).text("elements"));
        }
        Layout::Grid { nx, ny } => {
            ui.add(Slider::new(nx, 1..=20).text("columns (x)"));
            ui.add(Slider::new(ny, 1..=20).text("rows (y)"));
        }
        Layout::Hex { rings } => {
            ui.add(Slider::new(rings, 0..=10).text("rings"));
        }
        Layout::Spiral { n } => {
            ui.add(Slider::new(n, 1..=256).text("elements"));
        }
    }
}

/// Disable some more, spread evenly.
fn break_some(dead: &mut Vec<usize>, n: usize) {
    let more = (n / 20).max(1);
    let mut added = 0;
    let mut u = 0.31;
    for _ in 0..8 * n {
        // golden-ratio steps cover evenly
        u = (u + 0.618_034f64).fract();
        let i = ((u * n as f64) as usize).min(n.saturating_sub(1));
        if added < more && i < n && !dead.contains(&i) {
            dead.push(i);
            added += 1;
        }
    }
    dead.sort_unstable();
}

/// Plain-words trouble with this array.
fn warnings(ui: &mut Ui, c: &Config) {
    let s = &c.spec;
    let lambda = c.medium.wavelength(s.freq_hz);
    let across = 2.0 * s.radius;
    let room = spacing(&s.layout, s.pitch);
    if across > room * 1.001 {
        warn(
            ui,
            format!(
                "Elements overlap: {} across, but only {} apart. Not buildable.",
                mm(across),
                mm(room)
            ),
        );
    }
    if let Some(w) = worst_lobe(c) {
        let tilt = |u: [f64; 2]| u[0].hypot(u[1]).min(1.0).asin().to_degrees();
        let deg = |a: Option<f64>| a.map_or(90.0, f64::to_degrees);
        let when = if c.scan == Scan::Off {
            "Aimed"
        } else {
            "Scanned"
        };
        let how = if w.db > 1.0 {
            format!("{} dB stronger than the beam", fmt::fixed(w.db, 0))
        } else if w.db > -1.0 {
            "as strong as the beam".to_owned()
        } else {
            format!("{} dB below the beam", fmt::fixed(-w.db, 0))
        };
        let mut text = format!(
            "{when} {:.0}° off axis, a grating lobe appears at {:.0}°, {how}.",
            tilt(w.aim),
            tilt(w.lobe.u),
        );
        let (six, same) = (deg(lobe_limit(c, -6.0)), deg(lobe_limit(c, 0.0)));
        text += &if six > 0.5 {
            format!(" It is 6 dB down at {six:.0}° of steering and matches the beam at {same:.0}°.")
        } else {
            format!(" It matches the beam at {same:.0}° of steering.")
        };
        let whole = match s.layout {
            // hex rows are √3/2 apart
            Layout::Hex { .. } => 2.0 / 3f64.sqrt(),
            _ => 1.0,
        };
        let sin = w.aim[0].hypot(w.aim[1]);
        text += &format!(
            " Pitch under {} avoids it.",
            mm(whole * lambda / (1.0 + sin))
        );
        if w.db > -10.0 {
            warn(ui, text);
        } else {
            note(ui, text);
        }
    }
    if let Some(at) = c.law.target() {
        let lost = c.medium.alpha_db(s.freq_hz) * norm(at);
        if lost > 20.0 {
            warn(
                ui,
                format!(
                    "{} dB is absorbed on the way to the target: lower the frequency.",
                    fmt::fixed(lost, 0)
                ),
            );
        }
    }
}

/// Medium choice and its conditions.
pub fn medium(ui: &mut Ui, c: &mut Config) {
    ui.horizontal_wrapped(|ui| {
        for m in [
            Medium::default(),
            Medium::Water { temp_c: 20.0 },
            Medium::Tissue,
            Medium::Steel,
            Medium::Aluminium,
        ] {
            let on = m.name() == c.medium.name();
            let hint = if class(&m) == class(&c.medium) {
                "Only the medium changes"
            } else {
                "Moves to a usual frequency and rescales the array, \
                 so it stays the same in wavelengths"
            };
            if ui
                .selectable_label(on, m.name())
                .on_hover_text(hint)
                .clicked()
                && !on
            {
                set_medium(c, m);
            }
        }
    });
    match &mut c.medium {
        Medium::Air { temp_c, humidity } => {
            ui.add(Slider::new(temp_c, -20.0..=50.0).text("°C"));
            ui.add(
                Slider::new(humidity, 0.0..=1.0)
                    .custom_formatter(|v, _| format!("{:.0} %", 100.0 * v))
                    .custom_parser(|t| fmt::parse_si(t.trim_end_matches('%')).map(|v| v / 100.0))
                    .text("humidity"),
            );
        }
        Medium::Water { temp_c } => {
            ui.add(Slider::new(temp_c, 0.0..=60.0).text("°C"));
        }
        Medium::Tissue => {}
        Medium::Steel | Medium::Aluminium => {
            note(ui, "Longitudinal waves only; shear waves left out.".into());
        }
    }
}

/// Drive law, target, phase resolution.
pub fn drive(ui: &mut Ui, c: &mut Config) {
    let size = c.spec.aperture();
    let lambda = c.medium.wavelength(c.spec.freq_hz);
    let at = c.law.target().unwrap_or_else(|| {
        // along the beam, one aperture out
        let u = heading(&c.law);
        let w = (1.0 - u[0] * u[0] - u[1] * u[1]).max(0.05).sqrt();
        [u[0] * size, u[1] * size, w * size]
    });
    ui.horizontal_wrapped(|ui| {
        let tilt = at[0].hypot(at[1]).atan2(at[2]);
        let steer = if tilt > 0.02 {
            Law::Steer {
                theta: tilt,
                phi: at[1].atan2(at[0]),
            }
        } else {
            Law::Steer {
                theta: 20f64.to_radians(),
                phi: 0.0,
            }
        };
        // clear of one beam width
        let half = (0.9 * lambda * norm(at) / size).max(0.15 * size);
        let list = [
            ("flat", "All in phase", Law::Flat),
            ("steer", "Plane wave at an angle", steer),
            (
                "focus",
                "All arrive in phase at the target",
                Law::Focus { at },
            ),
            (
                "twin",
                "Halves in antiphase: two lobes that grip",
                Law::Twin { at },
            ),
            (
                "vortex",
                "Phase turns round the axis: a ring with a dark core",
                Law::Vortex { at, charge: 1 },
            ),
            (
                "bottle",
                "Centre in antiphase: dark spot closed all round",
                Law::Bottle { at },
            ),
            (
                "two foci",
                "Alternate elements serve two points",
                Law::TwoFoci {
                    a: [at[0] - half, at[1], at[2]],
                    b: [at[0] + half, at[1], at[2]],
                },
            ),
        ];
        for (name, about, law) in list {
            let on = std::mem::discriminant(&law) == std::mem::discriminant(&c.law);
            if ui.selectable_label(on, name).on_hover_text(about).clicked() && !on {
                c.law = law;
            }
        }
    });
    let reach = (3.0 * size).max(12.0 * lambda);
    let point = |ui: &mut Ui, p: &mut V3| {
        for (v, name) in p.iter_mut().zip(["x", "y", "z"]) {
            let (lo, hi) = if name == "z" {
                (0.25 * lambda, reach)
            } else {
                (-0.5 * reach, 0.5 * reach)
            };
            ui.add(length(v, lo, hi, name));
        }
    };
    match &mut c.law {
        Law::Flat => {}
        Law::Steer { theta, phi } => {
            ui.add(angle(theta, 0.0, 80f64.to_radians(), "off axis"));
            ui.add(angle(phi, -PI, PI, "azimuth"));
        }
        Law::Focus { at } | Law::Twin { at } | Law::Bottle { at } => point(ui, at),
        Law::Vortex { at, charge } => {
            point(ui, at);
            ui.add(Slider::new(charge, -4..=4).text("turns"));
        }
        Law::TwoFoci { a, b } => {
            ui.weak("first focus");
            ui.push_id("a", |ui| point(ui, a));
            ui.weak("second focus");
            ui.push_id("b", |ui| point(ui, b));
        }
    }
    let steps = ui
        .add(
            Slider::new(&mut c.phase_steps, 0..=64)
                .custom_formatter(|v, _| {
                    if v < 2.0 {
                        "exact".into()
                    } else {
                        format!("{v:.0}")
                    }
                })
                .custom_parser(|t| Some(fmt::parse_si(t).unwrap_or(0.0)))
                .text("phase steps"),
        )
        .on_hover_text("Phases per cycle the driver can make");
    if steps.changed() && c.phase_steps == 1 {
        // one step means no phasing
        c.phase_steps = 0;
    }
    if c.phase_steps > 1 {
        let n = c.phase_steps as f64;
        note(
            ui,
            format!(
                "One step = {}° = {}",
                fmt::capped(360.0 / n, 3, 3),
                fmt::si(1.0 / (n * c.spec.freq_hz), "s")
            ),
        );
    }
}

/// Automatic motion of the target.
pub fn scan(ui: &mut Ui, st: &mut Setup) {
    let size = st.cfg.spec.aperture();
    let c = &mut st.cfg;
    ui.horizontal_wrapped(|ui| {
        let list = [
            ("off", "Target stays put", Scan::Off),
            (
                "sector",
                "Sweep the angle in the x–z plane",
                Scan::Sector { half_angle: 0.6 },
            ),
            (
                "circle",
                "Circle round the target",
                Scan::Circle { radius: 0.3 * size },
            ),
            (
                "raster",
                "Lines along x, stepping in y",
                Scan::Raster {
                    width: 0.8 * size,
                    height: 0.8 * size,
                    lines: 6,
                },
            ),
        ];
        for (name, about, s) in list {
            let on = std::mem::discriminant(&s) == std::mem::discriminant(&c.scan);
            if ui.selectable_label(on, name).on_hover_text(about).clicked() && !on {
                c.scan = s;
            }
        }
    });
    match &mut c.scan {
        Scan::Off => return,
        Scan::Sector { half_angle } => {
            ui.add(angle(half_angle, 0.02, 80f64.to_radians(), "half angle"));
        }
        Scan::Circle { radius } => {
            ui.add(length(radius, 0.0, 1.5 * size, "radius"));
        }
        Scan::Raster {
            width,
            height,
            lines,
        } => {
            ui.add(length(width, 0.0, 2.0 * size, "width"));
            ui.add(length(height, 0.0, 2.0 * size, "height"));
            ui.add(Slider::new(lines, 1..=40).text("lines"));
        }
    }
    ui.add(Slider::new(&mut st.scan_time, 1.0..=30.0).text("s per pass"))
        .on_hover_text("Slowed to watch; real scans are far faster");
    if st.cfg.law == Law::Flat {
        note(ui, "Flat drive has no target: pick steer or focus.".into());
    }
}

/// Numbers that hold for every view.
pub fn readout(ui: &mut Ui, st: &mut Setup) {
    let c = &st.cfg;
    let lam = c.medium.wavelength(c.spec.freq_hz);
    let [x, y] = board(c);
    let n = c.spec.layout.len();
    let off = c.dead.iter().filter(|i| **i < n).count();
    let count = if off > 0 {
        format!("{n}, {off} off")
    } else {
        n.to_string()
    };
    let mut list: Vec<(String, String)> = vec![
        ("Elements".into(), count),
        ("Array size".into(), size_text(x, y)),
        ("Sound speed".into(), format!("{:.1} m/s", c.medium.c())),
        ("Wavelength λ".into(), mm(lam)),
        ("Period".into(), fmt::si(1.0 / c.spec.freq_hz, "s")),
        ("Pitch / λ".into(), fmt::fixed(c.spec.pitch / lam, 2)),
        ("No grating lobe".into(), clean_range(c, lam)),
        ("Lobe 6 dB down at".into(), limit_text(c, -6.0)),
        ("Lobe = beam at".into(), limit_text(c, 0.0)),
        ("One element −6 dB".into(), element_angle(c, lam)),
        ("Near-field length".into(), mm(near_field(c))),
        (
            "Absorption".into(),
            format!("{} dB/m", fmt::sig(c.medium.alpha_db(c.spec.freq_hz), 3)),
        ),
    ];
    if let Some(at) = c.law.target() {
        let t = 2.0 * norm(at) / c.medium.c();
        list.push((
            "Echo from target".into(),
            format!("{} later", fmt::si(t, "s")),
        ));
    }
    rows(ui, "ultrasound_common", &list);
    exposure(ui, st);
}

/// Loud beams: say what the guideline allows.
fn exposure(ui: &mut Ui, st: &mut Setup) {
    let f = st.cfg.spec.freq_hz;
    if !matches!(st.cfg.medium, Medium::Air { .. }) || !(25e3..=100e3).contains(&f) {
        return;
    }
    let sol = st.solve();
    let u = heading(&sol.law);
    let w = (1.0 - u[0] * u[0] - u[1] * u[1]).max(0.0).sqrt();
    let far = spl_db(sol.beam.pressure([u[0], u[1], w]).norm());
    let near = sol
        .law
        .target()
        .map(|p| spl_db(sol.beam.pressure(p).norm()));
    let most = near.unwrap_or(far).max(far);
    if most > 100.0 {
        let place = near.map_or(String::new(), |n| format!("{n:.0} dB SPL at the target, "));
        note(
            ui,
            format!(
                "Exposure: {place}{far:.0} dB SPL at 1 m in the beam. \
                 IRPA's 1984 interim guideline for 25–100 kHz is 100 dB for the public, \
                 110 dB at work. Stay out of the beam."
            ),
        );
    }
}

fn size_text(x: f64, y: f64) -> String {
    let (a, b) = (mm(x), mm(y));
    match (a.strip_suffix(" mm"), b.ends_with(" mm")) {
        (Some(a), true) => format!("{a} × {b}"),
        _ => format!("{a} × {b}"),
    }
}

/// Steering range free of grating lobes.
fn clean_range(c: &Config, lambda: f64) -> String {
    // lobes enter at sin θ = λg−1
    match lobe_step(c, lambda).map(|g| g - 1.0) {
        Some(s) if s <= 0.0 => "at no angle".into(),
        Some(s) if s < 1.0 => format!("up to {:.0}°", s.asin().to_degrees()),
        _ => "at any angle".into(),
    }
}

fn limit_text(c: &Config, db: f64) -> String {
    match lobe_limit(c, db) {
        Some(a) if a <= 0.0 => "no steering".into(),
        Some(a) => format!("{:.0}° steering", a.to_degrees()),
        None => "no angle".into(),
    }
}

/// Half-pressure angle of one transducer.
fn element_angle(c: &Config, lambda: f64) -> String {
    // 2J₁(x)/x = ½ at x = 2.2150
    let s = 2.2150 * lambda / (TAU * c.spec.radius);
    if s < 1.0 {
        format!("±{:.0}°", s.asin().to_degrees())
    } else {
        "wider than ±90°".into()
    }
}

pub fn extra_rows(ui: &mut Ui, list: &[(String, String)]) {
    rows(ui, "ultrasound_view_rows", list);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(layout: Layout, pitch: f64) -> Config {
        let mut c = Config::default();
        c.spec.layout = layout;
        c.spec.pitch = pitch;
        c
    }

    /// Research file, limits table.
    #[test]
    fn steering_limits_match_the_table() {
        let grid = Layout::Grid { nx: 8, ny: 8 };
        for (layout, pitch, six, same) in [
            (grid, 10.0e-3, 9.8, 25.4),
            (grid, 10.5e-3, 7.8, 24.1),
            (Layout::Hex { rings: 4 }, 10.0e-3, 16.1, 29.7),
        ] {
            let c = with(layout, pitch);
            let deg = |db| lobe_limit(&c, db).unwrap().to_degrees();
            assert!((deg(-6.0) - six).abs() < 0.2, "{layout:?} {}", deg(-6.0));
            assert!((deg(0.0) - same).abs() < 0.2, "{layout:?} {}", deg(0.0));
        }
        assert_eq!(lobe_limit(&with(grid, 4.0e-3), 0.0), None);
        assert_eq!(
            lobe_limit(&with(Layout::Spiral { n: 64 }, 10e-3), 0.0),
            None
        );
    }

    #[test]
    fn warnings_follow_the_scan() {
        let mut c = with(Layout::Grid { nx: 8, ny: 8 }, 6e-3);
        c.spec.radius = 2.5e-3;
        assert!(worst_lobe(&c).is_none(), "clean on axis");
        c.scan = Scan::Sector { half_angle: 0.6 };
        let w = worst_lobe(&c).unwrap();
        // sin θ = sin 34.4° − 1.43
        assert!((w.aim[0].abs() - 0.6f64.sin()).abs() < 0.01);
        assert!((w.lobe.u[0].abs() - 0.865).abs() < 0.02);
    }

    #[test]
    fn hexagonal_lobes_sit_on_their_lattice() {
        let lambda = 8.58e-3;
        let l = lobes(&Layout::Hex { rings: 3 }, 10e-3, lambda, [0.0; 2]);
        assert_eq!(l.len(), 6);
        for l in l {
            let r = l.u[0].hypot(l.u[1]);
            assert!((r.asin().to_degrees() - 82.2).abs() < 0.2);
        }
    }

    #[test]
    fn near_field_matches_summed_maxima() {
        // last axial maxima, summed numerically
        let c = with(Layout::Grid { nx: 8, ny: 8 }, 10e-3);
        assert!((near_field(&c) / 0.2501 - 1.0).abs() < 0.03);
        let c = with(Layout::Grid { nx: 16, ny: 8 }, 10e-3);
        assert!((near_field(&c) / 0.7525 - 1.0).abs() < 0.03);
    }

    #[test]
    fn medium_change_keeps_the_shape() {
        let mut c = Config {
            scan: Scan::Circle { radius: 0.02 },
            ..Default::default()
        };
        let shape = |c: &Config| {
            let l = c.medium.wavelength(c.spec.freq_hz);
            [
                c.spec.pitch / l,
                c.spec.radius / l,
                c.law.target().unwrap()[2] / l,
            ]
        };
        let before = shape(&c);
        for m in [
            Medium::Tissue,
            Medium::Steel,
            Medium::Water { temp_c: 20.0 },
            Medium::default(),
        ] {
            set_medium(&mut c, m);
            for (a, b) in shape(&c).iter().zip(before) {
                assert!((a / b - 1.0).abs() < 1e-9, "{}", m.name());
            }
        }
        assert_eq!(c.spec.freq_hz, 40e3);
        assert!((c.spec.source_pa_m / 2.7 - 1.0).abs() < 0.05);
        // same class: hardware stays
        set_medium(&mut c, Medium::Water { temp_c: 20.0 });
        let spec = c.spec;
        set_medium(&mut c, Medium::Tissue);
        assert_eq!(c.spec, spec);
    }

    #[test]
    fn parts_are_buildable_and_recognised() {
        for p in PARTS {
            let mut c = Config::default();
            p.fit(&mut c);
            assert!(p.fits(&c), "{}", p.name);
            assert!(2.0 * c.spec.radius <= c.spec.pitch && c.spec.pitch >= p.least_pitch);
            let r = norm(c.law.target().unwrap()) / c.spec.aperture();
            assert!((0.3..3.0).contains(&r), "{}: {r}", p.name);
        }
    }

    #[test]
    fn text_units_round_trip() {
        assert_eq!(mm(0.0105), "10.5 mm");
        assert_eq!(mm(0.2567e-3), "0.257 mm");
        assert_eq!(parse_mm("10"), Some(0.01));
        assert!((parse_mm("2 cm").unwrap_or(0.0) - 0.02).abs() < 1e-12);
        assert!((parse_deg("20°").unwrap() - 20f64.to_radians()).abs() < 1e-12);
    }

    #[test]
    fn breaking_spreads_out() {
        let mut dead = Vec::new();
        break_some(&mut dead, 64);
        break_some(&mut dead, 64);
        assert_eq!(dead.len(), 6);
        assert!(dead.windows(2).all(|w| w[0] < w[1]) && dead[5] < 64);
        break_some(&mut Vec::new(), 1);
    }
}
