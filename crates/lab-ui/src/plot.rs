//! Small painter-based 2-D plot.
//!
//! Immediate mode: build one per frame,
//! call the drawing methods in paint order.

use egui::{
    pos2, vec2, Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui,
};

use std::cell::RefCell;

use crate::render::plate;
use crate::theme::Palette;

/// Room for tick labels around a frame.
pub const MARGIN_LEFT: f32 = 54.0;
pub const MARGIN_RIGHT: f32 = 14.0;
pub const MARGIN_TOP: f32 = 8.0;
pub const MARGIN_BOTTOM: f32 = 36.0;

/// One legend row.
#[derive(Clone, Copy, Debug)]
pub struct Legend<'a> {
    pub label: &'a str,
    pub color: Color32,
    pub dashed: bool,
}

impl<'a> Legend<'a> {
    pub fn solid(label: &'a str, color: Color32) -> Self {
        Self {
            label,
            color,
            dashed: false,
        }
    }

    pub fn dashed(label: &'a str, color: Color32) -> Self {
        Self {
            label,
            color,
            dashed: true,
        }
    }
}

/// Data-to-screen mapping plus a painter.
pub struct Plot {
    painter: Painter,
    clip: Painter,
    /// Data area in screen points.
    pub frame: Rect,
    pub x: (f64, f64),
    pub y: (f64, f64),
    pub pal: Palette,
    /// Heading, painted with the border.
    heading: RefCell<Option<String>>,
}

impl Plot {
    /// Data area inside `outer`, default margins.
    pub fn inner(outer: Rect) -> Rect {
        Rect::from_min_max(
            pos2(outer.left() + MARGIN_LEFT, outer.top() + MARGIN_TOP),
            pos2(outer.right() - MARGIN_RIGHT, outer.bottom() - MARGIN_BOTTOM),
        )
    }

    pub fn new(ui: &Ui, frame: Rect, x: (f64, f64), y: (f64, f64)) -> Self {
        let painter = ui.painter().clone();
        let clip = painter.with_clip_rect(frame.intersect(painter.clip_rect()));
        Self {
            painter,
            clip,
            frame,
            x,
            y,
            pal: Palette::of(ui),
            heading: RefCell::new(None),
        }
    }

    pub fn x_px(&self, x: f64) -> f32 {
        let u = (x - self.x.0) / (self.x.1 - self.x.0);
        self.frame.left() + self.frame.width() * u as f32
    }

    pub fn y_px(&self, y: f64) -> f32 {
        let u = (y - self.y.0) / (self.y.1 - self.y.0);
        self.frame.bottom() - self.frame.height() * u as f32
    }

    pub fn pos(&self, x: f64, y: f64) -> Pos2 {
        pos2(self.x_px(x), self.y_px(y))
    }

    /// Data x under a screen x.
    pub fn x_at(&self, px: f32) -> f64 {
        let u = ((px - self.frame.left()) / self.frame.width()) as f64;
        self.x.0 + u * (self.x.1 - self.x.0)
    }

    /// Data y under a screen y.
    pub fn y_at(&self, py: f32) -> f64 {
        let u = ((self.frame.bottom() - py) / self.frame.height()) as f64;
        self.y.0 + u * (self.y.1 - self.y.0)
    }

    /// Painter clipped to the data area.
    pub fn clipped(&self) -> &Painter {
        &self.clip
    }

    /// Painter that may draw outside it.
    pub fn painter(&self) -> &Painter {
        &self.painter
    }

    pub fn background(&self) {
        plate(&self.painter, self.frame, 2.0, &self.pal);
    }

    /// Frame outline; also the deferred heading.
    pub fn border(&self) {
        if let Some(text) = self.heading.borrow_mut().take() {
            self.title(&text);
        }
        self.painter.rect_stroke(
            self.frame,
            2.0,
            Stroke::new(1.0, self.pal.frame),
            StrokeKind::Inside,
        );
    }

