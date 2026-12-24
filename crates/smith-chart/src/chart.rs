//! The chart widget: input handling and painting.

use egui::{
    vec2, Align2, Color32, FontId, Key, Painter, PointerButton, Pos2, Rect, Response, Sense, Shape,
    Stroke, Ui, Vec2,
};
use lab_ui::plot::dashes;
use rf_core::{distance_toward_generator, gamma_to_y, gamma_to_z, rotate, swr, StubKind, C64};
use std::f64::consts::{PI, TAU};

use crate::fmt;
use crate::grid::{self, Arc, Family, GridParams};
use crate::state::{Drag, Overlay, SmithState, Tool};
use crate::view::Transform;

/// Room around the unit circle for scales.
const RIM_MARGIN: f32 = 92.0;
const PLAIN_MARGIN: f32 = 18.0;
const HIT_RADIUS: f32 = 10.0;
const SNAP_PX: f32 = 7.0;
/// Pixel offsets of the three rim rings.
const RING_ANGLE: f32 = 0.0;
const RING_WTG: f32 = 30.0;
const RING_WTL: f32 = 58.0;

/// What [`show`] hands back.
pub struct ChartResponse {
    pub response: Response,
    /// Γ under the cursor, if any.
    pub hover: Option<C64>,
}

struct Palette {
    bg: Color32,
    z_grid: Color32,
    y_grid: Color32,
    ink: Color32,
    weak: Color32,
    accent: Color32,
    second: Color32,
}

impl Palette {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: Color32::from_rgb(17, 19, 23),
                z_grid: Color32::from_rgb(118, 158, 220),
                y_grid: Color32::from_rgb(222, 150, 96),
                ink: Color32::from_gray(228),
                weak: Color32::from_gray(150),
                accent: Color32::from_rgb(255, 205, 70),
                second: Color32::from_rgb(90, 210, 160),
            }
        } else {
            Self {
                bg: Color32::from_rgb(253, 253, 251),
                z_grid: Color32::from_rgb(36, 82, 156),
                y_grid: Color32::from_rgb(190, 88, 24),
                ink: Color32::from_gray(26),
                weak: Color32::from_gray(105),
                accent: Color32::from_rgb(196, 30, 58),
                second: Color32::from_rgb(0, 128, 96),
            }
        }
    }

    /// Colours for the render style in use.
    fn of(ui: &Ui) -> Self {
        let lab = lab_ui::Palette::of(ui);
        let own = Self::new(lab.dark);
        if !lab.look.restyled() {
            return own;
        }
        Self {
            bg: lab.bg,
            z_grid: lab.tint(own.z_grid),
            y_grid: lab.tint(own.y_grid),
            ink: lab.ink,
            weak: lab.weak,
            ..own
        }
    }

    fn label_bg(&self) -> Color32 {
        self.bg.gamma_multiply(0.86)
    }
}

/// Draw the chart and handle its input.
pub fn show(ui: &mut Ui, st: &mut SmithState) -> ChartResponse {
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    // rim scales need room
    st.rim_now = st.opts.rim && rect.width().min(rect.height()) >= 430.0;
    let margin = if st.rim_now { RIM_MARGIN } else { PLAIN_MARGIN };
    let tf = handle_input(ui, &response, rect, margin, st);
    let pal = Palette::of(ui);
    let painter = ui.painter_at(rect);
    paint(&painter, &tf, st, &pal, response.hover_pos());
    ChartResponse {
        response,
        hover: st.hover,
    }
}

// ───────────────────────────────────────────────────────────── input

fn handle_input(
    ui: &Ui,
    resp: &Response,
    rect: Rect,
    margin: f32,
    st: &mut SmithState,
) -> Transform {
    let mut tf = Transform::new(rect, &st.view, margin);

    if let Some(pos) = resp.hover_pos() {
        let (pinch, scroll) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta.y));
        let factor = pinch * (scroll * 0.005).exp();
        if (factor - 1.0).abs() > 1e-4 {
            st.view.zoom_about(&tf, pos, factor);
            tf = Transform::new(rect, &st.view, margin);
        }
    }
    if resp.dragged_by(PointerButton::Secondary) || resp.dragged_by(PointerButton::Middle) {
        st.view.pan(&tf, resp.drag_delta());
        tf = Transform::new(rect, &st.view, margin);
    }

    let pointer = resp.interact_pointer_pos();
    if resp.drag_started_by(PointerButton::Primary) {
        if let Some(p) = ui.input(|i| i.pointer.press_origin()).or(pointer) {
            begin_drag(st, &tf, p);
        }
    }
    if resp.dragged_by(PointerButton::Primary) {
        if let Some(p) = pointer {
            update_drag(st, &tf, p, resp.drag_delta());
            tf = Transform::new(rect, &st.view, margin);
        }
    }
    if resp.drag_stopped_by(PointerButton::Primary) {
        end_drag(st);
    }
    if resp.clicked() {
        if let Some(p) = pointer {
            click(st, &tf, p);
        }
    }
    if resp.double_clicked() && st.tool == Tool::Pointer {
        if let Some(p) = pointer {
            if hit(st, &tf, p, None).is_none() && tf.to_gamma(p).norm() <= 1.02 {
                let g = snap(st, &tf, p, None);
                st.add_marker(g, "placed");
            }
        }
    }

    st.hover = resp.hover_pos().map(|p| tf.to_gamma(p));
    if resp.secondary_clicked() {
        st.menu_at = st.hover;
    }
    resp.context_menu(|ui| {
        let at = st.menu_at.filter(|g| g.norm() <= 1.0);
        if ui
            .add_enabled(at.is_some(), egui::Button::new("Add point here"))
            .clicked()
        {
            if let Some(g) = at {
                st.add_marker(g, "placed");
            }
            ui.close();
        }
        if ui
            .add_enabled(at.is_some(), egui::Button::new("SWR circle through here"))
            .clicked()
        {
            if let Some(g) = at {
                st.add_swr_circle(g.norm());
            }
            ui.close();
        }
        ui.separator();
        if ui.button("Reset view").clicked() {
            st.reset_view();
            ui.close();
        }
        if ui.button("Clear construction").clicked() {
            st.overlay = None;
            ui.close();
        }
    });

    if resp.hovered() {
        let (esc, del) = ui.input(|i| {
            (
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
            )
        });
        if esc {
            st.drag = Drag::None;
            st.overlay = None;
        }
        if ui.memory(|m| m.focused().is_none()) {
            if del {
                if let Some(i) = st.selected {
                    st.remove_marker(i);
                }
            }
            // number keys pick a tool
            let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
            for (key, tool) in keys.into_iter().zip(Tool::ALL) {
                if ui.input(|i| i.key_pressed(key)) {
                    st.tool = tool;
                }
            }
        }
    }
    tf
}

