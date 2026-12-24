//! Painter-based polar plot.
//!
//! Angle around, radius from 0 to 1.

use egui::{pos2, vec2, Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke, Ui};
use std::f64::consts::TAU;

use crate::theme::Palette;

/// Where angle zero sits on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zero {
    /// Zero at the top, clockwise.
    Top,
    /// Zero on the right, counter-clockwise.
    Right,
}

/// Data-to-screen mapping plus a painter.
pub struct Polar {
    painter: Painter,
    pub center: Pos2,
    /// Screen radius of the rim.
    pub radius: f32,
    pub pal: Palette,
    zero: Zero,
}

impl Polar {
    /// Largest circle inside `rect`.
    pub fn new(ui: &Ui, rect: Rect, zero: Zero) -> Self {
        Self {
            painter: ui.painter().clone(),
            center: rect.center(),
            radius: (0.5 * rect.width().min(rect.height())).max(1.0),
            pal: Palette::of(ui),
            zero,
        }
    }

    /// Screen direction of a data angle.
    pub fn dir(&self, angle: f64) -> egui::Vec2 {
        let (s, c) = (angle.sin() as f32, angle.cos() as f32);
        match self.zero {
            Zero::Top => vec2(s, -c),
            Zero::Right => vec2(c, -s),
        }
    }

    /// Screen point at `angle`, radius `r`.
    pub fn pos(&self, angle: f64, r: f64) -> Pos2 {
        self.center + self.dir(angle) * (self.radius * r as f32)
    }

    /// Data angle under a screen point.
    pub fn angle_at(&self, p: Pos2) -> f64 {
        let d = p - self.center;
        let a = match self.zero {
            Zero::Top => (d.x as f64).atan2(-d.y as f64),
            Zero::Right => (-d.y as f64).atan2(d.x as f64),
        };
        a.rem_euclid(TAU)
    }

    pub fn painter(&self) -> &Painter {
        &self.painter
    }

    /// Filled disc behind everything.
    pub fn background(&self, color: Color32) {
        self.painter.circle_filled(self.center, self.radius, color);
    }

    /// Circles at the given radii.
    pub fn rings(&self, radii: &[f64]) {
        for r in radii {
            self.painter.circle_stroke(
                self.center,
                self.radius * *r as f32,
                Stroke::new(1.0, self.pal.grid),
            );
        }
    }

    /// Radial grid lines every `step_deg`.
    pub fn spokes(&self, step_deg: f64) {
        let n = (360.0 / step_deg).round().max(1.0) as usize;
        for k in 0..n {
            let a = (k as f64 * step_deg).to_radians();
            self.painter.line_segment(
                [self.center, self.pos(a, 1.0)],
                Stroke::new(1.0, self.pal.grid),
            );
        }
    }

    /// The rim circle.
    pub fn border(&self) {
        self.painter
            .circle_stroke(self.center, self.radius, Stroke::new(1.0, self.pal.frame));
    }

    /// Labels outside the rim every `step_deg`.
    pub fn rim_labels(&self, step_deg: f64, text: impl Fn(f64) -> String) {
        let n = (360.0 / step_deg).round().max(1.0) as usize;
        let font = FontId::proportional(11.0);
        for k in 0..n {
            let deg = k as f64 * step_deg;
            let d = self.dir(deg.to_radians());
            // anchor on the side facing in
            let h = if d.x > 0.3 {
                egui::Align::Min
            } else if d.x < -0.3 {
                egui::Align::Max
            } else {
                egui::Align::Center
            };
            let v = if d.y > 0.3 {
                egui::Align::Min
            } else if d.y < -0.3 {
                egui::Align::Max
            } else {
                egui::Align::Center
            };
            self.painter.text(
                self.center + d * (self.radius + 5.0),
                Align2([h, v]),
                text(deg),
                font.clone(),
                self.pal.weak,
            );
        }
    }

    /// Ring values along one screen direction.
    pub fn ring_labels(&self, screen_deg: f32, items: &[(f64, String)]) {
        let a = screen_deg.to_radians();
        let d = vec2(a.cos(), -a.sin());
        for (r, text) in items {
            let at = self.center + d * (self.radius * *r as f32);
            self.boxed_text(at, Align2::CENTER_CENTER, text, self.pal.weak, 10.5);
        }
    }

    fn path(&self, pts: impl IntoIterator<Item = (f64, f64)>) -> Vec<Pos2> {
        pts.into_iter()
            .filter(|(a, r)| a.is_finite() && r.is_finite())
            .map(|(a, r)| self.pos(a, r))
            .collect()
    }