    /// Vertical grid lines and tick labels.
    pub fn x_axis(&self, label: &str, fmt: impl Fn(f64, f64) -> String) {
        let n = (self.frame.width() / 95.0).clamp(2.0, 12.0);
        let (ticks, step) = nice_ticks(self.x.0, self.x.1, n as f64);
        let font = FontId::proportional(11.0);
        for t in ticks {
            let px = self.x_px(t);
            self.clip
                .vline(px, self.frame.y_range(), Stroke::new(1.0, self.pal.grid));
            self.painter.text(
                pos2(px, self.frame.bottom() + 4.0),
                Align2::CENTER_TOP,
                fmt(t, step),
                font.clone(),
                self.pal.weak,
            );
        }
        if !label.is_empty() {
            self.painter.text(
                pos2(self.frame.center().x, self.frame.bottom() + 19.0),
                Align2::CENTER_TOP,
                label,
                FontId::proportional(12.0),
                self.pal.ink,
            );
        }
    }

    /// Horizontal grid lines and tick labels.
    ///
    /// `label` appears when `border` is called.
    pub fn y_axis(&self, label: &str) {
        let n = (self.frame.height() / 34.0).clamp(2.0, 10.0);
        let (ticks, step) = nice_ticks(self.y.0, self.y.1, n as f64);
        let font = FontId::proportional(11.0);
        for t in ticks {
            let py = self.y_px(t);
            self.clip
                .hline(self.frame.x_range(), py, Stroke::new(1.0, self.pal.grid));
            self.painter.text(
                pos2(self.frame.left() - 5.0, py),
                Align2::RIGHT_CENTER,
                tick_label(t, step),
                font.clone(),
                self.pal.weak,
            );
        }
        if !label.is_empty() {
            // drawn later, above the curves
            *self.heading.borrow_mut() = Some(label.to_owned());
        }
    }

    /// Horizontal grid lines, no labels.
    pub fn y_grid(&self) {
        let n = (self.frame.height() / 34.0).clamp(2.0, 10.0);
        for t in nice_ticks(self.y.0, self.y.1, n as f64).0 {
            self.clip.hline(
                self.frame.x_range(),
                self.y_px(t),
                Stroke::new(1.0, self.pal.grid),
            );
        }
    }

    /// Small heading inside the top-left corner.
    pub fn title(&self, text: &str) {
        self.boxed_text(
            self.frame.left_top() + vec2(6.0, 4.0),
            Align2::LEFT_TOP,
            text,
            self.pal.ink,
        );
    }

    /// The y = 0 line, slightly stronger.
    pub fn zero_line(&self) {
        if self.y.0.min(self.y.1) < 0.0 && self.y.0.max(self.y.1) > 0.0 {
            self.hline(0.0, Stroke::new(1.0, self.pal.frame));
        }
    }

    fn points(&self, pts: impl IntoIterator<Item = (f64, f64)>) -> Vec<Vec<Pos2>> {
        // split at non-finite samples
        let mut runs: Vec<Vec<Pos2>> = vec![Vec::new()];
        for (x, y) in pts {
            if x.is_finite() && y.is_finite() {
                let run = runs.last_mut().unwrap();
                let p = self.pos(x, y);
                // flat stretches need only their ends
                match run[..] {
                    [.., a, b] if a.y == p.y && b.y == p.y => *run.last_mut().unwrap() = p,
                    _ => run.push(p),
                }
            } else if !runs.last().unwrap().is_empty() {
                runs.push(Vec::new());
            }
        }
        runs.retain(|r| r.len() >= 2);
        runs
    }

    pub fn line(&self, pts: impl IntoIterator<Item = (f64, f64)>, stroke: Stroke) {
        for run in self.points(pts) {
            self.clip.line(run, stroke);
        }
    }

