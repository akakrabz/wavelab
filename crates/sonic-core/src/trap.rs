//! Radiation force on a small sphere.

use std::f64::consts::{PI, TAU};

use crate::{norm, sub, Medium, C64, V3};

/// Standard gravity, m/s².
pub const GRAVITY: f64 = 9.806_65;

/// A small bead or drop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sphere {
    pub radius: f64,
    /// Density, kg/m³.
    pub rho: f64,
    /// Sound speed inside, m/s.
    pub c: f64,
}

impl Sphere {
    /// Expanded polystyrene.
    pub fn foam(radius: f64) -> Self {
        Self {
            radius,
            rho: 29.0,
            c: 900.0,
        }
    }

    pub fn water(radius: f64) -> Self {
        Self {
            radius,
            rho: 998.0,
            c: 1482.0,
        }
    }

    pub fn volume(&self) -> f64 {
        4.0 / 3.0 * PI * self.radius.powi(3)
    }

    /// Weight less buoyancy, N.
    pub fn weight(&self, medium: &Medium) -> f64 {
        (self.rho - medium.rho()) * self.volume() * GRAVITY
    }

    /// Compressibility and density contrasts f₁, f₂.
    pub fn contrast(&self, medium: &Medium) -> (f64, f64) {
        let ratio = self.rho / medium.rho();
        let f1 = 1.0 - (medium.c() / self.c).powi(2) / ratio;
        (f1, 2.0 * (ratio - 1.0) / (2.0 * ratio + 1.0))
    }
}

/// Where the small-sphere theory holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Validity {
    /// Size against wavelength, 2πa/λ.
    pub ka: f64,
    /// Radius under λ/10.
    pub small: bool,
    /// Radius over 10 viscous layers.
    ///
    /// None: viscosity unknown.
    pub inviscid: Option<bool>,
}

impl Validity {
    pub fn ok(&self) -> bool {
        self.small && self.inviscid != Some(false)
    }
}

/// Gor'kov force model for one sphere.
///
/// U = K₁|p|² − K₂|∇p|², force −∇U.
///
/// Peak amplitudes; sphere does not echo.
#[derive(Clone, Copy, Debug)]
pub struct Gorkov {
    pub k1: f64,
    pub k2: f64,
    pub weight: f64,
    pub validity: Validity,
    /// Stencil step, metres.
    step: f64,
    /// Force per unit intensity, m²·s/m.
    push: f64,
    /// Intensity per Im(p·∇p*), 1/(2ωρ).
    flow: f64,
}

/// Pressure with first and second derivatives.
struct Local {
    p: C64,
    grad: [C64; 3],
    hess: [[C64; 3]; 3],
}

/// Fourth-order central differences.
fn local(field: &impl Fn(V3) -> C64, at: V3, h: f64) -> Local {
    let zero = C64::new(0.0, 0.0);
    let p = field(at);
    let shifted = |moves: &[(usize, f64)]| {
        let mut q = at;
        for (axis, by) in moves {
            q[*axis] += by * h;
        }
        field(q)
    };
    let (mut grad, mut hess) = ([zero; 3], [[zero; 3]; 3]);
    let pairs = [(1, 0), (2, 0), (2, 1)];
    for i in 0..3 {
        let [a, b, c, d] = [-2.0, -1.0, 1.0, 2.0].map(|s| shifted(&[(i, s)]));
        grad[i] = ((c - b) * 8.0 - (d - a)) / (12.0 * h);
        hess[i][i] = ((b + c) * 16.0 - a - d - p * 30.0) / (12.0 * h * h);
    }
    for (i, j) in pairs {
        let cross = |s: f64| {
            let at = |x: f64, y: f64| shifted(&[(i, x * s), (j, y * s)]);
            (at(1.0, 1.0) - at(1.0, -1.0) - at(-1.0, 1.0) + at(-1.0, -1.0)) / (4.0 * s * s * h * h)
        };
        hess[i][j] = (cross(1.0) * 4.0 - cross(2.0)) / 3.0;
        hess[j][i] = hess[i][j];
    }
    Local { p, grad, hess }
}

