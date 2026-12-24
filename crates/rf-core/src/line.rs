//! Moving along a lossless line.

use crate::{gamma_to_z, z_to_gamma, C0, C64};
use std::f64::consts::PI;

/// Γ seen `d` wavelengths toward the generator.
///
/// Negative `d` moves toward the load.
pub fn rotate(gamma: C64, d_lambda: f64) -> C64 {
    gamma * C64::from_polar(1.0, -4.0 * PI * d_lambda)
}

/// Rim scale, wavelengths toward generator.
pub fn wtg(gamma: C64) -> f64 {
    wrap_half((PI - gamma.arg()) / (4.0 * PI))
}

/// Rim scale, wavelengths toward load.
pub fn wtl(gamma: C64) -> f64 {
    wrap_half((gamma.arg() + PI) / (4.0 * PI))
}

/// Toward generator to first V max.
pub fn dist_to_vmax(gamma: C64) -> f64 {
    wrap_half(gamma.arg() / (4.0 * PI))
}

/// Toward generator to first V min.
pub fn dist_to_vmin(gamma: C64) -> f64 {
    wrap_half((gamma.arg() + PI) / (4.0 * PI))
}

/// Wavelengths toward generator from `from` to `to`.
///
/// Same SWR circle; result 0 to 0.5.
pub fn distance_toward_generator(from: C64, to: C64) -> f64 {
    wrap_half((from.arg() - to.arg()) / (4.0 * PI))
}

/// Input impedance by the tangent formula (normalized).
pub fn input_impedance(z_load: C64, d_lambda: f64) -> C64 {
    let t = (2.0 * PI * d_lambda).tan();
    let j = C64::new(0.0, 1.0);
    (z_load + j * t) / (C64::new(1.0, 0.0) + j * z_load * t)
}

/// Input impedance by rotating Γ (normalized).
pub fn input_impedance_via_gamma(z_load: C64, d_lambda: f64) -> C64 {
    gamma_to_z(rotate(z_to_gamma(z_load), d_lambda))
}

/// Map a value into [0, 0.5).
pub fn wrap_half(x: f64) -> f64 {
    let r = x.rem_euclid(0.5);
    if (0.5 - r) < 1e-12 {
        0.0
    } else {
        r
    }
}

/// Frequency and velocity factor of a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medium {
    pub freq_hz: f64,
    /// Phase velocity over c, 0 to 1.
    pub velocity_factor: f64,
}

impl Default for Medium {
    fn default() -> Self {
        Self {
            freq_hz: 300e6,
            velocity_factor: 1.0,
        }
    }
}

impl Medium {
    /// Wavelength on the line in metres.
    pub fn wavelength(&self) -> f64 {
        C0 * self.velocity_factor / self.freq_hz
    }

    pub fn to_metres(&self, d_lambda: f64) -> f64 {
        d_lambda * self.wavelength()
    }

    pub fn to_wavelengths(&self, metres: f64) -> f64 {
        metres / self.wavelength()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_matches_tangent_formula() {
        let zl = C64::new(2.0, 1.0);
        for &d in &[0.05, 0.125, 0.2, 0.3, 0.45] {
            let a = input_impedance(zl, d);
            let b = input_impedance_via_gamma(zl, d);
            assert!((a - b).norm() < 1e-9, "d = {d}");
        }
    }

    #[test]
    fn quarter_wave_inverts() {
        let zl = C64::new(0.5, -0.8);
        let zin = input_impedance_via_gamma(zl, 0.25);
        assert!((zin * zl - 1.0).norm() < 1e-9);
    }

    #[test]
    fn half_wave_repeats() {
        let g = C64::new(0.3, -0.4);
        assert!((rotate(g, 0.5) - g).norm() < 1e-9);
    }

    #[test]
    fn rim_scales() {
        let short = C64::new(-1.0, 0.0);
        let open = C64::new(1.0, 0.0);
        assert!(wtg(short).abs() < 1e-12);
        assert!((wtg(open) - 0.25).abs() < 1e-12);
        // upper half: inductive, WTG below 0.25
        let ind = z_to_gamma(C64::new(0.0, 1.0));
        assert!((wtg(ind) - 0.125).abs() < 1e-12);
        assert!((wtl(ind) - 0.375).abs() < 1e-12);
    }

    #[test]
    fn extrema_distances() {
        // z = 2 + j
        let g = z_to_gamma(C64::new(2.0, 1.0));
        let dmax = dist_to_vmax(g);
        let at_max = gamma_to_z(rotate(g, dmax));
        assert!(at_max.im.abs() < 1e-9 && at_max.re > 1.0);
        let dmin = dist_to_vmin(g);
        let at_min = gamma_to_z(rotate(g, dmin));
        assert!(at_min.im.abs() < 1e-9 && at_min.re < 1.0);
        assert!((dmin - dmax - 0.25).abs() < 1e-12);
    }

    #[test]
    fn medium_lengths() {
        let m = Medium {
            freq_hz: 100e6,
            velocity_factor: 0.66,
        };
        assert!((m.wavelength() - 1.978_63).abs() < 1e-4);
        assert!((m.to_wavelengths(m.to_metres(0.3)) - 0.3).abs() < 1e-12);
    }

    #[test]
    fn distance_between_points() {
        let g = z_to_gamma(C64::new(0.4, 0.7));
        let h = rotate(g, 0.17);
        assert!((distance_toward_generator(g, h) - 0.17).abs() < 1e-12);
    }
}
