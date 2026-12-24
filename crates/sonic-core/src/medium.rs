//! Sound speed, density and absorption.

/// Standard pressure, Pa.
const P_ATM: f64 = 101_325.0;
/// Gas constant, J/(mol·K).
const R_GAS: f64 = 8.314_462_618;
/// Molar masses, kg/mol: dry air, water.
const M_DRY: f64 = 0.028_965_46;
const M_H2O: f64 = 0.018_015_28;
/// dB per neper.
const DB_PER_NP: f64 = 8.685_889_638_065_037;

/// What the wave travels through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Medium {
    /// At 1 atm.
    Air {
        temp_c: f64,
        /// Relative, 0 to 1.
        humidity: f64,
    },
    /// Fresh, at 1 atm.
    Water { temp_c: f64 },
    /// Average soft tissue.
    Tissue,
    /// Longitudinal waves only.
    Steel,
    /// Longitudinal waves only.
    Aluminium,
}

impl Default for Medium {
    fn default() -> Self {
        Medium::Air {
            temp_c: 20.0,
            humidity: 0.5,
        }
    }
}

/// Water vapour mole fraction, 0 to 1.
fn vapour(temp_c: f64, humidity: f64) -> f64 {
    let t = kelvin(temp_c);
    // ISO 9613-1 saturation pressure over 1 atm
    let sat = 10f64.powf(-6.8346 * (273.16 / t).powf(1.261) + 4.6151);
    (humidity.clamp(0.0, 1.0) * sat).min(1.0)
}

fn kelvin(temp_c: f64) -> f64 {
    (temp_c + 273.15).max(1.0)
}

/// ISO 9613-1 absorption at 1 atm, dB/m.
fn air_absorption(f: f64, temp_c: f64, humidity: f64) -> f64 {
    let t = kelvin(temp_c);
    let tr = t / 293.15;
    // vapour in percent
    let h = 100.0 * vapour(temp_c, humidity);
    // relaxation frequencies, Hz
    let fro = 24.0 + 4.04e4 * h * (0.02 + h) / (0.391 + h);
    let frn = (9.0 + 280.0 * h * (-4.170 * (tr.powf(-1.0 / 3.0) - 1.0)).exp()) / tr.sqrt();
    let classical = 1.84e-11 * tr.sqrt();
    let oxygen = 0.01275 * (-2239.1 / t).exp() / (fro + f * f / fro);
    let nitrogen = 0.1068 * (-3352.0 / t).exp() / (frn + f * f / frn);
    8.686 * f * f * (classical + tr.powf(-2.5) * (oxygen + nitrogen))
}