impl Gorkov {
    pub fn new(sphere: &Sphere, medium: &Medium, freq_hz: f64) -> Self {
        let (f1, f2) = sphere.contrast(medium);
        let (rho, c, w) = (medium.rho(), medium.c(), TAU * freq_hz);
        let (k, a, v) = (w / c, sphere.radius, sphere.volume());
        let layer = medium.viscosity().map(|nu| (2.0 * nu / w).sqrt());
        Self {
            k1: v * f1 / (4.0 * rho * c * c),
            // f₂ carries ρ_sphere − ρ_medium
            k2: 3.0 * v * f2 / (8.0 * rho * w * w),
            weight: sphere.weight(medium),
            validity: Validity {
                ka: k * a,
                small: k * a < 0.2 * PI,
                inviscid: layer.map(|d| a > 10.0 * d),
            },
            step: TAU / k / 60.0,
            push: 4.0 * PI * a * a * (k * a).powi(4) * (f1 * f1 + f1 * f2 + 0.75 * f2 * f2)
                / (9.0 * c),
            flow: 0.5 / (w * rho),
        }
    }

    /// Potential, J.
    pub fn potential(&self, field: &impl Fn(V3) -> C64, at: V3) -> f64 {
        let l = local(field, at, self.step);
        let slope: f64 = l.grad.iter().map(|g| g.norm_sqr()).sum();
        self.k1 * l.p.norm_sqr() - self.k2 * slope
    }

    /// Gradient force, N.
    pub fn force(&self, field: &impl Fn(V3) -> C64, at: V3) -> V3 {
        let l = local(field, at, self.step);
        std::array::from_fn(|i| {
            let slope: f64 = (0..3).map(|j| (l.grad[j].conj() * l.hess[i][j]).re).sum();
            -2.0 * self.k1 * (l.p.conj() * l.grad[i]).re + 2.0 * self.k2 * slope
        })
    }

    /// Scattering push along the energy flow, N.
    ///
    /// Plane-wave estimate, not in `force`.
    pub fn push(&self, field: &impl Fn(V3) -> C64, at: V3) -> V3 {
        let l = local(field, at, self.step);
        // I = Im(p·∇p*)/(2ωρ)
        l.grad.map(|g| self.push * self.flow * (l.p * g.conj()).im)
    }

    /// Restoring stiffness −∂F/∂x per axis, N/m.
    pub fn stiffness(&self, field: &impl Fn(V3) -> C64, at: V3) -> V3 {
        let h = self.step;
        std::array::from_fn(|i| {
            let f = |s: f64| {
                let mut q = at;
                q[i] += s;
                self.force(field, q)[i]
            };
            -(8.0 * (f(h) - f(-h)) - (f(2.0 * h) - f(-2.0 * h))) / (12.0 * h)
        })
    }

    /// Can it hang near `at`?
    ///
    /// Searches ±`reach` along `up`, a unit vector.
    pub fn hold(&self, field: &impl Fn(V3) -> C64, at: V3, up: V3, reach: f64) -> Hold {
        const N: usize = 48;
        let place = |s: f64| -> V3 { std::array::from_fn(|c| at[c] + s * up[c]) };
        let lift = |p: V3| {
            let f = self.force(field, p);
            f[0] * up[0] + f[1] * up[1] + f[2] * up[2]
        };
        let line: Vec<(f64, f64)> = (0..=N)
            .map(|i| {
                let s = reach * (2.0 * i as f64 / N as f64 - 1.0);
                (s, lift(place(s)))
            })
            .collect();
        let (top, most) = line
            .iter()
            .copied()
            .fold((0.0, f64::MIN), |a, b| if b.1 > a.1 { b } else { a });
        // force falls through the weight: stable upward
        let mut rests: Vec<f64> = line
            .windows(2)
            .filter(|w| w[0].1 >= self.weight && w[1].1 < self.weight)
            .map(|w| 0.5 * (w[0].0 + w[1].0))
            .collect();
        rests.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        let rest = rests
            .into_iter()
            .find_map(|s| self.settle(field, place(s), up));
        Hold {
            weight: self.weight,
            lift: most,
            lift_at: place(top),
            rest: rest.map(|r| r.0),
            stiffness: rest.map(|r| r.1).unwrap_or_default(),
        }
    }

