//! Side-panel controls for a chart.
//!
//! Independent functions; place them anywhere.

use egui::{Color32, DragValue, Grid, RichText, Ui};
use rf_core::{
    gamma_polar, gamma_to_z, quarter_wave, rotate, single_stub, y_to_gamma, z_to_gamma, Readout,
    StubKind, C64,
};

use crate::fmt;
use crate::state::{Overlay, SmithState, Tool};

/// How a typed-in point is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EntryMode {
    Ohms,
    Normalized,
    Polar,
    AdmittanceMs,
    AdmittanceNorm,
}

impl EntryMode {
    const ALL: [EntryMode; 5] = [
        EntryMode::Ohms,
        EntryMode::Normalized,
        EntryMode::Polar,
        EntryMode::AdmittanceMs,
        EntryMode::AdmittanceNorm,
    ];

    fn label(self) -> &'static str {
        match self {
            EntryMode::Ohms => "Z = R + jX  (Ω)",
            EntryMode::Normalized => "z = r + jx",
            EntryMode::Polar => "Γ = |Γ| ∠ θ",
            EntryMode::AdmittanceMs => "Y = G + jB  (mS)",
            EntryMode::AdmittanceNorm => "y = g + jb",
        }
    }

    fn fields(self) -> (&'static str, &'static str) {
        match self {
            EntryMode::Ohms => ("R", "X"),
            EntryMode::Normalized => ("r", "x"),
            EntryMode::Polar => ("|Γ|", "θ°"),
            EntryMode::AdmittanceMs => ("G", "B"),
            EntryMode::AdmittanceNorm => ("g", "b"),
        }
    }
}

/// Scratch values of the input widgets.
#[derive(Clone, Debug)]
pub(crate) struct Entry {
    mode: EntryMode,
    a: f64,
    b: f64,
    travel: f64,
    toward_generator: bool,
    stub: StubKind,
}

impl Default for Entry {
    fn default() -> Self {
        Self {
            mode: EntryMode::Ohms,
            a: 100.0,
            b: 50.0,
            travel: 0.125,
            toward_generator: true,
            stub: StubKind::Shunt,
        }
    }
}

impl Entry {
    fn gamma(&self, z0: f64) -> C64 {
        let v = C64::new(self.a, self.b);
        match self.mode {
            EntryMode::Ohms => z_to_gamma(v / z0),
            EntryMode::Normalized => z_to_gamma(v),
            EntryMode::Polar => gamma_polar(self.a, self.b),
            EntryMode::AdmittanceMs => y_to_gamma(v * 1e-3 * z0),
            EntryMode::AdmittanceNorm => y_to_gamma(v),
        }
    }
}

/// Tool selector with a hint line.
pub fn tools(ui: &mut Ui, st: &mut SmithState) {
    ui.horizontal_wrapped(|ui| {
        for t in Tool::ALL {
            ui.selectable_value(&mut st.tool, t, t.label())
                .on_hover_text(t.hint());
        }
    });
    ui.label(RichText::new(st.tool.hint()).weak().small());
}

/// Grid, rim and helper toggles.
pub fn display(ui: &mut Ui, st: &mut SmithState) {
    let o = &mut st.opts;
    Grid::new("smith_display").num_columns(2).show(ui, |ui| {
        ui.checkbox(&mut o.z_grid, "Impedance grid");
        ui.checkbox(&mut o.y_grid, "Admittance grid");
        ui.end_row();
        ui.checkbox(&mut o.labels, "Grid labels");
        ui.checkbox(&mut o.rim, "Rim scales");
        ui.end_row();
        ui.checkbox(&mut o.snap, "Snap");
        ui.checkbox(&mut o.hover_readout, "Cursor readout");
        ui.end_row();
    });
    ui.label(RichText::new("For the selected point").weak().small());
    Grid::new("smith_helpers").num_columns(2).show(ui, |ui| {
        ui.checkbox(&mut o.swr_circle, "SWR circle");
        ui.checkbox(&mut o.extrema, "V max / V min");
        ui.end_row();
        ui.checkbox(&mut o.radial, "Radial to rim");
        ui.checkbox(&mut o.rx_curves, "r and x curves");
        ui.end_row();
        ui.checkbox(&mut o.admittance_twin, "Admittance twin");
        ui.end_row();
    });
    ui.label(RichText::new(format!("zoom ×{}", fmt::capped(st.view.zoom as f64, 3, 3))).weak());
}

