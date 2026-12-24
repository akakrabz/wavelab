//! The one light of a scene.

use crate::scene3d::{v3, V3};

/// Ambient share the built-in shading uses.
const AMBIENT: f32 = 0.32;

/// Direction, strength and polish.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    /// Moves with the camera.
    pub follow: bool,
    /// Degrees from +x toward +y.
    pub azimuth: f32,
    /// Degrees above the ground plane.
    pub elevation: f32,
    /// Direct light, 1 as usual.
    pub power: f32,
    /// Light from everywhere, 0…1.
    pub ambient: f32,
    /// Highlight strength, 1 as usual.
    pub specular: f32,
    /// Highlight exponent; high is sharp.
    pub gloss: f32,
    /// Bright rims, 0 none.
    pub rim: f32,
    /// Air turbidity: a low sun reddens.
    pub haze: f32,
}

impl Default for Sun {
    fn default() -> Self {
        Self {
            follow: true,
            azimuth: -120.0,
            elevation: 45.0,
            power: 1.0,
            ambient: AMBIENT,
            specular: 1.0,
            gloss: Self::GLOSS,
            rim: 0.0,
            haze: 0.0,
        }
    }
}

impl Sun {
    /// Usual highlight exponent.
    pub const GLOSS: f32 = 28.0;

    /// Unit vector toward the sun.
    pub fn dir(&self) -> V3 {
        let (sa, ca) = self.azimuth.to_radians().sin_cos();
        let (se, ce) = self.elevation.to_radians().sin_cos();
        v3(ce * ca, ce * sa, se)
    }

    /// Ambient share for shading built with `own`.
    ///
    /// Exactly `own` at the usual setting.
    pub fn ambient_like(&self, own: f32) -> f32 {
        let a = self.ambient.clamp(0.0, 1.0);
        if a >= AMBIENT {
            own + (a - AMBIENT) / (1.0 - AMBIENT) * (1.0 - own)
        } else {
            own * a / AMBIENT
        }
    }

    /// Diffuse share beside that ambient share.
    pub fn diffuse_like(&self, own_ambient: f32, own: f32) -> f32 {
        let left = 1.0 - self.ambient_like(own_ambient);
        own * self.power * (left / (1.0 - own_ambient))
    }

    /// Highlight exponent for a usual one.
    pub fn gloss_like(&self, own: f32) -> f32 {
        own * (self.gloss.max(1.0) / Self::GLOSS)
    }

    /// Colour of the direct light.
    ///
    /// Rayleigh optical depths at 680, 550, 440 nm,
    /// Kasten–Young air mass; overhead is white.
    pub fn tint(&self) -> [f32; 3] {
        if self.follow || self.haze <= 0.0 {
            return [1.0; 3];
        }
        const DEPTH: [f32; 3] = [0.041, 0.097, 0.243];
        let e = self.elevation.clamp(0.0, 90.0);
        let mass = 1.0 / (e.to_radians().sin() + 0.505_72 * (e + 6.079_95).powf(-1.6364));
        let left = DEPTH.map(|d| (-self.haze * d * (mass - 1.0).max(0.0)).exp());
        // the eye adapts to the brightest
        left.map(|x| x / left[0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles_are_world_angles() {
        let at = |azimuth, elevation| {
            Sun {
                azimuth,
                elevation,
                ..Sun::default()
            }
            .dir()
        };
        assert!((at(0.0, 0.0) - V3::X).len() < 1e-6);
        assert!((at(90.0, 0.0) - V3::Y).len() < 1e-6);
        assert!((at(37.0, 90.0) - V3::Z).len() < 1e-6);
    }

    #[test]
    fn usual_setting_keeps_every_shader() {
        let s = Sun::default();
        for (a, d) in [(0.32, 0.68), (0.45, 0.6), (0.6, 0.4)] {
            assert_eq!(s.ambient_like(a), a);
            assert_eq!(s.diffuse_like(a, d), d);
        }
        assert_eq!(s.gloss_like(24.0), 24.0);
        assert_eq!(s.tint(), [1.0; 3]);
        // full ambient leaves no direct light
        let flat = Sun { ambient: 1.0, ..s };
        assert_eq!(flat.ambient_like(0.45), 1.0);
        assert!(flat.diffuse_like(0.45, 0.6).abs() < 1e-6);
    }

    #[test]
    fn a_low_sun_is_red() {
        let sun = |elevation| Sun {
            follow: false,
            haze: 1.0,
            elevation,
            ..Sun::default()
        };
        let noon = sun(90.0).tint();
        assert!(noon.iter().all(|x| (x - 1.0).abs() < 1e-3), "{noon:?}");
        let [r, g, b] = sun(8.0).tint();
        assert!(r == 1.0 && g < 0.75 && b < 0.4 && b < g, "{g} {b}");
    }
}
