//! Smith chart tab: chart plus panels.

use rf_core::{quarter_wave, rotate, single_stub, z_to_gamma, StubKind, C64};
use smith_chart::{panels, Overlay, SmithState, Tool};

use crate::app::StartOptions;
use crate::module::{Module, Request};
use crate::tab_frame::{central, examples, section, TabFrame};

const TITLE: &str = "Smith chart";

pub struct SmithModule {
    state: SmithState,
    frame: TabFrame,
}

/// A ready-made scenario.
struct Example {
    title: &'static str,
    about: &'static str,
    load: fn(&mut SmithState),
}

const EXAMPLES: &[Example] = &[
    Example {
        title: "Load 100 + j50 Ω on a 50 Ω line",
        about: "One point: read z, Γ, SWR and the rim scales.",
        load: |s| {
            s.add_impedance("L", C64::new(100.0, 50.0));
        },
    },
    Example {
        title: "Input impedance 0.2 λ from a load",
        about: "25 − j50 Ω moved 0.2 λ toward the generator.",
        load: |s| {
            let i = s.add_impedance("L", C64::new(25.0, -50.0));
            let from = s.markers[i].gamma;
            s.add_named("in", rotate(from, 0.2), "L moved 0.2000 λ toward generator");
            s.overlay = Some(Overlay::Travel { from, d: 0.2 });
        },
    },
    Example {
        title: "Short, open and matched loads",
        about: "The three reference points of the chart.",
        load: |s| {
            s.add_named("short", C64::new(-1.0, 0.0), "Z = 0");
            s.add_named("open", C64::new(1.0, 0.0), "Z = ∞");
            s.add_named("matched", C64::new(0.0, 0.0), "Z = Z0");
            s.selected = None;
        },
    },
    Example {
        title: "Single-stub tuner for 100 + j50 Ω",
        about: "Walk to the g = 1 circle, then cancel the susceptance.",
        load: |s| {
            let i = s.add_impedance("L", C64::new(100.0, 50.0));
            let load = s.markers[i].gamma;
            s.opts.y_grid = true;
            if let Some(sol) = single_stub(load, StubKind::Shunt).first() {
                s.overlay = Some(Overlay::Stub { load, sol: *sol });
            }
        },
    },
    Example {
        title: "Quarter-wave transformer for 200 Ω",
        about: "A real load: the section goes right at the load.",
        load: |s| {
            let i = s.add_impedance("L", C64::new(200.0, 0.0));
            let load = s.markers[i].gamma;
            if let Some(q) = quarter_wave(load).first() {
                s.overlay = Some(Overlay::QuarterWave { load, sol: *q });
            }
        },
    },
    Example {
        title: "50 Ω coax into a 75 Ω load",
        about: "Γ = 0.2, SWR 1.5, 4 % of the power reflected.",
        load: |s| {
            let g = z_to_gamma(C64::new(1.5, 0.0));
            s.add_named("L", g, "75 Ω on 50 Ω");
        },
    },
];

impl SmithModule {
    pub fn new(start: &StartOptions) -> Self {
        let mut me = Self {
            state: SmithState::default(),
            frame: TabFrame::new("smith"),
        };
        let pick = start.example.or(start.preset_for(TITLE));
        me.load_example(pick.unwrap_or(0));
        if let Some(t) = &start.tool {
            if let Some(tool) = Tool::ALL
                .into_iter()
                .find(|x| x.label().to_lowercase().starts_with(t.as_str()))
            {
                me.state.tool = tool;
            }
        }
        me
    }

    fn load_example(&mut self, i: usize) {
        let Some(ex) = EXAMPLES.get(i) else { return };
        // keep line settings, drop everything else
        let (medium, physical) = (self.state.medium, self.state.physical_lengths);
        self.state = SmithState::default();
        self.state.medium = medium;
        self.state.physical_lengths = physical;
        (ex.load)(&mut self.state);
    }
}

