//! Array, medium and drive, shared by views.

use lab_ui::Clock;
use sonic_core::{ArraySpec, Beam, Drive, Law, Medium, Scan};

/// Everything the user sets for the array.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub spec: ArraySpec,
    pub medium: Medium,
    pub law: Law,
    pub scan: Scan,
    /// Phase steps per cycle; 0 = continuous.
    pub phase_steps: usize,
    /// Elements that do not work.
    pub dead: Vec<usize>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            spec: ArraySpec::default(),
            medium: Medium::default(),
            law: Law::Focus {
                at: [0.0, 0.0, 0.1],
            },
            scan: Scan::Off,
            phase_steps: 0,
            dead: Vec::new(),
        }
    }
}

/// The array solved for one instant.
#[derive(Clone, Debug)]
pub struct Solved {
    pub law: Law,
    pub drive: Drive,
    pub beam: Beam,
    pub wavelength: f64,
}

pub struct Setup {
    pub cfg: Config,
    /// Scan phase runs on this clock.
    pub clock: Clock,
    /// Seconds of animation per scan pass.
    pub scan_time: f64,
    last: Option<(Config, Law)>,
    solved: Option<Solved>,
    /// Geometry or medium changed.
    pub geometry_gen: u64,
    /// Any change, scan steps included.
    pub drive_gen: u64,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            cfg: Config::default(),
            clock: Clock::new(1.0),
            scan_time: 6.0,
            last: None,
            solved: None,
            geometry_gen: 0,
            drive_gen: 0,
        }
    }
}

impl Setup {
    /// Scan phase in [0, 1).
    pub fn scan_phase(&self) -> f64 {
        (self.clock.t / self.scan_time).rem_euclid(1.0)
    }

    /// Law now, scan included.
    pub fn law_now(&self) -> Law {
        if self.cfg.scan == Scan::Off {
            return self.cfg.law;
        }
        // steering has a direction, no point
        let ahead = self.cfg.law.direction().map(|c| 0.1 * c);
        let centre = self.cfg.law.target().unwrap_or(ahead);
        self.cfg
            .law
            .aimed_at(self.cfg.scan.at(centre, self.scan_phase()))
    }

    /// Latest solution; call `solve` first.
    pub fn solved(&self) -> &Solved {
        self.solved.as_ref().expect("solve first")
    }

    /// Re-solve only what changed.
    pub fn solve(&mut self) -> &Solved {
        let law = self.law_now();
        let key = (self.cfg.clone(), law);
        if self.last.as_ref() != Some(&key) || self.solved.is_none() {
            let same = |a: &Config, b: &Config| a.spec == b.spec && a.medium == b.medium;
            let moved = !self
                .last
                .as_ref()
                .is_some_and(|(old, _)| same(old, &self.cfg));
            if moved {
                self.geometry_gen += 1;
            }
            self.drive_gen += 1;
            let c = &self.cfg;
            let wavelength = c.medium.wavelength(c.spec.freq_hz);
            let k = std::f64::consts::TAU / wavelength;
            let mut drive = law.drive(&c.spec.positions(), k).quantized(c.phase_steps);
            for &i in &c.dead {
                if let Some(a) = drive.amp.get_mut(i) {
                    *a = 0.0;
                }
            }
            let beam = Beam::new(&c.spec, &c.medium, &drive);
            self.solved = Some(Solved {
                law,
                drive,
                beam,
                wavelength,
            });
            self.last = Some(key);
        }
        self.solved.as_ref().expect("just solved")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steering_scan_re_solves() {
        let mut s = Setup::default();
        s.cfg.law = Law::Steer {
            theta: 0.2,
            phi: 0.0,
        };
        s.cfg.scan = Scan::Sector { half_angle: 0.3 };
        s.solve();
        let (d, p) = (s.drive_gen, s.solved().drive.clone());
        s.clock.t += 1.0;
        s.solve();
        assert_eq!(s.drive_gen, d + 1);
        assert_ne!(s.solved().drive, p);
    }

    #[test]
    fn generations_track_changes() {
        let mut s = Setup::default();
        s.solve();
        let (g, d) = (s.geometry_gen, s.drive_gen);
        s.solve();
        assert_eq!((s.geometry_gen, s.drive_gen), (g, d));
        s.cfg.law = Law::Flat;
        s.solve();
        assert_eq!((s.geometry_gen, s.drive_gen), (g, d + 1));
        s.cfg.spec.pitch *= 1.1;
        s.solve();
        assert_eq!(s.geometry_gen, g + 1);
        s.cfg.law = Law::Focus {
            at: [0.0, 0.0, 0.1],
        };
        s.cfg.scan = Scan::Circle { radius: 0.02 };
        s.solve();
        let d = s.drive_gen;
        s.clock.t += 0.5;
        s.solve();
        assert_eq!(s.drive_gen, d + 1, "scan moves the target");
    }
}
