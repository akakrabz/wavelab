//! Side-panel controls and readouts.

use egui::{
    pos2, vec2, Align2, Color32, FontId, RichText, Sense, Slider, SliderClamping, Stroke, Ui,
};
use lab_ui::widgets::{si_slider, table};
use lab_ui::{fmt, Palette};
use rf_core::{Material, PlaneWave, Regime, C0};

use crate::state::{MediaState, Scene, Signal, View};

/// Scene and waveform pickers.
pub fn scene(ui: &mut Ui, st: &mut MediaState) {
    ui.horizontal(|ui| {
        ui.selectable_value(&mut st.scene, Scene::Single, "One medium")
            .on_hover_text("A wave travelling through one material");
        ui.selectable_value(&mut st.scene, Scene::Boundary, "Two media")
            .on_hover_text("Normal incidence on a flat boundary");
    });
    if st.scene == Scene::Single {
        ui.horizontal(|ui| {
            ui.label("Signal");
            ui.selectable_value(&mut st.signal, Signal::Sine, "Sine");
            ui.selectable_value(&mut st.signal, Signal::Pulse, "Pulse")
                .on_hover_text("A short burst: watch it fade and spread");
        });
        if st.signal == Signal::Pulse {
            ui.add(
                Slider::new(&mut st.cycles, 1.0..=10.0)
                    .text("cycles long")
                    .fixed_decimals(1),
            );
        }
    }
    ui.horizontal(|ui| {
        ui.label("f");
        si_slider(ui, &mut st.freq_hz, 1e3..=1e11, "Hz");
    });
}

/// εr, μr and σ of one medium.
pub fn material(ui: &mut Ui, m: &mut Material, freq_hz: f64, memory: &mut f64) {
    ui.horizontal(|ui| {
        ui.label("εr");
        ui.add(Slider::new(&mut m.eps_r, 1.0..=100.0).logarithmic(true));
    });
    ui.horizontal(|ui| {
        ui.label("μr");
        ui.add(Slider::new(&mut m.mu_r, 1.0..=100.0).logarithmic(true));
    });
    let mut lossless = m.sigma == 0.0;
    if ui
        .checkbox(&mut lossless, "Lossless  (σ = 0)")
        .on_hover_text("Switch conduction off to compare")
        .changed()
    {
        if lossless {
            *memory = m.sigma;
            m.sigma = 0.0;
        } else {
            m.sigma = memory.max(1e-6);
        }
    }
    if !lossless {
        ui.horizontal(|ui| {
            ui.label("σ");
            si_slider(ui, &mut m.sigma, 1e-6..=1e8, "S/m");
        });
        let mut p = m.loss_tangent(freq_hz);
        ui.horizontal(|ui| {
            ui.label("σ/ωε");
            let r = ui.add(
                Slider::new(&mut p, 1e-4..=1e10)
                    .logarithmic(true)
                    .clamping(SliderClamping::Edits)
                    .custom_formatter(|v, _| fmt::automatic(|| fmt::sig(v, 3))),
            );
            if r.changed() {
                m.sigma = m.sigma_for(freq_hz, p).clamp(1e-12, 1e9);
            }
        })
        .response
        .on_hover_text("Loss tangent: sets σ for this f and εr");
    }
}

/// What to draw and how wide.
pub fn display(ui: &mut Ui, st: &mut MediaState) {
    if st.scene == Scene::Single {
        ui.horizontal(|ui| {
            ui.label("View");
            ui.selectable_value(&mut st.view, View::Graph, "Graph");
            ui.selectable_value(&mut st.view, View::Oblique, "3-D");
        });
    }
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut st.show.e, "E");
        ui.checkbox(&mut st.show.h, "H");
        ui.checkbox(&mut st.show.envelope, "Envelope");
    });
    match st.scene {
        Scene::Single => {
            ui.checkbox(&mut st.show.reference, "Lossless reference")
                .on_hover_text("The same wave with σ = 0");
        }
        Scene::Boundary => {
            ui.checkbox(&mut st.show.parts, "Incident and reflected parts");
        }
    }
    ui.checkbox(&mut st.show.markers, "δ and λ markers");
    ui.checkbox(&mut st.show.power, "Power plot");
    ui.separator();
    ui.checkbox(&mut st.auto_span, "Fit window to the wave");
    if !st.auto_span {
        ui.add(
            Slider::new(&mut st.span_wl, 0.25..=100.0)
                .logarithmic(true)
                .text("λ shown"),
        );
    }
}

