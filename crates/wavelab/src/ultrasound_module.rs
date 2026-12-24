//! Ultrasound tab.

use egui::CollapsingHeader;
use lab_ui::Palette;
use sonic_core::Law;
use ultrasound::views::beam::BeamView;
use ultrasound::{panels, Setup, ViewCtx, Views, PRESETS};

use crate::app::StartOptions;
use crate::module::{Module, Request};
use crate::tab_frame::{central, examples, play, section, TabFrame};

const TITLE: &str = "Ultrasound";

pub struct UltrasoundModule {
    setup: Setup,
    views: Views,
    frame: TabFrame,
}

impl UltrasoundModule {
    pub fn new(start: &StartOptions) -> Self {
        let mut me = Self {
            setup: Setup::default(),
            views: Views::default(),
            frame: TabFrame::new("ultrasound"),
        };
        me.load(start.preset_for(TITLE).unwrap_or(0));
        start.apply_clock(&mut me.setup.clock);
        if let Some(v) = start.view.as_deref().filter(|_| start.targets(TITLE)) {
            me.views.pick(v);
        }
        if let Some(deg) = start.steer.filter(|_| start.targets(TITLE)) {
            me.setup.cfg.law = Law::Steer {
                theta: deg.to_radians(),
                phi: 0.0,
            };
        }
        if let Some((yaw, pitch)) = start.cam.filter(|_| start.targets(TITLE)) {
            me.views.set("cam", &format!("{yaw},{pitch}"));
        }
        for (key, value) in start.settings_for(TITLE) {
            me.views.set(key, value);
        }
        me
    }

    fn load(&mut self, i: usize) {
        if let Some(p) = PRESETS.get(i) {
            (p.apply)(&mut self.setup, &mut self.views);
            self.frame.about = p.about;
        }
    }
}

impl Module for UltrasoundModule {
    fn title(&self) -> &'static str {
        TITLE
    }

    fn report(&mut self) -> Vec<(String, String)> {
        let pal = Palette::new(false);
        self.setup.solve();
        self.views
            .current()
            .readout(&context(&self.setup, pal, false))
    }

    fn ui(&mut self, ui: &mut egui::Ui, _out: &mut Vec<Request>) {
        let (setup, views) = (&mut self.setup, &mut self.views);
        let pick = self.frame.bar(ui, |frame, ui| {
            let pick = examples(ui, PRESETS.iter().map(|p| (p.title, p.about)), None);
            let mut active = views.active;
            for (i, v) in views.iter().enumerate() {
                ui.selectable_value(&mut active, i, v.title())
                    .on_hover_text(v.about());
            }
            views.active = active;
            ui.separator();
            play(ui, &mut setup.clock);
            ui.separator();
            frame.toggles(ui);
            pick
        });
        if let Some(i) = pick {
            self.load(i);
        }
        let Self {
            setup: st,
            views,
            frame,
        } = self;
        st.clock.tick(ui);
        st.solve();
        let how = "Linear acoustics · piston elements · time slowed to watch";
        frame.status(ui, frame.about, how);
        let interacting = ui.input(|i| i.pointer.any_down());
        let pal = Palette::of(ui);
        frame.controls(ui, 280.0, 240.0, |ui| {
            section(ui, "Array", |ui| panels::array(ui, &mut st.cfg));
            section(ui, "Drive", |ui| panels::drive(ui, &mut st.cfg));
            section(ui, "Scan", |ui| panels::scan(ui, st));
            CollapsingHeader::new("Medium").show(ui, |ui| panels::medium(ui, &mut st.cfg));
            st.solve();
            let ctx = context(st, pal, interacting);
            let view = views.current();
            section(ui, view.title(), |ui| view.controls(ui, &ctx));
        });
        st.solve();
        frame.readout(ui, 300.0, 250.0, |ui| {
            panels::readout(ui, st);
            ui.separator();
            let list = views.current().readout(&context(st, pal, interacting));
            panels::extra_rows(ui, &list);
        });
        let page = egui::Frame::central_panel(ui.style());
        central(ui, page, |ui| {
            views.current().show(ui, &context(st, pal, interacting));
        });
        // clicks made in the Beam view
        if let Some(v) = views.find_mut::<BeamView>() {
            v.apply(&mut st.cfg);
        }
    }
}

fn context(st: &Setup, pal: Palette, interacting: bool) -> ViewCtx<'_> {
    ViewCtx {
        cfg: &st.cfg,
        solved: st.solved(),
        geometry_gen: st.geometry_gen,
        drive_gen: st.drive_gen,
        t: st.clock.t,
        playing: st.clock.playing,
        scan_phase: st.scan_phase(),
        pal,
        interacting,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Idle drawing leaves every setting alone.
    #[test]
    fn drawing_changes_no_setting() {
        for (i, p) in PRESETS.iter().enumerate() {
            for view in ["beam", "3-d", "time", "imag"] {
                let mut me = UltrasoundModule::new(&StartOptions::default());
                me.load(i);
                me.views.pick(view);
                me.setup.clock.playing = false;
                let before = me.setup.cfg.clone();
                let ctx = egui::Context::default();
                for _ in 0..4 {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1360.0, 2400.0),
                        )),
                        ..Default::default()
                    };
                    ctx.run_ui(input, |ui| me.ui(ui, &mut Vec::new()))
                        .drop_without_applying_deltas();
                }
                assert_eq!(me.setup.cfg, before, "{} in {view}", p.title);
            }
        }
    }
}
