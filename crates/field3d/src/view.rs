//! The 3-D view: box, emitter, layers.

use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Ui};
use lab_ui::render::{backdrop, Fog};
use lab_ui::scene3d::{
    arrow, colour_bar, gizmo, ground_grid, rod, sphere, wire_box, BoxStyle, ColourBar, Scene, V3,
};
use lab_ui::{fmt, Palette};

use crate::model::{ElementGeom, Shape as Kind};
use crate::state::FieldState;

/// Draw the view into remaining space.
pub fn show(ui: &mut Ui, st: &mut FieldState) {
    let pal = Palette::of(ui);
    let rect = ui.available_rect_before_wrap();
    let resp = ui.allocate_rect(rect, Sense::click_and_drag());
    st.camera.set_viewport(rect);
    if st.camera.interact(&resp, ui) {
        ui.ctx().request_repaint();
    }
    st.clock.tick(ui);
    let t = st.clock.t;
    // solved once per antenna; layers reuse it
    st.radiation();
    let (src, generation) = st.source();
    let cam = st.camera;
    let busy = ui.input(|i| i.pointer.any_down());
    let ctx = st.ctx(src.as_ref(), generation, pal, &cam, busy);
    st.layers.update(ui, &ctx, t);

    let mut scene = st.scene.take().unwrap_or_else(|| Scene::new(cam));
    scene.clear(cam);
    let h = st.half as f32;
    scene.sun = pal.look.sun;
    scene.fog = Fog::new(&pal, cam.distance, 1.4 * h);
    let step = if h > 6.5 { 2.0 } else { 1.0 };
    if st.show.floor {
        let c = Palette::fade(pal.frame, if pal.dark { 0.28 } else { 0.35 });
        ground_grid(&mut scene, -h, [-h, -h], [h, h], step, c);
        shadows(&mut scene, src.elements(), -h, &pal);
    }
    if st.show.frame {
        let style = BoxStyle {
            edge: Palette::fade(pal.frame, 0.85),
            width: 1.2,
            ink: pal.weak,
            halo: None,
            step,
            names: ["x / λ".into(), "y / λ".into(), "z / λ".into()],
            label_size: 11.0,
            labels_on_top: true,
        };
        wire_box(&mut scene, V3::ONE * -h, V3::ONE * h, &style);
    }
    st.layers.draw(&mut scene, &ctx, t);
    // emitter wins ties with coplanar slices
    scene.depth_bias = 0.3;
    if st.show.emitter {
        for g in src.elements() {
            element(&mut scene, g, &pal, wire_radius(h));
        }
    }
    if st.show.arrows {
        arrows(&mut scene, st, &pal);
    }
    scene.depth_bias = 0.0;

    let painter = ui.painter_at(rect);
    let own = if pal.dark {
        [Color32::from_rgb(30, 35, 48), Color32::from_rgb(11, 12, 16)]
    } else {
        [
            Color32::from_rgb(252, 252, 250),
            Color32::from_rgb(226, 231, 238),
        ]
    };
    backdrop(&painter, rect, &pal, own);
    scene.paint(&painter);
    st.layers.overlay(&painter, &ctx);
    overlays(&painter, rect, st, &pal, t);
    st.scene = Some(scene);
}

fn copper(pal: &Palette) -> Color32 {
    pal.tint(if pal.dark {
        Color32::from_rgb(222, 172, 98)
    } else {
        Color32::from_rgb(176, 120, 52)
    })
}

/// Drawn wire radius, visible in any box.
fn wire_radius(half: f32) -> f32 {
    (0.0075 * half).max(0.022)
}

