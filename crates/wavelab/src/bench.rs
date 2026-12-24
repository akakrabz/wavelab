//! Headless frame timing, no window.
//!
//! `cargo test -p wavelab frame_times -- --ignored --nocapture`

use std::time::Instant;

use egui::{pos2, vec2, Event, RawInput, Rect};

use crate::app::{StartOptions, WavelabApp};

/// Name and command-line options.
const SCENES: &[(&str, &[&str])] = &[
    ("smith", &["--tab", "smith", "--example", "3"]),
    ("waves", &["--tab", "waves", "--preset", "4"]),
    ("waves pulse", &["--tab", "waves", "--preset", "8"]),
    (
        "waves 3d",
        &["--tab", "waves", "--preset", "4", "--view", "3d"],
    ),
    ("line steady", &["--tab", "trans", "--preset", "0"]),
    ("line bounce", &["--tab", "trans", "--preset", "6"]),
    ("ant cuts", &["--tab", "ant", "--preset", "8"]),
    ("ant 3d", &["--tab", "ant", "--preset", "8", "--view", "3d"]),
    (
        "ant wave",
        &["--tab", "ant", "--preset", "8", "--view", "wave"],
    ),
    (
        "field slice",
        &["--tab", "field", "--preset", "3", "--layers", "slice"],
    ),
    (
        "field glyph",
        &["--tab", "field", "--preset", "3", "--layers", "glyph"],
    ),
    (
        "field flow",
        &["--tab", "field", "--preset", "3", "--layers", "flow"],
    ),
    (
        "field shell",
        &["--tab", "field", "--preset", "3", "--layers", "shell"],
    ),
    (
        "field probe",
        &["--tab", "field", "--preset", "3", "--layers", "probe"],
    ),
    (
        "field all",
        &[
            "--tab",
            "field",
            "--preset",
            "3",
            "--layers",
            "slice,glyph,flow,shell,probe",
        ],
    ),
];

// ultrasound scenes: preset, view
const SOUND: &[(&str, &[&str])] = &[
    (
        "us beam",
        &["--tab", "ultra", "--preset", "0", "--view", "beam"],
    ),
    (
        "us scan",
        &["--tab", "ultra", "--preset", "1", "--view", "beam"],
    ),
    (
        "us 3d",
        &["--tab", "ultra", "--preset", "1", "--view", "3-d"],
    ),
    (
        "us pulse",
        &["--tab", "ultra", "--preset", "0", "--view", "time"],
    ),
    (
        "us image",
        &["--tab", "ultra", "--preset", "2", "--view", "imag"],
    ),
];

struct Rig {
    ctx: egui::Context,
    app: WavelabApp,
    time: f64,
}

impl Rig {
    fn new(args: &[&str]) -> Self {
        let ctx = egui::Context::default();
        let start = StartOptions::from_args(args.iter().map(|s| s.to_string()));
        let app = WavelabApp::new(&ctx, start);
        Self {
            ctx,
            app,
            time: 0.0,
        }
    }

    /// One frame: ui ms, tessellate ms, vertices.
    fn frame(&mut self, events: Vec<Event>) -> (f64, f64, usize) {
        self.time += 1.0 / 60.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1360.0, 880.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let t0 = Instant::now();
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.show(ui));
        let t1 = Instant::now();
        let shapes = std::mem::take(&mut out.shapes);
        let prims = self.ctx.tessellate(shapes, out.pixels_per_point);
        let t2 = Instant::now();
        let verts = prims
            .iter()
            .map(|p| match &p.primitive {
                egui::epaint::Primitive::Mesh(m) => m.vertices.len(),
                _ => 0,
            })
            .sum();
        out.drop_without_applying_deltas();
        (ms(t0, t1), ms(t1, t2), verts)
    }
}

fn ms(a: Instant, b: Instant) -> f64 {
    (b - a).as_secs_f64() * 1e3
}

#[test]
#[ignore = "timing report, run by hand"]
fn frame_times() {
    let only = std::env::var("SCENE").unwrap_or_default();
    // minima: robust on a busy machine
    println!(
        "{:<14}{:>9}{:>9}{:>9}{:>9}",
        "scene", "rebuild", "ui", "tess", "verts"
    );
    for (name, args) in SCENES
        .iter()
        .chain(SOUND)
        .filter(|(n, _)| n.contains(&only))
    {
        let mut rig = Rig::new(args);
        rig.frame(Vec::new());
        // fresh state, warm fonts: full rebuild
        let rebuild = (0..5)
            .map(|_| {
                let start = StartOptions::from_args(args.iter().map(|s| s.to_string()));
                rig.app = WavelabApp::new(&rig.ctx, start);
                rig.frame(Vec::new()).0
            })
            .fold(f64::INFINITY, f64::min);
        let runs: Vec<_> = (0..90).map(|_| rig.frame(Vec::new())).collect();
        let least =
            |f: fn(&(f64, f64, usize)) -> f64| runs.iter().map(f).fold(f64::INFINITY, f64::min);
        let (u, t) = (least(|r| r.0), least(|r| r.1));
        println!("{name:<14}{rebuild:>9.2}{u:>9.2}{t:>9.2}{:>9}", runs[0].2);
    }
}

/// Every scene draws without a panic.
#[test]
fn scenes_draw() {
    for (name, args) in SCENES.iter().chain(SOUND) {
        let mut rig = Rig::new(args);
        rig.frame(Vec::new());
        let (_, _, verts) = rig.frame(Vec::new());
        assert!(verts > 500, "{name}: {verts}");
    }
}
