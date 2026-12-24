//! Antenna patterns and uniform linear arrays.
//!
//! Far field, `e^{jωt}`; θ from z.

use crate::turns::nearest;
use crate::waves::{self, pack, Pack, Wave};
use crate::{cos_sin_turns, cos_sin_turns_f32, C64, ETA0};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI, TAU};

/// Direction: θ from z, φ from x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Direction {
    pub theta: f64,
    pub phi: f64,
}

impl Direction {
    pub fn new(theta: f64, phi: f64) -> Self {
        Self { theta, phi }
    }

    /// Unit vector `[x, y, z]`.
    pub fn unit(&self) -> [f64; 3] {
        let s = self.theta.sin();
        [s * self.phi.cos(), s * self.phi.sin(), self.theta.cos()]
    }
}

/// One radiator, its axis along z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Element {
    /// Radiates equally everywhere; an idealisation.
    Isotropic,
    /// Short dipole, uniform current: sin θ.
    Hertzian,
    /// Thin centre-fed dipole, sinusoidal current.
    Dipole { len_wl: f64 },
}

/// Radiation resistance of a thin dipole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resistance {
    /// Referred to the current maximum, ohms.
    pub at_max: f64,
    /// Referred to the feed current.
    ///
    /// `None`: the feed is a current null.
    pub at_feed: Option<f64>,
}

impl Element {
    /// Signed field pattern, not normalized.
    pub fn field(&self, theta: f64) -> f64 {
        self.field_sc(theta.sin().abs(), theta.cos())
    }

    /// Same, from sin θ and cos θ.
    pub fn field_sc(&self, sin: f64, cos: f64) -> f64 {
        match *self {
            Element::Isotropic => 1.0,
            Element::Hertzian => sin,
            Element::Dipole { len_wl } => dipole_field(len_wl, sin, cos),
        }
    }

    /// Electrical length `kL`, for sampling.
    fn bandwidth(&self) -> f64 {
        match *self {
            Element::Dipole { len_wl } => TAU * len_wl,
            _ => 0.0,
        }
    }

    /// `∫ F² sin θ dθ` over 0…π.
    pub fn power_integral(&self) -> f64 {
        let n = nodes_for(self.bandwidth());
        gauss_legendre(n)
            .iter()
            .map(|&(u, w)| w * self.field(u.acos()).powi(2))
            .sum()
    }

    /// Radiation resistance; dipoles only.
    ///
    /// From `P = ½|I|²R`:
    /// `R = (η₀/2π)·∫F²·sin θ·dθ`.
    pub fn resistance(&self) -> Option<Resistance> {
        let Element::Dipole { len_wl } = *self else {
            return None;
        };
        let at_max = ETA0 / TAU * self.power_integral();
        // feed current is I·sin(kL/2)
        let feed = (PI * len_wl).sin().powi(2);
        Some(Resistance {
            at_max,
            at_feed: (feed > 1e-6).then(|| at_max / feed),
        })
    }
}

/// Hertzian dipole: `R ≈ 80π²(ℓ/λ)²`.
pub fn hertzian_resistance(len_wl: f64) -> f64 {
    // exactly (2π/3)·η₀·(ℓ/λ)²
    TAU / 3.0 * ETA0 * len_wl * len_wl
}

/// `[cos(a·cosθ) − cos(a)]/sinθ`, `a = kL/2`.
fn dipole_field(len_wl: f64, s: f64, c: f64) -> f64 {
    if s < 1e-150 {
        // limit on the axis
        return 0.0;
    }
    // 1 ∓ cos θ without cancellation
    let (minus, plus) = if c >= 0.0 {
        (s * s / (1.0 + c), 1.0 + c)
    } else {
        (1.0 - c, s * s / (1.0 - c))
    };
    // a(1 ± cos θ)/2, in turns
    let quarter = 0.25 * len_wl;
    let (_, p) = cos_sin_turns(quarter * plus);
    let (_, m) = cos_sin_turns(quarter * minus);
    2.0 * p * m / s
}

/// Line the elements sit on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrayAxis {
    /// Collinear with the dipoles.
    Z,
    /// Side by side.
    X,
}

impl ArrayAxis {
    /// The point `p` along this axis.
    pub fn along(self, p: f64) -> [f64; 3] {
        match self {
            ArrayAxis::Z => [0.0, 0.0, p],
            ArrayAxis::X => [p, 0.0, 0.0],
        }
    }
}

/// Element amplitudes along the array.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taper {
    Uniform,
    /// Binomial coefficients: no side lobes.
    Binomial,
}

/// Equally spaced elements, progressive phase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinearArray {
    pub n: usize,
    /// Spacing in wavelengths.
    pub spacing_wl: f64,
    /// Phase step α per element, radians.
    pub phase: f64,
    pub axis: ArrayAxis,
    pub taper: Taper,
}

impl LinearArray {
    /// One element: no array at all.
    pub const SINGLE: Self = Self {
        n: 1,
        spacing_wl: 0.5,
        phase: 0.0,
        axis: ArrayAxis::Z,
        taper: Taper::Uniform,
    };

    /// `kd`, radians.
    pub fn kd(&self) -> f64 {
        TAU * self.spacing_wl
    }

    /// Amplitudes; they sum to one.
    pub fn weights(&self) -> Vec<f64> {
        let n = self.n.max(1);
        match self.taper {
            Taper::Uniform => vec![1.0 / n as f64; n],
            Taper::Binomial => {
                let mut w = vec![0.5f64.powi(n as i32 - 1); n];
                // C(n−1, k) by the ratio rule
                for k in 1..n {
                    w[k] = w[k - 1] * (n - k) as f64 / k as f64;
                }
                w
            }
        }
    }

    /// Element positions, centred, in wavelengths.
    pub fn positions(&self) -> impl Iterator<Item = f64> {
        let (n, d) = (self.n.max(1), self.spacing_wl);
        (0..n).map(move |i| (i as f64 - 0.5 * (n - 1) as f64) * d)
    }

    /// `ψ = kd·cos γ + α`.
    pub fn psi(&self, cos_gamma: f64) -> f64 {
        self.kd() * cos_gamma + self.phase
    }

    /// Complex `AF = Σ aₙ·e^{jnψ}`; peak 1.
    pub fn af(&self, psi: f64) -> C64 {
        self.weights()
            .iter()
            .enumerate()
            .map(|(i, w)| C64::from_polar(*w, i as f64 * psi))
            .sum()
    }

    /// `|AF(ψ)|`, closed form.
    pub fn af_mag(&self, psi: f64) -> f64 {
        self.af_real(psi).abs()
    }

    /// AF about the array centre: real.
    ///
    /// ψ folded onto the nearest peak.
    #[inline]
    fn af_real(&self, psi: f64) -> f64 {
        let n = self.n.max(1);
        // ψ/2 in turns
        let x = psi / (2.0 * TAU);
        let x = x - 0.5 * nearest(2.0 * x);
        match self.taper {
            Taper::Uniform => {
                let nf = n as f64;
                let (h, nh) = (TAU * x, TAU * x * nf);
                if nh.abs() < 1e-3 {
                    // series: no 0/0 at the peak
                    1.0 - (nh * nh - h * h) / 6.0
                } else {
                    let (_, top) = cos_sin_turns(nf * x);
                    let (_, low) = cos_sin_turns(x);
                    top / (nf * low)
                }
            }
            Taper::Binomial => cos_sin_turns(x).0.powi(n as i32 - 1),
        }
    }

    /// ψ reached by real angles.
    pub fn visible(&self) -> (f64, f64) {
        (self.phase - self.kd(), self.phase + self.kd())
    }

    /// `cos γ₀ = −α/kd`, when real.
    ///
    /// Lobe m = 0; see `lobe_near`.
    pub fn beam_cos(&self) -> Option<f64> {
        let c = -self.phase / self.kd();
        (c.abs() <= 1.0 + 1e-12).then(|| c.clamp(-1.0, 1.0))
    }