/// One radiator, wires to scale.
fn element(scene: &mut Scene, g: &ElementGeom, pal: &Palette, wire_r: f32) {
    let c = V3::from_f64(g.centre);
    let a = V3::from_f64(g.axis);
    match g.shape {
        Kind::Point => {
            scene.point(c, 16.0, Palette::fade(pal.mark, 0.18));
            sphere(scene, c, 0.07, pal.mark);
        }
        Kind::Short | Kind::Wire => {
            let half = if g.shape == Kind::Wire {
                g.half_len as f32
            } else {
                // not to scale: ideal element
                0.06
            };
            let gap = (0.025f32).min(0.3 * half);
            rod(scene, c + a * gap, c + a * half, wire_r, copper(pal));
            rod(scene, c - a * gap, c - a * half, wire_r, copper(pal));
            sphere(scene, c, 1.6 * wire_r, pal.mark);
        }
    }
}

/// Wire shadows on the floor.
///
/// Straight down, or away from a fixed sun.
fn shadows(scene: &mut Scene, els: &[ElementGeom], z: f32, pal: &Palette) {
    let sun = pal.look.sun;
    let (slope, near) = if sun.follow {
        (V3::ZERO, f32::INFINITY)
    } else if sun.elevation > 3.0 {
        let d = sun.dir();
        (d * (-1.0 / d.z), -z + 1e-3)
    } else {
        return;
    };
    let ink = if pal.dark {
        Color32::from_black_alpha(150)
    } else {
        Color32::from_black_alpha(60)
    };
    for g in els {
        let c = V3::from_f64(g.centre);
        let a = V3::from_f64(g.axis) * (g.half_len.max(0.05) as f32);
        let (p, q) = (c - a, c + a);
        let flat = |v: V3| {
            let q = v + slope * (v.z - z);
            V3 { z, ..q }
        };
        // evening shadows may miss the floor
        if [p, q]
            .iter()
            .any(|v| flat(*v).x.abs().max(flat(*v).y.abs()) > near)
        {
            continue;
        }
        if (flat(p) - flat(q)).len() < 0.05 {
            scene.point(flat(c), 4.0, ink);
        } else {
            scene.line(flat(p), flat(q), 3.0, ink);
        }
    }
}

/// Small name, never hidden by the field.
fn name(scene: &mut Scene, at: V3, text: &str, size: f32, c: Color32) {
    let mid = Align2::CENTER_CENTER;
    scene.label_ex(at, text.into(), size, c, mid, None, true);
}

/// Array axis, local z′ and beam arrows.
fn arrows(scene: &mut Scene, st: &mut FieldState, pal: &Palette) {
    let pose = st.pose;
    let centre = V3::from_f64(pose.position);
    let ant = st.antenna;
    let z_len = match ant.element {
        rf_core::Element::Dipole { len_wl } => 0.5 * len_wl as f32 + 0.45,
        _ => 0.7,
    };
    let zdir = V3::from_f64(pose.dir([0.0, 0.0, 1.0]));
    let tip = centre + zdir * z_len;
    arrow(scene, centre + zdir * (z_len - 0.3), tip, 0.008, pal.weak);
    name(scene, tip + zdir * 0.15, "z'", 12.0, pal.weak);
    let arr = &ant.array;
    if arr.n > 1 {
        let local = match arr.axis {
            rf_core::ArrayAxis::X => [1.0, 0.0, 0.0],
            rf_core::ArrayAxis::Z => [0.0, 0.0, 1.0],
        };
        let d = V3::from_f64(pose.dir(local));
        let span = 0.5 * (arr.n - 1) as f32 * arr.spacing_wl as f32;
        let to = centre + d * (span + 0.7);
        // pieces between elements, never over them
        let bead = 1.6 * wire_radius(st.half as f32) + 0.01;
        let clear = match (arr.axis, ant.element) {
            (rf_core::ArrayAxis::Z, rf_core::Element::Dipole { len_wl }) => {
                bead.max(0.5 * len_wl as f32 + 0.01)
            }
            _ => bead,
        };
        let step = arr.spacing_wl as f32;
        if step > 2.0 * clear {
            for i in 0..arr.n - 1 {
                let p = centre + d * (step * i as f32 - span);
                rod(scene, p + d * clear, p + d * (step - clear), 0.012, pal.fwd);
            }
        }
        if clear < 0.6 {
            let first = centre - d * (span + clear);
            rod(scene, first - d * 0.25, first, 0.012, pal.fwd);
            arrow(scene, centre + d * (span + clear), to, 0.012, pal.fwd);
        }
        name(scene, to + d * 0.25, "array axis", 11.0, pal.fwd);
        // main beam, local frame to world
        let beam = st.radiation().beam.unit();
        let b = V3::from_f64(pose.dir(beam));
        let len = (0.35 * st.half as f32).clamp(1.0, 3.0);
        arrow(scene, centre, centre + b * len, 0.02, pal.mark);
        name(scene, centre + b * (len + 0.3), "beam", 12.0, pal.mark);
    }
}