/// Reference impedance, frequency, velocity factor.
pub fn line_setup(ui: &mut Ui, st: &mut SmithState) {
    Grid::new("smith_line").num_columns(2).show(ui, |ui| {
        ui.label("Z0");
        ui.add(
            DragValue::new(&mut st.z0)
                .speed(0.5)
                .range(0.1..=10_000.0)
                .suffix(" Ω"),
        );
        ui.end_row();
        ui.label("Lengths");
        ui.checkbox(&mut st.physical_lengths, "also in metres");
        ui.end_row();
        if st.physical_lengths {
            let mut mhz = st.medium.freq_hz / 1e6;
            ui.label("Frequency");
            if ui
                .add(
                    DragValue::new(&mut mhz)
                        .speed(1.0)
                        .range(0.001..=1e6)
                        .suffix(" MHz"),
                )
                .changed()
            {
                st.medium.freq_hz = mhz * 1e6;
            }
            ui.end_row();
            ui.label("Velocity factor");
            ui.add(
                DragValue::new(&mut st.medium.velocity_factor)
                    .speed(0.005)
                    .range(0.01..=1.0),
            );
            ui.end_row();
            ui.label("λ on the line");
            ui.label(fmt::metres(st.medium.wavelength()));
            ui.end_row();
        }
    });
}

/// Type in a point.
pub fn add_point(ui: &mut Ui, st: &mut SmithState) {
    egui::ComboBox::from_id_salt("smith_entry_mode")
        .selected_text(st.entry.mode.label())
        .show_ui(ui, |ui| {
            for m in EntryMode::ALL {
                ui.selectable_value(&mut st.entry.mode, m, m.label());
            }
        });
    let (la, lb) = st.entry.mode.fields();
    let speed = if matches!(st.entry.mode, EntryMode::Ohms | EntryMode::AdmittanceMs) {
        0.5
    } else {
        0.01
    };
    ui.horizontal(|ui| {
        ui.label(la);
        ui.add(DragValue::new(&mut st.entry.a).speed(speed));
        ui.label(lb);
        let speed_b = if st.entry.mode == EntryMode::Polar {
            1.0
        } else {
            speed
        };
        ui.add(DragValue::new(&mut st.entry.b).speed(speed_b));
    });
    let g = st.entry.gamma(st.z0);
    let ok = g.re.is_finite() && g.im.is_finite() && g.norm() <= 1.0 + 1e-9;
    ui.horizontal(|ui| {
        if ui.add_enabled(ok, egui::Button::new("Add point")).clicked() {
            st.add_marker(g, "entered");
        }
        if ok {
            ui.label(RichText::new(format!("z = {}", fmt::complex(gamma_to_z(g), 3))).weak());
        } else {
            ui.colored_label(Color32::from_rgb(213, 94, 0), "outside the chart");
        }
    });
}