    /// α that steers the beam to γ₀.
    ///
    /// Wrapped into (−π, π].
    pub fn phase_for(&self, gamma: f64) -> f64 {
        wrap_pi(-self.kd() * gamma.cos())
    }

    /// `(m, cos γ)` of each full-height lobe.
    ///
    /// ψ = 2πm inside the visible region.
    pub fn lobes(&self) -> Vec<(i32, f64)> {
        let (lo, hi) = self.visible();
        let slack = 1e-9;
        let first = ((lo - slack) / TAU).ceil() as i32;
        let last = ((hi + slack) / TAU).floor() as i32;
        (first..=last)
            .map(|m| {
                let c = (TAU * m as f64 - self.phase) / self.kd();
                (m, c.clamp(-1.0, 1.0))
            })
            .collect()
    }

    /// The full-height lobe nearest to γ.
    ///
    /// A wrapped α may name another:
    /// `cos γ₀ = (2πm − α)/kd`.
    pub fn lobe_near(&self, gamma: f64) -> Option<(i32, f64)> {
        let off = |l: &(i32, f64)| (l.1.acos() - gamma).abs();
        self.lobes()
            .into_iter()
            .min_by(|a, b| off(a).total_cmp(&off(b)))
    }

    /// More than one full-height lobe.
    pub fn has_grating_lobes(&self) -> bool {
        self.n > 1 && self.lobes().len() > 1
    }

    /// Largest spacing free of grating lobes.
    ///
    /// Beam at γ₀: `d/λ < 1/(1+|cos γ₀|)`.
    pub fn grating_free_spacing(&self) -> Option<f64> {
        self.beam_cos().map(spacing_limit)
    }
}

/// Largest `d/λ` without grating lobes.
pub fn spacing_limit(cos_gamma: f64) -> f64 {
    1.0 / (1.0 + cos_gamma.abs())
}

/// Wrap an angle into (−π, π].
pub fn wrap_pi(a: f64) -> f64 {
    let w = a.rem_euclid(TAU);
    if w > PI {
        w - TAU
    } else {
        w
    }
}

/// How a pattern repeats in space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symmetry {
    /// The same in every direction.
    Sphere,
    /// Independent of φ.
    AboutZ,
    /// Depends only on the angle from x.
    AboutX,
    None,
}

/// A plane cut through the pattern.
///
/// The cut angle `t` runs one turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cut {
    /// Contains z: θ = t at `phi`.
    ///
    /// Past 180°: continues at `phi + π`.
    Elevation { phi: f64 },
    /// Constant θ, φ = t.
    Conical { theta: f64 },
}

impl Cut {
    /// The x–y plane.
    pub const AZIMUTH: Self = Cut::Conical { theta: FRAC_PI_2 };

    pub fn direction(&self, t: f64) -> Direction {
        match *self {
            Cut::Elevation { phi } => {
                let t = t.rem_euclid(TAU);
                if t <= PI {
                    Direction::new(t, phi)
                } else {
                    Direction::new(TAU - t, phi + PI)
                }
            }
            Cut::Conical { theta } => Direction::new(theta, t),
        }
    }
}

/// The lobe next to the main beam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SideLobe {
    /// Cut angle of its peak.
    pub angle: f64,
    /// Field ratio to the cut's peak.
    pub level: f64,
}

/// What one cut of the pattern shows.
#[derive(Clone, Debug, PartialEq)]
pub struct CutReport {
    /// Field at `t = 2πk/len`, not normalized.
    pub values: Vec<f64>,
    pub peak_angle: f64,
    pub peak: f64,
    /// Half-power angles either side of the peak.
    ///
    /// Unwrapped: `lo < peak_angle < hi`.
    pub half_power: Option<(f64, f64)>,
    pub side_lobe: Option<SideLobe>,
    /// Cut angles of the nulls.
    pub nulls: Vec<f64>,
}

impl CutReport {
    /// Half-power beamwidth, radians.
    pub fn hpbw(&self) -> Option<f64> {
        self.half_power.map(|(lo, hi)| hi - lo)
    }

    /// Side-lobe level in dB, negative.
    pub fn side_lobe_db(&self) -> Option<f64> {
        self.side_lobe.map(|s| 20.0 * s.level.log10())
    }
}

/// Totals over the whole sphere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radiation {
    /// Largest field value, not normalized.
    pub peak: f64,
    /// Where that maximum is.
    pub beam: Direction,
    /// `∮ F² dΩ`.
    pub integral: f64,
}

impl Radiation {
    /// `D = 4π·U_max / ∮U dΩ`.
    pub fn directivity(&self) -> f64 {
        4.0 * PI * self.peak * self.peak / self.integral
    }

    pub fn dbi(&self) -> f64 {
        10.0 * self.directivity().log10()
    }

    /// Directive gain of a field value.
    pub fn gain(&self, field: f64) -> f64 {
        4.0 * PI * field * field / self.integral
    }

    /// Effective area `λ²D/4π`, in λ².
    pub fn area_wl2(&self) -> f64 {
        self.directivity() / (4.0 * PI)
    }
}

/// Elements of one kind in a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Antenna {
    pub element: Element,
    pub array: LinearArray,
}

impl Antenna {
    /// A single element.
    pub fn single(element: Element) -> Self {
        Self {
            element,
            array: LinearArray::SINGLE,
        }
    }

    /// Cosine of the angle from the axis.
    pub fn cos_gamma(&self, d: Direction) -> f64 {
        match self.array.axis {
            ArrayAxis::Z => d.theta.cos(),
            ArrayAxis::X => d.theta.sin() * d.phi.cos(),
        }
    }

    /// ψ seen in a direction.
    pub fn psi(&self, d: Direction) -> f64 {
        self.array.psi(self.cos_gamma(d))
    }

    /// Field magnitude: element pattern × |AF|.
    pub fn pattern(&self, d: Direction) -> f64 {
        let (s, c) = d.theta.sin_cos();
        let along = match self.array.axis {
            ArrayAxis::X if self.array.n > 1 => s * d.phi.cos(),
            _ => c,
        };
        self.level(s.abs(), c, along)
    }

    /// Same along a unit vector; no trigonometry.
    pub fn pattern_unit(&self, u: [f64; 3]) -> f64 {
        let along = match self.array.axis {
            ArrayAxis::Z => u[2],
            ArrayAxis::X => u[0],
        };
        self.level((u[0] * u[0] + u[1] * u[1]).sqrt(), u[2], along)
    }

    /// `|F·AF|` from sines and cosines.
    #[inline]
    fn level(&self, sin: f64, cos: f64, along: f64) -> f64 {
        (self.element.field_sc(sin, cos) * self.factor(along)).abs()
    }

    /// Signed AF; 1 without an array.
    #[inline]
    fn factor(&self, along: f64) -> f64 {
        if self.array.n > 1 {
            self.array.af_real(self.array.psi(along))
        } else {
            1.0
        }
    }

    pub fn symmetry(&self) -> Symmetry {
        let lone = self.array.n <= 1;
        match (self.element, self.array.axis) {
            (Element::Isotropic, _) if lone => Symmetry::Sphere,
            (_, _) if lone => Symmetry::AboutZ,
            (_, ArrayAxis::Z) => Symmetry::AboutZ,
            (Element::Isotropic, ArrayAxis::X) => Symmetry::AboutX,
            _ => Symmetry::None,
        }
    }

    /// Fastest variation of the array factor.
    fn array_bandwidth(&self) -> f64 {
        if self.array.n <= 1 {
            0.0
        } else {
            (self.array.n - 1) as f64 * self.array.kd()
        }
    }

