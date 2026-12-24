//! Γ, z, y conversions; mismatch figures.

use crate::C64;

const TINY: f64 = 1e-12;

/// Normalized impedance to reflection coefficient.
pub fn z_to_gamma(z: C64) -> C64 {
    if !z.re.is_finite() || !z.im.is_finite() {
        return C64::new(1.0, 0.0); // open circuit
    }
    let den = z + 1.0;
    if den.norm() < TINY {
        return C64::new(f64::INFINITY, 0.0);
    }
    (z - 1.0) / den
}

/// Reflection coefficient to normalized impedance.
pub fn gamma_to_z(g: C64) -> C64 {
    let den = C64::new(1.0, 0.0) - g;
    if den.norm() < TINY {
        return C64::new(f64::INFINITY, 0.0);
    }
    (g + 1.0) / den
}

/// Reflection coefficient to normalized admittance.
pub fn gamma_to_y(g: C64) -> C64 {
    gamma_to_z(-g)
}

/// Normalized admittance to reflection coefficient.
pub fn y_to_gamma(y: C64) -> C64 {
    -z_to_gamma(y)
}

/// Γ from magnitude and angle in degrees.
pub fn gamma_polar(mag: f64, deg: f64) -> C64 {
    C64::from_polar(mag, deg.to_radians())
}

/// Standing-wave ratio from |Γ|.
pub fn swr(mag: f64) -> f64 {
    if mag >= 1.0 {
        f64::INFINITY
    } else {
        (1.0 + mag) / (1.0 - mag)
    }
}

/// |Γ| from a standing-wave ratio.
pub fn swr_to_mag(s: f64) -> f64 {
    if !s.is_finite() {
        1.0
    } else {
        ((s - 1.0) / (s + 1.0)).abs()
    }
}

/// Return loss in dB, positive.
pub fn return_loss_db(mag: f64) -> f64 {
    -20.0 * mag.log10()
}

/// Mismatch loss in dB.
pub fn mismatch_loss_db(mag: f64) -> f64 {
    -10.0 * (1.0 - mag * mag).log10()
}

/// Fraction of incident power reflected.
pub fn reflected_power(mag: f64) -> f64 {
    mag * mag
}

/// Everything a chart point tells you.
#[derive(Clone, Copy, Debug)]
pub struct Readout {
    pub gamma: C64,
    pub mag: f64,
    pub angle_deg: f64,
    /// Normalized impedance r + jx.
    pub z: C64,
    /// Normalized admittance g + jb.
    pub y: C64,
    pub swr: f64,
    pub return_loss_db: f64,
    pub mismatch_loss_db: f64,
    pub reflected_power: f64,
    /// Rim reading, wavelengths toward generator.
    pub wtg: f64,
    /// Rim reading, wavelengths toward load.
    pub wtl: f64,
    /// Toward generator to first voltage maximum.
    pub d_vmax: f64,
    /// Toward generator to first voltage minimum.
    pub d_vmin: f64,
}

impl Readout {
    pub fn new(gamma: C64) -> Self {
        let mag = gamma.norm();
        Self {
            gamma,
            mag,
            angle_deg: gamma.arg().to_degrees(),
            z: gamma_to_z(gamma),
            y: gamma_to_y(gamma),
            swr: swr(mag),
            return_loss_db: return_loss_db(mag),
            mismatch_loss_db: mismatch_loss_db(mag),
            reflected_power: reflected_power(mag),
            wtg: crate::line::wtg(gamma),
            wtl: crate::line::wtl(gamma),
            d_vmax: crate::line::dist_to_vmax(gamma),
            d_vmin: crate::line::dist_to_vmin(gamma),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn load_100_j50_on_50() {
        let g = z_to_gamma(C64::new(2.0, 1.0));
        assert!(close(g.re, 0.4) && close(g.im, 0.2));
        assert!(close(
            swr(g.norm()),
            (1.0 + 0.2f64.sqrt()) / (1.0 - 0.2f64.sqrt())
        ));
    }

    #[test]
    fn special_loads() {
        assert!(close(z_to_gamma(C64::new(0.0, 0.0)).re, -1.0));
        assert!(close(z_to_gamma(C64::new(1.0, 0.0)).norm(), 0.0));
        assert!(close(z_to_gamma(C64::new(f64::INFINITY, 0.0)).re, 1.0));
        assert!(gamma_to_z(C64::new(1.0, 0.0)).re.is_infinite());
    }

    #[test]
    fn round_trips() {
        for &(r, x) in &[(0.3, -2.0), (5.0, 0.7), (1.0, 1.0), (0.0, 0.4)] {
            let z = C64::new(r, x);
            let back = gamma_to_z(z_to_gamma(z));
            assert!((back - z).norm() < 1e-9);
            let y = gamma_to_y(z_to_gamma(z));
            assert!((y * z - 1.0).norm() < 1e-9);
            assert!((y_to_gamma(y) - z_to_gamma(z)).norm() < 1e-9);
        }
    }

    #[test]
    fn coax_50_into_75() {
        let g = z_to_gamma(C64::new(1.5, 0.0));
        assert!(close(g.re, 0.2));
        assert!(close(swr(0.2), 1.5));
        assert!((return_loss_db(0.2) - 13.979).abs() < 1e-3);
        assert!(close(reflected_power(0.2), 0.04));
        assert!(close(swr_to_mag(1.5), 0.2));
    }
}