    pub fn dashed(&self, pts: impl IntoIterator<Item = (f64, f64)>, stroke: Stroke) {
        for run in self.points(pts) {
            self.clip.extend(dashes(&run, stroke, 6.0, 4.0));
        }
    }

    /// Fill between two curves on shared x.
    pub fn fill_between(&self, xs: &[f64], lo: &[f64], hi: &[f64], color: Color32) {
        let n = xs.len().min(lo.len()).min(hi.len());
        if n < 2 {
            return;
        }
        let mut mesh = Mesh::default();
        mesh.reserve_vertices(2 * n);
        mesh.reserve_triangles(2 * (n - 1));
        for i in 0..n {
            mesh.colored_vertex(self.pos(xs[i], lo[i]), color);
            mesh.colored_vertex(self.pos(xs[i], hi[i]), color);
        }
        for i in 0..(n - 1) as u32 {
            let a = 2 * i;
            mesh.add_triangle(a, a + 1, a + 2);
            mesh.add_triangle(a + 1, a + 3, a + 2);
        }
        self.clip.add(Shape::mesh(mesh));
    }

    /// Tint the strip between two x values.
    pub fn shade(&self, x0: f64, x1: f64, color: Color32) {
        let r = Rect::from_x_y_ranges(self.x_px(x0)..=self.x_px(x1), self.frame.y_range());
        self.clip.rect_filled(r, 0.0, color);
    }

    pub fn vline(&self, x: f64, stroke: Stroke) {
        self.clip.vline(self.x_px(x), self.frame.y_range(), stroke);
    }

    pub fn vline_dashed(&self, x: f64, stroke: Stroke) {
        let px = self.x_px(x);
        let path = [pos2(px, self.frame.top()), pos2(px, self.frame.bottom())];
        self.clip
            .extend(Shape::dashed_line(&path, stroke, 5.0, 4.0));
    }

    pub fn hline(&self, y: f64, stroke: Stroke) {
        self.clip.hline(self.frame.x_range(), self.y_px(y), stroke);
    }

    pub fn hline_dashed(&self, y: f64, stroke: Stroke) {
        let py = self.y_px(y);
        let path = [pos2(self.frame.left(), py), pos2(self.frame.right(), py)];
        self.clip
            .extend(Shape::dashed_line(&path, stroke, 5.0, 4.0));
    }

    pub fn dot(&self, x: f64, y: f64, radius: f32, color: Color32) {
        let p = self.pos(x, y);
        // surface ring keeps overlaps readable
        self.clip.circle_filled(p, radius + 1.5, self.pal.bg);
        self.clip.circle_filled(p, radius, color);
    }

    /// Text at a data position, clipped.
    pub fn text(&self, x: f64, y: f64, anchor: Align2, text: &str, color: Color32) {
        self.clip.text(
            self.pos(x, y),
            anchor,
            text,
            FontId::proportional(11.5),
            color,
        );
    }

    /// Text on a background patch.
    pub fn boxed_text(&self, at: Pos2, anchor: Align2, text: &str, color: Color32) -> Rect {
        let galley =
            self.painter
                .layout_no_wrap(text.to_owned(), FontId::proportional(11.5), color);
        let mut rect = anchor.anchor_size(at, galley.size());
        // keep inside the data area
        let dx = (self.frame.left() + 2.0 - rect.left()).max(0.0)
            - (rect.right() - self.frame.right() + 2.0).max(0.0);
        let dy = (self.frame.top() + 2.0 - rect.top()).max(0.0)
            - (rect.bottom() - self.frame.bottom() + 2.0).max(0.0);
        rect = rect.translate(vec2(dx, dy));
        self.clip.rect_filled(
            rect.expand2(vec2(3.0, 1.0)),
            2.0,
            Palette::fade(self.pal.bg, 0.85),
        );
        self.clip.galley(rect.min, galley, color);
        rect
    }