/// Nearest visible marker under the pointer.
fn hit(st: &SmithState, tf: &Transform, p: Pos2, skip: Option<usize>) -> Option<usize> {
    st.markers
        .iter()
        .enumerate()
        .filter(|(i, m)| m.visible && Some(*i) != skip)
        .map(|(i, m)| (i, tf.to_screen(m.gamma).distance(p)))
        .filter(|(_, d)| *d <= HIT_RADIUS)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Pointer position as Γ, snapped and clamped.
fn snap(st: &SmithState, tf: &Transform, p: Pos2, skip: Option<usize>) -> C64 {
    let mut g = tf.to_gamma(p);
    if st.opts.snap {
        if let Some(i) = hit(st, tf, p, skip) {
            return st.markers[i].gamma;
        }
        let px = (SNAP_PX / tf.scale) as f64;
        if g.norm() < px {
            return C64::new(0.0, 0.0);
        }
        if g.im.abs() < px {
            g.im = 0.0;
        }
        if (g.norm() - 1.0).abs() < px {
            g /= g.norm();
        }
    }
    if g.norm() > 1.0 {
        g /= g.norm();
    }
    g
}

fn compass_mag(st: &SmithState, tf: &Transform, p: Pos2) -> f64 {
    if st.opts.snap {
        if let Some(i) = hit(st, tf, p, None) {
            return st.markers[i].gamma.norm();
        }
    }
    snap(st, tf, p, None).norm()
}

fn begin_drag(st: &mut SmithState, tf: &Transform, p: Pos2) {
    let over = hit(st, tf, p, None);
    st.drag = match st.tool {
        Tool::Pointer => match over {
            Some(i) => {
                st.selected = Some(i);
                Drag::Marker(i)
            }
            None => Drag::Pan,
        },
        Tool::Add => Drag::Pan,
        Tool::Compass => Drag::Compass {
            mag: compass_mag(st, tf, p),
        },
        Tool::Travel => {
            if let Some(i) = over {
                st.selected = Some(i);
            }
            let from = snap(st, tf, p, None);
            if from.norm() < 1e-9 {
                Drag::None
            } else {
                st.overlay = None;
                Drag::Travel {
                    from,
                    turned: 0.0,
                    last: tf.to_gamma(p).arg(),
                    d: 0.0,
                }
            }
        }
        Tool::Ruler => {
            st.overlay = None;
            let a = snap(st, tf, p, None);
            Drag::Ruler { a, b: a }
        }
    };
}

fn update_drag(st: &mut SmithState, tf: &Transform, p: Pos2, delta: Vec2) {
    match st.drag {
        Drag::None => {}
        Drag::Pan => st.view.pan(tf, delta),
        Drag::Marker(i) => {
            let g = snap(st, tf, p, Some(i));
            if let Some(m) = st.markers.get_mut(i) {
                m.gamma = g;
            }
        }
        Drag::Compass { .. } => {
            st.drag = Drag::Compass {
                mag: compass_mag(st, tf, p),
            }
        }
        Drag::Travel {
            from, turned, last, ..
        } => {
            let a = tf.to_gamma(p).arg();
            let turned = (turned + wrap_pi(a - last)).clamp(-8.0 * PI, 8.0 * PI);
            let d = snap_travel(st, tf, from, -turned / (4.0 * PI));
            st.drag = Drag::Travel {
                from,
                turned,
                last: a,
                d,
            };
        }
        Drag::Ruler { a, .. } => {
            st.drag = Drag::Ruler {
                a,
                b: snap(st, tf, p, None),
            }
        }
    }
}

/// Snap travel end to axis or point.
fn snap_travel(st: &SmithState, tf: &Transform, from: C64, d: f64) -> f64 {
    if !st.opts.snap {
        return d;
    }
    let end = rotate(from, d);
    let px_per_rad = from.norm() * tf.scale as f64;
    let mut targets = vec![0.0, PI];
    for m in st.markers.iter().filter(|m| m.visible) {
        if (m.gamma.norm() - from.norm()).abs() * (tf.scale as f64) < 2.0 {
            targets.push(m.gamma.arg());
        }
    }
    targets
        .into_iter()
        .map(|t| wrap_pi(end.arg() - t))
        .filter(|da| da.abs() * px_per_rad < SNAP_PX as f64)
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        // turning back by da adds da/4π
        .map_or(d, |da| d + da / (4.0 * PI))
}

fn end_drag(st: &mut SmithState) {
    match std::mem::take(&mut st.drag) {
        Drag::Compass { mag } => st.add_swr_circle(mag),
        Drag::Travel { from, d, .. } if d.abs() > 1e-4 => {
            let src = st
                .markers
                .iter()
                .find(|m| (m.gamma - from).norm() < 1e-9)
                .map_or("point".to_owned(), |m| m.name.clone());
            let dir = if d > 0.0 {
                "toward generator"
            } else {
                "toward load"
            };
            st.add_marker(
                rotate(from, d),
                format!("{src} moved {} {dir}", fmt::lambda(d.abs())),
            );
            st.overlay = Some(Overlay::Travel { from, d });
        }
        Drag::Ruler { a, b } if (a - b).norm() > 1e-9 => st.overlay = Some(Overlay::Ruler { a, b }),
        _ => {}
    }
}

fn click(st: &mut SmithState, tf: &Transform, p: Pos2) {
    let over = hit(st, tf, p, None);
    match st.tool {
        Tool::Pointer => st.selected = over,
        Tool::Add => {
            if tf.to_gamma(p).norm() <= 1.0 + (HIT_RADIUS / tf.scale) as f64 {
                let g = snap(st, tf, p, None);
                st.add_marker(g, "placed");
            }
        }
        Tool::Compass => {
            let mag = compass_mag(st, tf, p);
            st.add_swr_circle(mag);
        }
        Tool::Travel | Tool::Ruler => match over {
            Some(i) => st.selected = Some(i),
            None => st.overlay = None,
        },
    }
}

fn wrap_pi(a: f64) -> f64 {
    let mut a = a % TAU;
    if a > PI {
        a -= TAU;
    } else if a < -PI {
        a += TAU;
    }
    a
}

// ───────────────────────────────────────────────────────────── painting

fn paint(p: &Painter, tf: &Transform, st: &SmithState, pal: &Palette, hover: Option<Pos2>) {
    let clip = tf.rect;
    p.rect_filled(clip, 0.0, pal.bg);

    let lines = grid::build(&GridParams {
        scale: tf.scale as f64,
        min_px: 26.0,
        label_px: 40.0,
        window: Some(tf.window()),
    });
    let grid_stroke =
        |c: Color32, strength: f32| Stroke::new(1.0, c.gamma_multiply(0.22 + 0.5 * strength));
    if st.opts.y_grid {
        for l in &lines {
            stroke_arc(
                p,
                tf,
                &l.arc.mirrored(),
                grid_stroke(pal.y_grid, l.strength),
            );
        }
    }
    if st.opts.z_grid {
        for l in &lines {
            stroke_arc(p, tf, &l.arc, grid_stroke(pal.z_grid, l.strength));
        }
    }
    let axis = if st.opts.z_grid || !st.opts.y_grid {
        pal.z_grid
    } else {
        pal.y_grid
    };
    p.line_segment(
        [
            tf.to_screen(C64::new(-1.0, 0.0)),
            tf.to_screen(C64::new(1.0, 0.0)),
        ],
        Stroke::new(1.0, axis.gamma_multiply(0.8)),
    );
    stroke_arc(p, tf, &Arc::swr_circle(1.0), Stroke::new(1.6, pal.ink));

    if st.opts.labels && (st.opts.z_grid || st.opts.y_grid) {
        paint_grid_labels(p, tf, &lines, pal, st.opts.z_grid);
    }
    if st.rim_now {
        paint_rim(p, tf, pal);
    }

    for &m in &st.swr_circles {
        let c = pal.weak;
        dashed_arc(p, tf, &Arc::swr_circle(m), Stroke::new(1.2, c), 6.0, 4.0);
        let at = tf.to_screen(C64::from_polar(m, 3.0 * PI / 4.0));
        text_bg(
            p,
            at,
            Align2::CENTER_CENTER,
            &format!("SWR {}", fmt::sig(swr(m), 3)),
            11.0,
            pal.ink,
            pal.label_bg(),
        );
    }

    if let Some(o) = &st.overlay {
        paint_overlay(p, tf, st, pal, o);
    }
    if let Some(m) = st.selected_marker().filter(|m| m.visible) {
        paint_selection(p, tf, st, pal, m.gamma, m.color);
    }
    for (i, m) in st.markers.iter().enumerate().filter(|(_, m)| m.visible) {
        let at = tf.to_screen(m.gamma);
        let selected = st.selected == Some(i);
        if selected {
            p.circle_stroke(at, 9.0, Stroke::new(1.5, pal.ink));
        }
        p.circle_filled(at, 5.5, pal.bg);
        p.circle_filled(at, 4.5, m.color);
        text_bg(
            p,
            at + vec2(9.0, -9.0),
            Align2::LEFT_BOTTOM,
            &m.name,
            13.0,
            pal.ink,
            pal.label_bg(),
        );
    }
    paint_drag(p, tf, st, pal);

    if st.opts.hover_readout && matches!(st.drag, Drag::None | Drag::Marker(_)) {
        if let Some(pos) = hover {
            let g = tf.to_gamma(pos);
            if g.norm() <= 1.0 + 1e-9 {
                paint_tooltip(p, tf, st, pal, pos, g);
            }
        }
    }
}

fn trim(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('-', "−")
}

fn paint_grid_labels(
    p: &Painter,
    tf: &Transform,
    lines: &[grid::GridLine],
    pal: &Palette,
    impedance: bool,
) {
    const LABEL_PX: f64 = 40.0;
    let clip = tf.rect.shrink(4.0);
    let inner = tf.rect.shrink(18.0);
    let color = pal.weak;
    let font = FontId::proportional(10.5);
    let sign = if impedance { 1.0 } else { -1.0 };
    let mut placed: Vec<Rect> = Vec::new();
    for l in lines {
        let text = match l.family {
            Family::Resistance => trim(l.value),
            Family::Reactance if l.value < 0.0 => format!("−j{}", trim(-l.value)),
            Family::Reactance => format!("j{}", trim(l.value)),
        };
        let anchor = tf.to_screen(l.anchor * sign);
        let (pos, align) = if clip.contains(anchor) {
            if !l.label_at_anchor {
                continue;
            }
            match l.family {
                Family::Resistance => (anchor + vec2(2.0, 1.0), Align2::LEFT_TOP),
                // tuck the label just inside the rim
                Family::Reactance => (
                    anchor + (tf.origin - anchor).normalized() * 15.0,
                    Align2::CENTER_CENTER,
                ),
            }
        } else {
            // zoomed in: label at view entry
            let arc = if impedance { l.arc } else { l.arc.mirrored() };
            let pts = arc_points(tf, &arc);
            let found = match l.family {
                Family::Resistance => pts.iter().find(|q| inner.contains(**q)),
                Family::Reactance => pts.iter().rev().find(|q| inner.contains(**q)),
            };
            let Some(&q) = found else { continue };
            let z = gamma_to_z(tf.to_gamma(q) * sign);
            if l.spacing_at(z, tf.scale as f64) < LABEL_PX {
                continue;
            }
            (q, Align2::CENTER_CENTER)
        };
        let galley = p.layout_no_wrap(text, font.clone(), color);
        let r = align.anchor_size(pos, galley.size());
        if placed.iter().any(|o| o.expand(3.0).intersects(r)) {
            continue;
        }
        p.rect_filled(r.expand2(vec2(2.0, 0.0)), 2.0, pal.label_bg());
        p.galley(r.min, galley, color);
        placed.push(r);
    }
    let zero = tf.to_screen(C64::new(-sign, 0.0));
    if clip.contains(zero) {
        let align = if impedance {
            Align2::LEFT_TOP
        } else {
            Align2::RIGHT_TOP
        };
        p.text(zero + vec2(4.0 * sign as f32, 1.0), align, "0", font, color);
    }
}

/// One circular scale outside the chart.
struct Ring {
    offset: f32,
    /// Value span of a full turn.
    span: f64,
    /// Γ-plane angle at value 0.
    zero: f64,
    /// Radians per unit of value.
    slope: f64,
    /// (label step, subdivisions, decimals), coarse first.
    steps: &'static [(f64, u32, usize)],
    /// Wrap displayed values above this.
    wrap_above: Option<f64>,
}

const ANGLE_STEPS: &[(f64, u32, usize)] = &[
    (30.0, 3, 0),
    (10.0, 2, 0),
    (5.0, 5, 0),
    (2.0, 2, 0),
    (1.0, 2, 0),
    (0.5, 5, 1),
    (0.2, 2, 1),
    (0.1, 2, 1),
    (0.05, 5, 2),
    (0.02, 2, 2),
    (0.01, 2, 2),
];
const LAMBDA_STEPS: &[(f64, u32, usize)] = &[
    (0.05, 5, 2),
    (0.02, 4, 2),
    (0.01, 5, 2),
    (0.005, 5, 3),
    (0.002, 4, 3),
    (0.001, 5, 3),
    (0.0005, 5, 4),
    (0.0002, 4, 4),
    (0.0001, 5, 4),
    (0.00005, 5, 5),
    (0.00002, 4, 5),
];

/// Γ-plane angles `rect` spans from `origin`.
///
/// `None`: the origin is inside, all angles.
fn seen_angles(origin: Pos2, rect: Rect) -> Option<(f64, f64)> {
    if rect.contains(origin) {
        return None;
    }
    let angle = |q: Pos2| -((q.y - origin.y) as f64).atan2((q.x - origin.x) as f64);
    let mid = angle(rect.center());
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.left_bottom(),
        rect.right_bottom(),
    ];
    let off = corners.map(|q| wrap_pi(angle(q) - mid));
    let (lo, hi) = off
        .iter()
        .fold((0.0f64, 0.0f64), |(l, h), d| (l.min(*d), h.max(*d)));
    Some((mid + lo, mid + hi))
}