    /// Closed curve through `(angle, r)` points.
    pub fn curve(&self, pts: impl IntoIterator<Item = (f64, f64)>, stroke: Stroke) {
        let mut path = self.path(pts);
        path.dedup_by(|a, b| a.distance_sq(*b) < 1e-4);
        let n = path.len();
        if n < 3 {
            return;
        }
        // cusps would grow miter spikes
        let mut run = vec![path[0]];
        for i in 1..=n {
            let p = path[i % n];
            run.push(p);
            let (a, b) = (p - path[i - 1], path[(i + 1) % n] - p);
            if a.dot(b) < 0.0 {
                self.painter
                    .line(std::mem::replace(&mut run, vec![p]), stroke);
            }
        }
        if run.len() >= 2 {
            self.painter.line(run, stroke);
        }
    }

    /// Area between the centre and a curve.
    pub fn fill(&self, pts: impl IntoIterator<Item = (f64, f64)>, color: Color32) {
        let path = self.path(pts);
        if path.len() < 3 {
            return;
        }
        let mut mesh = Mesh::default();
        mesh.reserve_vertices(path.len() + 1);
        mesh.reserve_triangles(path.len());
        mesh.colored_vertex(self.center, color);
        for p in &path {
            mesh.colored_vertex(*p, color);
        }
        let n = path.len() as u32;
        for i in 0..n {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
        }
        self.painter.add(Shape::mesh(mesh));
    }

    /// Radial segment from `r0` to `r1`.
    pub fn ray(&self, angle: f64, r0: f64, r1: f64, stroke: Stroke) {
        self.painter
            .line_segment([self.pos(angle, r0), self.pos(angle, r1)], stroke);
    }

    pub fn ray_dashed(&self, angle: f64, r0: f64, r1: f64, stroke: Stroke) {
        let path = [self.pos(angle, r0), self.pos(angle, r1)];
        self.painter
            .extend(Shape::dashed_line(&path, stroke, 5.0, 4.0));
    }

    /// Arc at radius `r`, `a0` to `a1`.
    pub fn arc(&self, a0: f64, a1: f64, r: f64, stroke: Stroke) {
        let n = (((a1 - a0).abs().to_degrees() / 2.0).ceil() as usize).clamp(2, 180);
        let path: Vec<Pos2> = (0..=n)
            .map(|k| self.pos(a0 + (a1 - a0) * k as f64 / n as f64, r))
            .collect();
        self.painter.line(path, stroke);
    }

    pub fn dot(&self, angle: f64, r: f64, radius: f32, color: Color32) {
        let p = self.pos(angle, r);
        // surface ring keeps overlaps readable
        self.painter.circle_filled(p, radius + 1.5, self.pal.bg);
        self.painter.circle_filled(p, radius, color);
    }

    /// Text on a background patch.
    pub fn boxed_text(&self, at: Pos2, anchor: Align2, text: &str, color: Color32, size: f32) {
        let galley =
            self.painter
                .layout_no_wrap(text.to_owned(), FontId::proportional(size), color);
        let rect = anchor.anchor_size(at, galley.size());
        self.painter.rect_filled(
            rect.expand2(vec2(3.0, 1.0)),
            2.0,
            Palette::fade(self.pal.bg, 0.85),
        );
        self.painter.galley(rect.min, galley, color);
    }
}

/// Square, centred, as large as fits.
pub fn square_in(rect: Rect) -> Rect {
    let side = rect.width().min(rect.height());
    Rect::from_center_size(rect.center(), vec2(side, side))
}

/// Corner of `rect`, inset for text.
pub fn corner(rect: Rect, anchor: Align2) -> Pos2 {
    let r = rect.shrink2(vec2(6.0, 4.0));
    pos2(
        match anchor.x() {
            egui::Align::Min => r.left(),
            egui::Align::Center => r.center().x,
            egui::Align::Max => r.right(),
        },
        match anchor.y() {
            egui::Align::Min => r.top(),
            egui::Align::Center => r.center().y,
            egui::Align::Max => r.bottom(),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squares() {
        let r = Rect::from_min_size(pos2(10.0, 20.0), vec2(300.0, 200.0));
        let s = square_in(r);
        assert_eq!(s.size(), vec2(200.0, 200.0));
        assert_eq!(s.center(), r.center());
        assert_eq!(corner(r, Align2::LEFT_TOP), pos2(16.0, 24.0));
        assert_eq!(corner(r, Align2::RIGHT_BOTTOM), pos2(304.0, 216.0));
    }
}
