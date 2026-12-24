//! Antennas tab.

use antenna_sim::{panels, AntennaState, View, Which, PRESETS};
use egui::CollapsingHeader;

use crate::app::StartOptions;
use crate::module::{Module, Request};
use crate::tab_frame::{central, examples, play, section, TabFrame};

const TITLE: &str = "Antennas";
/// First array example.
const ARRAYS: Option<usize> = Some(4);

pub struct AntennaModule {
    state: AntennaState,
    pub(crate) frame: TabFrame,
    /// Last configuration broadcast.
    sent: Option<(rf_core::Antenna, f64)>,
}

impl AntennaModule {
    pub fn new(start: &StartOptions) -> Self {
        let mut me = Self {
            state: AntennaState::default(),
            frame: TabFrame::new("antenna"),
            sent: None,
        };
        me.load(start.preset_for(TITLE).unwrap_or(1));
        start.apply_clock(&mut me.state.clock);
        if let Some(v) = start.view_for(TITLE) {
            me.state.set_view(v);
        }
        me
    }

    fn load(&mut self, i: usize) {
        if let Some(p) = PRESETS.get(i) {
            (p.apply)(&mut self.state);
            self.frame.about = p.about;
        }
    }

    /// Broadcast the configuration if it changed.
    fn announce(&mut self, out: &mut Vec<Request>) {
        let now = (self.state.antenna(), self.state.freq_hz);
        if self.sent != Some(now) {
            self.sent = Some(now);
            out.push(Request::AntennaConfig {
                antenna: now.0,
                freq_hz: now.1,
            });
        }
    }
}

impl Module for AntennaModule {
    fn title(&self) -> &'static str {
        TITLE
    }

    fn start(&mut self, out: &mut Vec<Request>) {
        self.announce(out);
    }

    fn ui(&mut self, ui: &mut egui::Ui, out: &mut Vec<Request>) {
        let st = &mut self.state;
        let pick = self.frame.bar(ui, |frame, ui| {
            let pick = examples(ui, PRESETS.iter().map(|p| (p.title, p.about)), ARRAYS);
            panels::mode(ui, st);
            ui.separator();
            if st.view == View::Wave {
                play(ui, &mut st.clock);
                ui.separator();
            }
            frame.toggles(ui);
            pick
        });
        if let Some(i) = pick {
            self.load(i);
        }
        let Self {
            state: st, frame, ..
        } = self;
        let hint = match st.view {
            View::Cuts => {
                "Drag on a cut to move its cursor · far field of ideal currents: \
                 element pattern × array factor, no mutual coupling or loss"
            }
            View::Solid => {
                "Drag to rotate · far field of ideal currents: \
                 element pattern × array factor, no mutual coupling or loss"
            }
            View::Wave => {
                "Scalar far-field-style model: each element sends a spherical wave weighted \
                 by its own pattern · not a near-field solution · time is slowed to watch"
            }
        };
        frame.status(ui, frame.about, hint);
        frame.controls(ui, 270.0, 235.0, |ui| {
            section(ui, "Element", |ui| panels::element(ui, st));
            section(ui, "Array", |ui| panels::array(ui, st));
            section(ui, "Display", |ui| panels::display(ui, st));
        });
        frame.readout(ui, 310.0, 260.0, |ui| {
            section(ui, "Pattern", |ui| panels::pattern_readout(ui, st));
            let phi = lab_ui::fmt::fixed(st.cut_phi_deg, 0);
            CollapsingHeader::new(format!("Elevation cut, φ = {phi}°"))
                .id_salt("antenna_elev_head")
                .default_open(true)
                .show(ui, |ui| panels::cut_readout(ui, st, Which::Elevation));
            section(ui, "Azimuth cut, θ = 90°", |ui| {
                panels::cut_readout(ui, st, Which::Azimuth);
            });
            if st.n > 1 {
                section(ui, "Array", |ui| panels::array_readout(ui, st));
            }
            section(ui, "Radiation resistance", |ui| {
                panels::element_readout(ui, st);
            });
            section(ui, "At the cursors", |ui| panels::cursor_readout(ui, st));
        });
        let page = egui::Frame::central_panel(ui.style());
        central(ui, page, |ui| antenna_sim::show(ui, st));
        self.announce(out);
    }
}
