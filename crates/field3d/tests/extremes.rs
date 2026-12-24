//! Odd emitters, boxes, cameras: vertices stay sane.

use egui::{pos2, vec2, Rect};
use field3d::layers::shells::{Canvas, Shells};
use field3d::layers::slices::{Normal, Quantity, Slices};
use field3d::{FieldState, Pose};
use lab_ui::scene3d::{CameraPreset, Projection};
use lab_ui::Palette;
use rf_core::{Antenna, ArrayAxis, Element, LinearArray, Taper};

fn array(element: Element, n: usize, spacing_wl: f64, axis: ArrayAxis) -> Antenna {
    Antenna {
        element,
        array: LinearArray {
            n,
            spacing_wl,
            phase: -1.2,
            axis,
            taper: Taper::Uniform,
        },
    }
}

/// One headless frame; meshes checked.
fn frame(ctx: &egui::Context, st: &mut FieldState, size: egui::Vec2, time: f64) -> FrameInfo {
    let rect = Rect::from_min_size(pos2(0.0, 0.0), size);
    let input = egui::RawInput {
        screen_rect: Some(rect),
        time: Some(time),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| field3d::show(ui, st));
    let shapes = std::mem::take(&mut out.shapes);
    let uploads = out.textures_delta.set.len();
    let wait = out.viewport_output.values().map(|v| v.repaint_delay).min();
    let mut verts = 0;
    for p in ctx.tessellate(shapes, 1.0) {
        if let egui::epaint::Primitive::Mesh(m) = &p.primitive {
            assert!(m.is_valid());
            for v in &m.vertices {
                assert!(v.pos.x.is_finite() && v.pos.y.is_finite(), "{:?}", v.pos);
            }
            verts += m.vertices.len();
        }
    }
    out.drop_without_applying_deltas();
    FrameInfo {
        verts,
        uploads,
        idle: wait.is_some_and(|d| d.as_secs() > 1000),
    }
}

struct FrameInfo {
    verts: usize,
    uploads: usize,
    /// No repaint was asked for.
    idle: bool,
}

fn all_layers(st: &mut FieldState) {
    for i in 0..st.layers.len() {
        st.layers.get_mut(i).set_enabled(true);
    }
}

#[test]
fn odd_setups_draw_finite_meshes() {
    let half_wave = Element::Dipole { len_wl: 0.5 };
    let emitters = [
        Antenna::single(Element::Isotropic),
        array(Element::Isotropic, 5, 0.5, ArrayAxis::Z),
        Antenna::single(Element::Hertzian),
        array(half_wave, 32, 0.5, ArrayAxis::X),
        array(Element::Dipole { len_wl: 3.0 }, 3, 2.0, ArrayAxis::Z),
    ];
    let ctx = egui::Context::default();
    let mut time = 0.0;
    for (k, ant) in emitters.into_iter().enumerate() {
        for half in [1.0, 12.0] {
            let mut st = FieldState::default();
            st.antenna = ant;
            st.set_half(half);
            all_layers(&mut st);
            // near a corner, tilted
            st.pose = Pose {
                position: [0.9 * half, -0.9 * half, 0.5 * half],
                tilt_deg: 50.0,
                azimuth_deg: 20.0,
                roll_deg: 10.0,
            };
            if k % 2 == 0 {
                st.pose.position = [0.0; 3];
            }
            for (i, dist) in [0.3, 0.8 * half as f32, 200.0].into_iter().enumerate() {
                st.camera.distance = dist;
                st.camera.look(CameraPreset::ALL[(i + k) % 4]);
                st.camera.projection = if i == 1 {
                    Projection::Orthographic
                } else {
                    Projection::Perspective
                };
                if let Some(s) = st.layers.find_mut::<Shells>() {
                    s.half_step = i == 0;
                    s.canvas = [Canvas::Off, Canvas::Sphere, Canvas::Walls][i];
                }
                let size = [vec2(700.0, 500.0), vec2(120.0, 90.0), vec2(300.0, 900.0)][i];
                for _ in 0..3 {
                    time += 0.05;
                    frame(&ctx, &mut st, size, time);
                }
            }
        }
    }
}

#[test]
fn every_quantity_and_plane_paints() {
    let ctx = egui::Context::default();
    let mut st = FieldState::default();
    let mut time = 0.0;
    for normal in [Normal::X, Normal::Y, Normal::Z] {
        for q in [
            Quantity::E(1),
            Quantity::H(0),
            Quantity::Amplitude,
            Quantity::Power,
            Quantity::Energy,
            Quantity::Scalar,
        ] {
            let s = st.layers.find_mut::<Slices>().unwrap();
            s.set_enabled_plane(normal);
            s.quantity = q;
            s.compensate = !s.compensate;
            time += 0.05;
            let f = frame(&ctx, &mut st, vec2(700.0, 500.0), time);
            assert!(f.verts > 400 && f.uploads >= 1, "{q:?}");
        }
    }
}

#[test]
fn paused_and_settled_is_free() {
    let ctx = egui::Context::default();
    let mut st = FieldState::default();
    st.antenna = array(Element::Dipole { len_wl: 0.5 }, 16, 0.5, ArrayAxis::X);
    all_layers(&mut st);
    if let Some(s) = st.layers.find_mut::<Shells>() {
        s.canvas = Canvas::Walls;
    }
    st.clock.playing = false;
    let mut time = 0.0;
    let mut settled = None;
    for i in 0..400 {
        time += 0.05;
        let f = frame(&ctx, &mut st, vec2(700.0, 500.0), time);
        if f.idle {
            settled = Some(i);
            break;
        }
    }
    println!("settled after {settled:?} frames");
    assert!(settled.is_some_and(|i| (1..60).contains(&i)), "{settled:?}");
    // forced repaints upload nothing new
    for _ in 0..3 {
        time += 0.05;
        let f = frame(&ctx, &mut st, vec2(700.0, 500.0), time);
        assert!(f.idle && f.uploads == 0, "{} uploads", f.uploads);
    }
}

#[test]
fn theme_change_repaints_a_paused_slice() {
    let ctx = egui::Context::default();
    let mut st = FieldState::default();
    st.clock.playing = false;
    for i in 0..30 {
        frame(&ctx, &mut st, vec2(700.0, 500.0), 0.1 * i as f64);
    }
    let theme = match Palette::new(ctx.global_style().visuals.dark_mode).dark {
        true => egui::Theme::Light,
        false => egui::Theme::Dark,
    };
    ctx.set_theme(theme);
    let f = frame(&ctx, &mut st, vec2(700.0, 500.0), 5.0);
    assert!(f.uploads >= 1, "stale colours");
}