fn paint_rim(p: &Painter, tf: &Transform, pal: &Palette) {
    let rings = [
        Ring {
            offset: RING_ANGLE,
            span: 360.0,
            zero: 0.0,
            slope: PI / 180.0,
            steps: ANGLE_STEPS,
            wrap_above: Some(180.0),
        },
        Ring {
            offset: RING_WTG,
            span: 0.5,
            zero: PI,
            slope: -4.0 * PI,
            steps: LAMBDA_STEPS,
            wrap_above: None,
        },
        Ring {
            offset: RING_WTL,
            span: 0.5,
            zero: -PI,
            slope: 4.0 * PI,
            steps: LAMBDA_STEPS,
            wrap_above: None,
        },
    ];
    let clip = tf.rect.expand(20.0);
    let view = seen_angles(tf.origin, clip);
    let font = FontId::proportional(10.0);
    for ring in &rings {
        let r_px = tf.scale + ring.offset;
        if ring.offset > 0.0 {
            let arc = Arc::swr_circle((r_px / tf.scale) as f64);
            stroke_arc(p, tf, &arc, Stroke::new(1.0, pal.weak.gamma_multiply(0.7)));
        }
        let px_per_unit = TAU * r_px as f64 / ring.span;
        let &(step, sub, decimals) = ring
            .steps
            .iter()
            .rev()
            .find(|(s, _, _)| s * px_per_unit >= 58.0)
            .unwrap_or(&ring.steps[0]);
        let minor = step / sub as f64;
        let n = (ring.span / minor).round() as i64;
        // zoomed in: only ticks in view
        let (first, last) = match view {
            Some((a0, a1)) => {
                let at = |a: f64| (a - ring.zero) / (ring.slope * minor);
                let (u, w) = (at(a0), at(a1));
                (u.min(w).ceil() as i64, u.max(w).floor() as i64)
            }
            None => (0, n - 1),
        };
        for i in first..=last {
            let i = i.rem_euclid(n);
            let v = i as f64 * minor;
            let a = ring.zero + ring.slope * v;
            let dir = vec2(a.cos() as f32, -(a.sin() as f32));
            let base = tf.origin + dir * r_px;
            if !clip.contains(base) {
                continue;
            }
            let major = i % sub as i64 == 0;
            let len = if major { 7.0 } else { 4.0 };
            p.line_segment([base, base + dir * len], Stroke::new(1.0, pal.weak));
            if major {
                let shown = match ring.wrap_above {
                    Some(w) if v > w => v - ring.span,
                    _ => v,
                };
                p.text(
                    base + dir * 17.0,
                    Align2::CENTER_CENTER,
                    fmt::fixed(shown, decimals),
                    font.clone(),
                    pal.weak,
                );
            }
        }
    }
    // legend, inner ring to outer
    let legend = "Rings, inside out: angle of Γ in degrees · wavelengths toward generator (clockwise) · wavelengths toward load";
    text_bg(
        p,
        tf.rect.left_bottom() + vec2(8.0, -6.0),
        Align2::LEFT_BOTTOM,
        legend,
        10.5,
        pal.weak,
        pal.label_bg(),
    );
}