    /// Integrate over the sphere; find the peak.
    ///
    /// Gauss–Legendre in cos γ, uniform around.
    /// |AF| is constant on each ring.
    pub fn radiation(&self) -> Radiation {
        let equator = Direction::new(FRAC_PI_2, 0.0);
        let sym = self.symmetry();
        if sym == Symmetry::Sphere {
            return Radiation {
                peak: 1.0,
                beam: equator,
                integral: 4.0 * PI,
            };
        }
        let we = self.element.bandwidth();
        let rule = gauss_legendre(nodes_for(self.array_bandwidth() + we));
        let round = sym == Symmetry::None;
        let around = Ring::new(self.element, if round { nodes_for(we) } else { 0 });
        // best field on a ring, and where
        let best = |s: f64, c: f64| match sym {
            Symmetry::AboutZ => (self.level(s, c, c), c),
            _ => {
                let (f, cos) = around.top(s);
                (f * self.array.af_mag(self.array.psi(c)), cos)
            }
        };
        let mut integral = 0.0;
        let mut vals = Vec::with_capacity(rule.len());
        for &(u, w) in &rule {
            let s = (1.0 - u * u).sqrt();
            vals.push(best(s, u).0);
            let power = match sym {
                Symmetry::AboutZ => self.level(s, u, u).powi(2),
                _ => around.mean_square(s) * self.array.af_mag(self.array.psi(u)).powi(2),
            };
            integral += TAU * w * power;
        }
        let (peak, beam) = self.main_beam(&rule, &vals, &best);
        Radiation {
            peak,
            beam: beam.unwrap_or(equator),
            integral,
        }
    }

    /// Refine the grid maxima; pick the beam.
    fn main_beam(
        &self,
        rule: &[(f64, f64)],
        vals: &[f64],
        best: &dyn Fn(f64, f64) -> (f64, f64),
    ) -> (f64, Option<Direction>) {
        let na = vals.len();
        let high = vals.iter().cloned().fold(0.0, f64::max);
        let f = |a: f64| best(a.sin(), a.cos()).0;
        // poles, equator, AF lobes: exact angles
        let mut marks = vec![0.0, FRAC_PI_2, PI];
        if self.array.n > 1 {
            marks.extend(self.array.lobes().iter().map(|l| l.1.acos()));
        }
        let mut found: Vec<(f64, Direction)> = Vec::new();
        for i in 0..na {
            let v = vals[i];
            let top = (i == 0 || v >= vals[i - 1]) && (i + 1 == na || v >= vals[i + 1]);
            // a true peak samples above half
            if !top || v < 0.5 * high {
                continue;
            }
            // nodes run from +axis to −axis
            let lo = if i > 0 { rule[i - 1].0.acos() } else { 0.0 };
            let hi = if i + 1 < na { rule[i + 1].0.acos() } else { PI };
            let (a, v) = polish(f, lo, hi, &marks);
            let (s, c) = a.sin_cos();
            let cos = best(s, c).1;
            let d = match (self.array.axis, self.array.n > 1) {
                (ArrayAxis::X, true) => {
                    // x is cos γ here
                    let y = (s * s - cos * cos).max(0.0).sqrt();
                    Direction::new(cos.acos(), y.atan2(c))
                }
                _ => Direction::new(a, 0.0),
            };
            found.push((v, d));
        }
        let peak = found.iter().map(|f| f.0).fold(0.0, f64::max);
        // equal lobes: nearest the equator wins
        let rank = |d: &Direction| ((d.theta - FRAC_PI_2).abs() * 1e6).round() + d.phi;
        let beam = found
            .iter()
            .filter(|f| f.0 >= peak * (1.0 - 1e-9))
            .map(|f| f.1)
            .min_by(|a, b| rank(a).total_cmp(&rank(b)));
        (peak, beam)
    }

    /// Samples for a cut: enough per lobe.
    fn cut_samples(&self) -> usize {
        let lobes = self.array.n as f64 * self.array.kd() / PI + 2.0 * self.element.bandwidth();
        360 * (lobes / 12.0).ceil().clamp(2.0, 20.0) as usize
    }

    /// Peak, beamwidth, side lobe and nulls.
    ///
    /// `floor`: fields below it count as nulls.
    pub fn cut(&self, cut: &Cut, floor: f64) -> CutReport {
        let m = self.cut_samples();
        let step = TAU / m as f64;
        let along_x = self.array.n > 1 && self.array.axis == ArrayAxis::X;
        // signed field at t in turns
        let at: Box<dyn Fn(f64) -> f64> = match *cut {
            Cut::Elevation { phi } => {
                let cp = phi.cos();
                Box::new(move |x| {
                    // past 180° φ turns: s < 0
                    let (c, s) = cos_sin_turns(x);
                    let along = if along_x { s * cp } else { c };
                    self.element.field_sc(s.abs(), c) * self.factor(along)
                })
            }
            Cut::Conical { theta } => {
                let (st, ct) = theta.sin_cos();
                let e = self.element.field_sc(st, ct);
                Box::new(move |x| {
                    let (c, _) = cos_sin_turns(x);
                    e * self.factor(if along_x { st * c } else { ct })
                })
            }
        };
        let g = |t: f64| at(t / TAU);
        let f = |t: f64| g(t).abs();
        // mirrored about the equator, or zero
        let twin = match cut {
            Cut::Elevation { .. } if along_x => m / 2,
            _ => m,
        };
        let mut signed = vec![0.0; m];
        for k in 0..m {
            let j = (twin + m - k) % m;
            signed[k] = if j < k {
                signed[j]
            } else {
                at(k as f64 / m as f64)
            };
        }
        let values: Vec<f64> = signed.iter().map(|v| v.abs()).collect();
        // circular access by signed index
        let v = |k: i64| values[k.rem_euclid(m as i64) as usize];
        let ang = |k: i64| k as f64 * step;
        // first of (nearly) equal maxima
        let top = values.iter().cloned().fold(0.0, f64::max) * (1.0 - 1e-9);
        let mut k0 = values.iter().position(|v| *v >= top).unwrap_or(0) as i64;
        // flat tops: climb the last steps
        while let Some(k) = [k0 + 1, k0 - 1].into_iter().find(|k| v(*k) > v(k0)) {
            k0 = k;
        }
        // a flat top keeps its grid angle
        let (peak_angle, peak) = polish(f, ang(k0 - 1), ang(k0 + 1), &[ang(k0)]);
        if peak <= floor {
            // the whole cut is a null
            return CutReport {
                values,
                peak_angle,
                peak,
                half_power: None,
                side_lobe: None,
                nulls: Vec::new(),
            };
        }
        let half = peak * FRAC_1_SQRT_2;
        let cross = |dir: i64| -> Option<f64> {
            (1..m as i64).find(|j| v(k0 + dir * j) < half).map(|j| {
                let inner = if j == 1 {
                    peak_angle
                } else {
                    ang(k0 + dir * (j - 1))
                };
                zero(|t| f(t) - half, inner, ang(k0 + dir * j))
            })
        };
        let half_power = cross(-1).zip(cross(1));
        let tol = 1e-12 * peak;
        let neighbour = |dir: i64| -> Option<SideLobe> {
            let m = m as i64;
            // down to the first minimum
            let dip = (1..m).find(|j| v(k0 + dir * (j + 1)) > v(k0 + dir * j) + tol)?;
            // then up to the next maximum
            let top = (dip + 1..m + dip).find(|j| v(k0 + dir * (j + 1)) < v(k0 + dir * j))?;
            let (a, b) = (ang(k0 + dir * (top - 1)), ang(k0 + dir * (top + 1)));
            let (angle, level) = golden_max(f, a.min(b), a.max(b), 1e-9);
            // equal height: another main lobe
            (level < peak * (1.0 - 1e-9)).then(|| SideLobe {
                angle: angle.rem_euclid(TAU),
                level: level / peak,
            })
        };
        let side_lobe = match (neighbour(-1), neighbour(1)) {
            (Some(a), Some(b)) => Some(if a.level >= b.level { a } else { b }),
            (a, b) => a.or(b),
        };
        let mut nulls = Vec::new();
        for k in 0..m as i64 {
            if v(k) < v(k - 1) && v(k) <= v(k + 1) && v(k) < 0.2 * peak {
                let sign = |k: i64| signed[k.rem_euclid(m as i64) as usize];
                let t = if v(k) == 0.0 {
                    ang(k)
                } else if sign(k - 1) * sign(k + 1) < 0.0 {
                    zero(g, ang(k - 1), ang(k + 1))
                } else {
                    // touches zero, or misses it
                    golden_max(|t| -f(t), ang(k - 1), ang(k + 1), 0.0).0
                };
                if f(t) <= floor {
                    // a hair under 2π is 0
                    let t = t.rem_euclid(TAU);
                    nulls.push(if TAU - t < 1e-7 { 0.0 } else { t });
                }
            }
        }
        nulls.sort_by(f64::total_cmp);
        CutReport {
            values,
            peak_angle,
            peak,
            half_power,
            side_lobe,
            nulls,
        }
    }