/// The list of points.
pub fn point_list(ui: &mut Ui, st: &mut SmithState) {
    if st.markers.is_empty() {
        ui.label(RichText::new("No points yet.").weak());
        return;
    }
    let mut remove = None;
    for i in 0..st.markers.len() {
        ui.horizontal(|ui| {
            ui.color_edit_button_srgba(&mut st.markers[i].color);
            let selected = st.selected == Some(i);
            let text = format!(
                "{}   {}",
                st.markers[i].name,
                fmt::complex(gamma_to_z(st.markers[i].gamma), 3)
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("✖").on_hover_text("Delete").clicked() {
                    remove = Some(i);
                }
                ui.checkbox(&mut st.markers[i].visible, "")
                    .on_hover_text("Show");
                // long numbers wrap in what is left
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::selectable(selected, text).wrap())
                        .on_hover_text(st.markers[i].note.clone())
                        .clicked()
                    {
                        st.selected = if selected { None } else { Some(i) };
                    }
                });
            });
        });
    }
    if let Some(i) = remove {
        st.remove_marker(i);
    }
    ui.horizontal(|ui| {
        if ui.button("Clear all").clicked() {
            st.clear();
        }
        if !st.swr_circles.is_empty() && ui.button("Clear circles").clicked() {
            st.swr_circles.clear();
        }
        if st.overlay.is_some() && ui.button("Clear construction").clicked() {
            st.overlay = None;
        }
    });
}

/// Rename and reposition the selection.
pub fn edit_selected(ui: &mut Ui, st: &mut SmithState) {
    let Some(i) = st.selected.filter(|&i| i < st.markers.len()) else {
        return;
    };
    let z0 = st.z0;
    let m = &mut st.markers[i];
    ui.horizontal(|ui| {
        ui.label("Name");
        ui.add(egui::TextEdit::singleline(&mut m.name).desired_width(90.0));
    });
    let z = gamma_to_z(m.gamma) * z0;
    if z.re.is_finite() && z.im.is_finite() {
        let (mut r, mut x) = (z.re, z.im);
        ui.horizontal(|ui| {
            ui.label("R");
            let a = ui
                .add(
                    DragValue::new(&mut r)
                        .speed(0.5)
                        .range(0.0..=1e9)
                        .suffix(" Ω"),
                )
                .changed();
            ui.label("X");
            let b = ui
                .add(DragValue::new(&mut x).speed(0.5).suffix(" Ω"))
                .changed();
            if a || b {
                m.gamma = z_to_gamma(C64::new(r, x) / z0);
            }
        });
    }
}

fn row(ui: &mut Ui, name: &str, value: String) {
    ui.label(RichText::new(name).weak());
    ui.monospace(value);
    ui.end_row();
}

/// Every number for one Γ.
pub fn readout_grid(ui: &mut Ui, st: &SmithState, id: &str, g: C64) {
    let r = Readout::new(g);
    let z0 = st.z0;
    Grid::new(id)
        .num_columns(2)
        .spacing([10.0, 3.0])
        .show(ui, |ui| {
            row(ui, "Γ", fmt::gamma(g, 4));
            row(ui, "", fmt::complex(g, 4));
            row(ui, "z", fmt::complex(r.z, 4));
            row(ui, "Z", format!("{} Ω", fmt::complex(r.z * z0, 4)));
            row(ui, "y", fmt::complex(r.y, 4));
            row(ui, "Y", format!("{} mS", fmt::complex(r.y / z0 * 1e3, 4)));
            row(ui, "SWR", fmt::sig(r.swr, 4));
            row(
                ui,
                "Return loss",
                format!("{} dB", fmt::capped(r.return_loss_db, 4, 4)),
            );
            row(
                ui,
                "Mismatch loss",
                format!("{} dB", fmt::capped(r.mismatch_loss_db, 3, 4)),
            );
            row(
                ui,
                "Power reflected",
                format!("{} %", fmt::capped(r.reflected_power * 100.0, 3, 4)),
            );
            row(ui, "Toward generator", fmt::lambda(r.wtg));
            row(ui, "Toward load", fmt::lambda(r.wtl));
            row(ui, "To V max", st.length_text(r.d_vmax));
            row(ui, "To V min", st.length_text(r.d_vmin));
        });
}

