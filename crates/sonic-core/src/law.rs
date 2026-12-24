//! Drive laws: amplitude and phase per element.

use std::f64::consts::{PI, TAU};

use crate::{norm, sub, V3};

/// What the array is asked to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Law {
    /// All in phase.
    Flat,
    /// Plane-wave steering; angles in radians.
    Steer { theta: f64, phi: f64 },
    /// All waves arrive in phase there.
    Focus { at: V3 },
    /// Focus with π across the y–z plane.
    ///
    /// Elements on that plane stay silent.
    Twin { at: V3 },
    /// Focus with a phase twist.
    ///
    /// An element on the axis stays silent.
    Vortex { at: V3, charge: i32 },
    /// Focus with π between inside and outside.
    ///
    /// The split balances both parts.
    Bottle { at: V3 },
    /// Two foci shared by a checkerboard.
    TwoFoci { a: V3, b: V3 },
}

/// Per-element drive: amp·cos(ωt + phase).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    /// 0 to 1.
    pub amp: Vec<f64>,
    /// Radians in [0, 2π).
    pub phase: Vec<f64>,
}

/// Amplitude from array centre to edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Taper {
    #[default]
    Uniform,
    /// Raised cosine down to `edge`.
    Cosine { edge: f64 },
    /// Gaussian down to `edge`.
    Gaussian { edge: f64 },
}

fn radius(p: &V3) -> f64 {
    p[0].hypot(p[1])
}

fn reach(elements: &[V3]) -> f64 {
    elements.iter().map(radius).fold(0.0, f64::max)
}

/// Checkerboard side of every element.
///
/// A change of y starts a row.
fn checker(elements: &[V3]) -> Vec<bool> {
    let (mut row, mut col) = (0usize, 0usize);
    elements
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if i > 0 {
                if p[1] == elements[i - 1][1] {
                    col += 1;
                } else {
                    row += 1;
                    col = 0;
                }
            }
            (row + col).is_multiple_of(2)
        })
        .collect()
}

/// Inner elements holding half the pressure.
fn inner_half(elements: &[V3], at: V3) -> Vec<bool> {
    let mut order: Vec<usize> = (0..elements.len()).collect();
    order.sort_by(|&a, &b| radius(&elements[a]).total_cmp(&radius(&elements[b])));
    let share = |i: usize| 1.0 / norm(sub(at, elements[i])).max(1e-9);
    let total: f64 = (0..elements.len()).map(share).sum();
    let same = 1e-6 * reach(elements);
    let (mut sum, mut best, mut cut) = (0.0, total, 0);
    for (n, &i) in order.iter().enumerate() {
        // whole rings only
        if n > 0 && radius(&elements[i]) - radius(&elements[order[n - 1]]) > same {
            let miss = (2.0 * sum - total).abs();
            if miss < best {
                (best, cut) = (miss, n);
            }
        }
        sum += share(i);
    }
    let mut inner = vec![false; elements.len()];
    for &i in &order[..cut] {
        inner[i] = true;
    }
    inner
}

impl Law {
    /// Path each wave must make up, metres.
    pub fn paths(&self, elements: &[V3]) -> Vec<f64> {
        let to = |p: &V3, at: V3| norm(sub(at, *p));
        match *self {
            Law::Flat => vec![0.0; elements.len()],
            Law::Steer { theta, phi } => {
                let (u, v) = (theta.sin() * phi.cos(), theta.sin() * phi.sin());
                elements.iter().map(|p| -(p[0] * u + p[1] * v)).collect()
            }
            Law::Focus { at } | Law::Twin { at } | Law::Vortex { at, .. } | Law::Bottle { at } => {
                elements.iter().map(|p| to(p, at)).collect()
            }
            Law::TwoFoci { a, b } => elements
                .iter()
                .zip(checker(elements))
                .map(|(p, first)| to(p, if first { a } else { b }))
                .collect(),
        }
    }

    /// Amplitude and extra phase beyond focusing.
    pub fn signature(&self, elements: &[V3]) -> Vec<(f64, f64)> {
        let tiny = 1e-9 * reach(elements);
        match *self {
            Law::Twin { .. } => elements
                .iter()
                .map(|p| match p[0] {
                    x if x.abs() <= tiny => (0.0, 0.0),
                    x if x > 0.0 => (1.0, PI),
                    _ => (1.0, 0.0),
                })
                .collect(),
            Law::Vortex { charge, .. } if charge != 0 => elements
                .iter()
                .map(|p| {
                    if radius(p) <= tiny {
                        (0.0, 0.0)
                    } else {
                        (1.0, charge as f64 * p[1].atan2(p[0]))
                    }
                })
                .collect(),
            Law::Bottle { at } => inner_half(elements, at)
                .into_iter()
                .map(|inner| (1.0, if inner { PI } else { 0.0 }))
                .collect(),
            _ => vec![(1.0, 0.0); elements.len()],
        }
    }