    /// Newton steps to a stable balance.
    fn settle(&self, field: &impl Fn(V3) -> C64, start: V3, up: V3) -> Option<(V3, V3)> {
        let far = 15.0 * self.step;
        let mut p = start;
        for _ in 0..12 {
            let (f, k) = (self.force(field, p), self.stiffness(field, p));
            if k.iter().any(|k| *k <= 0.0) {
                return None;
            }
            let by: V3 = std::array::from_fn(|c| {
                ((f[c] - self.weight * up[c]) / k[c]).clamp(-2.0 * self.step, 2.0 * self.step)
            });
            p = std::array::from_fn(|c| p[c] + by[c]);
            if norm(sub(p, start)) > far {
                return None;
            }
            if norm(by) < 1e-3 * self.step {
                return Some((p, self.stiffness(field, p)));
            }
        }
        None
    }
}

/// Result of a levitation search.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hold {
    /// Weight less buoyancy, N.
    pub weight: f64,
    /// Greatest upward force found, N.
    pub lift: f64,
    pub lift_at: V3,
    /// Stable resting point.
    pub rest: Option<V3>,
    /// Stiffness there, N/m.
    pub stiffness: V3,
}

impl Hold {
    pub fn levitates(&self) -> bool {
        self.rest.is_some()
    }

    /// Lift over weight.
    pub fn margin(&self) -> f64 {
        self.lift / self.weight.abs().max(1e-30)
    }

