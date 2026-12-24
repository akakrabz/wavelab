//! Side-panel controls, readout and status.

use egui::{RichText, Slider, Ui};
use lab_ui::scene3d::{CameraPreset, Projection};
use lab_ui::widgets::{si_slider, table};
use lab_ui::{fmt, Palette};
use rf_core::{ArrayAxis, Element};
use std::f64::consts::TAU;

use crate::state::{FieldState, HALF_RANGE};

/// Requests from the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    OpenAntennas,
}

/// Link toggle, summary, local editor.
pub fn emitter(ui: &mut Ui, st: &mut FieldState) -> Option<Action> {
    let mut act = None;
    let mut linked = st.linked;
    if ui
        .checkbox(&mut linked, "Linked to Antennas tab")
        .on_hover_text("Follow the element and array set in the Antennas tab")
        .changed()
    {
        st.set_linked(linked);
    }
    ui.label(RichText::new(st.summary()).strong());
    if ui.button("Open Antennas tab").clicked() {
        act = Some(Action::OpenAntennas);
    }
    if st.linked {
        ui.label(
            RichText::new("Unlink to edit a local copy here.")
                .weak()
                .small(),
        );
        return act;
    }
    local_editor(ui, st);
    act
}

/// Edit the unlinked copy.
fn local_editor(ui: &mut Ui, st: &mut FieldState) {
    let ant = &mut st.antenna;
    let len = match ant.element {
        Element::Dipole { len_wl } => len_wl,
        _ => 0.5,
    };
    ui.horizontal_wrapped(|ui| {
        let e = &mut ant.element;
        if ui
            .selectable_label(*e == Element::Isotropic, "Isotropic")
            .clicked()
        {
            *e = Element::Isotropic;
        }
        if ui
            .selectable_label(*e == Element::Hertzian, "Hertzian")
            .clicked()
        {
            *e = Element::Hertzian;
        }
        let is_dipole = matches!(e, Element::Dipole { .. });
        if ui.selectable_label(is_dipole, "Dipole").clicked() {
            *e = Element::Dipole { len_wl: len };
        }
    });
    if let Element::Dipole { len_wl } = &mut ant.element {
        ui.horizontal(|ui| {
            ui.label("L");
            ui.add(
                Slider::new(len_wl, 0.05..=3.0)
                    .clamping(egui::SliderClamping::Edits)
                    .fixed_decimals(2)
                    .suffix(" λ"),
            );
        });
    }
    let arr = &mut ant.array;
    ui.horizontal(|ui| {
        ui.label("N");
        ui.add(Slider::new(&mut arr.n, 1..=16).clamping(egui::SliderClamping::Edits));
    });
    if arr.n > 1 {
        ui.horizontal(|ui| {
            ui.label("d");
            ui.add(
                Slider::new(&mut arr.spacing_wl, 0.05..=2.0)
                    .clamping(egui::SliderClamping::Edits)
                    .fixed_decimals(2)
                    .suffix(" λ"),
            );
        });
        let mut deg = arr.phase.to_degrees();
        ui.horizontal(|ui| {
            ui.label("α");
            if ui
                .add(
                    Slider::new(&mut deg, -180.0..=180.0)
                        .clamping(egui::SliderClamping::Edits)
                        .fixed_decimals(0)
                        .suffix("°"),
                )
                .changed()
            {
                arr.phase = deg.to_radians();
            }
        });
        ui.horizontal(|ui| {
            ui.label("axis");
            ui.selectable_value(&mut arr.axis, ArrayAxis::X, "x' (side by side)");
            ui.selectable_value(&mut arr.axis, ArrayAxis::Z, "z' (collinear)");
        });
    }
    ui.horizontal(|ui| {
        ui.label("f");
        si_slider(ui, &mut st.freq_hz, 1e6..=1e11, "Hz");
    });
}

/// Emitter centre sliders.
pub fn position(ui: &mut Ui, st: &mut FieldState) {
    let h = st.half;
    for (i, name) in ["x", "y", "z"].iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(*name);
            ui.add(
                Slider::new(&mut st.pose.position[i], -h..=h)
                    .clamping(egui::SliderClamping::Edits)
                    .fixed_decimals(2)
                    .suffix(" λ"),
            );
        });
    }
    if ui.button("Centre").clicked() {
        st.pose.position = [0.0; 3];
    }
}

/// Tilt, azimuth, roll.
pub fn orientation(ui: &mut Ui, st: &mut FieldState) {
    let p = &mut st.pose;
    let rows: [(&str, &mut f64, f64, f64, &str); 3] = [
        (
            "tilt",
            &mut p.tilt_deg,
            0.0,
            180.0,
            "Lean z' away from z, toward +x",
        ),
        (
            "azimuth",
            &mut p.azimuth_deg,
            -180.0,
            180.0,
            "Then turn about world z",
        ),
        (
            "roll",
            &mut p.roll_deg,
            -180.0,
            180.0,
            "First spin about z'",
        ),
    ];
    for (name, v, lo, hi, tip) in rows {
        ui.horizontal(|ui| {
            ui.label(name);
            ui.add(
                Slider::new(v, lo..=hi)
                    .clamping(egui::SliderClamping::Edits)
                    .fixed_decimals(0)
                    .suffix("°"),
            )
            .on_hover_text(tip);
        });
    }
    if ui.button("Upright").clicked() {
        p.tilt_deg = 0.0;
        p.azimuth_deg = 0.0;
        p.roll_deg = 0.0;
    }
}