fn paint_selection(
    p: &Painter,
    tf: &Transform,
    st: &SmithState,
    pal: &Palette,
    g: C64,
    color: Color32,
) {
    let mag = g.norm();
    let o = &st.opts;
    if o.rx_curves && mag < 1.0 - 1e-9 {
        let z = gamma_to_z(g);
        let s = Stroke::new(1.4, color.gamma_multiply(0.75));
        stroke_arc(p, tf, &grid::r_circle(z.re), s);
        if z.im.abs() > 1e-9 {
            stroke_arc(p, tf, &grid::x_arc(z.im, None), s);
        }
    }
    if o.swr_circle && mag > 1e-9 {
        stroke_arc(p, tf, &Arc::swr_circle(mag), Stroke::new(1.5, color));
    }
    if o.extrema && mag > 1e-9 && mag < 1.0 - 1e-9 {
        let s = swr(mag);
        for (x, name, val) in [(mag, "V max", s), (-mag, "V min", 1.0 / s)] {
            let at = tf.to_screen(C64::new(x, 0.0));
            p.circle_stroke(at, 4.0, Stroke::new(1.5, color));
            let label = format!("{name}\nz = {}", fmt::reading(val, 3));
            text_bg(
                p,
                at + vec2(0.0, 8.0),
                Align2::CENTER_TOP,
                &label,
                10.5,
                pal.ink,
                pal.label_bg(),
            );
        }
    }
    if o.radial && mag > 1e-9 {
        let dir = vec2((g.re / mag) as f32, -(g.im / mag) as f32);
        let reach = tf.scale + if st.rim_now { RING_WTL } else { 0.0 };
        let ends = [tf.origin, tf.origin + dir * reach];
        dashed_segment(p, tf, ends, Stroke::new(1.0, color), 5.0, 4.0);
        if st.rim_now {
            for off in [RING_ANGLE, RING_WTG, RING_WTL] {
                p.circle_filled(tf.origin + dir * (tf.scale + off), 3.0, color);
            }
        }
    }
    if o.admittance_twin && mag > 1e-9 {
        let twin = tf.to_screen(-g);
        let ends = [tf.to_screen(g), twin];
        dashed_segment(p, tf, ends, Stroke::new(1.0, pal.y_grid), 3.0, 3.0);
        p.circle_filled(twin, 4.5, pal.bg);
        p.circle_stroke(twin, 4.5, Stroke::new(1.6, pal.y_grid));
        let y = gamma_to_y(g);
        text_bg(
            p,
            twin + vec2(9.0, -9.0),
            Align2::LEFT_BOTTOM,
            &format!("y = {}", fmt::complex(y, 3)),
            11.0,
            pal.ink,
            pal.label_bg(),
        );
    }
}

