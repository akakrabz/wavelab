//! Side-panel controls and readouts.

use egui::{
    pos2, vec2, Align2, DragValue, FontId, RichText, Sense, Shape, Slider, SliderClamping, Stroke,
    Ui,
};
use lab_ui::plot::arrow;
use lab_ui::widgets::{si_slider, table};
use lab_ui::{fmt, Palette};
use rf_core::{
    dist_to_vmax, dist_to_vmin, mismatch_loss_db, return_loss_db, LineSolution, Source, C64,
};

use crate::state::{LineState, LoadKind, Mode};
use crate::transient::volts;

/// Steady state or transient.
pub fn mode(ui: &mut Ui, st: &mut LineState) {
    ui.horizontal(|ui| {
        ui.selectable_value(&mut st.mode, Mode::Steady, "Sinusoidal")
            .on_hover_text("Steady state: standing waves, impedance along the line");
        ui.selectable_value(&mut st.mode, Mode::Transient, "Transient")
            .on_hover_text("Step or pulse: reflections and the bounce diagram");
    });
}

fn ohms(ui: &mut Ui, label: &str, value: &mut f64, range: std::ops::RangeInclusive<f64>) {
    ui.label(label);
    ui.add(
        DragValue::new(value)
            .speed(0.5)
            .range(range)
            .max_decimals(2)
            .suffix(" Ω"),
    );
}

/// Line and generator, steady state.
pub fn line(ui: &mut Ui, st: &mut LineState) {
    ui.horizontal(|ui| {
        ohms(ui, "Z₀", &mut st.z0, 1.0..=1000.0);
    });
    ui.add(
        Slider::new(&mut st.len_wl, 0.05..=3.0)
            .text("λ long")
            .fixed_decimals(3),
    );
    ui.add(
        Slider::new(&mut st.loss_db, 0.0..=12.0)
            .text("dB loss")
            .fixed_decimals(1),
    )
    .on_hover_text("One-way attenuation over the whole line");
    ui.horizontal(|ui| {
        ui.label("f");
        si_slider(ui, &mut st.freq_hz, 1e3..=1e11, "Hz");
    });
    velocity(ui, st);
    ui.label(
        RichText::new(format!(
            "λ = {},  line = {}",
            fmt::si(st.wavelength(), "m"),
            fmt::si(st.wavelength() * st.len_wl, "m")
        ))
        .small()
        .weak(),
    );
}

fn velocity(ui: &mut Ui, st: &mut LineState) {
    ui.add(
        Slider::new(&mut st.vf, 0.2..=1.0)
            .text("v / c")
            .fixed_decimals(2),
    )
    .on_hover_text("Velocity factor: 1/√εr of the insulation");
}

pub fn generator(ui: &mut Ui, st: &mut LineState) {
    ui.horizontal(|ui| {
        ui.label("Vg");
        ui.add(
            DragValue::new(&mut st.vg)
                .speed(0.05)
                .range(0.01..=1000.0)
                .max_decimals(2)
                .suffix(" V"),
        );
    });
    ui.horizontal(|ui| {
        ohms(ui, "Rg", &mut st.rg, 0.0..=10_000.0);
        ohms(ui, "Xg", &mut st.xg, -10_000.0..=10_000.0);
    });
}

pub fn load(ui: &mut Ui, st: &mut LineState) {
    ui.horizontal_wrapped(|ui| {
        for (kind, name) in [
            (LoadKind::Matched, "Matched"),
            (LoadKind::Short, "Short"),
            (LoadKind::Open, "Open"),
            (LoadKind::Custom, "R + jX"),
        ] {
            ui.selectable_value(&mut st.load_kind, kind, name);
        }
    });
    if st.load_kind == LoadKind::Custom {
        ui.horizontal(|ui| {
            ohms(ui, "R", &mut st.rl, 0.0..=10_000.0);
            ohms(ui, "X", &mut st.xl, -10_000.0..=10_000.0);
        });
    }
}

