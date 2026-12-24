//! Orbit camera with perspective or orthographic projection.

use egui::{pos2, vec2, PointerButton, Pos2, Rect, Response, Ui};

use super::{v3, V3};

/// How view space becomes the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Projection {
    Perspective,
    Orthographic,
}

/// Named viewing directions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraPreset {
    /// Looking along +y; x right, z up.
    Front,
    /// Looking down −z; x right, y up.
    Top,
    /// Looking along −x; y right, z up.
    Side,
    /// From +x, −y and above.
    Iso,
}

impl CameraPreset {
    pub const ALL: [CameraPreset; 4] = [Self::Front, Self::Top, Self::Side, Self::Iso];

    pub fn name(self) -> &'static str {
        match self {
            Self::Front => "Front",
            Self::Top => "Top",
            Self::Side => "Side",
            Self::Iso => "Iso",
        }
    }

    /// Parse a `--view` name.
    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|p| p.name().eq_ignore_ascii_case(s))
    }

    /// Yaw and pitch, radians.
    pub fn angles(self) -> (f32, f32) {
        use std::f32::consts::FRAC_PI_2;
        match self {
            Self::Front => (-FRAC_PI_2, 0.0),
            Self::Top => (-FRAC_PI_2, Camera::PITCH_MAX),
            Self::Side => (0.0, 0.0),
            Self::Iso => (-0.62, 0.48),
        }
    }
}

/// Orbits `target`; yaw about z, pitch above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub target: V3,
    /// Eye azimuth from +x, radians.
    pub yaw: f32,
    /// Eye elevation, radians, clamped.
    pub pitch: f32,
    /// Eye to target, world units.
    pub distance: f32,
    /// Vertical field of view, radians.
    pub fov_y: f32,
    pub projection: Projection,
    pub min_distance: f32,
    pub max_distance: f32,
    /// Restored by double-click.
    home: (V3, f32, f32, f32),
    viewport: Rect,
}

/// Camera reduced to numbers.
///
/// Take one per frame for many points.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    pub eye: V3,
    pub right: V3,
    pub up: V3,
    pub forward: V3,
    pub centre: Pos2,
    /// Pixels per unit at depth 1.
    focal: f32,
    /// Fixed scale; orthographic only.
    pub flat: Option<f32>,
    /// Closest depth; −∞ if orthographic.
    pub near: f32,
}

impl Lens {
    /// World to view: right, up, depth.
    #[inline]
    pub fn view(&self, p: V3) -> V3 {
        let d = p - self.eye;
        v3(d.dot(self.right), d.dot(self.up), d.dot(self.forward))
    }

    /// Pixels per world unit at depth.
    #[inline]
    pub fn scale(&self, z: f32) -> f32 {
        match self.flat {
            Some(s) => s,
            None => self.focal / z.max(1e-6),
        }
    }

    /// View space to screen.
    #[inline]
    pub fn screen(&self, v: V3) -> Pos2 {
        let s = self.scale(v.z);
        pos2(self.centre.x + v.x * s, self.centre.y - v.y * s)
    }

    /// Vector from a point toward the eye.
    #[inline]
    pub fn to_eye(&self, p: V3) -> V3 {
        if self.flat.is_some() {
            -self.forward
        } else {
            self.eye - p
        }
    }
}

impl Camera {
    /// Just short of straight down.
    pub const PITCH_MAX: f32 = 1.55;

    pub fn new(target: V3, yaw: f32, pitch: f32, distance: f32) -> Self {
        let pitch = pitch.clamp(-Self::PITCH_MAX, Self::PITCH_MAX);
        Self {
            target,
            yaw,
            pitch,
            distance,
            fov_y: 0.7,
            projection: Projection::Perspective,
            min_distance: 0.05 * distance,
            max_distance: 20.0 * distance,
            home: (target, yaw, pitch, distance),
            viewport: Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
        }
    }

    /// Current pose becomes the double-click pose.
    pub fn set_home(&mut self) {
        self.home = (self.target, self.yaw, self.pitch, self.distance);
    }

    pub fn reset(&mut self) {
        (self.target, self.yaw, self.pitch, self.distance) = self.home;
    }

    /// Look from a preset direction.
    pub fn look(&mut self, p: CameraPreset) {
        (self.yaw, self.pitch) = p.angles();
    }

    /// Screen rectangle to draw into.
    pub fn set_viewport(&mut self, rect: Rect) {
        self.viewport = rect;
    }