impl Medium {
    pub fn name(&self) -> &'static str {
        match self {
            Medium::Air { .. } => "Air",
            Medium::Water { .. } => "Water",
            Medium::Tissue => "Soft tissue",
            Medium::Steel => "Steel",
            Medium::Aluminium => "Aluminium",
        }
    }

    /// Where the numbers come from.
    pub fn note(&self) -> &'static str {
        match self {
            Medium::Air { .. } => "Absorption: ISO 9613-1, 1 atm. Humid ideal gas.",
            Medium::Water { .. } => "Fresh water, 1 atm. Speed: Marczak 1997.",
            Medium::Tissue => "Typical average: 0.5 dB/cm/MHz.",
            Medium::Steel => {
                "Longitudinal waves only. Absorption typical: 15 dB/m at 1 MHz, varies with grain."
            }
            Medium::Aluminium => {
                "Longitudinal waves only. Absorption typical: 5 dB/m at 1 MHz, varies with grain."
            }
        }
    }

    /// Sound speed, m/s.
    pub fn c(&self) -> f64 {
        match *self {
            Medium::Air { temp_c, humidity } => {
                // ideal mixture: √(γRT/M)
                let x = vapour(temp_c, humidity);
                let cp = 3.5 + 0.54 * x;
                let gamma = cp / (cp - 1.0);
                let m = M_DRY + (M_H2O - M_DRY) * x;
                (gamma * R_GAS * kelvin(temp_c) / m).sqrt()
            }
            Medium::Water { temp_c } => {
                // Marczak 1997, 0–95 °C
                let t = temp_c.clamp(0.0, 100.0);
                [
                    2.787_860e-9,
                    -1.398_845e-6,
                    3.287_156e-4,
                    -5.799_136e-2,
                    5.038_813,
                    1_402.385,
                ]
                .iter()
                .fold(0.0, |s, a| s * t + a)
            }
            Medium::Tissue => 1540.0,
            Medium::Steel => 5900.0,
            Medium::Aluminium => 6320.0,
        }
    }

    /// Density, kg/m³.
    pub fn rho(&self) -> f64 {
        match *self {
            Medium::Air { temp_c, humidity } => {
                let x = vapour(temp_c, humidity);
                P_ATM * (M_DRY + (M_H2O - M_DRY) * x) / (R_GAS * kelvin(temp_c))
            }
            Medium::Water { temp_c } => {
                // Kell 1975
                let t = temp_c.clamp(0.0, 100.0);
                let top = [
                    -280.542_53e-12,
                    105.563_02e-9,
                    -46.170_461e-6,
                    -7.987_040_1e-3,
                    16.945_176,
                    999.839_52,
                ]
                .iter()
                .fold(0.0, |s, a| s * t + a);
                top / (1.0 + 16.879_850e-3 * t)
            }
            Medium::Tissue => 1050.0,
            Medium::Steel => 7850.0,
            Medium::Aluminium => 2700.0,
        }
    }

    /// Absorption, dB per metre.
    ///
    /// Metals: typical, grain dependent.
    pub fn alpha_db(&self, freq_hz: f64) -> f64 {
        let mhz = freq_hz / 1e6;
        match *self {
            Medium::Air { temp_c, humidity } => air_absorption(freq_hz, temp_c, humidity),
            Medium::Water { temp_c } => {
                // Francois–Garrison pure water, dB/m/MHz²
                let t = temp_c.clamp(0.0, 90.0);
                let a = if t <= 20.0 {
                    0.4937 + t * (-0.0259 + t * (9.11e-4 - 1.50e-5 * t))
                } else {
                    0.3964 + t * (-0.01146 + t * (1.45e-4 - 6.5e-7 * t))
                };
                a * mhz * mhz
            }
            Medium::Tissue => 50.0 * mhz,
            // published 5–30 and under 10
            // linear in f: no grain scattering
            Medium::Steel => 15.0 * mhz,
            Medium::Aluminium => 5.0 * mhz,
        }
    }

    /// Absorption, nepers per metre.
    pub fn alpha_np(&self, freq_hz: f64) -> f64 {
        self.alpha_db(freq_hz) / DB_PER_NP
    }

    /// Characteristic impedance ρc, rayl.
    pub fn impedance(&self) -> f64 {
        self.rho() * self.c()
    }

    pub fn wavelength(&self, freq_hz: f64) -> f64 {
        self.c() / freq_hz
    }

    /// Nonlinearity β = 1 + B/2A.
    ///
    /// None for solids: not modelled.
    pub fn beta(&self) -> Option<f64> {
        match self {
            Medium::Air { .. } => Some(1.2),
            Medium::Water { .. } => Some(3.5),
            Medium::Tissue => Some(4.5),
            Medium::Steel | Medium::Aluminium => None,
        }
    }

    /// Kinematic viscosity, m²/s, fluids only.
    pub fn viscosity(&self) -> Option<f64> {
        match *self {
            Medium::Air { temp_c, .. } => {
                // Sutherland's law
                let t = kelvin(temp_c);
                Some(1.458e-6 * t.powf(1.5) / (t + 110.4) / self.rho())
            }
            Medium::Water { temp_c } => {
                // Vogel equation
                let t = kelvin(temp_c.clamp(0.0, 100.0));
                Some(2.414e-5 * 10f64.powf(247.8 / (t - 140.0)) / self.rho())
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn air(temp_c: f64, rh: f64) -> Medium {
        Medium::Air {
            temp_c,
            humidity: rh / 100.0,
        }
    }

    fn close(a: f64, b: f64, rel: f64) {
        assert!((a / b - 1.0).abs() < rel, "{a} vs {b}");
    }

    #[test]
    fn iso_9613_published_table() {
        // ISO 9613-2 table 2, 8 kHz, dB/km
        let f = 1e3 * 10f64.powf(0.9);
        for (t, rh, db_km) in [
            (10.0, 70.0, 117.0),
            (20.0, 70.0, 76.6),
            (30.0, 70.0, 59.3),
            (15.0, 20.0, 202.0),
            (15.0, 50.0, 129.0),
            (15.0, 80.0, 82.8),
        ] {
            close(1e3 * air(t, rh).alpha_db(f), db_km, 5e-3);
        }
    }

    #[test]
    fn iso_9613_at_ultrasound() {
        // hand evaluation of each term
        // h 1.1530 %, relaxation 35414, 331.85 Hz
        let hand = 0.255_716 + 1.059_196 + 0.003_330;
        close(air(20.0, 50.0).alpha_db(40e3), hand, 1e-5);
        close(air(20.0, 50.0).alpha_db(25e3), 0.7316, 1e-3);
        close(air(20.0, 50.0).alpha_db(200e3), 8.228, 1e-3);
        close(air(20.0, 10.0).alpha_db(40e3), 0.456, 2e-3);
        close(air(0.0, 50.0).alpha_db(40e3), 0.450, 2e-3);
        close(air(40.0, 50.0).alpha_db(40e3), 1.094, 2e-3);
    }

    /// Cramer 1993, 0–30 °C, 400 ppm CO₂.
    fn cramer(t: f64, xw: f64) -> f64 {
        let (p, xc) = (P_ATM, 4e-4);
        331.5024 + 0.603055 * t - 0.000528 * t * t
            + (51.471935 + 0.1495874 * t - 0.000782 * t * t) * xw
            + (-1.82e-7 + 3.73e-8 * t - 2.93e-10 * t * t) * p
            + (-85.20931 - 0.228525 * t + 5.91e-5 * t * t) * xc
            - 2.835149 * xw * xw
            - 2.15e-13 * p * p
            + 29.179762 * xc * xc
            + 0.000486 * xw * p * xc
    }

    #[test]
    fn air_speed_and_density() {
        for t in [0.0, 10.0, 20.0, 30.0] {
            for rh in [0.0, 50.0, 100.0] {
                let x = vapour(t, rh / 100.0);
                close(air(t, rh).c(), cramer(t, x), 6e-4);
            }
        }
        close(air(20.0, 0.0).c(), 343.2, 3e-4);
        close(air(20.0, 0.0).rho(), 1.2041, 2e-4);
        close(air(0.0, 0.0).rho(), 1.2922, 5e-4);
        // humid air is lighter
        close(air(20.0, 50.0).rho(), 1.1988, 5e-4);
    }

    #[test]
    fn water_reference_points() {
        let w = |temp_c| Medium::Water { temp_c };
        for (t, c) in [
            (0.0, 1402.385),
            (10.0, 1447.289),
            (20.0, 1482.380),
            (25.0, 1496.728),
            (37.0, 1523.653),
            (74.0, 1555.14),
        ] {
            close(w(t).c(), c, 1e-6 * 5.0);
        }
        for (t, rho) in [(4.0, 999.97), (20.0, 998.2), (25.0, 997.05), (60.0, 983.2)] {
            close(w(t).rho(), rho, 2e-5);
        }
        // Pinkerton: 25.3e-15 Np·s²/m at 20 °C
        close(w(20.0).alpha_np(1e6), 25.3e-3, 5e-3);
        close(w(0.0).alpha_np(1e6), 56.9e-3, 5e-3);
        close(w(20.0).alpha_db(2e6), 4.0 * w(20.0).alpha_db(1e6), 1e-12);
        // branches meet at 20 °C
        close(w(20.0001).alpha_db(1e6), w(20.0).alpha_db(1e6), 5e-3);
        close(w(20.0).impedance(), 1.48e6, 2e-3);
    }

    #[test]
    fn viscosity_and_solids() {
        close(air(20.0, 0.0).viscosity().unwrap(), 1.51e-5, 0.01);
        let w = Medium::Water { temp_c: 20.0 };
        close(w.viscosity().unwrap(), 1.004e-6, 0.01);
        let (steel, alu) = (Medium::Steel.alpha_db(1e6), Medium::Aluminium.alpha_db(1e6));
        assert!((5.0..30.0).contains(&steel) && alu > 0.0 && alu < 10.0);
        for m in [Medium::Steel, Medium::Aluminium] {
            assert!(m.note().contains("typical"));
        }
        close(Medium::Tissue.alpha_db(3e6), 150.0, 1e-12);
    }
}