fn overlays(painter: &egui::Painter, rect: Rect, st: &FieldState, pal: &Palette, t: f64) {
    let caps = st.layers.captions().join("  ·  ");
    let title = if caps.is_empty() {
        "Field 3-D".to_owned()
    } else {
        format!("Field 3-D  ·  {caps}")
    };
    let bars = st.layers.colour_bars();
    let at = rect.left_top() + vec2(10.0, 8.0);
    // wrap clear of the colour bars
    let side = if bars.is_empty() { 20.0 } else { 110.0 };
    let width = (rect.width() - side).max(120.0);
    let title = painter.layout(title, FontId::proportional(13.0), pal.ink, width);
    let below = title.size().y + 2.0;
    if pal.look.quiet {
        side_marks(painter, rect, st, pal, &bars);
        return;
    }
    // readable over a zoomed-in scene
    let plate = vec2(title.size().x.max(190.0), below + 14.0);
    let plate = Rect::from_min_size(at, plate).expand2(vec2(6.0, 4.0));
    painter.rect_filled(plate, 4.0, Palette::fade(pal.bg, 0.55));
    painter.galley(at, title, pal.ink);
    let time = format!(
        "t = {} T   ·   λ = {}",
        fmt::fixed(t.rem_euclid(1000.0), 2),
        fmt::metres(st.wavelength())
    );
    painter.text(
        at + vec2(0.0, below),
        Align2::LEFT_TOP,
        time,
        FontId::monospace(11.0),
        pal.weak,
    );
    let hint = if rect.width() > 560.0 {
        "drag: rotate  ·  right-drag or shift-drag: pan  ·  scroll: zoom  ·  double-click: reset"
    } else {
        "drag rotate · right-drag pan · scroll zoom"
    };
    let galley = painter.layout_no_wrap(hint.into(), FontId::proportional(11.0), pal.weak);
    let at = rect.left_bottom() + vec2(10.0, -8.0 - galley.size().y);
    let back = Rect::from_min_size(at, galley.size()).expand2(vec2(6.0, 3.0));
    painter.rect_filled(back, 4.0, Palette::fade(pal.bg, 0.8));
    painter.galley(at, galley, pal.weak);
    side_marks(painter, rect, st, pal, &bars);
}

/// Gizmo and colour bars.
fn side_marks(
    painter: &egui::Painter,
    rect: Rect,
    st: &FieldState,
    pal: &Palette,
    bars: &[ColourBar],
) {
    if st.show.gizmo {
        let c = rect.right_bottom() + vec2(-46.0, -46.0);
        gizmo(painter, &st.camera, c, 28.0, pal.dark, pal.gizmo_plate());
    }
    // one bar per layer, stacked downward
    let n = bars.len().clamp(1, 3) as f32;
    let room = (rect.height() - 124.0).max(120.0);
    let hgt = ((room - (n - 1.0) * 44.0) / n).clamp(50.0, 190.0);
    for (i, bar) in bars.iter().take(3).enumerate() {
        let top = rect.top() + 34.0 + i as f32 * (hgt + 44.0);
        let r = Rect::from_min_size(pos2(rect.right() - 26.0, top), vec2(10.0, hgt));
        colour_bar(painter, r, bar, pal.ink, pal.weak);
    }
}