fn regime_note(r: Regime) -> &'static str {
    match r {
        Regime::Lossless => "No attenuation; E and H in phase; η real.",
        Regime::LowLoss => "β and |η| as if lossless; small α set by σ.",
        Regime::General => "Neither shortcut is accurate here.",
        Regime::GoodConductor => "α = β = 1/δ; H lags E by 45°.",
    }
}

/// Numbers for the single-medium scene.
pub fn readout(ui: &mut Ui, st: &MediaState) {
    let w = st.wave();
    let m = &st.medium;
    let regime = w.regime();
    ui.label(RichText::new(regime.label()).strong());
    ui.label(RichText::new(regime_note(regime)).small().weak());
    ui.add_space(2.0);
    let mut rows = vec![
        ("σ/ωε", fmt::sig(w.loss_tangent, 4)),
        (
            "α",
            format!(
                "{}  ({})",
                fmt::plain(w.alpha, "Np/m"),
                fmt::plain(w.db_per_m(), "dB/m")
            ),
        ),
        ("β", fmt::plain(w.beta, "rad/m")),
        ("λ = 2π/β", fmt::si(w.wavelength(), "m")),
        (
            "v_p = ω/β",
            format!(
                "{}  ({} c)",
                fmt::si(w.v_phase(), "m/s"),
                fmt::sig(w.v_phase() / C0, 3)
            ),
        ),
    ];
    if w.alpha > 0.0 {
        rows.push(("v_g = dω/dβ", fmt::si(m.group_velocity(st.freq_hz), "m/s")));
        rows.push(("δ = 1/α", fmt::si(w.depth(), "m")));
        rows.push(("δ / λ", fmt::sig(w.depth() / w.wavelength(), 3)));
        rows.push((
            "loss per λ",
            format!("{} dB", fmt::sig(w.db_per_wavelength(), 4)),
        ));
    }
    rows.push(("η", fmt::polar_unit(w.eta, "Ω")));
    if w.alpha > 0.0 {
        rows.push((
            "H lags E by",
            format!(
                "{}°  ({})",
                fmt::fixed(w.tau().to_degrees(), 2),
                fmt::si(w.tau() / w.omega, "s")
            ),
        ));
        rows.push(("σ = ωε at", fmt::si(m.crossover_hz(), "Hz")));
    }
    table(ui, "media_readout", &rows);
}

/// Exact values against the regime shortcut.
pub fn approximation(ui: &mut Ui, st: &MediaState) {
    let w = st.wave();
    let Some(a) = st.medium.approx(st.freq_hz) else {
        let why = if w.alpha == 0.0 {
            "Lossless: the exact forms are already simple."
        } else {
            "0.1 < σ/ωε < 10: no shortcut, use the exact γ and η."
        };
        ui.label(RichText::new(why).weak());
        return;
    };
    let formula = match w.regime() {
        Regime::LowLoss => "α ≈ (σ/2)√(μ/ε),  β ≈ ω√(με),  arg η ≈ σ/2ωε",
        _ => "α = β = √(πfμσ),  η = (1 + j)α/σ",
    };
    ui.label(RichText::new(formula).small());
    let err = |approx: f64, exact: f64| fmt::percent((approx - exact).abs() / exact.abs());
    table(
        ui,
        "media_approx",
        &[
            (
                "α",
                format!(
                    "{}  (off {})",
                    fmt::plain(a.alpha, "Np/m"),
                    err(a.alpha, w.alpha)
                ),
            ),
            (
                "β",
                format!(
                    "{}  (off {})",
                    fmt::plain(a.beta, "rad/m"),
                    err(a.beta, w.beta)
                ),
            ),
            (
                "|η|",
                format!(
                    "{}  (off {})",
                    fmt::si(a.eta.norm(), "Ω"),
                    err(a.eta.norm(), w.eta.norm())
                ),
            ),
            (
                "arg η",
                format!(
                    "{}°  (exact {}°)",
                    fmt::fixed(a.eta.arg().to_degrees(), 2),
                    fmt::fixed(w.tau().to_degrees(), 2)
                ),
            ),
        ],
    );
}

