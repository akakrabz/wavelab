//! Painter-only 3-D drawing kit.
//!
//! Orbit [`Camera`], depth-sorted [`Scene`], helpers.
//! World axes: z up, right-handed.

mod camera;
mod kit;
mod scene;
mod shadow;
mod sprites;

pub use camera::{Camera, CameraPreset, Lens, Projection};
pub use kit::{
    arrow, axis_colours, axis_triad, colour_bar, gizmo, ground_grid, rod, seg_line, sphere,
    wire_box, zero_line, BoxStyle, ColourBar, Light,
};
pub use scene::{Corner, Scene};
pub use shadow::{Shadow, ShadowMap};

use std::ops::{Add, AddAssign, Mul, Neg, Sub};

/// Point or vector in world space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

/// Shorthand constructor.
pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    pub const ZERO: V3 = v3(0.0, 0.0, 0.0);
    pub const X: V3 = v3(1.0, 0.0, 0.0);
    pub const Y: V3 = v3(0.0, 1.0, 0.0);
    pub const Z: V3 = v3(0.0, 0.0, 1.0);
    pub const ONE: V3 = v3(1.0, 1.0, 1.0);

    #[inline]
    pub fn from_f64(p: [f64; 3]) -> Self {
        v3(p[0] as f32, p[1] as f32, p[2] as f32)
    }

    #[inline]
    pub fn to_f64(self) -> [f64; 3] {
        [self.x as f64, self.y as f64, self.z as f64]
    }

    #[inline]
    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    #[inline]
    pub fn cross(self, o: V3) -> V3 {
        v3(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    #[inline]
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }

    /// Unit vector; zero stays zero.
    #[inline]
    pub fn norm(self) -> V3 {
        let l = self.len();
        if l > 1e-20 {
            self * (1.0 / l)
        } else {
            V3::ZERO
        }
    }

    #[inline]
    pub fn lerp(self, o: V3, t: f32) -> V3 {
        self + (o - self) * t
    }

    /// Some unit vector perpendicular to this.
    #[inline]
    pub fn any_perp(self) -> V3 {
        let a = if self.x.abs() < 0.8 { V3::X } else { V3::Y };
        self.cross(a).norm()
    }
}

impl Add for V3 {
    type Output = V3;
    #[inline]
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl AddAssign for V3 {
    #[inline]
    fn add_assign(&mut self, o: V3) {
        *self = *self + o;
    }
}

impl Sub for V3 {
    type Output = V3;
    #[inline]
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f32> for V3 {
    type Output = V3;
    #[inline]
    fn mul(self, k: f32) -> V3 {
        v3(self.x * k, self.y * k, self.z * k)
    }
}

impl Neg for V3 {
    type Output = V3;
    #[inline]
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vector_basics() {
        assert_eq!(V3::X.cross(V3::Y), V3::Z);
        assert_eq!((v3(3.0, 4.0, 0.0)).len(), 5.0);
        assert_eq!(V3::ZERO.norm(), V3::ZERO);
        for v in [V3::X, V3::Y, V3::Z, v3(0.3, -0.9, 0.2)] {
            let p = v.any_perp();
            assert!(p.dot(v).abs() < 1e-6);
            assert!((p.len() - 1.0).abs() < 1e-6);
        }
    }
}
