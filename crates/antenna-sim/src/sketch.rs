//! Small drawing of the element or array.

use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Ui};
use lab_ui::plot::arrow;
use lab_ui::{fmt, Palette};
use rf_core::{ArrayAxis, Element};
use std::f64::consts::{PI, TAU};

use crate::state::{AntennaState, Solved};

/// Colour of a phase angle.
fn phase_color(phase: f64, pal: &Palette) -> Color32 {
    let hue = (phase.rem_euclid(TAU) / TAU) as f32;
    let (s, v) = if pal.dark { (0.62, 0.98) } else { (0.85, 0.72) };
    egui::ecolor::Hsva::new(hue, s, v, 1.0).into()
}

pub fn draw(ui: &Ui, st: &AntennaState, sol: &Solved, rect: Rect) {
    let pal = Palette::of(ui);
    let p = ui.painter_at(rect);
    lab_ui::render::plate(&p, rect, 2.0, &pal);
    p.rect_stroke(
        rect,
        2.0,
        Stroke::new(1.0, pal.frame),
        egui::StrokeKind::Inside,
    );
    if sol.ant.array.n <= 1 {
        single(&p, st, sol, rect, &pal);
    } else {
        array(&p, st, sol, rect, &pal);
    }
}

fn caption(p: &Painter, rect: Rect, pal: &Palette, title: &str, lines: &[String]) {
    p.text(
        rect.left_top() + vec2(6.0, 4.0),
        Align2::LEFT_TOP,
        title,
        FontId::proportional(12.0),
        pal.ink,
    );
    let font = FontId::proportional(11.0);
    for (i, line) in lines.iter().rev().enumerate() {
        p.text(
            rect.left_bottom() + vec2(6.0, -4.0 - 14.0 * i as f32),
            Align2::LEFT_BOTTOM,
            line,
            font.clone(),
            pal.weak,
        );
    }
}

/// One element with its current.
fn single(p: &Painter, st: &AntennaState, sol: &Solved, rect: Rect, pal: &Palette) {
    let wl = st.wavelength();
    let wire = Stroke::new(2.2, pal.ink);
    let mid = pos2(rect.center().x, rect.center().y + 2.0);
    let room = (rect.height() - 84.0).max(20.0);
    match sol.ant.element {
        Element::Isotropic => {
            for r in [10.0, 18.0, 26.0] {
                p.circle_stroke(mid, r, Stroke::new(1.0, pal.grid));
            }
            p.circle_filled(mid, 3.5, pal.ink);
            caption(
                p,
                rect,
                pal,
                "Isotropic source",
                &["equal in every direction: an idealisation".into()],
            );
        }
        Element::Hertzian => {
            let half = 0.16 * room;
            let x = mid.x - 14.0;
            let (a, b) = (pos2(x, mid.y - half), pos2(x, mid.y + half));
            // uniform current: a rectangle
            let amp = 26.0;
            p.rect_filled(
                Rect::from_min_max(a, b + vec2(amp, 0.0)),
                0.0,
                Palette::fade(pal.h, 0.25),
            );
            p.line_segment(
                [a + vec2(amp, 0.0), b + vec2(amp, 0.0)],
                Stroke::new(1.6, pal.h),
            );
            p.line_segment([a, b], wire);
            feed(p, pos2(x, mid.y), pal);
            z_arrow(p, pos2(x, a.y), pal);
            caption(
                p,
                rect,
                pal,
                "Hertzian dipole",
                &[
                    "uniform current, ℓ much shorter than λ".into(),
                    format!(
                        "ℓ = {} λ = {}",
                        fmt::sig(st.short_wl, 3),
                        fmt::metres(st.short_wl * wl)
                    ),
                ],
            );
        }
        Element::Dipole { len_wl } => {
            let half = 0.5 * room;
            let x = mid.x - 14.0;
            let (a, b) = (pos2(x, mid.y - half), pos2(x, mid.y + half));
            // I(z) = sin k(L/2 − |z|)
            let n = 120;
            let current = |u: f64| (PI * len_wl * (1.0 - u.abs())).sin();
            let top = (0..=n)
                .map(|k| current(2.0 * k as f64 / n as f64 - 1.0).abs())
                .fold(0.0, f64::max)
                .max(1e-9);
            let amp = (0.3 * rect.width()).min(54.0);
            let curve: Vec<Pos2> = (0..=n)
                .map(|k| {
                    let u = 2.0 * k as f64 / n as f64 - 1.0;
                    pos2(x + amp * (current(u) / top) as f32, mid.y - half * u as f32)
                })
                .collect();
            let mut mesh = egui::Mesh::default();
            let tint = Palette::fade(pal.h, 0.25);
            for q in &curve {
                mesh.colored_vertex(pos2(x, q.y), tint);
                mesh.colored_vertex(*q, tint);
            }
            for i in 0..n as u32 {
                let k = 2 * i;
                mesh.add_triangle(k, k + 1, k + 2);
                mesh.add_triangle(k + 1, k + 3, k + 2);
            }
            p.add(Shape::mesh(mesh));
            p.line(curve, Stroke::new(1.6, pal.h));
            p.line_segment([a, b], wire);
            feed(p, pos2(x, mid.y), pal);
            z_arrow(p, pos2(x, a.y), pal);
            caption(
                p,
                rect,
                pal,
                "Dipole and its current",
                &[
                    "assumed I(z) = I·sin k(L/2 − |z|)".into(),
                    format!(
                        "L = {} λ = {}",
                        fmt::sig(len_wl, 3),
                        fmt::metres(len_wl * wl)
                    ),
                ],
            );
        }
    }
}