/// Box half size.
pub fn box_size(ui: &mut Ui, st: &mut FieldState) {
    let mut h = st.half;
    ui.horizontal(|ui| {
        ui.label("±");
        if ui
            .add(
                Slider::new(&mut h, HALF_RANGE)
                    .clamping(egui::SliderClamping::Edits)
                    .fixed_decimals(1)
                    .suffix(" λ"),
            )
            .changed()
        {
            st.set_half(h);
            st.touch();
        }
    });
    let edge = 2.0 * st.half * st.wavelength();
    ui.label(RichText::new(format!("edge = {}", fmt::metres(edge))).weak());
}

/// Every layer with its controls.
pub fn layers(ui: &mut Ui, st: &mut FieldState, pal: Palette) {
    st.radiation();
    let (src, generation) = st.source();
    let cam = st.camera;
    let ctx = st.ctx(src.as_ref(), generation, pal, &cam, false);
    for i in 0..st.layers.len() {
        st.layers.ui(i, ui, &ctx);
    }
}

/// View presets and projection.
pub fn camera(ui: &mut Ui, st: &mut FieldState) {
    ui.horizontal_wrapped(|ui| {
        for p in CameraPreset::ALL {
            if ui.button(p.name()).clicked() {
                st.camera.look(p);
            }
        }
    });
    ui.horizontal(|ui| {
        let c = &mut st.camera;
        ui.selectable_value(&mut c.projection, Projection::Perspective, "Perspective");
        ui.selectable_value(&mut c.projection, Projection::Orthographic, "Orthographic");
    });
}

/// Furniture toggles.
pub fn display(ui: &mut Ui, st: &mut FieldState) {
    let s = &mut st.show;
    ui.checkbox(&mut s.frame, "Box with λ ticks");
    ui.checkbox(&mut s.floor, "Floor grid and shadows");
    ui.checkbox(&mut s.emitter, "Emitter");
    ui.checkbox(&mut s.arrows, "Axis and beam arrows");
    ui.checkbox(&mut s.gizmo, "Orientation gizmo");
}

/// Emitter, sizes and field regions.
pub fn readout(ui: &mut Ui, st: &mut FieldState, pal: Palette) {
    let wl = st.wavelength();
    let rad = st.radiation();
    let d = st.size_wl();
    let n = st.antenna.array.n.max(1);
    let rows = vec![
        ("Emitter", st.summary()),
        ("Elements", n.to_string()),
        (
            "D",
            format!(
                "{} ({} dBi)",
                fmt::fixed(rad.directivity(), 2),
                fmt::fixed(rad.dbi(), 2)
            ),
        ),
        ("f", fmt::si(st.freq_hz, "Hz")),
        ("λ", fmt::metres(wl)),
    ];
    table(ui, "field3d_emitter", &rows);
    ui.separator();
    let reactive = (1.0 / TAU).max(0.62 * (d * d * d).sqrt());
    let fraunhofer = 2.0 * d * d;
    let corner = far_corner(st);
    let lam = |x: f64| format!("{} λ = {}", fmt::fixed(x, 2), fmt::metres(x * wl));
    let rows = vec![
        (
            "Box",
            format!(
                "±{} λ = ±{}",
                fmt::fixed(st.half, 1),
                fmt::metres(st.half * wl)
            ),
        ),
        ("Emitter size D", lam(d)),
        ("Reactive near field", format!("r < {}", lam(reactive))),
        ("Far field 2D²/λ", lam(fraunhofer)),
        ("Farthest corner", lam(corner)),
    ];
    table(ui, "field3d_regions", &rows);
    ui.label(
        RichText::new(
            "Reactive: max(λ/2π, 0.62√(D³/λ)). Far field also needs r much larger than λ and D.",
        )
        .weak()
        .small(),
    );
    let (src, generation) = st.source();
    let cam = st.camera;
    let ctx = st.ctx(src.as_ref(), generation, pal, &cam, false);
    let extra = st.layers.readout(&ctx);
    if !extra.is_empty() {
        ui.separator();
        let rows: Vec<(&str, String)> =
            extra.iter().map(|(a, b)| (a.as_str(), b.clone())).collect();
        table(ui, "field3d_layers", &rows);
    }
}

/// Emitter to the farthest box corner.
fn far_corner(st: &FieldState) -> f64 {
    let p = st.pose.position;
    let h = st.half;
    (0..3).map(|i| (p[i].abs() + h).powi(2)).sum::<f64>().sqrt()
}

/// Two status lines: what and how.
pub fn status(st: &mut FieldState) -> (String, String) {
    let link = if st.linked {
        "linked to Antennas tab"
    } else {
        "local copy, unlinked"
    };
    let (src, _) = st.source();
    let what = format!(
        "Simulating: {} · {link} · f = {}",
        st.summary(),
        fmt::si(st.freq_hz, "Hz")
    );
    let how = format!(
        "Field model: {} · assumed currents, no coupling or loss · time slowed to watch",
        src.model()
    );
    (what, how)
}