    /// Point sources of the scalar wave model.
    pub fn sources(&self) -> Sources {
        let arr = &self.array;
        let items: Vec<Wave> = arr
            .weights()
            .into_iter()
            .zip(arr.positions())
            .enumerate()
            .map(|(i, (w, p))| Wave {
                at: arr.axis.along(p),
                coef: C64::from_polar(w, i as f64 * arr.phase),
            })
            .collect();
        Sources {
            element: self.element,
            waves: pack(&items),
            items,
        }
    }
}

/// Spherical waves, one per element.
///
/// A scalar model, not a near-field solution.
#[derive(Clone, Debug)]
pub struct Sources {
    element: Element,
    /// Positions in wavelengths.
    items: Vec<Wave>,
    /// The same, packed.
    waves: Pack,
}

/// Below this sin θ: series for F.
const NEAR_POLE: f64 = 1e-4;

impl Sources {
    /// Element positions `[x, y, z]`, in wavelengths.
    pub fn positions(&self) -> impl Iterator<Item = [f64; 3]> + '_ {
        self.items.iter().map(|w| w.at)
    }

    /// `Σ aₙ·g(θₙ)·e^{j(nα − kRₙ)}/Rₙ`.
    ///
    /// The point is in wavelengths.
    pub fn phasor(&self, at: [f64; 3]) -> C64 {
        match self.element {
            Element::Isotropic => waves::scalar(&self.waves, at, 1.0, |_, _| 1.0),
            Element::Hertzian => waves::scalar(&self.waves, at, 1.0, |sin, _| sin),
            Element::Dipole { len_wl } => {
                // one cosine less than `dipole_field`
                let half = 0.5 * len_wl;
                let (ca, sa) = cos_sin_turns(half);
                let slope = 0.5 * PI * len_wl * sa;
                waves::scalar(&self.waves, at, 1.0, |sin, cos| {
                    let f = (cos_sin_turns(half * cos).0 - ca) / sin;
                    if sin > NEAR_POLE {
                        f
                    } else {
                        slope * sin
                    }
                })
            }
        }
    }

    /// `phasor` along a row, for pictures.
    ///
    /// Points `start + i·step`; `f32`, error ~1e-4.
    pub fn fill_row(&self, start: [f64; 3], step: [f64; 3], re: &mut [f32], im: &mut [f32]) {
        let flat = start[2] == 0.0 && step[2] == 0.0;
        match self.element {
            // equator: every element pattern is constant
            e if flat && self.items.iter().all(|w| w.at[2] == 0.0) => {
                let g = e.field_sc(1.0, 0.0) as f32;
                self.row(start, step, re, im, |_, _| g);
            }
            Element::Isotropic => self.row(start, step, re, im, |_, _| 1.0),
            Element::Hertzian => self.row(start, step, re, im, |sin, _| sin),
            Element::Dipole { len_wl } => {
                let half = 0.5 * len_wl as f32;
                let (ca, _) = cos_sin_turns_f32(half);
                self.row(start, step, re, im, |sin, cos| {
                    // soft 1/sin θ: F → 0 there
                    (cos_sin_turns_f32(half * cos).0 - ca) * sin / (sin * sin + 1e-6)
                });
            }
        }
    }

    #[inline(always)]
    fn row(
        &self,
        start: [f64; 3],
        step: [f64; 3],
        re: &mut [f32],
        im: &mut [f32],
        pattern: impl Fn(f32, f32) -> f32,
    ) {
        // plain indexing and equal lengths: loop vectorises
        let n = re.len().min(im.len());
        let (re, im) = (&mut re[..n], &mut im[..n]);
        re.fill(0.0);
        im.fill(0.0);
        let s = step.map(|v| v as f32);
        for w in &self.items {
            let o = [0, 1, 2].map(|k| (start[k] - w.at[k]) as f32);
            let (wr, wi) = (w.coef.re as f32, w.coef.im as f32);
            for i in 0..n {
                let t = i as i32 as f32;
                let d = [o[0] + t * s[0], o[1] + t * s[1], o[2] + t * s[2]];
                let across = d[0] * d[0] + d[1] * d[1];
                // a call to max() stops vectorising
                let r = (across + d[2] * d[2] + 1e-12).sqrt();
                let inv = 1.0 / r;
                let g = inv * pattern(across.sqrt() * inv, d[2] * inv);
                let (c, s) = cos_sin_turns_f32(r);
                re[i] += g * (wr * c + wi * s);
                im[i] += g * (wi * c - wr * s);
            }
        }
    }
}

/// Node count for an oscillation `e^{jωu}`.
///
/// Measured need for 1e-13: `ω/2 + 5∛ω`.
fn nodes_for(omega: f64) -> usize {
    (0.5 * omega + 5.0 * omega.cbrt()).ceil() as usize + 8
}

/// Gauss–Legendre nodes and weights on [−1, 1].
///
/// Nodes in falling order.
pub fn gauss_legendre(n: usize) -> Vec<(f64, f64)> {
    let n = n.max(1);
    let nf = n as f64;
    let mut rule = vec![(0.0, 0.0); n];
    // Bonnet's recursion, a = 2 − 1/k
    let steps: Vec<f64> = (1..=n).map(|k| 2.0 - 1.0 / k as f64).collect();
    // mirror the other half
    for i in 0..n.div_ceil(2) {
        // Tricomi's guess, then Halley's method
        let t = PI * (i as f64 + 0.75) / (nf + 0.5);
        let mut x = t.cos() * (1.0 - (nf - 1.0) / (8.0 * nf * nf * nf));
        let mut dp = 1.0;
        for _ in 0..20 {
            let (mut p0, mut p1) = (0.0, 1.0);
            for a in &steps {
                (p0, p1) = (p1, a * x * p1 - (a - 1.0) * p0);
            }
            let y2 = 1.0 - x * x;
            dp = nf * (p0 - x * p1) / y2;
            // Legendre's equation gives P″
            let ddp = (2.0 * x * dp - nf * (nf + 1.0) * p1) / y2;
            let dx = p1 / dp;
            let dx = dx * (1.0 + 0.5 * dx * ddp / dp);
            x -= dx;
            dp -= dx * ddp;
            if dx.abs() * nf < 1e-9 * y2.sqrt() {
                break;
            }
        }
        if 2 * i + 1 == n {
            x = 0.0;
        }
        let w = 2.0 / ((1.0 - x * x) * dp * dp);
        rule[i] = (x, w);
        rule[n - 1 - i] = (-x, w);
    }
    rule
}

/// Element field around the array axis.
///
/// `cosθ = sinγ·sinβ` on ring γ.
struct Ring {
    element: Element,
    /// sin β over an open quarter turn.
    sines: Vec<f64>,
    /// Lobes `(cos θ, |F|)`, equator first.
    lobes: Vec<(f64, f64)>,
}

impl Ring {
    /// `nodes`: per half turn; 0 for none.
    fn new(element: Element, nodes: usize) -> Self {
        let quarter = nodes.div_ceil(2);
        let sines = (1..quarter)
            .map(|j| cos_sin_turns(0.25 * j as f64 / quarter as f64).1)
            .collect();
        let f = |c: f64| element.field_sc((1.0 - c * c).max(0.0).sqrt(), c).abs();
        let mut lobes = vec![(0.0, f(0.0))];
        if let Element::Dipole { len_wl } = element {
            let n = 32 + (16.0 * len_wl) as usize;
            let v: Vec<f64> = (0..=n).map(|k| f(k as f64 / n as f64)).collect();
            for k in 1..n {
                if v[k] >= v[k - 1] && v[k] > v[k + 1] {
                    let (lo, hi) = ((k - 1) as f64, (k + 1) as f64);
                    lobes.push(golden_max(f, lo / n as f64, hi / n as f64, 1e-9));
                }
            }
        }
        Self {
            element,
            sines,
            lobes,
        }
    }

