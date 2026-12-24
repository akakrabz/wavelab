//! Transmission-line tab.

use tline_viz::{panels, LineState, Mode, PRESETS};

use crate::app::StartOptions;
use crate::module::{Module, Request};
use crate::tab_frame::{central, examples, play, section, TabFrame};

const TITLE: &str = "Transmission line";
/// First transient example.
const TRANSIENTS: Option<usize> = Some(6);

pub struct LineModule {
    state: LineState,
    pub(crate) frame: TabFrame,
}

impl LineModule {
    pub fn new(start: &StartOptions) -> Self {
        let mut me = Self {
            state: LineState::default(),
            frame: TabFrame::new("line"),
        };
        me.load(start.preset_for(TITLE).unwrap_or(0));
        start.apply_clock(me.state.clock_mut());
        if start.view_for(TITLE) == Some("parts") {
            me.state.show.parts = true;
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

/// Buttons after the clock, per mode.
fn mode_tools(ui: &mut egui::Ui, st: &mut LineState, out: &mut Vec<Request>) {
    match st.mode {
        Mode::Transient => {
            if ui.button("Restart").clicked() {
                st.tclock.t = 0.0;
                st.tclock.playing = true;
            }
            panels::time(ui, st);
        }
        Mode::Steady => {
            if let Some(z_load) = st.load().impedance() {
                if ui
                    .button("Show on Smith chart")
                    .on_hover_text("Plot this load and the probe position")
                    .clicked()
                {
                    out.push(Request::SmithLoad {
                        z0: st.z0,
                        z_load,
                        toward_gen: st.probe_d(),
                    });
                }
            }
        }
    }
}

impl Module for LineModule {
    fn title(&self) -> &'static str {
        TITLE
    }

    fn ui(&mut self, ui: &mut egui::Ui, out: &mut Vec<Request>) {
        let st = &mut self.state;
        let pick = self.frame.bar(ui, |frame, ui| {
            let pick = examples(ui, PRESETS.iter().map(|p| (p.title, p.about)), TRANSIENTS);
            panels::mode(ui, st);
            ui.separator();
            play(ui, st.clock_mut());
            mode_tools(ui, st, out);
            ui.separator();
            frame.toggles(ui);
            pick
        });
        if let Some(i) = pick {
            self.load(i);
        }
        let Self { state: st, frame } = self;
        let hint = match st.mode {
            Mode::Steady => {
                "Drag on the plots to move the probe · the generator is on the left, \
                 distances are measured back from the load · Z₀ real, time slowed to watch"
            }
            Mode::Transient => {
                "Drag the upper plots to move the probe · drag the bounce diagram to scrub time · \
                 lossless line, resistive ends, z = 0 at the generator"
            }
        };
        frame.status(ui, frame.about, hint);
        frame.controls(ui, 270.0, 230.0, |ui| {
            match st.mode {
                Mode::Steady => {
                    section(ui, "Line", |ui| panels::line(ui, st));
                    section(ui, "Generator", |ui| panels::generator(ui, st));
                    section(ui, "Load", |ui| panels::load(ui, st));
                }
                Mode::Transient => section(ui, "Circuit", |ui| panels::transient(ui, st)),
            }
            section(ui, "Display", |ui| panels::display(ui, st));
        });
        frame.readout(ui, 300.0, 250.0, |ui| match st.mode {
            Mode::Steady => {
                section(ui, "Circuit", |ui| panels::steady_readout(ui, st));
                section(ui, "At the probe", |ui| panels::probe_readout(ui, st));
            }
            Mode::Transient => section(ui, "Bounces", |ui| panels::transient_readout(ui, st)),
        });
        let page = egui::Frame::central_panel(ui.style());
        central(ui, page, |ui| tline_viz::show(ui, st));
    }
}