fn paint_travel(
    p: &Painter,
    tf: &Transform,
    st: &SmithState,
    pal: &Palette,
    from: C64,
    d: f64,
    color: Color32,
) {
    let arc = Arc::travel(from, d);
    stroke_arc(p, tf, &arc, Stroke::new(2.6, color));
    let end = rotate(from, d);
    arrow_head(p, tf.to_screen(arc.at(0.985)), tf.to_screen(end), color);
    p.circle_filled(tf.to_screen(from), 3.5, color);
    let dir = if d >= 0.0 {
        "toward generator"
    } else {
        "toward load"
    };
    let z = gamma_to_z(end);
    let label = format!(
        "{} {dir}\nz = {}",
        st.length_text(d.abs()),
        fmt::complex(z, 3)
    );
    // label sits outside the arc's midpoint
    let mid = arc.at(0.5);
    let out = if mid.norm() > 1e-9 {
        mid / mid.norm()
    } else {
        C64::new(0.0, 1.0)
    };
    let at = tf.to_screen(mid) + vec2(out.re as f32, -(out.im as f32)) * 16.0;
    let anchor = if out.re >= 0.0 {
        Align2::LEFT_CENTER
    } else {
        Align2::RIGHT_CENTER
    };
    text_bg(p, at, anchor, &label, 11.5, pal.ink, pal.label_bg());
}

