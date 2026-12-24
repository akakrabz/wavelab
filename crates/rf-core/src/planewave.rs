//! Uniform plane waves in linear media.
//!
//! Phasors use `e^{jωt}`; travel is along +z.

use crate::{C0, C64};
use std::f64::consts::{PI, TAU};

/// Permeability of vacuum, H/m.
pub const MU0: f64 = 4.0e-7 * PI;
/// Permittivity of vacuum, F/m.
pub const EPS0: f64 = 1.0 / (MU0 * C0 * C0);
/// Impedance of vacuum, ohms.
pub const ETA0: f64 = MU0 * C0;
/// Decibels per neper.
pub const DB_PER_NP: f64 = 8.685_889_638_065_037;

/// A homogeneous medium with constant parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub eps_r: f64,
    pub mu_r: f64,
    /// Conductivity, S/m.
    pub sigma: f64,
}

impl Material {
    pub const VACUUM: Self = Self {
        eps_r: 1.0,
        mu_r: 1.0,
        sigma: 0.0,
    };

    pub fn new(eps_r: f64, mu_r: f64, sigma: f64) -> Self {
        Self { eps_r, mu_r, sigma }
    }

    pub fn eps(&self) -> f64 {
        self.eps_r * EPS0
    }

    pub fn mu(&self) -> f64 {
        self.mu_r * MU0
    }

    /// Same medium with σ = 0.
    pub fn lossless(&self) -> Self {
        Self {
            sigma: 0.0,
            ..*self
        }
    }

    /// σ/ωε.
    pub fn loss_tangent(&self, freq_hz: f64) -> f64 {
        self.sigma / (TAU * freq_hz * self.eps())
    }

    /// σ giving loss tangent `p`.
    pub fn sigma_for(&self, freq_hz: f64, p: f64) -> f64 {
        p * TAU * freq_hz * self.eps()
    }

    /// Frequency where σ = ωε.
    pub fn crossover_hz(&self) -> f64 {
        self.sigma / (TAU * self.eps())
    }

    /// Exact wave parameters at one frequency.
    pub fn wave(&self, freq_hz: f64) -> PlaneWave {
        let omega = TAU * freq_hz;
        let (mu, eps) = (self.mu(), self.eps());
        let p = self.sigma / (omega * eps);
        let k = omega * (mu * eps / 2.0).sqrt();
        let root = (1.0 + p * p).sqrt();
        // p²/(root+1) avoids cancellation
        let alpha = k * (p * p / (root + 1.0)).sqrt();
        let beta = k * (root + 1.0).sqrt();
        let eta = C64::new(0.0, omega * mu) / C64::new(alpha, beta);
        PlaneWave {
            freq_hz,
            omega,
            alpha,
            beta,
            eta,
            loss_tangent: p,
        }
    }

    /// dω/dβ by central difference.
    pub fn group_velocity(&self, freq_hz: f64) -> f64 {
        let h = freq_hz * 1e-4;
        let b1 = self.wave(freq_hz - h).beta;
        let b2 = self.wave(freq_hz + h).beta;
        TAU * 2.0 * h / (b2 - b1)
    }
}

/// Which simplification fits the medium.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Regime {
    Lossless,
    /// σ/ωε below 0.1.
    LowLoss,
    General,
    /// σ/ωε above 10.
    GoodConductor,
}

impl Regime {
    pub fn of(p: f64) -> Self {
        if p == 0.0 {
            Self::Lossless
        } else if p < 0.1 {
            Self::LowLoss
        } else if p > 10.0 {
            Self::GoodConductor
        } else {
            Self::General
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Lossless => "perfect dielectric",
            Self::LowLoss => "imperfect dielectric",
            Self::General => "in between: use exact forms",
            Self::GoodConductor => "good conductor",
        }
    }
}

/// γ and η at one frequency.
#[derive(Clone, Copy, Debug)]
pub struct PlaneWave {
    pub freq_hz: f64,
    pub omega: f64,
    /// Attenuation, Np/m.
    pub alpha: f64,
    /// Phase constant, rad/m.
    pub beta: f64,
    /// Intrinsic impedance, ohms.
    pub eta: C64,
    pub loss_tangent: f64,
}

impl PlaneWave {
    pub fn gamma(&self) -> C64 {
        C64::new(self.alpha, self.beta)
    }

