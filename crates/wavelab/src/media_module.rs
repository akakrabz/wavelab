//! Waves-in-media tab.

use egui::CollapsingHeader;
use wave_sim::{panels, MediaState, Scene, PRESETS};

use crate::app::StartOptions;
use crate::module::{Module, Request};
use crate::tab_frame::{central, examples, play, section, TabFrame};

const TITLE: &str = "Waves in media";

pub struct MediaModule {
    state: MediaState,
    pub(crate) frame: TabFrame,
}

impl MediaModule {
    pub fn new(start: &StartOptions) -> Self {
        let mut me = Self {
            state: MediaState::default(),
            frame: TabFrame::new("media"),
        };
        me.load(start.preset_for(TITLE).unwrap_or(2));
        start.apply_clock(&mut me.state.clock);
        if start.view_for(TITLE) == Some("3d") {
            me.state.view = wave_sim::View::Oblique;
        }
        me
    }

    fn load(&mut self, i: usize) {
        if let Some(p) = PRESETS.get(i) {
            (p.apply)(&mut self.state);
            self.frame.about = p.about;
        }
    }
}

impl Module for MediaModule {
    fn title(&self) -> &'static str {
        TITLE
    }

    fn ui(&mut self, ui: &mut egui::Ui, _out: &mut Vec<Request>) {
        let st = &mut self.state;
        let pick = self.frame.bar(ui, |frame, ui| {
            let pick = examples(ui, PRESETS.iter().map(|p| (p.title, p.about)), None);
            play(ui, &mut st.clock);
            ui.separator();
            frame.toggles(ui);
            pick
        });
        if let Some(i) = pick {
            self.load(i);
        }
        let Self { state: st, frame } = self;
        frame.status(
            ui,
            frame.about,
            "Exact γ = √(jωμ(σ + jωε)) and η = √(jωμ/(σ + jωε)) at every frequency · \
             H is drawn as |η|·H so it shares E's scale · time is slowed to watch",
        );
        frame.controls(ui, 280.0, 240.0, |ui| {
            section(ui, "Wave", |ui| panels::scene(ui, st));
            let f = st.freq_hz;
            if st.scene == Scene::Boundary {
                section(ui, "Medium 1  (incident side)", |ui| {
                    panels::material(ui, &mut st.medium1, f, &mut st.sigma_memory1);
                });
            }
            let name = match st.scene {
                Scene::Single => "Medium",
                Scene::Boundary => "Medium 2",
            };
            section(ui, name, |ui| {
                panels::material(ui, &mut st.medium, f, &mut st.sigma_memory);
            });
            section(ui, "Display", |ui| panels::display(ui, st));
        });
        frame.readout(ui, 310.0, 260.0, |ui| {
            if st.scene == Scene::Boundary {
                section(ui, "Boundary", |ui| panels::boundary_readout(ui, st));
            }
            let name = match st.scene {
                Scene::Single => "Wave parameters",
                Scene::Boundary => "Medium 2 parameters",
            };
            section(ui, name, |ui| panels::readout(ui, st));
            section(ui, "Angles of γ and η", |ui| {
                panels::angles(ui, &st.wave());
            });
            CollapsingHeader::new("Regime shortcut")
                .default_open(st.scene == Scene::Single)
                .show(ui, |ui| panels::approximation(ui, st));
        });
        let page = egui::Frame::central_panel(ui.style());
        central(ui, page, |ui| wave_sim::show(ui, st));
    }
}