fn paint_ruler(p: &Painter, tf: &Transform, st: &SmithState, pal: &Palette, a: C64, b: C64) {
    let (pa, pb) = (tf.to_screen(a), tf.to_screen(b));
    for q in [pa, pb] {
        p.line_segment([tf.origin, q], Stroke::new(1.0, pal.weak));
        p.circle_filled(q, 3.5, pal.accent);
    }
    p.line_segment([pa, pb], Stroke::new(1.8, pal.accent));
    let d = distance_toward_generator(a, b);
    let label = format!(
        "a to b: {} toward generator ({}°)\n|Γ| {} to {}   SWR {} to {}",
        st.length_text(d),
        fmt::fixed(d * 720.0, 1),
        fmt::reading(a.norm(), 3),
        fmt::reading(b.norm(), 3),
        fmt::sig(swr(a.norm()), 3),
        fmt::sig(swr(b.norm()), 3),
    );
    let mid = pa + (pb - pa) * 0.5;
    text_bg(
        p,
        mid + vec2(0.0, -10.0),
        Align2::CENTER_BOTTOM,
        &label,
        11.5,
        pal.ink,
        pal.label_bg(),
    );
    p.text(
        pa + vec2(-8.0, -8.0),
        Align2::RIGHT_BOTTOM,
        "a",
        FontId::proportional(12.0),
        pal.accent,
    );
    p.text(
        pb + vec2(8.0, -8.0),
        Align2::LEFT_BOTTOM,
        "b",
        FontId::proportional(12.0),
        pal.accent,
    );
}

fn paint_overlay(p: &Painter, tf: &Transform, st: &SmithState, pal: &Palette, o: &Overlay) {
    match o {
        Overlay::Travel { from, d } => paint_travel(p, tf, st, pal, *from, *d, pal.accent),
        Overlay::Ruler { a, b } => paint_ruler(p, tf, st, pal, *a, *b),
        Overlay::Stub { load, sol } => {
            dashed_arc(
                p,
                tf,
                &Arc::swr_circle(load.norm()),
                Stroke::new(1.2, pal.weak),
                6.0,
                4.0,
            );
            // circle of unit real part
            let unit = match sol.kind {
                StubKind::Shunt => grid::r_circle(1.0).mirrored(),
                StubKind::Series => grid::r_circle(1.0),
            };
            let unit_color = if sol.kind == StubKind::Shunt {
                pal.y_grid
            } else {
                pal.z_grid
            };
            stroke_arc(p, tf, &unit, Stroke::new(1.8, unit_color));
            paint_travel(p, tf, st, pal, *load, sol.d, pal.accent);
            // stub slides along it to centre
            let at_stub = sol.gamma_at_stub;
            let a0 = (at_stub - unit.center).arg();
            let a1 = (-unit.center).arg();
            let slide = Arc {
                center: unit.center,
                radius: unit.radius,
                start: a0,
                sweep: wrap_pi(a1 - a0),
            };
            stroke_arc(p, tf, &slide, Stroke::new(2.6, pal.second));
            arrow_head(p, tf.to_screen(slide.at(0.93)), tf.origin, pal.second);
            let ps = tf.to_screen(at_stub);
            p.circle_filled(ps, 4.0, pal.second);
            let (what, unit_name) = match sol.kind {
                StubKind::Shunt => ("y", "shunt"),
                StubKind::Series => ("z", "series"),
            };
            let sign = if sol.imm < 0.0 { "−" } else { "+" };
            let label = format!(
                "{what} = 1 {sign} j{}\n{unit_name} stub: short {}, open {}",
                fmt::reading(sol.imm.abs(), 3),
                fmt::lambda(sol.len_short),
                fmt::lambda(sol.len_open),
            );
            let below = at_stub.im < 0.0;
            let (off, anchor) = if below {
                (vec2(0.0, 12.0), Align2::CENTER_TOP)
            } else {
                (vec2(0.0, -12.0), Align2::CENTER_BOTTOM)
            };
            text_bg(p, ps + off, anchor, &label, 11.5, pal.ink, pal.label_bg());
        }
        Overlay::QuarterWave { load, sol } => {
            dashed_arc(
                p,
                tf,
                &Arc::swr_circle(load.norm()),
                Stroke::new(1.2, pal.weak),
                6.0,
                4.0,
            );
            if sol.d > 1e-9 {
                paint_travel(p, tf, st, pal, *load, sol.d, pal.accent);
            }
            let at = tf.to_screen(rotate(*load, sol.d));
            p.circle_filled(at, 4.0, pal.second);
            let label = format!(
                "z = {} (real)\nλ/4 section: {} Ω",
                fmt::reading(sol.r, 3),
                fmt::sig(sol.z0t * st.z0, 4)
            );
            text_bg(
                p,
                at + vec2(0.0, -12.0),
                Align2::CENTER_BOTTOM,
                &label,
                11.5,
                pal.ink,
                pal.label_bg(),
            );
        }
    }
}