    /// Angle of η: H lags E.
    pub fn tau(&self) -> f64 {
        self.eta.arg()
    }

    pub fn wavelength(&self) -> f64 {
        TAU / self.beta
    }

    pub fn v_phase(&self) -> f64 {
        self.omega / self.beta
    }

    /// 1/α; infinite when lossless.
    pub fn depth(&self) -> f64 {
        if self.alpha > 0.0 {
            1.0 / self.alpha
        } else {
            f64::INFINITY
        }
    }

    pub fn regime(&self) -> Regime {
        Regime::of(self.loss_tangent)
    }

    pub fn db_per_m(&self) -> f64 {
        DB_PER_NP * self.alpha
    }

    pub fn db_per_wavelength(&self) -> f64 {
        self.db_per_m() * self.wavelength()
    }

    /// E phasor at `z` for unit amplitude.
    pub fn e(&self, z: f64) -> C64 {
        (-self.gamma() * z).exp()
    }

    /// H phasor at `z`, A/m.
    pub fn h(&self, z: f64) -> C64 {
        self.e(z) / self.eta
    }

    /// ⟨S⟩ at `z` for 1 V/m.
    pub fn s_avg(&self, z: f64) -> f64 {
        0.5 * (self.e(z) * self.h(z).conj()).re
    }
}

/// Textbook approximation of α, β, η.
#[derive(Clone, Copy, Debug)]
pub struct Approx {
    pub alpha: f64,
    pub beta: f64,
    pub eta: C64,
}

impl Material {
    /// Regime formulas; `None` when none applies.
    pub fn approx(&self, freq_hz: f64) -> Option<Approx> {
        let omega = TAU * freq_hz;
        let (mu, eps) = (self.mu(), self.eps());
        let p = self.loss_tangent(freq_hz);
        match Regime::of(p) {
            Regime::Lossless | Regime::General => None,
            Regime::LowLoss => {
                let eta0 = (mu / eps).sqrt();
                Some(Approx {
                    alpha: 0.5 * self.sigma * eta0,
                    beta: omega * (mu * eps).sqrt(),
                    eta: C64::from_polar(eta0, p / 2.0),
                })
            }
            Regime::GoodConductor => {
                let a = (PI * freq_hz * mu * self.sigma).sqrt();
                Some(Approx {
                    alpha: a,
                    beta: a,
                    eta: C64::new(1.0, 1.0) * (a / self.sigma),
                })
            }
        }
    }
}

/// Normal incidence, medium 1 onto 2.
///
/// Boundary at z=0; medium 1 at z<0.
/// Incident E: 1 V/m at boundary.
#[derive(Clone, Copy, Debug)]
pub struct Interface {
    pub w1: PlaneWave,
    pub w2: PlaneWave,
    /// Reflection coefficient of E.
    pub refl: C64,
    /// Transmission coefficient of E.
    pub trans: C64,
}

impl Interface {
    pub fn new(m1: &Material, m2: &Material, freq_hz: f64) -> Self {
        let (w1, w2) = (m1.wave(freq_hz), m2.wave(freq_hz));
        let sum = w2.eta + w1.eta;
        Self {
            w1,
            w2,
            refl: (w2.eta - w1.eta) / sum,
            trans: 2.0 * w2.eta / sum,
        }
    }

    pub fn e_inc(&self, z: f64) -> C64 {
        (-self.w1.gamma() * z).exp()
    }

    pub fn e_ref(&self, z: f64) -> C64 {
        self.refl * (self.w1.gamma() * z).exp()
    }

    /// Total E phasor, either side.
    pub fn e(&self, z: f64) -> C64 {
        if z < 0.0 {
            self.e_inc(z) + self.e_ref(z)
        } else {
            self.trans * (-self.w2.gamma() * z).exp()
        }
    }

    /// Total H phasor, either side.
    pub fn h(&self, z: f64) -> C64 {
        if z < 0.0 {
            (self.e_inc(z) - self.e_ref(z)) / self.w1.eta
        } else {
            self.e(z) / self.w2.eta
        }
    }

    /// Net ⟨S_z⟩, W/m² per (V/m)².
    pub fn s_avg(&self, z: f64) -> f64 {
        0.5 * (self.e(z) * self.h(z).conj()).re
    }