    /// Drive scale that just lifts it.
    ///
    /// Force goes with pressure squared.
    pub fn drive_needed(&self) -> f64 {
        if self.lift > 0.0 {
            (self.weight.max(0.0) / self.lift).sqrt()
        } else {
            f64::INFINITY
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{metrics::focused, source_from_vpp, ArraySpec, Beam, Law};

    const DRY: Medium = Medium::Air {
        temp_c: 20.0,
        humidity: 0.0,
    };
    const F: f64 = 40e3;
    const UP: V3 = [0.0, 0.0, 1.0];

    fn k0() -> f64 {
        TAU / DRY.wavelength(F)
    }

    /// p = pa·cos(kz).
    fn standing(pa: f64) -> impl Fn(V3) -> C64 {
        move |p| C64::new(pa * (k0() * p[2]).cos(), 0.0)
    }

    #[test]
    fn standing_wave_closed_form() {
        // F = 4πΦa³kE·sin(2kz)
        let (pa, a) = (2000.0, 0.5e-3);
        let e = pa * pa / (4.0 * DRY.rho() * DRY.c().powi(2));
        for ball in [Sphere::foam(a), Sphere::water(a)] {
            let g = Gorkov::new(&ball, &DRY, F);
            let (f1, f2) = ball.contrast(&DRY);
            let phi = f1 / 3.0 + f2 / 2.0;
            for z in [0.3e-3, 1.0e-3, 1.7e-3, 3.0e-3] {
                let got = g.force(&standing(pa), [0.0, 0.0, z]);
                let want = 4.0 * PI * phi * a.powi(3) * k0() * e * (2.0 * k0() * z).sin();
                assert!((got[2] / want - 1.0).abs() < 1e-5, "{got:?} {want}");
                assert!(got[0].abs() < 1e-9 * want.abs());
            }
        }
    }

    #[test]
    fn foam_reference_values() {
        // evaluated independently at 343.21 m/s
        let g = Gorkov::new(&Sphere::foam(0.5e-3), &DRY, F);
        assert!((g.k1 / 9.1733e-16 - 1.0).abs() < 1e-3);
        assert!((g.k2 / 2.4241e-21 - 1.0).abs() < 1e-3);
        let quarter = [0.0, 0.0, PI / 4.0 / k0()];
        let f = g.force(&standing(2000.0), quarter)[2];
        assert!((f / 6.495e-6 - 1.0).abs() < 1e-3, "{f:e}");
    }

    #[test]
    fn force_is_minus_the_potential_gradient() {
        let at = [0.0, 0.0, 0.05];
        let b = focused(&ArraySpec::default(), &DRY, at);
        let field = |p: V3| b.pressure(p);
        let g = Gorkov::new(&Sphere::foam(0.7e-3), &DRY, F);
        let p = [0.002, -0.001, 0.047];
        let f = g.force(&field, p);
        for i in 0..3 {
            let u = |s: f64| {
                let mut q = p;
                q[i] += s;
                g.potential(&field, q)
            };
            let h = 2e-5;
            let want = -(u(h) - u(-h)) / (2.0 * h);
            assert!((f[i] - want).abs() < 2e-4 * norm(f), "{i}: {f:?} {want:e}");
        }
    }

    #[test]
    fn travelling_wave_only_pushes() {
        // King, rigid heavy sphere: 11/36·4πa²(ka)⁴E
        let (pa, a) = (1000.0, 0.5e-3);
        let field = |p: V3| C64::from_polar(pa, -k0() * p[2]);
        let rigid = Sphere {
            radius: a,
            rho: 1e9,
            c: 1e9,
        };
        let g = Gorkov::new(&rigid, &DRY, F);
        let e = pa * pa / (2.0 * DRY.rho() * DRY.c().powi(2));
        let want = 11.0 / 36.0 * 4.0 * PI * a * a * (k0() * a).powi(4) * e;
        let got = g.push(&field, [0.0; 3]);
        assert!((got[2] / want - 1.0).abs() < 1e-5, "{got:?} {want:e}");
        assert!(g.force(&field, [0.0; 3])[2].abs() < 1e-6 * want);
    }

    #[test]
    fn standing_wave_levitation() {
        // water: least amplitude 1743 Pa
        let g = Gorkov::new(&Sphere::water(0.5e-3), &DRY, F);
        // lateral hold from a slow Gaussian
        let field = |pa: f64| {
            move |p: V3| {
                let r2 = p[0] * p[0] + p[1] * p[1];
                standing(pa)(p) * (-r2 / 4e-4f64).exp()
            }
        };
        let node = [0.0, 0.0, PI / 2.0 / k0()];
        let h = g.hold(&field(2000.0), node, UP, 2e-3);
        assert!((h.drive_needed() * 2000.0 / 1743.0 - 1.0).abs() < 2e-3);
        assert!((h.margin() - 6.75 / 5.13).abs() < 0.01);
        let rest = h.rest.expect("levitates");
        // sags below the node
        assert!(rest[2] < node[2]);
        let f = g.force(&field(2000.0), rest)[2];
        assert!((f / h.weight - 1.0).abs() < 1e-3);
        assert!(!g.hold(&field(1700.0), node, UP, 2e-3).levitates());
    }

    #[test]
    fn published_twin_trap_stiffness() {
        // Marzo 2015: 16 Vpp, 15 mm up
        let spec = ArraySpec {
            source_pa_m: source_from_vpp(16.0),
            ..Default::default()
        };
        let law = Law::Twin {
            at: [0.0, 0.0, 0.015],
        };
        let b = Beam::new(&spec, &DRY, &law.drive(&spec.positions(), k0()));
        let ball = Sphere {
            radius: 0.92e-3,
            rho: 29.36,
            c: 900.0,
        };
        let g = Gorkov::new(&ball, &DRY, F);
        let field = |p: V3| b.pressure(p);
        let k = g.stiffness(&field, [0.0, 0.0, 0.015]).map(|k| 1e3 * k);
        // independent sum: 5.60, 1.58, 0.245
        // measured: 4.68, 1.60, 0.28
        for (k, want) in k.iter().zip([5.60, 1.58, 0.245]) {
            assert!((k / want - 1.0).abs() < 0.01, "{k} {want}");
        }
        assert!(!g.validity.small && (g.validity.ka - 0.674).abs() < 1e-2);
    }

    #[test]
    fn validity_limits() {
        let v = |a: f64| Gorkov::new(&Sphere::foam(a), &DRY, F).validity;
        assert!(v(0.5e-3).ok());
        assert!(!v(2e-3).small);
        // viscous layer 11 µm
        assert_eq!(v(50e-6).inviscid, Some(false));
        assert!(!v(50e-6).ok());
    }
}
