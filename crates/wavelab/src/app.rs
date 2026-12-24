//! App shell: top bar and module tabs.

use crate::antenna_module::AntennaModule;
use crate::field3d_module::FieldModule;
use crate::line_module::LineModule;
use crate::media_module::MediaModule;
use crate::module::{Module, Request};
use crate::smith_module::SmithModule;
use crate::ultrasound_module::UltrasoundModule;
use lab_ui::fmt::{self, Notation};
use lab_ui::render::{self, Background, Look, RenderStyle};

/// Startup choices: command line or URL.
///
/// `--tab field --preset 3` equals `?tab=field&preset=3`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StartOptions {
    /// Index into the Smith chart examples.
    pub example: Option<usize>,
    pub theme: Option<egui::Theme>,
    pub tool: Option<String>,
    /// Tab to open, by title prefix.
    pub tab: Option<String>,
    /// Example of the opened tab.
    pub preset: Option<usize>,
    /// Freeze animations at this time.
    pub time: Option<f64>,
    pub view: Option<String>,
    /// Camera yaw and pitch, degrees.
    pub cam: Option<(f32, f32)>,
    /// Field 3-D layers on.
    pub layers: Option<Vec<String>>,
    pub look: Option<Look>,
    pub bg: Option<Background>,
    /// Sun azimuth and elevation, degrees.
    pub sun: Option<(f32, f32)>,
    pub ambient: Option<f32>,
    /// Only the central view, no words.
    pub bare: bool,
    /// How readouts write numbers.
    pub notation: Option<Notation>,
    /// Ultrasound beam direction, degrees.
    pub steer: Option<f64>,
    /// Named settings of an ultrasound view.
    pub set: Vec<(String, String)>,
    /// Picture file; native only, like the rest.
    pub shot: Option<String>,
    /// Picture size, points.
    pub size: Option<[f32; 2]>,
    /// Pixels per point.
    pub scale: Option<f32>,
    /// Font file for the picture.
    pub font: Option<String>,
}

impl StartOptions {
    /// Command line: `--key value` pairs.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn from_args(args: impl Iterator<Item = String>) -> Self {
        let args: Vec<String> = args.collect();
        Self::from_pairs(
            args.windows(2)
                .filter_map(|w| Some((w[0].strip_prefix("--")?, w[1].as_str()))),
        )
    }

    /// Decoded `key`, `value` pairs, any order.
    ///
    /// Unknown keys and bad values are ignored.
    pub fn from_pairs<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut out = Self::default();
        for (key, value) in pairs {
            let word = value.trim().to_lowercase();
            match key {
                "example" => out.example = word.parse().ok(),
                "theme" => {
                    out.theme = match word.as_str() {
                        "dark" => Some(egui::Theme::Dark),
                        "light" => Some(egui::Theme::Light),
                        _ => None,
                    }
                }
                "tool" => out.tool = Some(word),
                "tab" => out.tab = Some(word),
                "preset" => out.preset = word.parse().ok(),
                // links may say nan or inf
                "time" => out.time = word.parse().ok().filter(|t: &f64| t.is_finite()),
                "view" => out.view = Some(word),
                "cam" => out.cam = parse_pair(&word),
                "look" => out.look = Look::from_name(&word),
                "bg" => out.bg = Background::parse(&word),
                "sun" => out.sun = parse_pair(&word),
                "ambient" => out.ambient = number(&word, 0.0..=1.0),
                "bare" => out.bare = matches!(word.as_str(), "on" | "1" | "true"),
                "notation" => out.notation = Notation::from_name(&word),
                "steer" => out.steer = number(&word, -90.0..=90.0).map(f64::from),
                "set" => {
                    if let Some((k, v)) = word.split_once('=') {
                        out.set.push((k.trim().into(), v.trim().into()));
                    }
                }
                "shot" => out.shot = Some(value.trim().to_owned()),
                "size" => {
                    out.size = word.split_once('x').and_then(|(w, h)| {
                        let side = |s: &str| number(s, 120.0..=8192.0);
                        Some([side(w)?, side(h)?])
                    });
                }
                "scale" => out.scale = number(&word, 0.5..=16.0),
                "font" => out.font = Some(value.trim().to_owned()),
                "layers" => {
                    out.layers = Some(word.split(',').map(|x| x.trim().to_owned()).collect());
                }
                _ => {}
            }
        }
        out
    }

    /// `--tab` names this tab, or none.
    pub fn targets(&self, title: &str) -> bool {
        self.tab
            .as_ref()
            .is_none_or(|t| title.to_lowercase().starts_with(t))
    }

    /// `--preset`, only for the targeted tab.
    pub fn preset_for(&self, title: &str) -> Option<usize> {
        self.preset
            .filter(|_| self.tab.is_some() && self.targets(title))
    }

    /// `--view`, only for the targeted tab.
    pub fn view_for(&self, title: &str) -> Option<&str> {
        self.view
            .as_deref()
            .filter(|_| self.tab.is_some() && self.targets(title))
    }

    /// Named settings and beam, only for the targeted tab.
    pub fn settings_for(&self, title: &str) -> &[(String, String)] {
        match self.tab {
            Some(_) if self.targets(title) => &self.set,
            _ => &[],
        }
    }

    /// Render style the flags ask for.
    pub fn style(&self) -> RenderStyle {
        let mut s = RenderStyle::default();
        if let Some(look) = self.look {
            s.wear(look);
        }
        if let Some(bg) = self.bg {
            s.back = bg;
        }
        if let Some((azimuth, elevation)) = self.sun {
            s.sun.azimuth = azimuth;
            s.sun.elevation = elevation.clamp(0.0, 90.0);
            s.sun.follow = false;
        }
        if let Some(a) = self.ambient {
            s.sun.ambient = a;
        }
        (s.quiet, s.bare) = (self.bare, self.bare);
        if self.shot.is_some() {
            s.detail = self.scale.unwrap_or(2.0).clamp(1.0, 4.0);
        }
        s
    }

    /// Pause a clock at `--time`.
    pub fn apply_clock(&self, clock: &mut lab_ui::Clock) {
        // pictures are always frozen
        let still = self.shot.is_some().then_some(0.0);
        if let Some(t) = self.time.or(still) {
            clock.t = t;
            clock.playing = false;
        }
    }
}

