//! Field 3-D tab.

use egui::{CollapsingHeader, RichText};
use field3d::panels::{self, Action};
use field3d::{FieldState, PRESETS};
use lab_ui::Palette;

use crate::app::StartOptions;
use crate::module::{Module, Request};
use crate::tab_frame::{central, examples, play, section, TabFrame};

const TITLE: &str = "Field 3-D";

pub struct FieldModule {
    state: FieldState,
    frame: TabFrame,
}

impl FieldModule {
    pub fn new(start: &StartOptions) -> Self {
        let mut me = Self {
            state: FieldState::default(),
            frame: TabFrame::new("field3d"),
        };
        me.load(start.preset_for(TITLE).unwrap_or(0));
        start.apply_clock(&mut me.state.clock);
        if let Some(v) = start.view_for(TITLE) {
            me.state.set_view(v);
        }
        if let Some(want) = &start.layers {
            // exactly the named layers on
            let layers = &mut me.state.layers;
            for i in 0..layers.len() {
                let name = layers.get(i).name().to_lowercase();
                let on = want
                    .iter()
                    .any(|w| !w.is_empty() && name.contains(w.as_str()));
                layers.get_mut(i).set_enabled(on);
            }
        }
        if let Some((yaw, pitch)) = start.cam {
            let c = &mut me.state.camera;
            c.yaw = yaw.to_radians();
            c.pitch = pitch.to_radians().clamp(
                -lab_ui::scene3d::Camera::PITCH_MAX,
                lab_ui::scene3d::Camera::PITCH_MAX,
            );
        }
        me
    }

    fn load(&mut self, i: usize) {
        if let Some(p) = PRESETS.get(i) {
            (p.apply)(&mut self.state);
            self.frame.about = p.about;
        }
    }

    #[cfg(test)]
    pub fn state(&self) -> &FieldState {
        &self.state
    }
}

impl Module for FieldModule {
    fn title(&self) -> &'static str {
        TITLE
    }

    fn accept(&mut self, req: &Request) -> bool {
        match req {
            Request::AntennaConfig { antenna, freq_hz } => {
                self.state.receive(*antenna, *freq_hz);
                true
            }
            _ => false,
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, out: &mut Vec<Request>) {
        let pal = Palette::of(ui);
        let st = &mut self.state;
        let pick = self.frame.bar(ui, |frame, ui| {
            let pick = examples(ui, PRESETS.iter().map(|p| (p.title, p.about)), None);
            play(ui, &mut st.clock);
            ui.separator();
            frame.toggles(ui);
            if ui.button("Reset view").clicked() {
                st.camera.reset();
            }
            pick
        });
        if let Some(i) = pick {
            self.load(i);
        }
        let Self { state: st, frame } = self;
        let (what, how) = panels::status(st);
        frame.status(ui, &what, &how);
        frame.controls(ui, 280.0, 240.0, |ui| {
            section(ui, "Emitter", |ui| {
                if panels::emitter(ui, st) == Some(Action::OpenAntennas) {
                    out.push(Request::ShowTab("Antennas"));
                }
            });
            section(ui, "Position", |ui| panels::position(ui, st));
            section(ui, "Orientation", |ui| panels::orientation(ui, st));
            CollapsingHeader::new("Box").show(ui, |ui| panels::box_size(ui, st));
            section(ui, "Layers", |ui| panels::layers(ui, st, pal));
            section(ui, "Camera", |ui| panels::camera(ui, st));
            CollapsingHeader::new("Display").show(ui, |ui| panels::display(ui, st));
        });
        frame.readout(ui, 300.0, 250.0, |ui| {
            ui.label(RichText::new(frame.about).weak());
            ui.add_space(4.0);
            section(ui, "Emitter and regions", |ui| {
                panels::readout(ui, st, pal);
            });
        });
        let page = egui::Frame::central_panel(ui.style());
        central(ui, page, |ui| field3d::show(ui, st));
    }
}