    fn field(&self, cos: f64) -> f64 {
        self.element
            .field_sc((1.0 - cos * cos).max(0.0).sqrt(), cos)
            .abs()
    }

    /// Largest |F| on a ring, where.
    fn top(&self, sin_gamma: f64) -> (f64, f64) {
        let mut top = (self.lobes[0].1, 0.0);
        let edge = (sin_gamma, self.field(sin_gamma));
        for (c, f) in self.lobes[1..].iter().chain([&edge]) {
            if *c <= sin_gamma && *f > top.0 {
                top = (*f, *c);
            }
        }
        top
    }

    /// Mean of F² around a ring.
    fn mean_square(&self, sin_gamma: f64) -> f64 {
        if self.element == Element::Isotropic {
            return 1.0;
        }
        let sq = |c: f64| self.field(c).powi(2);
        // four equal quarters share their ends
        let inner: f64 = self.sines.iter().map(|s| sq(sin_gamma * s)).sum();
        let ends = 0.5 * (sq(0.0) + sq(sin_gamma));
        (ends + inner) / (self.sines.len() + 1) as f64
    }
}

/// Golden search; exact angles win ties.
///
/// A flat top hides its true centre.
fn polish(f: impl Fn(f64) -> f64, lo: f64, hi: f64, marks: &[f64]) -> (f64, f64) {
    let mut top = golden_max(&f, lo, hi, 1e-9);
    for m in marks.iter().filter(|m| (lo..=hi).contains(*m)) {
        let v = f(*m);
        if v >= top.1 * (1.0 - 1e-14) {
            top = (*m, v.max(top.1));
        }
    }
    top
}

/// Maximum of a one-peak function.
///
/// Smooth peaks need no `tol` below 1e-9.
fn golden_max(f: impl Fn(f64) -> f64, mut a: f64, mut b: f64, tol: f64) -> (f64, f64) {
    const R: f64 = 0.618_033_988_749_894_9;
    let (mut x1, mut x2) = (b - R * (b - a), a + R * (b - a));
    let (mut f1, mut f2) = (f(x1), f(x2));
    for _ in 0..64 {
        if b - a < tol {
            break;
        }
        if f1 < f2 {
            a = x1;
            x1 = x2;
            f1 = f2;
            x2 = a + R * (b - a);
            f2 = f(x2);
        } else {
            b = x2;
            x2 = x1;
            f2 = f1;
            x1 = b - R * (b - a);
            f1 = f(x1);
        }
    }
    // ends may hold the maximum
    let mut best = (0.5 * (a + b), f(0.5 * (a + b)));
    for x in [a, b] {
        let y = f(x);
        if y > best.1 {
            best = (x, y);
        }
    }
    best
}