fn paint_drag(p: &Painter, tf: &Transform, st: &SmithState, pal: &Palette) {
    match st.drag {
        Drag::Compass { mag } => {
            stroke_arc(p, tf, &Arc::swr_circle(mag), Stroke::new(2.0, pal.accent));
            let at = tf.to_screen(C64::new(mag, 0.0));
            p.line_segment([tf.origin, at], Stroke::new(1.0, pal.accent));
            p.circle_filled(at, 3.5, pal.accent);
            let label = format!(
                "|Γ| = {}\nSWR = {}",
                fmt::reading(mag, 3),
                fmt::sig(swr(mag), 3)
            );
            text_bg(
                p,
                at + vec2(8.0, -8.0),
                Align2::LEFT_BOTTOM,
                &label,
                12.0,
                pal.ink,
                pal.label_bg(),
            );
        }
        Drag::Travel { from, d, .. } => {
            dashed_arc(
                p,
                tf,
                &Arc::swr_circle(from.norm()),
                Stroke::new(1.0, pal.weak),
                5.0,
                4.0,
            );
            paint_travel(p, tf, st, pal, from, d, pal.accent);
            p.circle_filled(tf.to_screen(rotate(from, d)), 4.5, pal.accent);
        }
        Drag::Ruler { a, b } => paint_ruler(p, tf, st, pal, a, b),
        _ => {}
    }
}

fn paint_tooltip(p: &Painter, tf: &Transform, st: &SmithState, pal: &Palette, pos: Pos2, g: C64) {
    let z = gamma_to_z(g);
    let mut text = format!(
        "z = {}\nΓ = {}\nSWR = {}",
        fmt::complex(z, 3),
        fmt::gamma(g, 3),
        fmt::sig(swr(g.norm()), 3)
    );
    if st.opts.y_grid {
        text.push_str(&format!("\ny = {}", fmt::complex(gamma_to_y(g), 3)));
    }
    let galley = p.layout_no_wrap(text, FontId::monospace(11.5), pal.ink);
    let size = galley.size() + vec2(12.0, 8.0);
    let mut min = pos + vec2(16.0, 14.0);
    if min.x + size.x > tf.rect.right() {
        min.x = pos.x - 16.0 - size.x;
    }
    if min.y + size.y > tf.rect.bottom() {
        min.y = pos.y - 14.0 - size.y;
    }
    let r = Rect::from_min_size(min, size);
    p.rect_filled(r, 4.0, pal.bg.gamma_multiply(0.94));
    p.rect_stroke(
        r,
        4.0,
        Stroke::new(1.0, pal.weak.gamma_multiply(0.6)),
        egui::StrokeKind::Inside,
    );
    p.galley(min + vec2(6.0, 4.0), galley, pal.ink);
}

// ───────────────────────────────────────────────────────────── primitives

/// Screen polyline of an arc's visible part.
fn arc_points(tf: &Transform, arc: &Arc) -> Vec<Pos2> {
    let r_px = arc.radius * tf.scale as f64;
    if !r_px.is_finite() || arc.sweep == 0.0 {
        return Vec::new();
    }
    let clip = tf.rect.expand(8.0);
    // coarse pass: which part is on screen
    const K: usize = 96;
    let seg = arc.sweep.abs() / K as f64;
    let sagitta = (r_px * (1.0 - (seg / 2.0).cos())) as f32 + 2.0;
    let (mut lo, mut hi) = (K, 0usize);
    let mut prev = tf.to_screen(arc.at(0.0));
    for i in 1..=K {
        let q = tf.to_screen(arc.at(i as f64 / K as f64));
        if Rect::from_two_pos(prev, q).expand(sagitta).intersects(clip) {
            lo = lo.min(i - 1);
            hi = hi.max(i);
        }
        prev = q;
    }
    if lo >= hi {
        return Vec::new();
    }
    let (t0, t1) = (lo as f64 / K as f64, hi as f64 / K as f64);
    // fine pass: chord error below 0.2 px
    let step = if r_px > 0.4 {
        2.0 * (0.4 / r_px).sqrt()
    } else {
        1.0
    };
    let n = ((arc.sweep.abs() * (t1 - t0) / step).ceil() as usize).clamp(2, 6000);
    (0..=n)
        .map(|i| tf.to_screen(arc.at(t0 + (t1 - t0) * i as f64 / n as f64)))
        .collect()
}