/// Readout of the selection, else the cursor.
pub fn readout(ui: &mut Ui, st: &SmithState) {
    if let Some(m) = st.selected_marker() {
        ui.label(RichText::new(format!("Point {}", m.name)).strong());
        if !m.note.is_empty() {
            ui.label(RichText::new(&m.note).weak().small());
        }
        readout_grid(ui, st, "smith_readout", m.gamma);
    } else if let Some(g) = st.hover.filter(|g| g.norm() <= 1.0) {
        ui.label(RichText::new("Under the cursor").strong());
        readout_grid(ui, st, "smith_readout", g);
    } else {
        ui.label(RichText::new("Select a point or hover over the chart.").weak());
    }
}

/// Move the selection along the line.
pub fn travel(ui: &mut Ui, st: &mut SmithState) {
    let Some(src) = st.selected_marker().cloned() else {
        ui.label(RichText::new("Select a point first.").weak());
        return;
    };
    ui.horizontal(|ui| {
        ui.label("d");
        ui.add(
            DragValue::new(&mut st.entry.travel)
                .speed(0.001)
                .range(0.0..=5.0)
                .suffix(" λ")
                .max_decimals(4),
        );
        ui.selectable_value(&mut st.entry.toward_generator, true, "to generator");
        ui.selectable_value(&mut st.entry.toward_generator, false, "to load");
    });
    let d = if st.entry.toward_generator {
        st.entry.travel
    } else {
        -st.entry.travel
    };
    let g = rotate(src.gamma, d);
    let z = gamma_to_z(g);
    ui.monospace(format!("z = {}", fmt::complex(z, 4)));
    ui.monospace(format!("Z = {} Ω", fmt::complex(z * st.z0, 4)));
    if st.physical_lengths {
        ui.label(RichText::new(fmt::metres(st.medium.to_metres(st.entry.travel))).weak());
    }
    ui.horizontal(|ui| {
        if ui.button("Show").clicked() {
            st.overlay = Some(Overlay::Travel { from: src.gamma, d });
        }
        if ui.button("Add as point").clicked() {
            let dir = if d >= 0.0 {
                "toward generator"
            } else {
                "toward load"
            };
            st.add_marker(
                g,
                format!("{} moved {} {dir}", src.name, fmt::lambda(d.abs())),
            );
            st.overlay = Some(Overlay::Travel { from: src.gamma, d });
        }
    });
}

/// Single-stub and quarter-wave matching.
pub fn matching(ui: &mut Ui, st: &mut SmithState) {
    let Some(load) = st.selected_marker().map(|m| m.gamma) else {
        ui.label(RichText::new("Select the load point first.").weak());
        return;
    };
    ui.horizontal(|ui| {
        ui.label("Single stub");
        ui.selectable_value(&mut st.entry.stub, StubKind::Shunt, "shunt");
        ui.selectable_value(&mut st.entry.stub, StubKind::Series, "series");
    });
    let sols = single_stub(load, st.entry.stub);
    if sols.is_empty() {
        ui.label(RichText::new("No stub match: the load is matched or lossless.").weak());
    }
    for (i, sol) in sols.iter().enumerate() {
        ui.horizontal(|ui| {
            if ui.button(format!("Show {}", i + 1)).clicked() {
                st.overlay = Some(Overlay::Stub { load, sol: *sol });
            }
            ui.vertical(|ui| {
                ui.monospace(format!("d = {}", st.length_text(sol.d)));
                ui.monospace(format!("short stub {}", fmt::lambda(sol.len_short)));
                ui.monospace(format!("open stub  {}", fmt::lambda(sol.len_open)));
            });
        });
    }
    ui.separator();
    ui.label("Quarter-wave transformer");
    for (i, q) in quarter_wave(load).iter().enumerate() {
        ui.horizontal(|ui| {
            if ui.button(format!("Show {}", i + 1)).clicked() {
                st.overlay = Some(Overlay::QuarterWave { load, sol: *q });
            }
            ui.vertical(|ui| {
                let place = if q.at_vmax { "V max" } else { "V min" };
                ui.monospace(format!("d = {}  ({place})", st.length_text(q.d)));
                ui.monospace(format!("section Z0 = {} Ω", fmt::sig(q.z0t * st.z0, 4)));
            });
        });
    }
}