    pub fn drive(&self, elements: &[V3], k: f64) -> Drive {
        let (amp, phase) = self
            .paths(elements)
            .into_iter()
            .zip(self.signature(elements))
            .map(|(path, (amp, extra))| (amp, wrap(k * path + extra)))
            .unzip();
        Drive { amp, phase }
    }

    /// True firing delays, seconds, earliest 0.
    ///
    /// For pulses; add `signature` phases separately.
    pub fn delays(&self, elements: &[V3], c: f64) -> Vec<f64> {
        let paths = self.paths(elements);
        let far = paths.iter().copied().fold(f64::MIN, f64::max);
        paths.iter().map(|p| (far - p) / c).collect()
    }

    /// Move the target or steering direction.
    pub fn aimed_at(self, to: V3) -> Self {
        match self {
            Law::Flat => Law::Flat,
            Law::Steer { .. } => Law::Steer {
                theta: to[0].hypot(to[1]).atan2(to[2]),
                phi: to[1].atan2(to[0]),
            },
            Law::Focus { .. } => Law::Focus { at: to },
            Law::Twin { .. } => Law::Twin { at: to },
            Law::Vortex { charge, .. } => Law::Vortex { at: to, charge },
            Law::Bottle { .. } => Law::Bottle { at: to },
            Law::TwoFoci { a, b } => Law::TwoFoci {
                a: to,
                b: [
                    to[0] + b[0] - a[0],
                    to[1] + b[1] - a[1],
                    to[2] + b[2] - a[2],
                ],
            },
        }
    }

    /// Focus point, if any.
    pub fn target(&self) -> Option<V3> {
        match *self {
            Law::Flat | Law::Steer { .. } => None,
            Law::Focus { at } | Law::Twin { at } | Law::Vortex { at, .. } | Law::Bottle { at } => {
                Some(at)
            }
            Law::TwoFoci { a, .. } => Some(a),
        }
    }

    /// Unit vector the beam leaves along.
    pub fn direction(&self) -> V3 {
        match (*self, self.target()) {
            (Law::Steer { theta, phi }, _) => crate::unit(theta, phi),
            (_, Some(t)) if norm(t) > 0.0 => {
                let r = norm(t);
                [t[0] / r, t[1] / r, t[2] / r]
            }
            _ => [0.0, 0.0, 1.0],
        }
    }

    /// Designed to be silent at its target.
    pub fn is_trap(&self) -> bool {
        match self {
            Law::Twin { .. } | Law::Bottle { .. } => true,
            Law::Vortex { charge, .. } => *charge != 0,
            _ => false,
        }
    }
}

/// Into [0, 2π).
fn wrap(p: f64) -> f64 {
    let w = p.rem_euclid(TAU);
    // tiny negatives round up to 2π
    if w < TAU {
        w
    } else {
        0.0
    }
}

/// Small seeded generator (splitmix64).
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Uniform in [0, 1).
    pub fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Mean 0, variance 1.
    pub fn normal(&mut self) -> f64 {
        let r = (-2.0 * (1.0 - self.uniform()).ln()).sqrt();
        r * (TAU * self.uniform()).cos()
    }
}

impl Drive {
    /// Round phases to `steps` per cycle.
    pub fn quantized(mut self, steps: usize) -> Self {
        if steps > 0 {
            let q = TAU / steps as f64;
            for p in &mut self.phase {
                *p = wrap((*p / q).round() % steps as f64 * q);
            }
        }
        self
    }

    /// Scale amplitudes by the taper.
    pub fn tapered(mut self, elements: &[V3], taper: Taper) -> Self {
        let far = reach(elements).max(1e-12);
        for (a, p) in self.amp.iter_mut().zip(elements) {
            let x = radius(p) / far;
            *a *= match taper {
                Taper::Uniform => 1.0,
                Taper::Cosine { edge } => edge + (1.0 - edge) * (0.5 * PI * x).cos().powi(2),
                Taper::Gaussian { edge } => edge.clamp(1e-6, 1.0).powf(x * x),
            };
        }
        self
    }

    /// Switch these elements off.
    pub fn without(mut self, dead: &[usize]) -> Self {
        for &i in dead {
            if let Some(a) = self.amp.get_mut(i) {
                *a = 0.0;
            }
        }
        self
    }