    /// ⟨S⟩ of the incident wave alone.
    pub fn s_incident(&self) -> f64 {
        0.5 * (1.0 / self.w1.eta.conj()).re
    }

    /// Fraction of incident power entering medium 2.
    pub fn transmitted_fraction(&self) -> f64 {
        self.s_avg(0.0) / self.s_incident()
    }

    /// Standing-wave ratio in medium 1.
    pub fn swr(&self) -> f64 {
        crate::swr(self.refl.norm())
    }
}

/// Carrier with a Gaussian envelope.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PulseSpec {
    pub carrier_hz: f64,
    /// Envelope FWHM in carrier periods.
    pub cycles: f64,
}

#[derive(Clone, Copy, Debug)]
struct Component {
    omega: f64,
    amp: f64,
    phase: f64,
    alpha: f64,
    beta: f64,
    eta_mag: f64,
    tau: f64,
}

/// A pulse summed from exact plane waves.
///
/// Each frequency has its own γ, η,
/// so attenuation and dispersion are both exact.
#[derive(Clone, Debug)]
pub struct Pulse {
    comps: Vec<Component>,
    /// Repetition period of the synthesis, s.
    pub period: f64,
    /// Time the peak enters z = 0.
    pub t0: f64,
    /// Envelope standard deviation, s.
    pub sigma_t: f64,
    carrier: f64,
}

impl Pulse {
    /// Build for a window `span` metres long.
    pub fn new(mat: &Material, spec: PulseSpec, span: f64) -> Self {
        let period0 = 1.0 / spec.carrier_hz;
        let sigma_t = spec.cycles * period0 / (2.0 * (2.0 * 2f64.ln()).sqrt());
        let t0 = 4.0 * sigma_t;
        let vp = mat.wave(spec.carrier_hz).v_phase();
        let period = t0 + 2.0 * span / vp + 6.0 * sigma_t;
        let d_omega = TAU / period;
        let omega0 = TAU * spec.carrier_hz;
        let half = 4.5 / sigma_t;
        let k_lo = ((omega0 - half) / d_omega).ceil().max(1.0) as usize;
        let k_hi = (((omega0 + half) / d_omega).floor() as usize).max(k_lo);
        let scale = sigma_t * TAU.sqrt() / period;
        let comps = (k_lo..=k_hi)
            .map(|k| {
                let omega = k as f64 * d_omega;
                let w = mat.wave(omega / TAU);
                let x = (omega - omega0) * sigma_t;
                Component {
                    omega,
                    amp: scale * (-0.5 * x * x).exp(),
                    phase: -omega * t0,
                    alpha: w.alpha,
                    beta: w.beta,
                    eta_mag: w.eta.norm(),
                    tau: w.tau(),
                }
            })
            .collect();
        Self {
            comps,
            period,
            t0,
            sigma_t,
            carrier: spec.carrier_hz,
        }
    }

    pub fn components(&self) -> usize {
        self.comps.len()
    }

    /// E(z, t), peak 1 at entry.
    pub fn e(&self, z: f64, t: f64) -> f64 {
        self.comps
            .iter()
            .map(|c| c.amp * (-c.alpha * z).exp() * (c.omega * t + c.phase - c.beta * z).cos())
            .sum()
    }

    /// `eta_ref`·H at (z, t).
    pub fn h_scaled(&self, z: f64, t: f64, eta_ref: f64) -> f64 {
        self.comps
            .iter()
            .map(|c| {
                c.amp * eta_ref / c.eta_mag
                    * (-c.alpha * z).exp()
                    * (c.omega * t + c.phase - c.beta * z - c.tau).cos()
            })
            .sum()
    }

    /// Same pulse in a lossless medium.
    pub fn ideal(&self, z: f64, t: f64, v: f64) -> f64 {
        let u = t - z / v - self.t0;
        (-0.5 * (u / self.sigma_t).powi(2)).exp() * (TAU * self.carrier * u).cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) -> bool {
        (a - b).abs() <= rel * b.abs().max(1e-300)
    }

