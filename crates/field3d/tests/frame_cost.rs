//! Where a Field 3-D frame's time goes.
//!
//! `cargo test -p field3d --test frame_cost -- --ignored --nocapture`

use egui::{pos2, vec2, Rect};
use field3d::{FieldState, PRESETS};
use lab_ui::scene3d::Scene;
use lab_ui::Palette;
use std::time::Instant;

/// Frames between forced rebuilds.
const CYCLE: usize = 24;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

#[test]
#[ignore = "timing report, run by hand"]
fn frame_cost() {
    println!(
        "{:<10}{:>9}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}{:>8}",
        "layers", "rebuild", "refine", "frame", "fill", "paint", "tess", "verts", "items", "draws"
    );
    let sets: [(&str, &[&str]); 7] = [
        ("slice", &["Field slice"]),
        ("glyph", &["Vector glyphs"]),
        ("flow", &["Power flow"]),
        ("shell", &["Wavefront shells"]),
        ("probe", &["Probe"]),
        ("p6", &["Field slice", "Power flow"]),
        (
            "all",
            &[
                "Field slice",
                "Vector glyphs",
                "Power flow",
                "Wavefront shells",
                "Probe",
            ],
        ),
    ];
    // SET=shell: that row only
    let only = std::env::var("SET").unwrap_or_default();
    for (name, on) in sets.into_iter().filter(|(n, _)| n.contains(&only)) {
        let mut st = FieldState::default();
        (PRESETS[3].apply)(&mut st);
        for i in 0..st.layers.len() {
            let want = on.contains(&st.layers.get(i).name());
            st.layers.get_mut(i).set_enabled(want);
        }
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(780.0, 800.0));
        st.camera.set_viewport(rect);
        let egui_ctx = egui::Context::default();
        let mut scene = Scene::new(st.camera);
        // rebuild, frame, fill, paint, tessellate
        let mut best = [f64::INFINITY; 5];
        // fastest seen, per frame after a rebuild
        let mut after = [f64::INFINITY; CYCLE];
        st.radiation();
        let (mut verts, mut draws) = (0, 0);
        for k in 0..8 * CYCLE {
            if k % CYCLE == 0 {
                st.touch();
            }
            let input = egui::RawInput {
                screen_rect: Some(rect),
                time: Some(k as f64 / 60.0),
                ..Default::default()
            };
            let mut out = egui_ctx.run_ui(input, |ui| {
                let t = k as f64 * 0.013;
                let (src, generation) = st.source();
                let cam = st.camera;
                let pal = Palette::new(true);
                let ctx = st.ctx(src.as_ref(), generation, pal, &cam, false);
                let t0 = Instant::now();
                st.layers.update(ui, &ctx, t);
                let took = ms(t0);
                let slot = (k % CYCLE).min(1);
                best[slot] = best[slot].min(took);
                after[k % CYCLE] = after[k % CYCLE].min(took);
                let t1 = Instant::now();
                scene.clear(cam);
                st.layers.draw(&mut scene, &ctx, t);
                best[2] = best[2].min(ms(t1));
                let t2 = Instant::now();
                scene.paint(ui.painter());
                best[3] = best[3].min(ms(t2));
            });
            let t3 = Instant::now();
            let shapes = std::mem::take(&mut out.shapes);
            let prims = egui_ctx.tessellate(shapes, 1.0);
            best[4] = best[4].min(ms(t3));
            draws = prims.len();
            verts = prims
                .iter()
                .map(|p| match &p.primitive {
                    egui::epaint::Primitive::Mesh(m) => m.vertices.len(),
                    _ => 0,
                })
                .sum();
            out.drop_without_applying_deltas();
        }
        // slowest later frame, usual noise removed
        let refine = after[1..].iter().copied().fold(0.0, f64::max);
        println!(
            "{name:<10}{:>9.2}{refine:>8.2}{:>8.2}{:>8.2}{:>8.2}{:>8.2}{verts:>8}{:>8}{draws:>8}",
            best[0],
            best[1],
            best[2],
            best[3],
            best[4],
            scene.len()
        );
    }
}
