//! Controls of the render style.

use egui::{
    vec2, Align2, Color32, CursorIcon, DragValue, FontId, Pos2, Response, Sense, Shape, Slider,
    Stroke, Ui,
};

use super::{Background, Look, RenderStyle, Sun};
use crate::theme::{mix, Palette};

/// All settings; true when one changed.
pub fn show(ui: &mut Ui, s: &mut RenderStyle) -> bool {
    let before = *s;
    looks(ui, s);
    ui.separator();
    background(ui, &mut s.back);
    ui.separator();
    sun(ui, &mut s.sun);
    ui.separator();
    ink(ui, s);
    before != *s
}

fn looks(ui: &mut Ui, s: &mut RenderStyle) {
    let mut pick = None;
    ui.horizontal_wrapped(|ui| {
        for l in Look::ALL {
            let on = s.look == l;
            if ui
                .selectable_label(on, l.name())
                .on_hover_text(l.about())
                .clicked()
            {
                pick = Some(l);
            }
        }
    });
    if let Some(l) = pick {
        s.wear(l);
    }
}

fn background(ui: &mut Ui, b: &mut Background) {
    let dark = ui.visuals().dark_mode;
    let now = b.mean().unwrap_or(Palette::new(dark).bg);
    ui.horizontal_wrapped(|ui| {
        ui.weak("background");
        let flat = matches!(b, Background::Flat(c) if *c != Color32::WHITE);
        let two = matches!(b, Background::Gradient(..));
        if ui
            .selectable_label(*b == Background::Theme, "theme")
            .clicked()
        {
            *b = Background::Theme;
        }
        if ui
            .selectable_label(*b == Background::WHITE, "white")
            .clicked()
        {
            *b = Background::WHITE;
        }
        if ui.selectable_label(flat, "colour").clicked() && !flat {
            // white is its own button
            *b = Background::Flat(mix(now, Color32::from_rgb(120, 150, 190), 0.12));
        }
        if ui.selectable_label(two, "gradient").clicked() && !two {
            *b = Background::Gradient(now, mix(now, Color32::from_gray(128), 0.35));
        }
        let mut edit = |c: &mut Color32| {
            let mut rgb = [c.r(), c.g(), c.b()];
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                *c = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            }
        };
        match b {
            Background::Theme => {}
            Background::Flat(c) => edit(c),
            Background::Gradient(a, c) => {
                edit(a);
                edit(c);
            }
        }
    });
}

fn sun(ui: &mut Ui, s: &mut Sun) {
    ui.horizontal(|ui| {
        dial(ui, s);
        ui.vertical(|ui| {
            ui.checkbox(&mut s.follow, "follow the camera")
                .on_hover_text("Lamp beside the viewer; off: a sun fixed in the scene");
            let was = (s.azimuth, s.elevation);
            ui.horizontal(|ui| {
                ui.weak("azimuth");
                ui.add(DragValue::new(&mut s.azimuth).speed(1.0).suffix("°"))
                    .on_hover_text("From +x toward +y");
            });
            ui.horizontal(|ui| {
                ui.weak("elevation");
                let range = 0.0..=90.0;
                ui.add(
                    DragValue::new(&mut s.elevation)
                        .range(range)
                        .speed(0.5)
                        .suffix("°"),
                );
            });
            if was != (s.azimuth, s.elevation) {
                s.azimuth = wrap(s.azimuth);
                s.follow = false;
            }
        });
    });
    let mut row = |v: &mut f32, top: f32, name: &str, tip: &str| {
        ui.add(Slider::new(v, 0.0..=top).max_decimals(2).text(name))
            .on_hover_text(tip);
    };
    row(&mut s.power, 2.0, "sun", "Direct light");
    row(&mut s.ambient, 1.0, "ambient", "Light from everywhere");
    row(&mut s.specular, 3.0, "shine", "Highlight strength");
    row(
        &mut s.rim,
        1.0,
        "rim",
        "Bright edges against the background",
    );
    row(
        &mut s.haze,
        3.0,
        "haze",
        "Air turbidity: reddens a low, fixed sun",
    );
    ui.add(
        Slider::new(&mut s.gloss, 4.0..=120.0)
            .logarithmic(true)
            .max_decimals(0)
            .text("gloss"),
    )
    .on_hover_text("Highlight exponent: high is small and sharp");
}

fn ink(ui: &mut Ui, s: &mut RenderStyle) {
    ui.add(
        Slider::new(&mut s.shadow, 0.0..=1.0)
            .max_decimals(2)
            .text("shadow"),
    )
    .on_hover_text("Cast on the ground; needs a fixed sun");
    ui.add(
        Slider::new(&mut s.fog, 0.0..=1.0)
            .max_decimals(2)
            .text("fog"),
    );
    ui.add(
        Slider::new(&mut s.edges, 0.0..=3.0)
            .max_decimals(1)
            .text("ink edges"),
    );
    ui.add(
        Slider::new(&mut s.glass, -1.0..=1.0)
            .max_decimals(2)
            .text("glass"),
    )
    .on_hover_text("−1 solid surfaces, 0 usual, 1 only their rims");
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut s.rings, "height rings")
            .on_hover_text("Contours on the pressure surfaces, whole wavelengths apart");
        ui.checkbox(&mut s.floor, "ground grid");
        ui.checkbox(&mut s.quiet, "no captions");
    });
}