/// `a,b` as two numbers.
fn parse_pair(s: &str) -> Option<(f32, f32)> {
    let (a, b) = s.split_once(',')?;
    let num = |t: &str| t.trim().parse().ok().filter(|x: &f32| x.is_finite());
    Some((num(a)?, num(b)?))
}

/// A number inside `range`.
fn number(s: &str, range: std::ops::RangeInclusive<f32>) -> Option<f32> {
    s.trim().parse().ok().filter(|x| range.contains(x))
}

/// Deliver requests; focused ones switch tabs.
fn route(modules: &mut [Box<dyn Module>], active: &mut usize, requests: Vec<Request>) {
    for req in requests {
        if let Request::ShowTab(title) = req {
            if let Some(i) = modules.iter().position(|m| m.title() == title) {
                *active = i;
            }
        } else if req.is_broadcast() {
            for m in modules.iter_mut() {
                m.accept(&req);
            }
        } else if let Some(i) = modules.iter_mut().position(|m| m.accept(&req)) {
            // first tool that accepts gets focus
            *active = i;
        }
    }
}

/// egui's fonts, with every raised digit and sign.
pub fn fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    // the text font has no raised minus, the monospace one does
    let text = fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default();
    text.push("Hack".into());
    fonts
}

/// Width of the settings, render and theme buttons.
const THEME_BUTTONS: f32 = 230.0;

pub struct WavelabApp {
    modules: Vec<Box<dyn Module>>,
    active: usize,
    /// Render settings on show.
    styling: bool,
    /// Other settings on show.
    setting: bool,
}

impl WavelabApp {
    pub fn new(ctx: &egui::Context, start: StartOptions) -> Self {
        if let Some(theme) = start.theme {
            ctx.set_theme(theme);
        }
        start.style().store(ctx);
        // a picture may bring its own font
        if start.font.is_none() {
            ctx.set_fonts(fonts());
        }
        fmt::set_notation(start.notation.unwrap_or_default());
        let mut modules: Vec<Box<dyn Module>> = vec![
            Box::new(SmithModule::new(&start)),
            Box::new(MediaModule::new(&start)),
            Box::new(LineModule::new(&start)),
            Box::new(AntennaModule::new(&start)),
            Box::new(FieldModule::new(&start)),
            Box::new(UltrasoundModule::new(&start)),
        ];
        let mut active = start
            .tab
            .as_ref()
            .and_then(|t| {
                modules
                    .iter()
                    .position(|m| m.title().to_lowercase().starts_with(t))
            })
            .unwrap_or(0);
        let mut first = Vec::new();
        for m in modules.iter_mut() {
            m.start(&mut first);
        }
        route(&mut modules, &mut active, first);
        Self {
            modules,
            active,
            styling: false,
            setting: false,
        }
    }
}