    #[test]
    fn vacuum() {
        let w = Material::VACUUM.wave(1e9);
        assert_eq!(w.alpha, 0.0);
        assert!(close(w.v_phase(), C0, 1e-12));
        assert!(close(w.eta.re, 376.730_313, 1e-8));
        assert!(w.eta.im.abs() < 1e-9);
        assert!(w.depth().is_infinite());
        assert_eq!(w.regime(), Regime::Lossless);
    }

    #[test]
    fn copper_skin_depth() {
        let cu = Material::new(1.0, 1.0, 5.8e7);
        let w = cu.wave(1e9);
        assert!(close(w.depth(), 2.0898e-6, 1e-4));
        assert!(close(w.alpha, w.beta, 1e-8));
        assert!(close(w.tau().to_degrees(), 45.0, 1e-8));
        assert!(close(w.wavelength(), TAU * w.depth(), 1e-8));
        assert_eq!(w.regime(), Regime::GoodConductor);
        let a = cu.approx(1e9).unwrap();
        assert!(close(a.alpha, w.alpha, 1e-8));
    }

    #[test]
    fn identities_hold() {
        // γη = jωμ, γ/η = σ+jωε
        let m = Material::new(81.0, 1.0, 4.0);
        let w = m.wave(1e9);
        let a = w.gamma() * w.eta;
        assert!(a.re.abs() < 1e-6 * a.im);
        assert!(close(a.im, w.omega * m.mu(), 1e-12));
        let b = w.gamma() / w.eta;
        assert!(close(b.re, 4.0, 1e-12));
        assert!(close(b.im, w.omega * m.eps(), 1e-12));
        // τ is half the loss angle
        assert!(close(w.tau(), 0.5 * w.loss_tangent.atan(), 1e-12));
        assert!(close(w.alpha / w.beta, w.tau().tan(), 1e-12));
    }

    #[test]
    fn low_loss_approximation() {
        let mut m = Material::new(4.0, 1.0, 0.0);
        m.sigma = m.sigma_for(1e9, 0.02);
        let (w, a) = (m.wave(1e9), m.approx(1e9).unwrap());
        assert!(close(a.alpha, w.alpha, 1e-3));
        assert!(close(a.beta, w.beta, 1e-3));
        assert!(close(a.eta.arg(), w.tau(), 1e-3));
    }

    #[test]
    fn air_to_glass() {
        let i = Interface::new(&Material::VACUUM, &Material::new(4.0, 1.0, 0.0), 1e9);
        assert!(close(i.refl.re, -1.0 / 3.0, 1e-12));
        assert!(close(i.trans.re, 2.0 / 3.0, 1e-12));
        assert!(close(i.transmitted_fraction(), 8.0 / 9.0, 1e-12));
        assert!(close(i.swr(), 2.0, 1e-12));
        // fields continuous at the boundary
        let (l, r) = (i.e(-1e-12), i.e(0.0));
        assert!((l - r).norm() < 1e-9);
        let (l, r) = (i.h(-1e-12), i.h(0.0));
        assert!((l - r).norm() < 1e-9);
    }

    #[test]
    fn power_conserved_at_lossy_boundary() {
        let i = Interface::new(&Material::VACUUM, &Material::new(81.0, 1.0, 4.0), 1e9);
        let t = i.transmitted_fraction();
        assert!(close(t, 1.0 - i.refl.norm_sqr(), 1e-10));
        // net flux constant through lossless side
        assert!(close(i.s_avg(-0.3), i.s_avg(-1e-9), 1e-8));
    }

    #[test]
    fn pulse_matches_ideal_without_loss() {
        let m = Material::new(4.0, 1.0, 0.0);
        let spec = PulseSpec {
            carrier_hz: 1e9,
            cycles: 3.0,
        };
        let span = 6.0 * m.wave(1e9).wavelength();
        let p = Pulse::new(&m, spec, span);
        let v = m.wave(1e9).v_phase();
        for i in 0..40 {
            let z = span * i as f64 / 40.0;
            let t = p.t0 + 0.5 * span / v;
            assert!((p.e(z, t) - p.ideal(z, t, v)).abs() < 2e-3, "z = {z}");
        }
    }

    #[test]
    fn group_velocity_in_conductor_doubles() {
        let cu = Material::new(1.0, 1.0, 5.8e7);
        let vp = cu.wave(1e6).v_phase();
        assert!(close(cu.group_velocity(1e6), 2.0 * vp, 1e-4));
    }
}