/// Angle in −180…180°.
fn wrap(a: f32) -> f32 {
    (a + 180.0).rem_euclid(360.0) - 180.0
}

/// Radius of the sky map, points.
const SKY: f32 = 44.0;

/// Sun's place on the map; zenith central.
fn place(centre: Pos2, azimuth: f32, elevation: f32) -> Pos2 {
    let r = SKY * (1.0 - elevation.clamp(0.0, 90.0) / 90.0);
    let (s, c) = azimuth.to_radians().sin_cos();
    centre + vec2(c, -s) * r
}

/// Sky seen from below the zenith.
///
/// x to the right, y up; drag the sun.
fn dial(ui: &mut Ui, s: &mut Sun) -> Response {
    let (rect, resp) =
        ui.allocate_exact_size(vec2(2.0, 2.0) * (SKY + 12.0), Sense::click_and_drag());
    let mid = rect.center();
    if let Some(p) = resp.interact_pointer_pos() {
        let d = p - mid;
        s.elevation = (90.0 * (1.0 - d.length() / SKY)).clamp(0.0, 90.0).round();
        if d.length() > 2.0 {
            s.azimuth = (-d.y).atan2(d.x).to_degrees().round();
        }
        s.follow = false;
    }
    let v = ui.visuals();
    let (line, text) = (v.weak_text_color(), v.text_color());
    let p = ui.painter();
    let [_, g, b] = Sun {
        follow: false,
        ..*s
    }
    .tint();
    let light = Color32::from_rgb(255, (232.0 * g) as u8, (120.0 * b) as u8);
    p.circle_filled(mid, SKY, v.extreme_bg_color);
    let faint = Stroke::new(1.0, line.gamma_multiply(0.4));
    for e in [30.0, 60.0] {
        p.circle_stroke(mid, SKY * (1.0 - e / 90.0), faint);
    }
    p.line_segment([mid - vec2(SKY, 0.0), mid + vec2(SKY, 0.0)], faint);
    p.line_segment([mid - vec2(0.0, SKY), mid + vec2(0.0, SKY)], faint);
    p.circle_stroke(mid, SKY, Stroke::new(1.2, line));
    let font = FontId::proportional(10.0);
    let right = mid + vec2(SKY + 6.0, 0.0);
    p.text(right, Align2::CENTER_CENTER, "x", font.clone(), line);
    let up = mid - vec2(0.0, SKY + 6.0);
    p.text(up, Align2::CENTER_CENTER, "y", font, line);
    let alpha = if s.follow { 0.35 } else { 1.0 };
    let at = place(mid, s.azimuth, s.elevation);
    // a gnomon and its shadow
    let d = mid - at;
    let long = SKY * 0.9 * (1.0 - s.elevation / 90.0);
    if d.length() > 1.0 {
        let tip = mid + d.normalized() * long;
        p.line_segment(
            [mid, tip],
            Stroke::new(2.5, text.gamma_multiply(0.4 * alpha)),
        );
    }
    p.circle_filled(mid, 2.5, text.gamma_multiply(alpha));
    for i in 0..8 {
        let a = std::f32::consts::TAU * i as f32 / 8.0;
        let u = vec2(a.cos(), a.sin());
        p.add(Shape::line_segment(
            [at + u * 7.0, at + u * 10.0],
            Stroke::new(1.4, light.gamma_multiply(alpha)),
        ));
    }
    p.circle_filled(at, 5.0, light.gamma_multiply(alpha));
    p.circle_stroke(at, 5.0, Stroke::new(1.0, text.gamma_multiply(0.5 * alpha)));
    resp.on_hover_cursor(CursorIcon::Grab)
        .on_hover_text("Drag the sun: centre is overhead, rim is the horizon")
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn sky_map_puts_the_zenith_central() {
        let c = pos2(10.0, 20.0);
        assert_eq!(place(c, 33.0, 90.0), c);
        let east = place(c, 0.0, 0.0);
        assert!((east - c - vec2(SKY, 0.0)).length() < 1e-4);
        // y is up the screen
        assert!(place(c, 90.0, 30.0).y < c.y);
        assert_eq!(wrap(270.0), -90.0);
        assert_eq!(wrap(-180.0), -180.0);
    }

    #[test]
    fn panel_draws_and_changes_nothing() {
        let ctx = egui::Context::default();
        for l in Look::ALL {
            let mut s = l.style();
            for _ in 0..3 {
                ctx.run_ui(egui::RawInput::default(), |ui| {
                    assert!(!show(ui, &mut s), "{l:?}");
                })
                .drop_without_applying_deltas();
            }
            assert_eq!(s, l.style());
        }
    }
}