/// Root between ends of opposite sign.
///
/// False position, Illinois variant.
fn zero(f: impl Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    let (mut fa, mut fb) = (f(a), f(b));
    for _ in 0..60 {
        if fb == fa {
            break;
        }
        let c = b - fb * (b - a) / (fb - fa);
        let fc = f(c);
        let moved = (c - b).abs();
        if fc * fb < 0.0 {
            (a, fa) = (b, fb);
        } else {
            // stuck end: halve its weight
            fa *= 0.5;
        }
        (b, fb) = (c, fc);
        if fc == 0.0 || moved < 1e-14 {
            break;
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEG: f64 = PI / 180.0;

    fn near(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    /// Angles equal modulo a turn.
    fn same_angle(a: f64, b: f64, tol: f64) -> bool {
        wrap_pi(a - b).abs() <= tol
    }

    fn array(n: usize, spacing_wl: f64, phase_deg: f64, axis: ArrayAxis) -> LinearArray {
        LinearArray {
            n,
            spacing_wl,
            phase: phase_deg * DEG,
            axis,
            taper: Taper::Uniform,
        }
    }

    fn iso(n: usize, spacing_wl: f64, phase_deg: f64, axis: ArrayAxis) -> Antenna {
        Antenna {
            element: Element::Isotropic,
            array: array(n, spacing_wl, phase_deg, axis),
        }
    }

    fn elevation(a: &Antenna) -> CutReport {
        a.cut(&Cut::Elevation { phi: 0.0 }, 1e-9)
    }

    /// Simpson reference, independent of the solver.
    fn simpson(f: impl Fn(f64) -> f64, a: f64, b: f64, n: usize) -> f64 {
        let h = (b - a) / n as f64;
        let mut s = f(a) + f(b);
        for i in 1..n {
            s += if i % 2 == 1 { 4.0 } else { 2.0 } * f(a + i as f64 * h);
        }
        s * h / 3.0
    }

    /// Textbook form, with its 0/0 on axis.
    fn dipole_plain(len_wl: f64, theta: f64) -> f64 {
        let a = PI * len_wl;
        ((a * theta.cos()).cos() - a.cos()) / theta.sin()
    }

    #[test]
    fn quadrature_is_exact_for_polynomials() {
        let rule = gauss_legendre(5);
        let sum = |p: i32| rule.iter().map(|(x, w)| w * x.powi(p)).sum::<f64>();
        assert!(near(sum(0), 2.0, 1e-14));
        assert!(near(sum(8), 2.0 / 9.0, 1e-14));
        assert!(near(sum(3), 0.0, 1e-14));
        assert!(near(gauss_legendre(1)[0].1, 2.0, 1e-14));
    }

    #[test]
    fn dipole_pattern_matches_textbook_form() {
        for len in [0.1, 0.5, 1.0, 1.25, 1.5, 2.7] {
            for k in 1..90 {
                let t = k as f64 * 2.0 * DEG;
                let want = dipole_plain(len, t);
                let got = Element::Dipole { len_wl: len }.field(t);
                assert!(near(got, want, 1e-12 * (1.0 + want.abs())));
            }
            // axis limit, both ends
            let e = Element::Dipole { len_wl: len };
            assert_eq!(e.field(0.0), 0.0);
            assert!(e.field(PI).abs() < 1e-15);
            assert!(e.field(1e-7).abs() < 1e-6);
        }
    }

    #[test]
    fn hertzian_dipole() {
        let a = Antenna::single(Element::Hertzian);
        let r = a.radiation();
        assert!(near(r.directivity(), 1.5, 1e-12));
        assert!(near(r.dbi(), 1.760_912_590_6, 1e-9));
        assert!(near(r.beam.theta, 90.0 * DEG, 1e-6));
        let cut = elevation(&a);
        assert!(near(cut.hpbw().unwrap(), 90.0 * DEG, 1e-9));
        assert!(near(cut.peak_angle, 90.0 * DEG, 1e-6));
        assert_eq!(cut.side_lobe, None);
        // nulls on the axis, both ways
        assert_eq!(cut.nulls.len(), 2);
        assert!(cut.nulls.iter().any(|t| same_angle(*t, 0.0, 1e-6)));
        assert!(cut.nulls.iter().any(|t| same_angle(*t, PI, 1e-6)));
        // omnidirectional in azimuth
        let az = a.cut(&Cut::AZIMUTH, 1e-9);
        assert_eq!(az.half_power, None);
        assert!(az.nulls.is_empty());
        // 80π² with η₀ = 120π
        let want = 80.0 * PI * PI * 0.01 * 0.01;
        assert!(near(hertzian_resistance(0.01), want, 1e-3 * want));
        assert!(near(r.area_wl2(), 3.0 / (8.0 * PI), 1e-12));
    }

    #[test]
    fn half_wave_dipole() {
        let e = Element::Dipole { len_wl: 0.5 };
        let a = Antenna::single(e);
        let r = a.radiation();
        // ∫cos²(π/2·cos θ)/sin θ dθ = 1.21883
        let i = simpson(
            |t| dipole_plain(0.5, t).powi(2) * t.sin(),
            1e-9,
            PI - 1e-9,
            4000,
        );
        assert!(near(i, 1.218_826_7, 1e-6));
        assert!(near(e.power_integral(), i, 1e-9));
        assert!(near(r.directivity(), 2.0 / i, 1e-9));
        assert!(near(r.directivity(), 1.641, 5e-4));
        assert!(near(r.dbi(), 2.15, 5e-3));
        let res = e.resistance().unwrap();
        assert!(near(res.at_max, ETA0 / TAU * i, 1e-7));
        assert!(near(res.at_max, 73.1, 0.05));
        assert!(near(res.at_feed.unwrap(), res.at_max, 1e-9));
        let cut = elevation(&a);
        assert!(near(cut.hpbw().unwrap() / DEG, 78.08, 0.005));
        assert_eq!(cut.side_lobe, None);
    }

    #[test]
    fn full_wave_dipole() {
        let e = Element::Dipole { len_wl: 1.0 };
        let a = Antenna::single(e);
        let r = a.radiation();
        let i = simpson(
            |t| dipole_plain(1.0, t).powi(2) * t.sin(),
            1e-9,
            PI - 1e-9,
            4000,
        );
        assert!(near(r.peak, 2.0, 1e-12));
        assert!(near(r.directivity(), 8.0 / i, 1e-8));
        assert!(near(r.directivity(), 2.41, 2e-3));
        let res = e.resistance().unwrap();
        assert!(near(res.at_max, 199.0, 0.1));
        // feed at a current null
        assert_eq!(res.at_feed, None);
        assert!(near(elevation(&a).hpbw().unwrap() / DEG, 47.84, 0.005));
    }

    #[test]
    fn long_dipole_has_side_lobes() {
        let e = Element::Dipole { len_wl: 1.5 };
        let a = Antenna::single(e);
        let r = a.radiation();
        // main lobes tilt off broadside
        let tilt = r.beam.theta.min(PI - r.beam.theta);
        assert!(near(tilt / DEG, 42.56, 0.01));
        assert!(near(r.peak, 1.399_005, 1e-6));
        assert!(near(r.directivity(), 2.2263, 1e-4));
        let cut = elevation(&a);
        // broadside lobe: F = 1
        let side = cut.side_lobe.unwrap();
        assert!(near(side.level, 1.0 / 1.399_005, 1e-6));
        assert!(near(e.resistance().unwrap().at_max, 105.42, 0.01));
        // 1.25 λ: feed current is I/√2
        let res = Element::Dipole { len_wl: 1.25 }.resistance().unwrap();
        assert!(near(res.at_feed.unwrap(), 2.0 * res.at_max, 1e-9));
    }

    #[test]
    fn short_dipole_tends_to_the_triangular_value() {
        // 20π²(L/λ)² at the feed
        let res = Element::Dipole { len_wl: 0.05 }.resistance().unwrap();
        let want = 20.0 * PI * PI * 0.05 * 0.05;
        assert!(near(res.at_feed.unwrap(), want, 0.005 * want));
        let d = Antenna::single(Element::Dipole { len_wl: 0.05 })
            .radiation()
            .directivity();
        assert!(near(d, 1.5, 2e-3));
    }

    #[test]
    fn isotropic_source() {
        let a = Antenna::single(Element::Isotropic);
        assert_eq!(a.symmetry(), Symmetry::Sphere);
        let r = a.radiation();
        assert!(near(r.directivity(), 1.0, 1e-13));
        assert!(near(r.integral, 4.0 * PI, 1e-12));
        let cut = elevation(&a);
        assert_eq!(cut.half_power, None);
        assert_eq!(cut.side_lobe, None);
        assert!(cut.nulls.is_empty());
    }

    #[test]
    fn broadside_half_wave_spacing_gives_d_equal_n() {
        for n in [1, 2, 3, 5, 8, 16, 32] {
            for axis in [ArrayAxis::Z, ArrayAxis::X] {
                let d = iso(n, 0.5, 0.0, axis).radiation().directivity();
                assert!(near(d, n as f64, 1e-9 * n as f64), "{n} {axis:?} {d}");
            }
        }
    }

    #[test]
    fn directivity_does_not_depend_on_the_axis() {
        // isotropic elements: only orientation differs
        for (n, d, alpha) in [(4, 0.3, 40.0), (7, 0.8, -120.0), (12, 1.5, 75.0)] {
            let z = iso(n, d, alpha, ArrayAxis::Z).radiation();
            let x = iso(n, d, alpha, ArrayAxis::X).radiation();
            assert!(near(
                x.directivity(),
                z.directivity(),
                1e-8 * z.directivity()
            ));
            assert!(near(x.integral, z.integral, 1e-9 * z.integral));
        }
    }

    #[test]
    fn sphere_integral_matches_brute_force() {
        let a = Antenna {
            element: Element::Dipole { len_wl: 0.5 },
            array: array(4, 0.7, 50.0, ArrayAxis::X),
        };
        let r = a.radiation();
        let (nt, np) = (400, 400);
        let mut sum = 0.0;
        // midpoint rule, plain and slow
        for i in 0..nt {
            let t = (i as f64 + 0.5) * PI / nt as f64;
            for j in 0..np {
                let p = (j as f64 + 0.5) * TAU / np as f64;
                sum += a.pattern(Direction::new(t, p)).powi(2) * t.sin();
            }
        }
        sum *= PI / nt as f64 * TAU / np as f64;
        assert!(near(r.integral, sum, 2e-5 * sum));
        // and a fine rule about z
        let mut fine = 0.0;
        for (u, w) in gauss_legendre(200) {
            for j in 0..400 {
                let d = Direction::new(u.acos(), j as f64 * TAU / 400.0);
                fine += w * a.pattern(d).powi(2) * TAU / 400.0;
            }
        }
        assert!(near(r.integral, fine, 1e-11 * fine));
        // the found peak beats every sample
        for i in 0..=180 {
            for j in 0..360 {
                let d = Direction::new(i as f64 * DEG, j as f64 * DEG);
                assert!(a.pattern(d) <= r.peak * (1.0 + 1e-12));
            }
        }
    }

    #[test]
    fn peak_search_survives_narrow_cones() {
        // AF is a thin cone about x
        let a = Antenna {
            element: Element::Dipole { len_wl: 0.5 },
            array: array(32, 0.5, -90.0, ArrayAxis::X),
        };
        let r = a.radiation();
        assert!(near(r.peak, 1.0, 1e-9));
        assert!(near(r.beam.theta, FRAC_PI_2, 1e-5));
        assert!(near(r.beam.phi, 60.0 * DEG, 1e-5));
        // long dipoles: lobes off the equator
        for (n, d, alpha, len) in [
            (32, 2.0, 57.0, 3.0),
            (9, 0.7, -130.0, 1.5),
            (5, 0.3, 20.0, 2.2),
            (16, 1.2, 99.0, 1.25),
        ] {
            let a = Antenna {
                element: Element::Dipole { len_wl: len },
                array: array(n, d, alpha, ArrayAxis::X),
            };
            let r = a.radiation();
            // fine scan along each AF cone
            let mut best: f64 = 0.0;
            for k in 0..=6000 {
                let theta = PI * k as f64 / 6000.0;
                let el = a.element.field(theta).abs();
                best = best.max(el * cone_max(&a, theta));
            }
            assert!(near(r.peak, best, 1e-6 * best), "{n} {d} {alpha} {len}");
            assert!(near(a.pattern(r.beam), r.peak, 1e-12));
        }
    }

    /// Largest |AF| on the ring at θ.
    fn cone_max(a: &Antenna, theta: f64) -> f64 {
        let arr = &a.array;
        let reach = arr.kd() * theta.sin();
        let (lo, hi) = (arr.phase - reach, arr.phase + reach);
        // a full lobe on the ring?
        let m = (lo / TAU).ceil();
        if TAU * m <= hi {
            return 1.0;
        }
        (0..=2000)
            .map(|k| arr.af_mag(lo + (hi - lo) * k as f64 / 2000.0))
            .fold(0.0, f64::max)
    }

    #[test]
    fn two_in_phase_sources_null_along_the_axis() {
        for axis in [ArrayAxis::Z, ArrayAxis::X] {
            let a = iso(2, 0.5, 0.0, axis);
            let along = match axis {
                ArrayAxis::Z => [Direction::new(0.0, 0.0), Direction::new(PI, 0.0)],
                ArrayAxis::X => [
                    Direction::new(FRAC_PI_2, 0.0),
                    Direction::new(FRAC_PI_2, PI),
                ],
            };
            for d in along {
                assert!(a.pattern(d) < 1e-15);
            }
            // maximum broadside to the axis
            let side = Direction::new(FRAC_PI_2, FRAC_PI_2);
            let side = match axis {
                ArrayAxis::Z => side,
                ArrayAxis::X => Direction::new(0.3, FRAC_PI_2),
            };
            assert!(near(a.pattern(side), 1.0, 1e-15));
            assert!(near(a.radiation().directivity(), 2.0, 1e-9));
        }
        let cut = iso(2, 0.5, 0.0, ArrayAxis::X).cut(&Cut::AZIMUTH, 1e-9);
        assert_eq!(cut.nulls.len(), 2);
        assert!(cut.nulls.iter().any(|t| same_angle(*t, 0.0, 1e-6)));
        assert!(cut.nulls.iter().any(|t| same_angle(*t, PI, 1e-6)));
        // figure of eight: 60° lobes only
        assert!(near(cut.hpbw().unwrap(), 60.0 * DEG, 1e-8));
        assert_eq!(cut.side_lobe, None);
    }

    #[test]
    fn antiphase_pair_is_end_fire() {
        let a = iso(2, 0.5, 180.0, ArrayAxis::X);
        let ends = [
            Direction::new(FRAC_PI_2, 0.0),
            Direction::new(FRAC_PI_2, PI),
        ];
        for d in ends {
            assert!(near(a.pattern(d), 1.0, 1e-12));
        }
        assert!(a.pattern(Direction::new(FRAC_PI_2, FRAC_PI_2)) < 1e-15);
        assert!(a.array.has_grating_lobes());
        // the y–z plane is one big null
        let dead = a.cut(&Cut::Elevation { phi: FRAC_PI_2 }, 1e-9);
        assert!(dead.peak < 1e-12);
        assert_eq!(dead.half_power, None);
    }

    #[test]
    fn quarter_wave_quadrature_is_a_cardioid() {
        let a = iso(2, 0.25, -90.0, ArrayAxis::X);
        let fwd = Direction::new(FRAC_PI_2, 0.0);
        let back = Direction::new(FRAC_PI_2, PI);
        assert!(near(a.pattern(fwd), 1.0, 1e-15));
        assert!(a.pattern(back) < 1e-15);
        // |AF| = cos(π/4·(cos φ − 1))
        for k in 0..36 {
            let p = k as f64 * 10.0 * DEG;
            let want = (PI / 4.0 * (p.cos() - 1.0)).cos();
            assert!(near(a.pattern(Direction::new(FRAC_PI_2, p)), want, 1e-14));
        }
        let cut = a.cut(&Cut::AZIMUTH, 1e-9);
        assert_eq!(cut.nulls.len(), 1);
        assert!(near(cut.nulls[0], PI, 1e-6));
        // flat-topped maximum: looser
        assert!(same_angle(cut.peak_angle, 0.0, 5e-4));
        assert!(near(cut.hpbw().unwrap(), 180.0 * DEG, 1e-8));
        assert_eq!(a.array.beam_cos(), Some(1.0));
        assert!(!a.array.has_grating_lobes());
        // opposite sign points the other way
        let b = iso(2, 0.25, 90.0, ArrayAxis::X);
        assert!(b.pattern(fwd) < 1e-15);
    }

    #[test]
    fn binomial_taper_has_no_side_lobes() {
        for n in [2, 3, 5, 8, 12] {
            let mut a = iso(n, 0.5, 0.0, ArrayAxis::X);
            a.array.taper = Taper::Binomial;
            let w = a.array.weights();
            assert!(near(w.iter().sum::<f64>(), 1.0, 1e-14));
            assert!(near(w[0], 0.5f64.powi(n as i32 - 1), 1e-18));
            let cut = a.cut(&Cut::AZIMUTH, 1e-9);
            assert_eq!(cut.side_lobe, None, "n = {n}");
            // only the end-fire nulls remain
            assert_eq!(cut.nulls.len(), 2);
        }
        // the uniform array does have them
        let u = iso(5, 0.5, 0.0, ArrayAxis::X).cut(&Cut::AZIMUTH, 1e-9);
        assert!(near(u.side_lobe_db().unwrap(), -12.04, 0.01));
        assert_eq!(u.nulls.len(), 8);
        // large N tends to −13.26 dB
        let u = iso(32, 0.5, 0.0, ArrayAxis::X).cut(&Cut::AZIMUTH, 1e-9);
        assert!(near(u.side_lobe_db().unwrap(), -13.26, 0.03));
    }

    #[test]
    fn closed_forms_match_the_sum() {
        for taper in [Taper::Uniform, Taper::Binomial] {
            for n in [1, 2, 5, 9, 32] {
                let arr = LinearArray {
                    taper,
                    ..array(n, 0.5, 0.0, ArrayAxis::Z)
                };
                for k in -40..=40 {
                    let psi = k as f64 * 0.173;
                    assert!(near(arr.af(psi).norm(), arr.af_mag(psi), 1e-12));
                }
                assert!(near(arr.af_mag(0.0), 1.0, 1e-15));
                assert!(near(arr.af_mag(TAU), 1.0, 1e-12));
            }
        }
    }

    #[test]
    fn steering_relation() {
        let arr = array(8, 0.5, -90.0, ArrayAxis::X);
        // cos γ₀ = −α/kd = 0.5
        assert!(near(arr.beam_cos().unwrap(), 0.5, 1e-15));
        assert!(near(arr.phase_for(60.0 * DEG), -90.0 * DEG, 1e-12));
        let a = Antenna {
            element: Element::Isotropic,
            array: arr,
        };
        let cut = a.cut(&Cut::AZIMUTH, 1e-9);
        let peak = cut.peak_angle.rem_euclid(TAU);
        assert!(near(peak.min(TAU - peak), 60.0 * DEG, 1e-6));
        assert!(near(cut.peak, 1.0, 1e-12));
        for gamma in [20.0, 75.0, 90.0, 140.0] {
            let mut arr = array(6, 0.4, 0.0, ArrayAxis::Z);
            arr.phase = arr.phase_for(gamma * DEG);
            assert!(near(arr.beam_cos().unwrap(), (gamma * DEG).cos(), 1e-12));
            let a = Antenna {
                element: Element::Isotropic,
                array: arr,
            };
            assert!(near(a.radiation().beam.theta, gamma * DEG, 1e-6));
        }
        // beam outside the visible region
        assert_eq!(array(4, 0.2, 120.0, ArrayAxis::Z).beam_cos(), None);
        // wide spacing wraps the phase
        let wide = array(4, 1.5, 0.0, ArrayAxis::Z);
        assert!(near(wide.phase_for(0.0), PI, 1e-12));
    }

    #[test]
    fn visible_region_and_grating_lobes() {
        let arr = array(4, 1.5, 0.0, ArrayAxis::X);
        let (lo, hi) = arr.visible();
        assert!(near(lo, -3.0 * PI, 1e-12) && near(hi, 3.0 * PI, 1e-12));
        let lobes = arr.lobes();
        assert_eq!(lobes.len(), 3);
        // cos γ = mλ/d
        assert!(near(lobes[0].1, -2.0 / 3.0, 1e-12));
        assert!(near(lobes[2].1, 2.0 / 3.0, 1e-12));
        assert!(arr.has_grating_lobes());
        assert!(!array(8, 0.5, 0.0, ArrayAxis::X).has_grating_lobes());
        // end-fire at λ/2 is two-ended
        assert!(array(8, 0.5, 180.0, ArrayAxis::X).has_grating_lobes());
        assert!(!array(8, 0.4, 144.0, ArrayAxis::X).has_grating_lobes());
        // d < λ/(1 + |cos γ₀|)
        let steered = array(8, 0.5, -90.0, ArrayAxis::X);
        assert!(near(
            steered.grating_free_spacing().unwrap(),
            1.0 / 1.5,
            1e-12
        ));
        assert!(!LinearArray::SINGLE.has_grating_lobes());
    }

    #[test]
    fn pattern_multiplication() {
        let cases = [
            (Element::Hertzian, array(5, 0.6, 35.0, ArrayAxis::Z)),
            (
                Element::Dipole { len_wl: 0.5 },
                array(8, 0.5, -90.0, ArrayAxis::X),
            ),
            (
                Element::Dipole { len_wl: 1.5 },
                array(3, 1.1, 170.0, ArrayAxis::X),
            ),
        ];
        for (element, mut arr) in cases {
            for taper in [Taper::Uniform, Taper::Binomial] {
                arr.taper = taper;
                let a = Antenna {
                    element,
                    array: arr,
                };
                let w = arr.weights();
                for k in 0..200 {
                    let d = Direction::new(0.013 + k as f64 * 0.0156, k as f64 * 0.731);
                    let r = d.unit();
                    // sum the element fields directly
                    let mut sum = C64::new(0.0, 0.0);
                    for (i, p) in arr.positions().enumerate() {
                        let along = match arr.axis {
                            ArrayAxis::Z => r[2],
                            ArrayAxis::X => r[0],
                        };
                        let phase = TAU * p * along + i as f64 * arr.phase;
                        sum += C64::from_polar(w[i] * element.field(d.theta), phase);
                    }
                    assert!(near(sum.norm(), a.pattern(d), 1e-12));
                }
            }
        }
    }

    #[test]
    fn wave_model_tends_to_the_pattern() {
        let a = Antenna {
            element: Element::Dipole { len_wl: 0.5 },
            array: array(4, 0.5, -60.0, ArrayAxis::X),
        };
        let src = a.sources();
        let far = 1e6;
        for k in 0..60 {
            let d = Direction::new(0.05 + k as f64 * 0.05, k as f64 * 0.4);
            let u = d.unit();
            let v = src.phasor([far * u[0], far * u[1], far * u[2]]).norm() * far;
            assert!(near(v, a.pattern(d), 1e-5));
        }
        // one isotropic source: e^{−jkR}/R
        let one = Antenna::single(Element::Isotropic).sources();
        let v = one.phasor([0.0, 3.25, 0.0]);
        assert!(near(v.re, 0.0, 1e-12) && near(v.im, -1.0 / 3.25, 1e-12));
    }

    #[test]
    fn collinear_dipoles_cancel_their_grating_lobes() {
        // AF peaks fall on dipole nulls
        let a = Antenna {
            element: Element::Dipole { len_wl: 0.5 },
            array: array(4, 1.0, 0.0, ArrayAxis::Z),
        };
        assert!(a.array.has_grating_lobes());
        assert!(a.pattern(Direction::new(1e-9, 0.0)) < 1e-8);
        let r = a.radiation();
        assert!(near(r.beam.theta, FRAC_PI_2, 1e-6));
        assert!(r.directivity() > 6.0);
    }

    #[test]
    fn cut_directions() {
        let c = Cut::Elevation { phi: 0.5 };
        assert_eq!(c.direction(1.0), Direction::new(1.0, 0.5));
        let d = c.direction(PI + 1.0);
        assert!(near(d.theta, PI - 1.0, 1e-15) && near(d.phi, 0.5 + PI, 1e-15));
        assert_eq!(Cut::AZIMUTH.direction(2.0), Direction::new(FRAC_PI_2, 2.0));
        assert!(near(wrap_pi(3.0 * PI), PI, 1e-12));
        assert!(near(wrap_pi(-0.5 * PI), -0.5 * PI, 1e-15));
    }

    #[test]
    fn end_fire_beams_point_exactly_along_the_axis() {
        // quartic tops: a value search drifts
        for (n, el) in [
            (2, Element::Isotropic),
            (2, Element::Dipole { len_wl: 0.5 }),
            (8, Element::Isotropic),
            (19, Element::Hertzian),
        ] {
            for (alpha, phi) in [(-90.0, 0.0), (90.0, PI)] {
                let a = Antenna {
                    element: el,
                    array: array(n, 0.25, alpha, ArrayAxis::X),
                };
                let r = a.radiation();
                assert!(near(r.beam.theta, FRAC_PI_2, 1e-12), "{n} {:?}", r.beam);
                assert!(near(r.beam.phi, phi, 1e-12), "{n} {:?}", r.beam);
                assert!(near(r.peak, a.element.field(FRAC_PI_2), 1e-12));
                let cut = a.cut(&Cut::AZIMUTH, 1e-9);
                assert!(same_angle(cut.peak_angle, phi, 1e-12));
            }
            // along z: the poles
            let z = |alpha| iso(n, 0.25, alpha, ArrayAxis::Z).radiation().beam.theta;
            assert_eq!((z(-90.0), z(90.0)), (0.0, PI));
        }
        // the cardioid: D = 2 exactly
        let d = iso(2, 0.25, -90.0, ArrayAxis::X).radiation();
        assert!(near(d.directivity(), 2.0, 1e-12));
    }

    #[test]
    fn no_direction_beats_the_found_peak() {
        let mut seed = 7u64;
        let mut rnd = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        for k in 0..150 {
            let element = match k % 4 {
                0 => Element::Isotropic,
                1 => Element::Hertzian,
                _ => Element::Dipole {
                    len_wl: 0.1 + 2.9 * rnd(),
                },
            };
            let axis = [ArrayAxis::X, ArrayAxis::Z][k / 4 % 2];
            let n = 1 + (rnd() * 32.0) as usize;
            let arr = array(n, 0.05 + 1.95 * rnd(), 360.0 * rnd() - 180.0, axis);
            let a = Antenna {
                element,
                array: arr,
            };
            let r = a.radiation();
            assert!(near(a.pattern(r.beam), r.peak, 1e-9 * r.peak), "{a:?}");
            for _ in 0..400 {
                let d = Direction::new((1.0 - 2.0 * rnd()).acos(), TAU * rnd());
                assert!(a.pattern(d) <= r.peak * (1.0 + 1e-12), "{a:?} {d:?}");
                // both forms agree
                let u = a.pattern_unit(d.unit());
                assert!(near(u, a.pattern(d), 1e-10), "{a:?} {d:?}");
            }
        }
    }

    #[test]
    fn steered_lobe_survives_phase_wrapping() {
        let mut arr = array(8, 0.8, 0.0, ArrayAxis::X);
        arr.phase = arr.phase_for(30.0 * DEG);
        // α wraps: lobe 0 is elsewhere
        assert!(near(arr.beam_cos().unwrap().acos(), 112.6 * DEG, 1e-2));
        let (m, c) = arr.lobe_near(30.0 * DEG).unwrap();
        assert_eq!(m, 1);
        assert!(near(c, (30.0 * DEG).cos(), 1e-12));
        assert!(near(spacing_limit(c), 1.0 / (1.0 + c), 1e-15));
        assert_eq!(array(4, 0.2, 120.0, ArrayAxis::Z).lobe_near(0.0), None);
    }

    #[test]
    fn large_quadrature_rules() {
        for n in [2, 7, 64, 263] {
            let rule = gauss_legendre(n);
            let sum = |p: i32| rule.iter().map(|(x, w)| w * x.powi(p)).sum::<f64>();
            assert!(near(sum(0), 2.0, 1e-13), "{n}");
            assert!(near(sum(2), 2.0 / 3.0, 1e-13), "{n}");
            assert!(rule.windows(2).all(|p| p[0].0 > p[1].0));
            // ∫cos(ωx) = 2·sin ω/ω
            let w = n as f64;
            let c: f64 = rule.iter().map(|(x, q)| q * (w * x).cos()).sum();
            assert!(near(c, 2.0 * w.sin() / w, 1e-12) || n < 20, "{n}");
        }
    }
}
