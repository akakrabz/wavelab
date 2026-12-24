//! Bounce-diagram transients on a lossless line.
//!
//! Time unit: the one-way delay T.
//! Position `s`: 0 generator, 1 load.

/// What the generator does at t=0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    /// Vg·u(t).
    Step,
    /// Vg for `width` delays, then zero.
    Pulse { width: f64 },
}

impl Source {
    /// Unit waveform at time `t`.
    pub fn at(&self, t: f64) -> f64 {
        match *self {
            Self::Step => (t >= 0.0) as u8 as f64,
            Self::Pulse { width } => (t >= 0.0 && t < width) as u8 as f64,
        }
    }
}

/// Resistive source and load on a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounce {
    pub z0: f64,
    pub rg: f64,
    /// Load resistance; infinity is an open.
    pub rl: f64,
    pub vg: f64,
    pub source: Source,
}

impl Default for Bounce {
    fn default() -> Self {
        Self {
            z0: 50.0,
            rg: 25.0,
            rl: 100.0,
            vg: 1.0,
            source: Source::Step,
        }
    }
}

/// One wave on the bounce diagram.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    /// Launch time, in delays.
    pub t_start: f64,
    /// Travelling toward the load.
    pub forward: bool,
    /// Voltage of this wave.
    pub amp: f64,
}

fn refl(r: f64, z0: f64) -> f64 {
    if r.is_infinite() {
        1.0
    } else {
        (r - z0) / (r + z0)
    }
}

impl Bounce {
    pub fn gamma_g(&self) -> f64 {
        refl(self.rg, self.z0)
    }

    pub fn gamma_l(&self) -> f64 {
        refl(self.rl, self.z0)
    }

    /// First wave: divider of Rg and Z0.
    pub fn v_first(&self) -> f64 {
        self.vg * self.z0 / (self.rg + self.z0)
    }

    /// DC value a step settles to.
    pub fn v_final(&self) -> f64 {
        if self.rl.is_infinite() {
            self.vg
        } else if self.rg + self.rl == 0.0 {
            f64::NAN
        } else {
            self.vg * self.rl / (self.rg + self.rl)
        }
    }

    /// DC current a step settles to.
    pub fn i_final(&self) -> f64 {
        if self.rl.is_infinite() {
            0.0
        } else {
            self.vg / (self.rg + self.rl)
        }
    }

    /// Sum of all load-bound waves.
    pub fn v_fwd(&self, s: f64, t: f64) -> f64 {
        let round = self.gamma_g() * self.gamma_l();
        let mut amp = self.v_first();
        let mut sum = 0.0;
        let mut n = 0.0;
        while t - s - 2.0 * n >= 0.0 {
            sum += amp * self.source.at(t - s - 2.0 * n);
            amp *= round;
            n += 1.0;
        }
        sum
    }

    /// Sum of all generator-bound waves.
    pub fn v_bwd(&self, s: f64, t: f64) -> f64 {
        let round = self.gamma_g() * self.gamma_l();
        let mut amp = self.v_first() * self.gamma_l();
        let mut sum = 0.0;
        let mut n = 0.0;
        while t + s - 2.0 * (n + 1.0) >= 0.0 {
            sum += amp * self.source.at(t + s - 2.0 * (n + 1.0));
            amp *= round;
            n += 1.0;
        }
        sum
    }

    pub fn v(&self, s: f64, t: f64) -> f64 {
        self.v_fwd(s, t) + self.v_bwd(s, t)
    }

    /// Current toward the load, amps.
    pub fn i(&self, s: f64, t: f64) -> f64 {
        (self.v_fwd(s, t) - self.v_bwd(s, t)) / self.z0
    }

    /// Waves launched before `t_max`.
    pub fn legs(&self, t_max: f64) -> Vec<Leg> {
        let mut out = Vec::new();
        let mut amp = self.v_first();
        let mut t = 0.0;
        let mut forward = true;
        while t < t_max && out.len() < 400 {
            // a matched end stops the series
            if amp.abs() <= 1e-9 * self.vg.abs() {
                break;
            }
            out.push(Leg {
                t_start: t,
                forward,
                amp,
            });
            amp *= if forward {
                self.gamma_l()
            } else {
                self.gamma_g()
            };
            forward = !forward;
            t += 1.0;
        }
        out
    }

    /// Largest |V| a plot must hold.
    pub fn v_bound(&self, t_max: f64) -> f64 {
        let mut hi = self.vg.abs().max(self.v_first().abs());
        let n = (t_max * 8.0).ceil() as usize;
        for k in 0..=n {
            let t = k as f64 / 8.0 + 1e-9;
            hi = hi.max(self.v(0.0, t).abs()).max(self.v(1.0, t).abs());
        }
        hi
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coefficients() {
        let b = Bounce::default();
        assert!((b.gamma_g() + 1.0 / 3.0).abs() < 1e-12);
        assert!((b.gamma_l() - 1.0 / 3.0).abs() < 1e-12);
        assert!((b.v_first() - 2.0 / 3.0).abs() < 1e-12);
        assert!((b.v_final() - 0.8).abs() < 1e-12);
    }

    #[test]
    fn step_staircase() {
        let b = Bounce::default();
        // load: (1+Γl)·V1 after one delay
        assert_eq!(b.v(1.0, 0.5), 0.0);
        assert!((b.v(1.0, 1.5) - 8.0 / 9.0).abs() < 1e-12);
        // source end after the first return
        let v = 2.0 / 3.0 + 2.0 / 9.0 - 2.0 / 27.0;
        assert!((b.v(0.0, 2.5) - v).abs() < 1e-12);
        // settles to the DC divider
        assert!((b.v(0.3, 60.0) - 0.8).abs() < 1e-9);
        assert!((b.i(0.3, 60.0) - b.i_final()).abs() < 1e-9);
    }

    #[test]
    fn matched_source_open_load() {
        let b = Bounce {
            rg: 50.0,
            rl: f64::INFINITY,
            ..Default::default()
        };
        assert!((b.v(0.5, 0.75) - 0.5).abs() < 1e-12);
        assert!((b.v(0.5, 1.75) - 1.0).abs() < 1e-12);
        assert!(b.i(0.5, 1.75).abs() < 1e-12);
        assert!((b.v(0.5, 9.0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn pulse_inverts_at_short() {
        let b = Bounce {
            rg: 50.0,
            rl: 0.0,
            source: Source::Pulse { width: 0.2 },
            ..Default::default()
        };
        assert!((b.v(0.5, 0.6) - 0.5).abs() < 1e-12);
        // returning pulse is inverted
        assert!((b.v(0.5, 1.6) + 0.5).abs() < 1e-12);
        assert_eq!(b.v(0.5, 3.0), 0.0);
        assert_eq!(b.v(1.0, 1.1), 0.0);
    }

    #[test]
    fn legs_alternate() {
        let legs = Bounce::default().legs(3.5);
        assert_eq!(legs.len(), 4);
        assert!(legs[0].forward && !legs[1].forward);
        assert!((legs[1].amp - 2.0 / 9.0).abs() < 1e-12);
        assert!((legs[2].amp + 2.0 / 27.0).abs() < 1e-12);
    }
}