/// Numbers for the two-media scene.
pub fn boundary_readout(ui: &mut Ui, st: &MediaState) {
    let i = st.interface();
    let mut rows = vec![
        ("Γ = (η₂−η₁)/(η₂+η₁)", fmt::polar(i.refl, 4)),
        ("τ = 1 + Γ", fmt::polar(i.trans, 4)),
        ("reflected power", fmt::percent(i.refl.norm_sqr())),
        ("entering medium 2", fmt::percent(i.transmitted_fraction())),
    ];
    if i.w1.alpha == 0.0 {
        rows.push(("SWR in medium 1", fmt::sig(i.swr(), 4)));
    }
    rows.extend([
        ("η₁", fmt::polar_unit(i.w1.eta, "Ω")),
        ("η₂", fmt::polar_unit(i.w2.eta, "Ω")),
        ("λ₁", fmt::si(i.w1.wavelength(), "m")),
        ("λ₂", fmt::si(i.w2.wavelength(), "m")),
    ]);
    if i.w2.alpha > 0.0 {
        rows.push(("δ₂", fmt::si(i.w2.depth(), "m")));
    }
    table(ui, "boundary_readout", &rows);
    ui.add_space(2.0);
    let note = match i.w2.regime() {
        Regime::GoodConductor => {
            "Conductor: E almost cancels at the surface, H nearly doubles, \
             and the little that enters dies within a few δ."
        }
        _ if i.refl.norm() < 1e-9 => "Equal impedances: no reflection.",
        _ if i.refl.re < 0.0 => {
            "η₂ < η₁: reflected E is inverted, a minimum of E sits at the boundary."
        }
        _ => "η₂ > η₁: reflected E adds, a maximum of E sits at the boundary.",
    };
    ui.label(RichText::new(note).small().weak());
}

/// Where θ, τ and ∠γ sit.
pub fn angles(ui: &mut Ui, w: &PlaneWave) {
    let pal = Palette::of(ui);
    let size = vec2(ui.available_width().min(260.0), 168.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(rect);
    lab_ui::render::inset(&p, rect, &pal);
    let origin = pos2(rect.left() + 34.0, rect.bottom() - 22.0);
    let len = (rect.height() - 44.0).min(rect.width() - 96.0);
    let axis = Stroke::new(1.0, pal.frame);
    let font = FontId::proportional(11.5);
    p.line_segment([origin, origin + vec2(len + 12.0, 0.0)], axis);
    p.line_segment([origin, origin - vec2(0.0, len + 12.0)], axis);
    p.text(
        origin + vec2(len + 8.0, 4.0),
        Align2::CENTER_TOP,
        "Re",
        font.clone(),
        pal.weak,
    );
    p.text(
        origin - vec2(5.0, len + 6.0),
        Align2::RIGHT_CENTER,
        "Im",
        font.clone(),
        pal.weak,
    );
    let theta = w.loss_tangent.atan();
    let tau = w.tau();
    let half_pi = std::f64::consts::FRAC_PI_2;
    let ray = |angle: f64, scale: f32, color: Color32, label: &str, anchor: Align2| {
        let dir = vec2(angle.cos() as f32, -(angle.sin() as f32)) * len * scale;
        lab_ui::plot::arrow(&p, origin, origin + dir, Stroke::new(2.0, color));
        p.text(origin + dir * 1.06, anchor, label, font.clone(), pal.ink);
    };
    // quarter circle for scale
    let arc: Vec<_> = (0..=24)
        .map(|k| {
            let a = half_pi * k as f64 / 24.0;
            origin + vec2(a.cos() as f32, -(a.sin() as f32)) * len
        })
        .collect();
    p.line(arc, Stroke::new(1.0, pal.grid));
    ray(
        half_pi - theta,
        1.0,
        pal.reference,
        "σ + jωε",
        Align2::LEFT_BOTTOM,
    );
    ray(half_pi - tau, 0.82, pal.fwd, "γ", Align2::RIGHT_BOTTOM);
    ray(tau, 0.82, pal.e, "η", Align2::LEFT_TOP);
    let deg = |x: f64| fmt::fixed(x.to_degrees(), 1);
    ui.label(
        RichText::new(format!(
            "θ = atan(σ/ωε) = {}°\narg η = τ = θ/2 = {}°\narg γ = 90° − τ = {}°",
            deg(theta),
            deg(tau),
            deg(half_pi - tau)
        ))
        .small(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawing_the_panel_never_edits_the_medium() {
        // σ/ωε far outside the slider's range
        for (f, sigma) in [(1e4, 5.8e7), (1e11, 1e-6), (1e9, 1e-9)] {
            let ctx = egui::Context::default();
            let mut m = Material::new(4.0, 1.0, sigma);
            let mut memory = 0.0;
            for _ in 0..3 {
                ctx.run_ui(Default::default(), |ui| {
                    material(ui, &mut m, f, &mut memory);
                })
                .drop_without_applying_deltas();
            }
            assert_eq!(m.sigma, sigma, "f = {f}");
        }
    }
}