/// Source, line and load, transient.
pub fn transient(ui: &mut Ui, st: &mut LineState) {
    ui.horizontal(|ui| {
        ui.label("Source");
        ui.selectable_value(&mut st.pulse, false, "Step");
        ui.selectable_value(&mut st.pulse, true, "Pulse");
    });
    if st.pulse {
        ui.add(
            Slider::new(&mut st.width, 0.05..=3.0)
                .text("T wide")
                .fixed_decimals(2),
        );
    }
    ui.horizontal(|ui| {
        ui.label("Vg");
        ui.add(
            DragValue::new(&mut st.vg)
                .speed(0.05)
                .range(0.01..=1000.0)
                .max_decimals(2)
                .suffix(" V"),
        );
        ohms(ui, "Z₀", &mut st.z0, 1.0..=1000.0);
    });
    ui.add(
        Slider::new(&mut st.t_rg, 0.0..=500.0)
            .clamping(SliderClamping::Edits)
            .text("Ω  Rg")
            .max_decimals(2),
    );
    ui.checkbox(&mut st.t_open, "Open-circuit load");
    if !st.t_open {
        ui.add(
            Slider::new(&mut st.t_rl, 0.0..=500.0)
                .clamping(SliderClamping::Edits)
                .text("Ω  R_L")
                .max_decimals(2),
        );
    }
    ui.horizontal(|ui| {
        if ui.button("Rg = Z₀").clicked() {
            st.t_rg = st.z0;
        }
        if ui.button("R_L = Z₀").clicked() {
            st.t_open = false;
            st.t_rl = st.z0;
        }
        if ui.button("Short").clicked() {
            st.t_open = false;
            st.t_rl = 0.0;
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Length");
        ui.add(
            DragValue::new(&mut st.len_m)
                .speed(0.05)
                .range(0.001..=100_000.0)
                .max_decimals(3)
                .suffix(" m"),
        );
    });
    velocity(ui, st);
}

pub fn display(ui: &mut Ui, st: &mut LineState) {
    ui.checkbox(&mut st.show.parts, "Forward and reflected waves");
    ui.checkbox(&mut st.show.current, "Current plot");
    match st.mode {
        Mode::Steady => {
            ui.checkbox(&mut st.show.envelope, "Envelope, V max and V min");
            ui.checkbox(&mut st.show.impedance, "Impedance plot");
        }
        Mode::Transient => {
            ui.add(
                Slider::new(&mut st.t_max, 3.0..=24.0)
                    .text("T shown")
                    .fixed_decimals(0),
            );
        }
    }
}

/// Time scrubber for the transient.
pub fn time(ui: &mut Ui, st: &mut LineState) {
    // default sliders clamp and round their value
    let mut t = st.tclock.t.min(st.t_max);
    let r = ui.add(
        Slider::new(&mut t, 0.0..=st.t_max)
            .clamping(SliderClamping::Edits)
            .text("t / T")
            .fixed_decimals(2),
    );
    if r.changed() {
        st.tclock.t = t;
        st.tclock.playing = false;
    }
}

/// Zero out rounding noise below `scale`.
fn tidy(z: C64, scale: f64) -> C64 {
    let snap = |x: f64| if x.abs() < 1e-9 * scale { 0.0 } else { x };
    C64::new(snap(z.re), snap(z.im))
}

/// Impedance text; huge values read as open.
fn impedance_text(z: C64, z0: f64) -> String {
    if !z.re.is_finite() || !z.im.is_finite() || z.norm() > 1e9 * z0 {
        "∞  (open)".into()
    } else {
        format!("{} Ω", fmt::complex(tidy(z, z0), 4))
    }
}

/// Whole-circuit numbers, steady state.
pub fn steady_readout(ui: &mut Ui, st: &LineState) {
    let sol = st.circuit().solve();
    let g = sol.gamma_load;
    let mag = g.norm();
    let mut rows = vec![
        ("Γ at the load", fmt::gamma(g, 4)),
        ("SWR", fmt::sig(sol.swr(), 4)),
        (
            "return loss",
            format!("{} dB", fmt::capped(return_loss_db(mag), 4, 4)),
        ),
        (
            "mismatch loss",
            format!("{} dB", fmt::capped(mismatch_loss_db(mag), 3, 4)),
        ),
        ("Z in", impedance_text(sol.z_in(), sol.z0)),
    ];
    if !sol.lossless() {
        rows.push(("Γ at the input", fmt::gamma(sol.gamma_in, 4)));
    }
    let avail = sol.power_available();
    let (v_scale, i_scale) = (sol.vg, sol.vg / sol.z0);
    // noise floor for the power rows
    let p_scale = sol.vg * sol.vg / sol.z0;
    let watts = |p: f64| fmt::si(if p.abs() < 1e-9 * p_scale { 0.0 } else { p }, "W");
    rows.extend([
        (
            "V at the input",
            fmt::polar_si(tidy(sol.v(0.0), v_scale), "V"),
        ),
        (
            "V at the load",
            fmt::polar_si(tidy(sol.v(1.0), v_scale), "V"),
        ),
        (
            "I at the load",
            fmt::polar_si(tidy(sol.i(1.0), i_scale), "A"),
        ),
        ("power into line", watts(sol.power(0.0))),
        ("power in load", watts(sol.power(1.0))),
        ("available power", fmt::si(avail, "W")),
    ]);
    if avail.is_finite() && avail > 0.0 {
        rows.push((
            "delivered / available",
            fmt::percent(sol.power(1.0) / avail),
        ));
    }
    if mag > 1e-6 && sol.lossless() {
        rows.push(("first V max", fmt::lambda(dist_to_vmax(g))));
        rows.push(("first V min", fmt::lambda(dist_to_vmin(g))));
    }
    table(ui, "tline_steady", &rows);
}

/// Phasors at the probe.
pub fn probe_readout(ui: &mut Ui, st: &LineState) {
    let sol = st.circuit().solve();
    let s = st.probe;
    table(
        ui,
        "tline_probe",
        &[
            ("from the load", fmt::lambda(st.probe_d())),
            ("V", fmt::polar_si(tidy(sol.v(s), sol.vg), "V")),
            ("I", fmt::polar_si(tidy(sol.i(s), sol.vg / sol.z0), "A")),
            ("Z = V/I", impedance_text(sol.z_at(s), sol.z0)),
            ("Γ(d)", fmt::gamma(sol.gamma_at(s), 4)),
        ],
    );
    crank(ui, &sol, s);
}

/// Phasor sum V = V⁺(1+Γ(d)).
fn crank(ui: &mut Ui, sol: &LineSolution, s: f64) {
    let pal = Palette::of(ui);
    let size = vec2(ui.available_width().min(270.0), 150.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(rect);
    lab_ui::render::inset(&p, rect, &pal);
    let scale = (rect.width() / 2.35).min(rect.height() / 2.25);
    let origin = pos2(rect.left() + 0.12 * scale + 4.0, rect.center().y);
    let at = |z: C64| origin + vec2(z.re as f32, -z.im as f32) * scale;
    let g = sol.gamma_at(s);
    let one = C64::new(1.0, 0.0);
    let circle = |radius: f64, stroke: Stroke| {
        let pts: Vec<_> = (0..=64)
            .map(|k| at(one + C64::from_polar(radius, std::f64::consts::TAU * k as f64 / 64.0)))
            .collect();
        p.add(Shape::line(pts, stroke));
    };
    circle(1.0, Stroke::new(1.0, pal.grid));
    circle(g.norm(), Stroke::new(1.0, pal.weak));
    arrow(&p, origin, at(one), Stroke::new(2.0, pal.fwd));
    arrow(&p, at(one), at(one + g), Stroke::new(2.0, pal.bwd));
    arrow(&p, origin, at(one + g), Stroke::new(2.0, pal.e));
    let font = FontId::proportional(11.5);
    p.text(
        at(C64::new(0.5, 0.0)) + vec2(0.0, 3.0),
        Align2::CENTER_TOP,
        "1  (forward)",
        font.clone(),
        pal.ink,
    );
    p.text(
        at(one + g) + vec2(5.0, 0.0),
        Align2::LEFT_CENTER,
        "Γ(d)",
        font,
        pal.ink,
    );
    ui.label(
        RichText::new(format!(
            "|V| / |V⁺| = |1 + Γ(d)| = {}.  Moving the probe toward the generator turns Γ(d) clockwise.",
            fmt::reading((one + g).norm(), 3)
        ))
        .small(),
    );
}

/// Coefficients and the first bounces.
pub fn transient_readout(ui: &mut Ui, st: &LineState) {
    let b = st.bounce();
    let scale = volts(&b);
    let v = |x: f64| fmt::on_scale(x, scale, 4, "V");
    let mut rows = vec![
        ("Γg = (Rg−Z₀)/(Rg+Z₀)", fmt::fixed(b.gamma_g(), 4)),
        ("ΓL = (R_L−Z₀)/(R_L+Z₀)", fmt::fixed(b.gamma_l(), 4)),
        ("first wave  Vg·Z₀/(Rg+Z₀)", v(b.v_first())),
        ("one-way delay T", fmt::si(st.delay(), "s")),
    ];
    if b.source == Source::Step {
        rows.push(("final V = Vg·R_L/(Rg+R_L)", v(b.v_final())));
        rows.push(("final I", fmt::si(b.i_final(), "A")));
    }
    table(ui, "tline_transient", &rows);
    ui.add_space(4.0);
    ui.label(RichText::new("Waves, in launch order").strong());
    let legs = b.legs(st.t_max.min(10.0));
    let rows: Vec<(String, String)> = legs
        .iter()
        .map(|leg| {
            let dir = if leg.forward { "to load" } else { "back" };
            (
                format!("t = {} T, {dir}", fmt::fixed(leg.t_start, 0)),
                fmt::signed_on_scale(leg.amp, scale, 4, "V"),
            )
        })
        .collect();
    let rows: Vec<(&str, String)> = rows.iter().map(|(a, b)| (a.as_str(), b.clone())).collect();
    table(ui, "tline_legs", &rows);
    let t = st.tclock.t.min(st.t_max);
    let i = b.i(st.probe, t);
    // rounding noise of settled waves
    let i = if i.abs() < 1e-9 * scale / b.z0 {
        0.0
    } else {
        i
    };
    ui.add_space(4.0);
    ui.label(RichText::new(format!("At t = {} T", fmt::fixed(t, 2))).strong());
    table(
        ui,
        "tline_now",
        &[
            ("V generator end", v(b.v(0.0, t))),
            ("V at the probe", v(b.v(st.probe, t))),
            ("V load end", v(b.v(1.0, t))),
            ("I at the probe", fmt::si(i, "A")),
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transient_loops_with_the_scrubber_shown() {
        let ctx = egui::Context::default();
        let mut st = LineState {
            mode: Mode::Transient,
            t_max: 3.0,
            ..Default::default()
        };
        let (mut top, mut wrapped) = (0.0f64, false);
        for k in 0..600 {
            let input = egui::RawInput {
                time: Some(k as f64 / 60.0),
                ..Default::default()
            };
            let before = st.tclock.t;
            ctx.run_ui(input, |ui| {
                time(ui, &mut st);
                crate::show(ui, &mut st);
            })
            .drop_without_applying_deltas();
            top = top.max(st.tclock.t);
            wrapped |= st.tclock.t < before;
        }
        assert!(wrapped && top > 3.0, "reached {top}");
    }

    #[test]
    fn slow_clock_still_advances() {
        let ctx = egui::Context::default();
        let mut st = LineState {
            mode: Mode::Transient,
            ..Default::default()
        };
        st.tclock.speed = 0.02;
        for k in 0..240 {
            let input = egui::RawInput {
                time: Some(k as f64 / 240.0),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| {
                time(ui, &mut st);
                crate::show(ui, &mut st);
            })
            .drop_without_applying_deltas();
        }
        assert!(st.tclock.t > 0.015, "t = {}", st.tclock.t);
    }

    #[test]
    fn matching_an_odd_line_stays_matched() {
        let ctx = egui::Context::default();
        let mut st = LineState {
            mode: Mode::Transient,
            z0: 612.5,
            t_rg: 612.5,
            t_rl: 612.5,
            ..Default::default()
        };
        for _ in 0..3 {
            ctx.run_ui(Default::default(), |ui| transient(ui, &mut st))
                .drop_without_applying_deltas();
        }
        let b = st.bounce();
        assert_eq!((b.gamma_g(), b.gamma_l()), (0.0, 0.0));
    }

    #[test]
    fn paused_time_survives_a_shorter_window() {
        let ctx = egui::Context::default();
        let mut st = LineState {
            mode: Mode::Transient,
            t_max: 3.0,
            ..Default::default()
        };
        st.tclock.t = 7.0;
        st.tclock.playing = false;
        ctx.run_ui(Default::default(), |ui| crate::show(ui, &mut st))
            .drop_without_applying_deltas();
        assert_eq!(st.tclock.t, 7.0);
    }
}