    pub fn viewport(&self) -> Rect {
        self.viewport
    }

    /// Unit vector from target toward the eye.
    pub fn back(&self) -> V3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        v3(cp * cy, cp * sy, sp)
    }

    /// Viewing direction, eye toward target.
    pub fn forward(&self) -> V3 {
        -self.back()
    }

    /// Screen right, in world space.
    pub fn right(&self) -> V3 {
        let (sy, cy) = self.yaw.sin_cos();
        v3(-sy, cy, 0.0)
    }

    /// Screen up, in world space.
    pub fn up(&self) -> V3 {
        self.back().cross(self.right())
    }

    pub fn eye(&self) -> V3 {
        self.target + self.back() * self.distance
    }

    /// Focal length in pixels.
    ///
    /// `fov_y` spans the shorter side.
    fn focal(&self) -> f32 {
        let side = self.viewport.height().min(self.viewport.width());
        0.5 * side.max(1.0) / (0.5 * self.fov_y).tan()
    }

    /// Everything projection needs, computed once.
    pub fn lens(&self) -> Lens {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let back = v3(cp * cy, cp * sy, sp);
        let right = v3(-sy, cy, 0.0);
        Lens {
            eye: self.target + back * self.distance,
            right,
            up: back.cross(right),
            forward: -back,
            centre: self.viewport.center(),
            focal: self.focal(),
            flat: self.near().is_none().then(|| self.scale_at_target()),
            near: self.near().unwrap_or(f32::NEG_INFINITY),
        }
    }

    /// Pixels per world unit at the target.
    pub fn scale_at_target(&self) -> f32 {
        self.focal() / self.distance.max(1e-6)
    }

    /// Closest view depth drawn; perspective only.
    pub fn near(&self) -> Option<f32> {
        match self.projection {
            Projection::Perspective => Some((0.01 * self.distance).max(1e-4)),
            Projection::Orthographic => None,
        }
    }

    /// World to view: right, up, depth.
    pub fn to_view(&self, p: V3) -> V3 {
        self.lens().view(p)
    }

    /// View space to screen; check `near` first.
    pub fn view_to_screen(&self, v: V3) -> Pos2 {
        let c = self.viewport.center();
        let s = match self.projection {
            Projection::Perspective => self.focal() / v.z.max(1e-6),
            Projection::Orthographic => self.scale_at_target(),
        };
        pos2(c.x + v.x * s, c.y - v.y * s)
    }

    /// Screen point and depth, if visible.
    pub fn project(&self, p: V3) -> Option<(Pos2, f32)> {
        let lens = self.lens();
        let v = lens.view(p);
        (v.z >= lens.near).then(|| (lens.screen(v), v.z))
    }

    /// Rotate a world direction into view axes.
    pub fn rotate(&self, d: V3) -> V3 {
        v3(d.dot(self.right()), d.dot(self.up()), d.dot(self.forward()))
    }

    /// Mouse and touch: orbit, pan, zoom, reset.
    ///
    /// Returns true when the pose changed.
    pub fn interact(&mut self, resp: &Response, ui: &Ui) -> bool {
        let before = (self.target, self.yaw, self.pitch, self.distance);
        if resp.double_clicked() {
            self.reset();
            return true;
        }
        let touch = ui.input(|i| i.multi_touch());
        let shift = ui.input(|i| i.modifiers.shift);
        let d = resp.drag_delta();
        let pan_drag = resp.dragged_by(PointerButton::Secondary)
            || resp.dragged_by(PointerButton::Middle)
            || (shift && resp.dragged_by(PointerButton::Primary));
        if let Some(t) = touch {
            self.pan(t.translation_delta);
        } else if pan_drag {
            self.pan(d);
        } else if resp.dragged_by(PointerButton::Primary) {
            self.yaw -= 0.008 * d.x;
            self.pitch = (self.pitch + 0.008 * d.y).clamp(-Self::PITCH_MAX, Self::PITCH_MAX);
        }
        if resp.hovered() || touch.is_some() {
            let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let k = (-0.0015 * scroll).exp() / zoom.max(1e-3);
            self.distance = (self.distance * k).clamp(self.min_distance, self.max_distance);
        }
        before != (self.target, self.yaw, self.pitch, self.distance)
    }

    /// Move the target with a screen drag.
    pub fn pan(&mut self, d: egui::Vec2) {
        let s = 1.0 / self.scale_at_target();
        self.target += self.right() * (-d.x * s) + self.up() * (d.y * s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam() -> Camera {
        let mut c = Camera::new(V3::ZERO, 0.7, 0.4, 10.0);
        c.set_viewport(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)));
        c
    }

    #[test]
    fn basis_is_orthonormal_right_handed() {
        for (yaw, pitch) in [(0.0, 0.0), (0.7, 0.4), (-2.0, -1.2), (3.0, 1.55)] {
            let c = Camera::new(V3::ZERO, yaw, pitch, 5.0);
            let (r, u, f) = (c.right(), c.up(), c.forward());
            for v in [r, u, f] {
                assert!((v.len() - 1.0).abs() < 1e-5);
            }
            assert!(r.dot(u).abs() < 1e-5 && r.dot(f).abs() < 1e-5 && u.dot(f).abs() < 1e-5);
            // right × up = back
            assert!((r.cross(u) - c.back()).len() < 1e-5);
            assert!(u.z >= -1e-6, "up never flips");
        }
    }

    #[test]
    fn target_lands_on_centre() {
        for proj in [Projection::Perspective, Projection::Orthographic] {
            let mut c = cam();
            c.projection = proj;
            let (p, depth) = c.project(V3::ZERO).unwrap();
            assert!((p - pos2(400.0, 300.0)).length() < 1e-3);
            assert!((depth - 10.0).abs() < 1e-4);
            // z up the screen, right is right
            assert!(c.project(V3::Z).unwrap().0.y < 300.0);
            assert!(c.project(c.right()).unwrap().0.x > 400.0);
        }
    }

    #[test]
    fn perspective_shrinks_with_distance() {
        let c = cam();
        let near = c.project(c.right() + c.back() * 2.0).unwrap();
        let far = c.project(c.right() - c.back() * 2.0).unwrap();
        assert!(near.0.x > far.0.x);
        assert!(near.1 < far.1);
        // one unit at the target
        let s = c.project(c.right()).unwrap().0.x - 400.0;
        assert!((s - c.scale_at_target()).abs() < 1e-2);
    }

    #[test]
    fn behind_the_eye_is_culled() {
        let c = cam();
        assert!(c.project(c.eye() + c.back()).is_none());
        let mut o = c;
        o.projection = Projection::Orthographic;
        assert!(o.project(o.eye() + o.back()).is_some());
    }

    #[test]
    fn pan_keeps_target_on_pointer() {
        let mut c = cam();
        let p = v3(1.0, -2.0, 0.5);
        let before = c.project(p).unwrap().0;
        c.pan(vec2(30.0, -12.0));
        // target-depth points follow the drag
        let t = c.target;
        let at = c.project(t).unwrap().0;
        assert!((at - pos2(400.0, 300.0)).length() < 1e-3);
        assert_ne!(c.project(p).unwrap().0, before);
    }

    #[test]
    fn narrow_views_keep_the_width() {
        // a unit sideways fits either way
        let mut c = cam();
        c.set_viewport(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 900.0)));
        let half = c.distance * (0.5 * c.fov_y).tan();
        let edge = c.project(c.right() * half).unwrap().0.x;
        assert!((edge - 300.0).abs() < 0.5, "{edge}");
    }

    #[test]
    fn lens_matches_camera_axes() {
        for proj in [Projection::Perspective, Projection::Orthographic] {
            let mut c = cam();
            c.projection = proj;
            let l = c.lens();
            assert!((l.eye - c.eye()).len() < 1e-5);
            assert!((l.up - c.up()).len() < 1e-6 && (l.right - c.right()).len() < 1e-6);
            assert_eq!(l.flat.is_some(), proj == Projection::Orthographic);
            let s = l.scale(c.distance);
            assert!((s - c.scale_at_target()).abs() < 1e-3);
            let v = v3(0.4, -0.3, 7.0);
            assert!((l.screen(v) - c.view_to_screen(v)).length() < 1e-2);
        }
    }

    #[test]
    fn presets_and_reset() {
        let mut c = cam();
        c.look(CameraPreset::Top);
        assert!(c.forward().z < -0.99);
        c.look(CameraPreset::Front);
        assert!((c.forward() - V3::Y).len() < 1e-5);
        c.look(CameraPreset::Side);
        assert!((c.forward() + V3::X).len() < 1e-5);
        c.distance = 3.0;
        c.reset();
        assert_eq!(c.distance, 10.0);
        assert_eq!(CameraPreset::from_name("iso"), Some(CameraPreset::Iso));
    }
}