/// Feed gap marker.
fn feed(p: &Painter, at: Pos2, pal: &Palette) {
    p.circle_filled(at, 4.0, pal.bg);
    p.circle_stroke(at, 4.0, Stroke::new(1.4, pal.ink));
}

/// Little z arrow above a wire.
fn z_arrow(p: &Painter, top: Pos2, pal: &Palette) {
    let from = top - vec2(0.0, 4.0);
    let to = top - vec2(0.0, 20.0);
    arrow(p, from, to, Stroke::new(1.0, pal.frame));
    p.text(
        to + vec2(6.0, 2.0),
        Align2::LEFT_CENTER,
        "z",
        FontId::proportional(12.0),
        pal.ink,
    );
}

/// Elements in a row with phase dials.
fn array(p: &Painter, st: &AntennaState, sol: &Solved, rect: Rect, pal: &Palette) {
    let arr = &sol.ant.array;
    let wl = st.wavelength();
    let n = arr.n;
    let len_wl = match sol.ant.element {
        Element::Dipole { len_wl } => len_wl,
        _ => 0.0,
    };
    let aperture = (n - 1) as f64 * arr.spacing_wl;
    let along_z = arr.axis == ArrayAxis::Z;
    // drawing area between the captions
    let area = Rect::from_min_max(rect.min + vec2(12.0, 38.0), rect.max - vec2(12.0, 36.0));
    let (room_along, room_across) = if along_z {
        (area.height() - 44.0, area.width())
    } else {
        (area.width() - 34.0, area.height() - 30.0)
    };
    let extent = aperture + if along_z { len_wl.max(0.2) } else { 0.3 };
    let mut scale = (room_along as f64 / extent).min(170.0);
    if !along_z && len_wl > 0.0 {
        scale = scale.min(room_across as f64 / len_wl);
    }
    let scale = scale.max(1.0) as f32;
    let gap = scale * arr.spacing_wl as f32;
    let mid = area.center()
        + if along_z {
            vec2(-16.0, 8.0)
        } else {
            vec2(-8.0, 10.0)
        };
    let unit = if along_z {
        vec2(0.0, -1.0)
    } else {
        vec2(1.0, 0.0)
    };
    let half_wire = (0.5 * scale * len_wl as f32).max(match sol.ant.element {
        Element::Isotropic => 0.0,
        _ => 3.0,
    });

    // the array axis
    let reach = 0.5 * scale * aperture as f32 + if along_z { half_wire } else { 0.0 } + 16.0;
    arrow(
        p,
        mid - unit * (reach - 6.0),
        mid + unit * reach,
        Stroke::new(1.0, pal.frame),
    );
    p.text(
        mid + unit * (reach + 8.0),
        Align2::CENTER_CENTER,
        if along_z { "z" } else { "x" },
        FontId::proportional(12.0),
        pal.ink,
    );

    let weights = arr.weights();
    let top = weights.iter().cloned().fold(0.0, f64::max);
    let dial = (0.42 * gap).clamp(0.0, 10.0);
    let dials = dial >= 3.5;
    for (i, (pos, w)) in arr.positions().zip(&weights).enumerate() {
        let c = mid + unit * (scale * pos as f32);
        let phase = i as f64 * arr.phase;
        let color = phase_color(phase, pal);
        if half_wire > 0.0 {
            let d = vec2(0.0, half_wire);
            p.line_segment([c - d, c + d], Stroke::new(2.4, color));
        } else {
            p.circle_filled(c, 3.2, color);
        }
        if dials {
            // phasor dial beside the element
            let o = if along_z {
                c + vec2(20.0 + dial, 0.0)
            } else {
                c - vec2(0.0, half_wire + 8.0 + dial)
            };
            p.circle_stroke(o, dial, Stroke::new(1.0, pal.frame));
            let len = dial * (w / top).max(0.12) as f32;
            let tip = o + vec2(phase.cos() as f32, -(phase.sin() as f32)) * len;
            p.line_segment([o, tip], Stroke::new(1.8, color));
        }
    }
    // spacing bracket under the first pair
    if gap >= 24.0 {
        let a = mid + unit * (scale * (-0.5 * aperture) as f32);
        let b = a + unit * gap;
        let off = if along_z {
            vec2(-12.0, 0.0)
        } else {
            vec2(0.0, half_wire + 9.0)
        };
        let s = Stroke::new(1.0, pal.weak);
        p.line_segment([a + off, b + off], s);
        let t = if along_z {
            vec2(3.0, 0.0)
        } else {
            vec2(0.0, 3.0)
        };
        for q in [a + off, b + off] {
            p.line_segment([q - t, q + t], s);
        }
        let (at, anchor) = if along_z {
            (
                (a + b.to_vec2()) * 0.5 + off - vec2(4.0, 0.0),
                Align2::RIGHT_CENTER,
            )
        } else {
            (
                (a + b.to_vec2()) * 0.5 + off + vec2(0.0, 3.0),
                Align2::CENTER_TOP,
            )
        };
        p.text(at, anchor, "d", FontId::proportional(11.5), pal.ink);
    }
    let how = if dials {
        "dial: phase nα;  hand: amplitude"
    } else {
        "colour: phase nα"
    };
    let title = format!(
        "{n} {}",
        match sol.ant.element {
            Element::Isotropic => "isotropic sources",
            Element::Hertzian => "short dipoles",
            Element::Dipole { .. } => "dipoles",
        }
    );
    p.text(
        rect.left_top() + vec2(6.0, 20.0),
        Align2::LEFT_TOP,
        how,
        FontId::proportional(11.0),
        pal.weak,
    );
    caption(
        p,
        rect,
        pal,
        &title,
        &[
            format!(
                "d = {} λ = {}",
                fmt::sig(arr.spacing_wl, 3),
                fmt::metres(arr.spacing_wl * wl)
            ),
            format!(
                "length (N−1)d = {} λ = {}",
                fmt::sig(aperture, 3),
                fmt::metres(aperture * wl)
            ),
        ],
    );
}
