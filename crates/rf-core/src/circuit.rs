//! Generator, line and load: sinusoidal steady state.
//!
//! Position `s`: 0 generator, 1 load.
//! Voltages are peak phasors; Z0 is real.

use crate::planewave::DB_PER_NP;
use crate::{swr, C64};
use std::f64::consts::TAU;

/// Termination at the far end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Load {
    Impedance(C64),
    Open,
}

impl Load {
    pub const SHORT: Self = Self::Impedance(C64::new(0.0, 0.0));

    /// Load Γ on a `z0` line.
    pub fn gamma(&self, z0: f64) -> C64 {
        match *self {
            Self::Open => C64::new(1.0, 0.0),
            Self::Impedance(z) => (z - z0) / (z + z0),
        }
    }

    pub fn impedance(&self) -> Option<C64> {
        match *self {
            Self::Open => None,
            Self::Impedance(z) => Some(z),
        }
    }
}

/// The whole circuit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineCircuit {
    pub z0: f64,
    /// Line length in wavelengths.
    pub len_wl: f64,
    /// One-way attenuation over the line, dB.
    pub loss_db: f64,
    /// Generator open-circuit voltage, peak.
    pub vg: f64,
    pub zg: C64,
    pub load: Load,
}

impl Default for LineCircuit {
    fn default() -> Self {
        Self {
            z0: 50.0,
            len_wl: 1.25,
            loss_db: 0.0,
            vg: 1.0,
            zg: C64::new(50.0, 0.0),
            load: Load::Impedance(C64::new(100.0, 50.0)),
        }
    }
}

/// Phasors everywhere on the line.
#[derive(Clone, Copy, Debug)]
pub struct LineSolution {
    pub z0: f64,
    /// γℓ = αℓ + jβℓ.
    pub gl: C64,
    pub gamma_load: C64,
    pub gamma_in: C64,
    /// Forward wave at the generator end.
    pub v_plus0: C64,
    pub vg: f64,
    pub zg: C64,
}

impl LineCircuit {
    pub fn solve(&self) -> LineSolution {
        let gl = C64::new(self.loss_db / DB_PER_NP, TAU * self.len_wl);
        let gamma_load = self.load.gamma(self.z0);
        let gamma_in = gamma_load * (-2.0 * gl).exp();
        // Vg = V(0) + Zg·I(0)
        let v_plus0 = self.vg / ((1.0 + gamma_in) + self.zg / self.z0 * (1.0 - gamma_in));
        LineSolution {
            z0: self.z0,
            gl,
            gamma_load,
            gamma_in,
            v_plus0,
            vg: self.vg,
            zg: self.zg,
        }
    }
}

impl LineSolution {
    /// Γ seen looking toward the load.
    pub fn gamma_at(&self, s: f64) -> C64 {
        self.gamma_load * (-2.0 * self.gl * (1.0 - s)).exp()
    }

    pub fn v_inc(&self, s: f64) -> C64 {
        self.v_plus0 * (-self.gl * s).exp()
    }

    pub fn v_ref(&self, s: f64) -> C64 {
        self.v_inc(s) * self.gamma_at(s)
    }

    pub fn v(&self, s: f64) -> C64 {
        self.v_inc(s) * (1.0 + self.gamma_at(s))
    }

    /// Current toward the load, amps.
    pub fn i(&self, s: f64) -> C64 {
        self.v_inc(s) * (1.0 - self.gamma_at(s)) / self.z0
    }

    /// V/I looking toward the load.
    pub fn z_at(&self, s: f64) -> C64 {
        let g = self.gamma_at(s);
        self.z0 * (1.0 + g) / (1.0 - g)
    }

    pub fn z_in(&self) -> C64 {
        self.z_at(0.0)
    }

    /// Average power flowing toward the load.
    pub fn power(&self, s: f64) -> f64 {
        0.5 * (self.v(s) * self.i(s).conj()).re
    }

    /// Most the generator can deliver.
    pub fn power_available(&self) -> f64 {
        if self.zg.re > 0.0 {
            self.vg * self.vg / (8.0 * self.zg.re)
        } else {
            f64::INFINITY
        }
    }

    /// SWR at the load end.
    pub fn swr(&self) -> f64 {
        swr(self.gamma_load.norm())
    }

    pub fn lossless(&self) -> bool {
        self.gl.re == 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input_impedance;

    fn close(a: C64, b: C64) -> bool {
        (a - b).norm() <= 1e-9 * (1.0 + b.norm())
    }

    #[test]
    fn matched_line_is_flat() {
        let c = LineCircuit {
            load: Load::Impedance(C64::new(50.0, 0.0)),
            ..Default::default()
        };
        let s = c.solve();
        for k in 0..=10 {
            assert!((s.v(k as f64 / 10.0).norm() - 0.5).abs() < 1e-12);
        }
        assert!((s.power(1.0) - s.power_available()).abs() < 1e-12);
    }

    #[test]
    fn input_impedance_agrees() {
        let c = LineCircuit::default();
        let s = c.solve();
        let want = 50.0 * input_impedance(C64::new(2.0, 1.0), 1.25);
        assert!(close(s.z_in(), want));
        // divider at the generator terminals
        let v0 = c.vg * s.z_in() / (c.zg + s.z_in());
        assert!(close(s.v(0.0), v0));
    }

    #[test]
    fn load_obeys_ohm() {
        let c = LineCircuit::default();
        let s = c.solve();
        assert!(close(s.v(1.0), s.i(1.0) * C64::new(100.0, 50.0)));
        // lossless: same power at both ends
        assert!((s.power(0.0) - s.power(1.0)).abs() < 1e-12);
    }

    #[test]
    fn open_and_short() {
        let open = LineCircuit {
            load: Load::Open,
            len_wl: 0.25,
            ..Default::default()
        }
        .solve();
        assert!(open.i(1.0).norm() < 1e-12);
        // quarter wave: open looks shorted
        assert!(open.z_in().norm() < 1e-9);
        let short = LineCircuit {
            load: Load::SHORT,
            len_wl: 0.25,
            ..Default::default()
        }
        .solve();
        assert!(short.v(1.0).norm() < 1e-12);
        assert!(short.i(0.0).norm() < 1e-9);
    }

    #[test]
    fn loss_reduces_power_and_reflection() {
        let c = LineCircuit {
            loss_db: 3.0,
            load: Load::SHORT,
            ..Default::default()
        };
        let s = c.solve();
        // round trip of 6 dB
        assert!((s.gamma_in.norm() - 10f64.powf(-6.0 / 20.0)).abs() < 1e-12);
        assert!(s.power(0.0) > s.power(1.0));
    }
}