impl Module for SmithModule {
    fn title(&self) -> &'static str {
        TITLE
    }

    fn accept(&mut self, req: &Request) -> bool {
        let Request::SmithLoad {
            z0,
            z_load,
            toward_gen,
        } = *req
        else {
            return false;
        };
        let st = &mut self.state;
        st.clear();
        st.z0 = z0;
        let i = st.add_impedance("L", z_load);
        if toward_gen > 0.0 {
            let from = st.markers[i].gamma;
            let note = format!("L moved {toward_gen:.4} λ toward generator");
            st.add_named("probe", rotate(from, toward_gen), note);
            st.overlay = Some(Overlay::Travel {
                from,
                d: toward_gen,
            });
        }
        true
    }

    fn ui(&mut self, ui: &mut egui::Ui, _out: &mut Vec<Request>) {
        let st = &mut self.state;
        let pick = self.frame.bar(ui, |frame, ui| {
            let pick = examples(ui, EXAMPLES.iter().map(|e| (e.title, e.about)), None);
            for t in Tool::ALL {
                ui.selectable_value(&mut st.tool, t, t.label())
                    .on_hover_text(t.hint());
            }
            ui.separator();
            frame.toggles(ui);
            if ui.button("Reset view").clicked() {
                st.reset_view();
            }
            pick
        });
        if let Some(i) = pick {
            self.load_example(i);
        }
        let Self { state: st, frame } = self;
        frame.status(
            ui,
            st.tool.hint(),
            "Scroll or pinch to zoom · right-drag to pan · right-click for a menu · \
             keys 1–5 pick a tool · Esc clears a construction · Del removes the selected point",
        );
        frame.controls(ui, 280.0, 230.0, |ui| {
            section(ui, "Points", |ui| {
                panels::point_list(ui, st);
                panels::edit_selected(ui, st);
            });
            section(ui, "Add a point", |ui| panels::add_point(ui, st));
            section(ui, "Line", |ui| panels::line_setup(ui, st));
            section(ui, "Display", |ui| panels::display(ui, st));
        });
        frame.readout(ui, 300.0, 250.0, |ui| {
            section(ui, "Readout", |ui| panels::readout(ui, st));
            section(ui, "Move along the line", |ui| panels::travel(ui, st));
            section(ui, "Matching", |ui| panels::matching(ui, st));
        });
        central(ui, egui::Frame::NONE, |ui| {
            smith_chart::show(ui, st);
        });
    }
}

#[cfg(test)]
mod tests {
    use egui::{pos2, vec2, Event, Pos2, RawInput, Rect, Shape};

    use crate::app::{StartOptions, WavelabApp};

    fn texts(shape: &Shape, out: &mut Vec<(Pos2, String)>) {
        match shape {
            Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            Shape::Text(t) => out.push((t.pos, t.galley.text().to_owned())),
            _ => {}
        }
    }

    /// Readings near zero neither grow nor push the chart aside.
    #[test]
    fn readout_holds_still_under_the_cursor() {
        for (name, most) in [
            ("auto", "0.1234 + j0.1234 mS"),
            ("dec", "0.1234 + j0.1234 mS"),
            ("exp", "−1.234e−1 + j1.234e−1 mS"),
            ("sci", "−1.234×10⁻¹ + j1.234×10⁻¹ mS"),
            ("eng", "−123.4×10⁻³ + j123.4×10⁻³ mS"),
        ] {
            sweep(name, most.chars().count());
        }
    }

    /// Cursor along the real axis, where x passes through zero, then across.
    fn sweep(notation: &str, most: usize) {
        let ctx = egui::Context::default();
        // nothing selected: the readout follows the cursor
        let flags = format!("--tab smith --preset 2 --notation {notation}");
        let start = StartOptions::from_args(flags.split(' ').map(String::from));
        let mut app = WavelabApp::new(&ctx, start);
        let mut edge = None;
        let mut read = 0;
        for k in 0..400 {
            let y = if k < 200 {
                449.0 + (k % 5) as f32
            } else {
                300.0 + (k % 100) as f32 * 3.0
            };
            let at = pos2(480.0 + k as f32, y);
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 880.0))),
                time: Some(k as f64 / 60.0),
                events: vec![Event::PointerMoved(at)],
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| app.show(ui));
            out.textures_delta.clear();
            let mut all = Vec::new();
            out.shapes.iter().for_each(|s| texts(&s.shape, &mut all));
            // a few frames settle the layout
            if k < 5 {
                continue;
            }
            let Some(title) = all.iter().find(|t| t.1 == "Under the cursor") else {
                continue;
            };
            let x: f32 = *edge.get_or_insert(title.0.x);
            assert_eq!(x, title.0.x, "{notation} at {at}");
            for (_, text) in all.iter().filter(|t| t.0.x > title.0.x) {
                assert!(text.chars().count() <= most, "{notation}: {text}");
                read += usize::from(text.contains(" j"));
            }
        }
        assert!(read > 1000, "{notation}: {read}");
    }
}