impl eframe::App for WavelabApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

impl WavelabApp {
    /// Whole window, no eframe needed.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        if !RenderStyle::of(ui.ctx()).bare {
            self.top_bar(ui);
        }
        let mut requests = Vec::new();
        if let Some(m) = self.modules.get_mut(self.active) {
            m.ui(ui, &mut requests);
        }
        route(&mut self.modules, &mut self.active, requests);
    }

    /// Numbers of the open tab, for pictures.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn report(&mut self) -> Vec<(String, String)> {
        match self.modules.get_mut(self.active) {
            Some(m) => m.report(),
            None => Vec::new(),
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("wavelab_top").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong("Wavelab");
                ui.separator();
                for (i, m) in self.modules.iter().enumerate() {
                    ui.selectable_value(&mut self.active, i, m.title());
                }
                let (styling, setting) = (&mut self.styling, &mut self.setting);
                let mut theme = |ui: &mut egui::Ui| {
                    egui::widgets::global_theme_preference_buttons(ui);
                    ui.toggle_value(styling, "Render")
                        .on_hover_text("Looks, background, sun, shadows");
                    ui.toggle_value(setting, "Settings")
                        .on_hover_text("How numbers are written");
                };
                // right end, or a row below
                if ui.available_size_before_wrap().x < THEME_BUTTONS {
                    ui.end_row();
                    theme(ui);
                } else {
                    let right = egui::Layout::right_to_left(egui::Align::Center);
                    ui.with_layout(right, theme);
                }
            });
        });
        let mut style = RenderStyle::of(ui.ctx());
        let mut changed = false;
        egui::Window::new("Render")
            .open(&mut self.styling)
            .default_pos(ui.max_rect().right_top() + egui::vec2(-340.0, 40.0))
            .default_width(300.0)
            .resizable(false)
            .show(ui.ctx(), |ui| {
                changed = render::panel::show(ui, &mut style);
            });
        if changed {
            style.store(ui.ctx());
            ui.ctx().request_repaint();
        }
        let mut changed = false;
        egui::Window::new("Settings")
            .open(&mut self.setting)
            .default_pos(ui.max_rect().right_top() + egui::vec2(-710.0, 60.0))
            .resizable(false)
            .show(ui.ctx(), |ui| {
                ui.strong("Number notation");
                changed = lab_ui::widgets::notation_picker(ui);
                let kept = "For every readout. Angles, dB levels, percentages, axes, sketches \
                            and input boxes stay as they are.";
                ui.label(egui::RichText::new(kept).small().weak());
            });
        if changed {
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::smith_module::SmithModule;
    use rf_core::C64;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Records what it is offered.
    struct Probe(Rc<RefCell<Vec<String>>>);

    impl Module for Probe {
        fn title(&self) -> &'static str {
            "Probe"
        }
        fn ui(&mut self, _ui: &mut egui::Ui, _out: &mut Vec<Request>) {}
        fn accept(&mut self, req: &Request) -> bool {
            self.0.borrow_mut().push(format!("{req:?}"));
            matches!(req, Request::AntennaConfig { .. })
        }
    }

    #[test]
    fn antenna_config_broadcasts_without_focus() {
        let start = StartOptions::default();
        let mut ant = AntennaModule::new(&start);
        let mut first = Vec::new();
        ant.start(&mut first);
        assert_eq!(first.len(), 1, "announced once at start");
        let log = Rc::new(RefCell::new(Vec::new()));
        let log2 = Rc::new(RefCell::new(Vec::new()));
        let mut mods: Vec<Box<dyn Module>> = vec![
            Box::new(SmithModule::new(&start)),
            Box::new(Probe(log.clone())),
            Box::new(Probe(log2.clone())),
        ];
        let mut active = 0;
        route(&mut mods, &mut active, first);
        assert_eq!(active, 0, "broadcast keeps focus");
        assert_eq!(log.borrow().len(), 1);
        assert_eq!(log2.borrow().len(), 1, "every tab gets it");
        assert!(log.borrow()[0].contains("Dipole"));
    }

    #[test]
    fn smith_load_still_takes_focus() {
        let start = StartOptions::default();
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut mods: Vec<Box<dyn Module>> = vec![
            Box::new(Probe(log.clone())),
            Box::new(SmithModule::new(&start)),
        ];
        let mut active = 0;
        let req = Request::SmithLoad {
            z0: 50.0,
            z_load: C64::new(25.0, 10.0),
            toward_gen: 0.0,
        };
        route(&mut mods, &mut active, vec![req]);
        assert_eq!(active, 1);
        route(&mut mods, &mut active, vec![Request::ShowTab("Probe")]);
        assert_eq!(active, 0);
    }

    #[test]
    fn field_tab_follows_the_antennas_tab() {
        let start = StartOptions::default();
        let mut field = FieldModule::new(&start);
        let antenna = rf_core::Antenna::single(rf_core::Element::Hertzian);
        assert!(field.accept(&Request::AntennaConfig {
            antenna,
            freq_hz: 1e9
        }));
        assert_eq!(field.state().antenna, antenna);
        assert_eq!(field.state().freq_hz, 1e9);
    }

    /// Texts of one frame and where they are.
    fn frame(
        ctx: &egui::Context,
        app: &mut WavelabApp,
        events: Vec<egui::Event>,
    ) -> Vec<(egui::Pos2, String)> {
        fn texts(shape: &egui::Shape, out: &mut Vec<(egui::Pos2, String)>) {
            match shape {
                egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
                egui::Shape::Text(t) => {
                    let at = t.pos + t.galley.rect.center().to_vec2();
                    out.push((at, t.galley.text().to_owned()));
                }
                _ => {}
            }
        }
        let size = egui::vec2(1360.0, 880.0);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| app.show(ui));
        out.textures_delta.clear();
        let mut all = Vec::new();
        out.shapes.iter().for_each(|s| texts(&s.shape, &mut all));
        all
    }

    #[test]
    fn settings_change_the_readouts() {
        let ctx = egui::Context::default();
        let mut app = WavelabApp::new(&ctx, StartOptions::default());
        let mut click = |what: &str| {
            let all = frame(&ctx, &mut app, vec![]);
            let at = all.iter().find(|t| t.1 == what).expect(what).0;
            let press = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            for e in [egui::Event::PointerMoved(at), press(true), press(false)] {
                frame(&ctx, &mut app, vec![e]);
            }
            // a window takes a frame or two to appear
            frame(&ctx, &mut app, vec![]);
            let all = frame(&ctx, &mut app, vec![]);
            move |text: &str| all.iter().any(|t| t.1 == text)
        };
        // the load 100 + j50 Ω, and the box that sets Z0: input stays as it is
        let seen = click("Settings");
        assert!(seen("Number notation") && seen("100.0 + j50.00 Ω") && seen("50.0"));
        let seen = click("Scientific");
        assert!(seen("1.000×10² + j5.000×10¹ Ω") && seen("50.0"));
        let seen = click("Engineering");
        assert!(seen("400.0×10⁻³ + j200.0×10⁻³") && seen("100.0 + j50.00 Ω"));
        let seen = click("Automatic");
        assert!(seen("100.0 + j50.00 Ω"));
    }

    #[test]
    fn options_parse() {
        let o = StartOptions::from_args(
            [
                "--tab", "field", "--preset", "3", "--cam", "30,-10", "--view", "Top",
            ]
            .into_iter()
            .map(String::from),
        );
        assert_eq!(o.cam, Some((30.0, -10.0)));
        assert_eq!(o.view.as_deref(), Some("top"));
        assert_eq!(o.preset_for("Field 3-D"), Some(3));
        assert_eq!(o.preset_for("Antennas"), None);
        assert_eq!(o.view_for("Antennas"), None);
        assert!(StartOptions::default().targets("Antennas"));
        let sci = StartOptions::from_pairs([("notation", "Sci")]);
        assert_eq!(sci.notation, Some(Notation::Scientific));
    }

    #[test]
    fn url_and_flags_agree() {
        // ?tab=Field&preset=3&view=iso&time=0.3&cam=30,-10&layers=slice,flow
        let url = StartOptions::from_pairs([
            ("cam", "30,-10"),
            ("layers", "slice, flow"),
            ("preset", "3"),
            ("tab", "Field"),
            ("theme", "light"),
            ("time", "0.3"),
            ("view", "iso"),
        ]);
        let flags = "--tab field --preset 3 --view iso --time 0.3 \
                     --cam 30,-10 --layers slice,flow --theme light";
        let flags = StartOptions::from_args(flags.split_whitespace().map(String::from));
        assert_eq!(url, flags);
        assert_eq!(url.time, Some(0.3));
        assert_eq!(url.theme, Some(egui::Theme::Light));
        assert_eq!(url.layers.as_deref().map(<[_]>::len), Some(2));
    }

    #[test]
    fn render_flags_reach_the_style() {
        let flags = "--look golden --bg #ffffff,#d0e0f0 --sun -30,12 --ambient 0.4 --bare on \
                     --set levels=6+12 --set show=db --steer 30 --shot a/B.png --size 396x300 \
                     --scale 6 --tab ultra";
        let o = StartOptions::from_args(flags.split_whitespace().map(String::from));
        let s = o.style();
        assert_eq!((s.look, s.sun.follow), (Look::Golden, false));
        assert_eq!((s.sun.azimuth, s.sun.elevation), (-30.0, 12.0));
        assert_eq!((s.sun.ambient, s.detail), (0.4, 4.0));
        assert!(matches!(s.back, Background::Gradient(..)) && s.quiet && s.bare);
        assert_eq!((o.size, o.scale), (Some([396.0, 300.0]), Some(6.0)));
        assert_eq!(o.shot.as_deref(), Some("a/B.png"), "case kept");
        assert_eq!(o.settings_for("Ultrasound").len(), 2);
        assert!(o.settings_for("Antennas").is_empty());
        assert_eq!(StartOptions::default().style(), RenderStyle::default());
        // a sun alone keeps the theme colours
        let o = StartOptions::from_pairs([("sun", "10,20"), ("bg", "teal"), ("size", "9x9")]);
        assert!(!o.style().restyled() && !o.style().sun.follow && o.size.is_none());
    }

    #[test]
    fn bad_url_values_are_ignored() {
        let o = StartOptions::from_pairs([
            ("time", "NaN"),
            ("cam", "inf,2"),
            ("preset", "-1"),
            ("example", "x"),
            ("theme", "blue"),
            ("notation", "roman"),
            ("utm_source", "notes"),
        ]);
        assert_eq!(o, StartOptions::default());
        // past the end: still opens
        for tab in ["smith", "waves", "trans", "ant", "field", "nowhere", ""] {
            let ctx = egui::Context::default();
            let o = StartOptions::from_pairs([("tab", tab), ("preset", "99"), ("example", "99")]);
            WavelabApp::new(&ctx, o);
        }
    }

    #[test]
    fn preset_and_view_reach_one_tab() {
        let start = StartOptions::from_pairs([("tab", "field"), ("preset", "0"), ("view", "3d")]);
        let plain = StartOptions::from_pairs([("tab", "field")]);
        let about = |o: &StartOptions| {
            (
                MediaModule::new(o).frame.about,
                LineModule::new(o).frame.about,
                AntennaModule::new(o).frame.about,
            )
        };
        assert_eq!(about(&start), about(&plain));
    }

    /// Runs until egui asks for no frame.
    fn frames_until_idle(app: &mut WavelabApp, ctx: &egui::Context) -> Option<usize> {
        for k in 0..200 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1360.0, 880.0),
                )),
                time: Some(k as f64 / 60.0),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| app.show(ui));
            let delay = out.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            out.shapes.clear();
            out.drop_without_applying_deltas();
            if delay == std::time::Duration::MAX {
                return Some(k);
            }
        }
        None
    }

    #[test]
    fn paused_tabs_stop_repainting() {
        for tab in ["smith", "waves", "trans", "ant", "field", "ultra"] {
            let ctx = egui::Context::default();
            let start = StartOptions::from_pairs([("tab", tab), ("time", "0.3")]);
            let mut app = WavelabApp::new(&ctx, start);
            let n = frames_until_idle(&mut app, &ctx);
            assert!(n.is_some_and(|n| n < 60), "{tab}: {n:?}");
        }
        // a running clock keeps going
        let ctx = egui::Context::default();
        let mut app = WavelabApp::new(&ctx, StartOptions::from_pairs([("tab", "waves")]));
        assert_eq!(frames_until_idle(&mut app, &ctx), None);
    }
}