    /// Gaussian errors: phase rad, relative amplitude.
    pub fn perturbed(mut self, phase_sd: f64, amp_sd: f64, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        for (a, p) in self.amp.iter_mut().zip(&mut self.phase) {
            *p = wrap(*p + phase_sd * rng.normal());
            *a *= (1.0 + amp_sd * rng.normal()).max(0.0);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ArraySpec, Layout};

    const AT: V3 = [0.02, -0.01, 0.1];
    const K: f64 = 732.0;

    fn grid() -> Vec<V3> {
        ArraySpec::default().positions()
    }

    fn apart(a: f64, b: f64) -> f64 {
        let d = (a - b).rem_euclid(TAU);
        d.min(TAU - d)
    }

    #[test]
    fn focus_phase_makes_up_the_path() {
        let e = grid();
        let d = Law::Focus { at: AT }.drive(&e, K);
        for (p, ph) in e.iter().zip(&d.phase) {
            let arrives = ph - K * norm(sub(AT, *p));
            assert!(apart(arrives, 0.0) < 1e-9);
            assert!((0.0..TAU).contains(ph));
        }
    }

    #[test]
    fn delays_match_phases() {
        let (e, c) = (grid(), 343.0);
        for law in [
            Law::Focus { at: AT },
            Law::Steer {
                theta: 0.4,
                phi: 1.0,
            },
            Law::TwoFoci {
                a: AT,
                b: [-0.02, 0.0, 0.1],
            },
        ] {
            let t = law.delays(&e, c);
            let d = law.drive(&e, K);
            assert!(t.iter().all(|t| *t >= 0.0));
            assert!(t.contains(&0.0));
            // −ω·delay is the phase, plus a constant
            for i in 1..e.len() {
                let by_time = -K * c * (t[i] - t[0]);
                assert!(apart(by_time, d.phase[i] - d.phase[0]) < 1e-8);
            }
        }
    }

    #[test]
    fn nearest_element_fires_last() {
        let e = grid();
        let t = Law::Focus { at: AT }.delays(&e, 343.0);
        let near = (0..e.len())
            .min_by(|&a, &b| norm(sub(AT, e[a])).total_cmp(&norm(sub(AT, e[b]))))
            .unwrap();
        assert!(t.iter().all(|x| *x <= t[near]));
    }

    #[test]
    fn steering_follows_the_target() {
        let s = Law::Steer {
            theta: 0.0,
            phi: 0.0,
        };
        let Law::Steer { theta, phi } = s.aimed_at([0.1, 0.1, 0.1]) else {
            panic!()
        };
        assert!((theta - 2f64.sqrt().atan()).abs() < 1e-12);
        assert!((phi - PI / 4.0).abs() < 1e-12);
        // no direction: straight ahead
        let Law::Steer { theta, .. } = s.aimed_at([0.0; 3]) else {
            panic!()
        };
        assert_eq!(theta, 0.0);
        let u = s.aimed_at([0.3, 0.0, 0.4]).direction();
        assert!((u[0] - 0.6).abs() < 1e-12 && (u[2] - 0.8).abs() < 1e-12);
    }

    #[test]
    fn rounding_errors_stay_within_half_a_step() {
        let d = Law::Focus { at: AT }.drive(&grid(), K);
        for steps in [2, 3, 8, 10, 16] {
            let q = d.clone().quantized(steps);
            let step = TAU / steps as f64;
            for (a, b) in d.phase.iter().zip(&q.phase) {
                assert!(apart(*a, *b) <= step / 2.0 + 1e-9);
                let m = b / step;
                assert!((m - m.round()).abs() < 1e-9 && m.round() < steps as f64);
            }
        }
        assert_eq!(d.clone().quantized(0), d);
    }

    #[test]
    fn two_foci_interleave_in_both_axes() {
        let e = grid();
        let c = checker(&e);
        let cell = |p: &V3| (((p[0] + p[1]) / 0.01).round() as i64).rem_euclid(2);
        for (p, first) in e.iter().zip(&c) {
            assert_eq!(*first, cell(p) == cell(&e[0]));
        }
        assert_eq!(c.iter().filter(|x| **x).count(), 32);
    }

    #[test]
    fn split_elements_are_silent() {
        let e = Layout::Grid { nx: 5, ny: 5 }.positions(0.01);
        let silent = |l: Law| l.drive(&e, K).amp.iter().filter(|a| **a == 0.0).count();
        assert_eq!(silent(Law::Twin { at: AT }), 5);
        assert_eq!(silent(Law::Vortex { at: AT, charge: 1 }), 1);
        assert_eq!(silent(Law::Focus { at: AT }), 0);
    }

    #[test]
    fn taper_reaches_the_edge_value() {
        let e = Layout::Line { n: 9 }.positions(0.01);
        for t in [Taper::Cosine { edge: 0.3 }, Taper::Gaussian { edge: 0.3 }] {
            let a = Law::Flat.drive(&e, K).tapered(&e, t).amp;
            assert!((a[4] - 1.0).abs() < 1e-12);
            assert!((a[0] - 0.3).abs() < 1e-12 && (a[8] - 0.3).abs() < 1e-12);
            assert!(a[1] > a[0] && a[2] > a[1]);
        }
    }

    #[test]
    fn random_errors_have_the_asked_spread() {
        let n = 20_000;
        let d = Drive {
            amp: vec![0.5; n],
            phase: vec![PI; n],
        };
        let p = d.clone().perturbed(0.3, 0.1, 7);
        let sd = |v: &[f64], m: f64| {
            (v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / n as f64).sqrt()
        };
        assert!((sd(&p.phase, PI) - 0.3).abs() < 0.01);
        assert!((sd(&p.amp, 0.5) - 0.05).abs() < 0.002);
        assert_eq!(p, d.clone().perturbed(0.3, 0.1, 7));
        assert_ne!(p, d.perturbed(0.3, 0.1, 8));
    }
}