fn stroke_arc(p: &Painter, tf: &Transform, arc: &Arc, stroke: Stroke) {
    let pts = arc_points(tf, arc);
    if pts.len() >= 2 {
        p.line(pts, stroke);
    }
}

fn dashed_arc(p: &Painter, tf: &Transform, arc: &Arc, stroke: Stroke, dash: f32, gap: f32) {
    let pts = arc_points(tf, arc);
    if pts.len() >= 2 {
        p.extend(dashes(&pts, stroke, dash, gap));
    }
}

/// Dashes on a segment, near the view.
fn dashed_segment(
    p: &Painter,
    tf: &Transform,
    ends: [Pos2; 2],
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    let [a, b] = ends;
    let len = a.distance(b);
    let Some((t0, t1)) = clip_segment(a, b, tf.rect.expand(8.0)) else {
        return;
    };
    // whole periods skipped, dashes stay put
    let period = dash + gap;
    let from = (t0 * len / period).floor() * period / len;
    let cut = [a + (b - a) * from, a + (b - a) * t1];
    p.extend(Shape::dashed_line(&cut, stroke, dash, gap));
}

/// Part of a segment inside `r`, 0..1.
fn clip_segment(a: Pos2, b: Pos2, r: Rect) -> Option<(f32, f32)> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, d, lo, hi) in [
        (a.x, d.x, r.left(), r.right()),
        (a.y, d.y, r.top(), r.bottom()),
    ] {
        if d.abs() < 1e-6 {
            if p < lo || p > hi {
                return None;
            }
            continue;
        }
        let (u, w) = ((lo - p) / d, (hi - p) / d);
        t0 = t0.max(u.min(w));
        t1 = t1.min(u.max(w));
    }
    (t0 < t1).then_some((t0, t1))
}

/// Filled triangle at `tip`, away from `tail`.
fn arrow_head(p: &Painter, tail: Pos2, tip: Pos2, color: Color32) {
    let d = tip - tail;
    if d.length() < 1e-3 {
        return;
    }
    let d = d.normalized();
    let n = vec2(-d.y, d.x);
    let back = tip - d * 11.0;
    p.add(Shape::convex_polygon(
        vec![tip, back + n * 5.0, back - n * 5.0],
        color,
        Stroke::NONE,
    ));
}

/// Text on a soft background plate.
fn text_bg(
    p: &Painter,
    pos: Pos2,
    anchor: Align2,
    text: &str,
    size: f32,
    color: Color32,
    bg: Color32,
) -> Rect {
    let galley = p.layout_no_wrap(text.to_owned(), FontId::proportional(size), color);
    let r = anchor.anchor_size(pos, galley.size());
    p.rect_filled(r.expand2(vec2(3.0, 1.0)), 3.0, bg);
    p.galley(r.min, galley, color);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frame at a zoom: least ms, shapes.
    fn frame_ms(zoom: f32) -> (f64, usize) {
        let ctx = egui::Context::default();
        let mut st = SmithState::default();
        st.add_marker(C64::new(0.4, 0.2), "test");
        st.view.zoom = zoom;
        // look at the rim
        st.view.center = C64::from_polar(if zoom > 1.0 { 1.0 } else { 0.0 }, 0.7);
        let (mut least, mut shapes) = (f64::INFINITY, 0);
        for _ in 0..30 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 800.0))),
                ..Default::default()
            };
            let t = std::time::Instant::now();
            let out = ctx.run_ui(input, |ui| {
                show(ui, &mut st);
            });
            least = least.min(t.elapsed().as_secs_f64() * 1e3);
            shapes = out.shapes.len();
            out.drop_without_applying_deltas();
        }
        (least, shapes)
    }

    #[test]
    fn zooming_in_does_not_grow_the_frame() {
        let whole = frame_ms(1.0).1;
        for zoom in [30.0, 400.0] {
            let shapes = frame_ms(zoom).1;
            assert!(shapes < 2 * whole, "zoom {zoom}: {shapes} against {whole}");
        }
    }

    #[test]
    fn view_angles_and_clipping() {
        let r = Rect::from_min_size(Pos2::new(100.0, -50.0), vec2(100.0, 100.0));
        let (lo, hi) = seen_angles(Pos2::ZERO, r).unwrap();
        assert!((hi - 0.5f64.atan()).abs() < 1e-6 && (lo + 0.5f64.atan()).abs() < 1e-6);
        assert!(seen_angles(Pos2::new(150.0, 0.0), r).is_none());
        // straddles the ±π cut
        let left = Rect::from_min_size(Pos2::new(-200.0, -50.0), vec2(100.0, 100.0));
        let (lo, hi) = seen_angles(Pos2::ZERO, left).unwrap();
        assert!(hi - lo < 1.0 && lo < hi);
        let far = Pos2::new(400.0, 0.0);
        assert_eq!(clip_segment(Pos2::ZERO, far, r), Some((0.25, 0.5)));
        assert_eq!(clip_segment(Pos2::ZERO, Pos2::new(0.0, 90.0), r), None);
    }

    #[test]
    #[ignore = "timing report, run by hand"]
    fn zoomed_frame_times() {
        for zoom in [1.0, 10.0, 100.0, 400.0] {
            let (ms, shapes) = frame_ms(zoom);
            println!("zoom {zoom:>4}: {ms:.2} ms, {shapes} shapes");
        }
    }
}