    /// Legend box in the top-right corner.
    pub fn legend(&self, items: &[Legend<'_>]) {
        self.legend_in(items, false);
    }

    /// Legend box in the bottom-right corner.
    pub fn legend_bottom(&self, items: &[Legend<'_>]) {
        self.legend_in(items, true);
    }

    /// Legend as one row above the frame.
    ///
    /// Needs about 18 points there.
    pub fn legend_above(&self, items: &[Legend<'_>]) {
        let font = FontId::proportional(11.5);
        let swatch = 18.0;
        let y = self.frame.top() - 9.0;
        let mut x = self.frame.right();
        for it in items.iter().rev() {
            let g = self
                .painter
                .layout_no_wrap(it.label.to_owned(), font.clone(), self.pal.ink);
            x -= g.size().x;
            self.painter
                .galley(pos2(x, y - g.size().y / 2.0), g, self.pal.ink);
            x -= 5.0;
            let (a, b) = (pos2(x - swatch, y), pos2(x, y));
            let stroke = Stroke::new(2.0, it.color);
            if it.dashed {
                self.painter
                    .extend(Shape::dashed_line(&[a, b], stroke, 5.0, 3.0));
            } else {
                self.painter.line_segment([a, b], stroke);
            }
            x -= swatch + 14.0;
        }
    }

    fn legend_in(&self, items: &[Legend<'_>], bottom: bool) {
        if items.is_empty() {
            return;
        }
        let font = FontId::proportional(11.5);
        let galleys: Vec<_> = items
            .iter()
            .map(|it| {
                self.painter
                    .layout_no_wrap(it.label.to_owned(), font.clone(), self.pal.ink)
            })
            .collect();
        let row = 15.0;
        let swatch = 20.0;
        let w = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max) + swatch + 16.0;
        let h = row * items.len() as f32 + 6.0;
        let y = if bottom {
            self.frame.bottom() - h - 6.0
        } else {
            self.frame.top() + 6.0
        };
        let rect = Rect::from_min_size(pos2(self.frame.right() - w - 6.0, y), vec2(w, h));
        self.clip
            .rect_filled(rect, 3.0, Palette::fade(self.pal.bg, 0.88));
        self.clip.rect_stroke(
            rect,
            3.0,
            Stroke::new(1.0, self.pal.grid),
            StrokeKind::Inside,
        );
        for (i, (it, g)) in items.iter().zip(galleys).enumerate() {
            let y = rect.top() + 3.0 + row * (i as f32 + 0.5);
            let a = pos2(rect.left() + 6.0, y);
            let b = pos2(rect.left() + 6.0 + swatch, y);
            let stroke = Stroke::new(2.0, it.color);
            if it.dashed {
                self.clip
                    .extend(Shape::dashed_line(&[a, b], stroke, 5.0, 3.0));
            } else {
                self.clip.line_segment([a, b], stroke);
            }
            self.clip
                .galley(pos2(b.x + 5.0, y - g.size().y / 2.0), g, self.pal.ink);
        }
    }
}

/// Dashed polyline, one shape per dash.
///
/// `Shape::dashed_line` makes one per sample.
pub fn dashes(path: &[Pos2], stroke: Stroke, dash: f32, gap: f32) -> Vec<Shape> {
    let mut out = Vec::new();
    let mut run: Vec<Pos2> = Vec::new();
    // left until the next switch
    let (mut on, mut left) = (true, dash);
    for w in path.windows(2) {
        let (a, d) = (w[0], w[1] - w[0]);
        let len = d.length();
        let mut at = 0.0;
        if on && run.is_empty() {
            run.push(a);
        }
        while len - at > left {
            at += left;
            let q = a + d * (at / len);
            if on {
                run.push(q);
                out.push(Shape::line(std::mem::take(&mut run), stroke));
            } else {
                run.push(q);
            }
            on = !on;
            left = if on { dash } else { gap };
        }
        left -= len - at;
        if on {
            run.push(w[1]);
        }
    }
    if run.len() > 1 {
        out.push(Shape::line(run, stroke));
    }
    out
}

/// Line with a small fixed-size head.
pub fn arrow(p: &Painter, from: Pos2, to: Pos2, stroke: Stroke) {
    let d = to - from;
    let len = d.length();
    if len < 1.0 {
        return;
    }
    let u = d / len;
    let n = vec2(-u.y, u.x);
    let head = (len * 0.5).min(8.0);
    let base = to - u * head;
    p.line_segment([from, base], stroke);
    p.add(Shape::convex_polygon(
        vec![to, base + n * head * 0.42, base - n * head * 0.42],
        stroke.color,
        Stroke::NONE,
    ));
}

/// Round tick positions and their step.
pub fn nice_ticks(lo: f64, hi: f64, target: f64) -> (Vec<f64>, f64) {
    // reversed axes are fine
    let (lo, hi) = (lo.min(hi), lo.max(hi));
    let span = hi - lo;
    if !(span.is_finite() && span > 0.0) {
        return (Vec::new(), 1.0);
    }
    let raw = span / target.max(1.0);
    let mag = 10f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let step = mag
        * if norm < 1.5 {
            1.0
        } else if norm < 3.5 {
            2.0
        } else if norm < 7.5 {
            5.0
        } else {
            10.0
        };
    let first = (lo / step - 1e-9).ceil() as i64;
    let last = (hi / step + 1e-9).floor() as i64;
    let ticks = (first..=last).map(|k| k as f64 * step).collect();
    (ticks, step)
}

/// Tick text with decimals matching the step.
pub fn tick_label(v: f64, step: f64) -> String {
    let decimals = (-step.log10().floor()).clamp(0.0, 9.0) as usize;
    // one more digit for 2.5-like steps
    let s = format!("{v:.decimals$}");
    if s.trim_start_matches('-')
        .chars()
        .all(|c| c == '0' || c == '.')
    {
        return "0".into();
    }
    s.replace('-', "−")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_round() {
        let (t, step) = nice_ticks(0.0, 1.0, 5.0);
        assert_eq!(step, 0.2);
        assert_eq!(t.len(), 6);
        let (t, step) = nice_ticks(-2.2, 2.2, 4.0);
        assert_eq!(step, 1.0);
        assert_eq!(t, vec![-2.0, -1.0, 0.0, 1.0, 2.0]);
    }

    #[test]
    fn dashes_join_samples_and_keep_their_length() {
        let total = |shapes: &[Shape]| -> (usize, f32) {
            let mut sum = 0.0;
            for s in shapes {
                let Shape::Path(p) = s else { panic!("{s:?}") };
                sum += p
                    .points
                    .windows(2)
                    .map(|w| w[0].distance(w[1]))
                    .sum::<f32>();
            }
            (shapes.len(), sum)
        };
        let fine: Vec<Pos2> = (0..=1000).map(|k| pos2(k as f32 * 0.1, 0.0)).collect();
        let stroke = Stroke::new(1.0, Color32::WHITE);
        let coarse = [fine[0], *fine.last().unwrap()];
        for path in [&fine[..], &coarse[..]] {
            let (n, len) = total(&dashes(path, stroke, 6.0, 4.0));
            assert_eq!(n, 10);
            assert!((len - 60.0).abs() < 0.2, "{len}");
        }
        assert!(dashes(&[], stroke, 6.0, 4.0).is_empty());
        let dot = [pos2(1.0, 1.0); 3];
        assert!(dashes(&dot, stroke, 6.0, 4.0).len() <= 1);
    }

    #[test]
    fn labels() {
        assert_eq!(tick_label(0.25, 0.05), "0.25");
        assert_eq!(tick_label(-1.0, 0.5), "−1.0");
        assert_eq!(tick_label(-0.0, 0.5), "0");
        assert_eq!(tick_label(200.0, 100.0), "200");
    }
}
