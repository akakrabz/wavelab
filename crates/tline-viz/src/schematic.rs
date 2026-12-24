//! Circuit drawing above the plots.

use egui::{pos2, vec2, Align2, FontId, Painter, Rect, Stroke, StrokeKind};
use lab_ui::Palette;

/// Labels and shape of the two ends.
pub struct Ends {
    pub source: String,
    pub zg: String,
    pub line: String,
    pub load: String,
    pub termination: Termination,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Termination {
    Box,
    Open,
    Short,
}

/// Line drawn from `x0` to `x1`.
pub fn draw(
    p: &Painter,
    pal: &Palette,
    rect: Rect,
    x0: f32,
    x1: f32,
    ends: &Ends,
    probe: Option<f32>,
) {
    let top = rect.top() + 38.0;
    let bot = rect.bottom() - 10.0;
    let mid = (top + bot) / 2.0;
    let wire = Stroke::new(1.5, pal.ink);
    let font = FontId::proportional(12.0);
    let small = FontId::proportional(11.5);

    // the line itself, drawn heavier
    let heavy = Stroke::new(3.0, pal.ink);
    p.line_segment([pos2(x0, top), pos2(x1, top)], heavy);
    p.line_segment([pos2(x0, bot), pos2(x1, bot)], heavy);
    p.text(
        pos2((x0 + x1) / 2.0, mid),
        Align2::CENTER_CENTER,
        &ends.line,
        font.clone(),
        pal.ink,
    );

    // generator branch
    let xs = x0 - 54.0;
    let r = 10.0;
    p.line_segment([pos2(xs, top), pos2(xs, mid - r)], wire);
    p.line_segment([pos2(xs, mid + r), pos2(xs, bot)], wire);
    p.circle_stroke(pos2(xs, mid), r, wire);
    let wave: Vec<_> = (0..=12)
        .map(|k| {
            let u = k as f32 / 12.0;
            pos2(
                xs - 6.0 + 12.0 * u,
                mid - 4.0 * (u * std::f32::consts::TAU).sin(),
            )
        })
        .collect();
    p.line(wave, Stroke::new(1.2, pal.ink));
    p.text(
        pos2(rect.left() + 2.0, rect.top() + 2.0),
        Align2::LEFT_TOP,
        &ends.source,
        small.clone(),
        pal.ink,
    );
    // series source impedance
    let zb = Rect::from_center_size(pos2(x0 - 26.0, top), vec2(26.0, 11.0));
    p.line_segment([pos2(xs, top), pos2(zb.left(), top)], wire);
    p.line_segment([pos2(zb.right(), top), pos2(x0, top)], wire);
    p.rect_filled(zb, 1.0, pal.bg);
    p.rect_stroke(zb, 1.0, wire, StrokeKind::Middle);
    p.text(
        pos2(zb.center().x, zb.bottom() + 3.0),
        Align2::CENTER_TOP,
        &ends.zg,
        small.clone(),
        pal.ink,
    );
    p.line_segment([pos2(xs, bot), pos2(x0, bot)], wire);

    // load branch
    let xl = x1 + 26.0;
    match ends.termination {
        Termination::Open => {
            for y in [top, bot] {
                p.line_segment([pos2(x1, y), pos2(x1 + 12.0, y)], wire);
                p.circle_filled(pos2(x1 + 14.0, y), 3.0, pal.bg);
                p.circle_stroke(pos2(x1 + 14.0, y), 3.0, wire);
            }
        }
        Termination::Short => {
            p.line_segment([pos2(x1, top), pos2(xl, top)], wire);
            p.line_segment([pos2(x1, bot), pos2(xl, bot)], wire);
            p.line_segment([pos2(xl, top), pos2(xl, bot)], wire);
        }
        Termination::Box => {
            p.line_segment([pos2(x1, top), pos2(xl, top)], wire);
            p.line_segment([pos2(x1, bot), pos2(xl, bot)], wire);
            let lb = Rect::from_center_size(pos2(xl, mid), vec2(12.0, (bot - top) * 0.6));
            p.line_segment([pos2(xl, top), pos2(xl, lb.top())], wire);
            p.line_segment([pos2(xl, lb.bottom()), pos2(xl, bot)], wire);
            p.rect_filled(lb, 1.0, pal.bg);
            p.rect_stroke(lb, 1.0, wire, StrokeKind::Middle);
        }
    }
    p.text(
        pos2(rect.right() - 2.0, rect.top() + 2.0),
        Align2::RIGHT_TOP,
        &ends.load,
        small.clone(),
        pal.ink,
    );

    // probe tap on the top wire
    if let Some(x) = probe {
        let tip = pos2(x, top - 3.0);
        p.add(egui::Shape::convex_polygon(
            vec![tip, tip + vec2(-6.0, -10.0), tip + vec2(6.0, -10.0)],
            pal.mark,
            Stroke::NONE,
        ));
        p.text(
            tip + vec2(9.0, -6.0),
            Align2::LEFT_CENTER,
            "probe",
            small,
            pal.ink,
        );
    }
}
