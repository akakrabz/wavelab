//! Matching recipes read off the chart.

use crate::{dist_to_vmax, dist_to_vmin, gamma_to_y, gamma_to_z, rotate, swr, wrap_half, C64};
use std::f64::consts::PI;

/// How the stub is attached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StubKind {
    Shunt,
    Series,
}

/// One single-stub solution.
#[derive(Clone, Copy, Debug)]
pub struct StubSolution {
    pub kind: StubKind,
    /// Load to stub, wavelengths toward generator.
    pub d: f64,
    /// Γ on the line at the stub.
    pub gamma_at_stub: C64,
    /// Line immittance there: 1 + j·`imm`.
    pub imm: f64,
    /// Shorted-stub length in wavelengths.
    pub len_short: f64,
    /// Open-stub length in wavelengths.
    pub len_open: f64,
}

/// Single-stub tuner solutions (two, or none).
///
/// Shunt works in admittance, series in impedance.
pub fn single_stub(gamma_load: C64, kind: StubKind) -> Vec<StubSolution> {
    let m = gamma_load.norm();
    if !(1e-9..1.0 - 1e-9).contains(&m) {
        return Vec::new();
    }
    // g = 1 circle angles
    // unit-resistance circle: Γ angle ± acos m
    let a = m.acos();
    let targets = match kind {
        StubKind::Shunt => [PI - a, PI + a],
        StubKind::Series => [a, -a],
    };
    let mut out: Vec<StubSolution> = targets
        .iter()
        .map(|&t| {
            let d = wrap_half((gamma_load.arg() - t) / (4.0 * PI));
            let g = rotate(gamma_load, d);
            let imm = match kind {
                StubKind::Shunt => gamma_to_y(g).im,
                StubKind::Series => gamma_to_z(g).im,
            };
            // stub must supply −j·imm
            let (len_short, len_open) = match kind {
                // shunt short: y = −j cot βl
                StubKind::Shunt => (
                    wrap_half(1.0f64.atan2(imm) / (2.0 * PI)),
                    wrap_half((-imm).atan() / (2.0 * PI)),
                ),
                // series short: z = j tan βl
                StubKind::Series => (
                    wrap_half((-imm).atan() / (2.0 * PI)),
                    wrap_half(1.0f64.atan2(imm) / (2.0 * PI)),
                ),
            };
            StubSolution {
                kind,
                d,
                gamma_at_stub: g,
                imm,
                len_short,
                len_open,
            }
        })
        .collect();
    out.sort_by(|p, q| p.d.total_cmp(&q.d));
    out
}

/// Stub input immittance, imaginary part.
pub fn stub_immittance(kind: StubKind, shorted: bool, len: f64) -> f64 {
    let t = (2.0 * PI * len).tan();
    match (kind, shorted) {
        (StubKind::Shunt, true) => -1.0 / t,
        (StubKind::Shunt, false) => t,
        (StubKind::Series, true) => t,
        (StubKind::Series, false) => -1.0 / t,
    }
}

/// A quarter-wave transformer placement.
#[derive(Clone, Copy, Debug)]
pub struct QuarterWave {
    /// Load to transformer, wavelengths toward generator.
    pub d: f64,
    /// Real normalized impedance seen there.
    pub r: f64,
    /// Transformer impedance over Z0.
    pub z0t: f64,
    /// True at a voltage maximum.
    pub at_vmax: bool,
}

/// Quarter-wave matches at V-max and V-min.
pub fn quarter_wave(gamma_load: C64) -> Vec<QuarterWave> {
    let m = gamma_load.norm();
    if m >= 1.0 - 1e-9 {
        return Vec::new();
    }
    let s = swr(m);
    let mut out = vec![
        QuarterWave {
            d: dist_to_vmax(gamma_load),
            r: s,
            z0t: s.sqrt(),
            at_vmax: true,
        },
        QuarterWave {
            d: dist_to_vmin(gamma_load),
            r: 1.0 / s,
            z0t: (1.0 / s).sqrt(),
            at_vmax: false,
        },
    ];
    out.sort_by(|p, q| p.d.total_cmp(&q.d));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::z_to_gamma;

    #[test]
    fn shunt_stub_matches() {
        for &(r, x) in &[(2.0, 1.0), (0.5, -1.0), (0.2, 0.3), (4.0, 0.0)] {
            let gl = z_to_gamma(C64::new(r, x));
            let sols = single_stub(gl, StubKind::Shunt);
            assert_eq!(sols.len(), 2);
            for s in sols {
                let y = gamma_to_y(rotate(gl, s.d));
                assert!((y.re - 1.0).abs() < 1e-9);
                for (shorted, len) in [(true, s.len_short), (false, s.len_open)] {
                    let b = stub_immittance(StubKind::Shunt, shorted, len);
                    assert!((y.im + b).abs() < 1e-7, "z = {r}+j{x}");
                    assert!((0.0..0.5).contains(&len));
                }
            }
        }
    }

    #[test]
    fn series_stub_matches() {
        let gl = z_to_gamma(C64::new(0.4, 0.9));
        for s in single_stub(gl, StubKind::Series) {
            let z = gamma_to_z(rotate(gl, s.d));
            assert!((z.re - 1.0).abs() < 1e-9);
            let x = stub_immittance(StubKind::Series, true, s.len_short);
            assert!((z.im + x).abs() < 1e-7);
            let x = stub_immittance(StubKind::Series, false, s.len_open);
            assert!((z.im + x).abs() < 1e-7);
        }
    }

    #[test]
    fn no_stub_for_matched_or_lossless() {
        assert!(single_stub(C64::new(0.0, 0.0), StubKind::Shunt).is_empty());
        assert!(single_stub(C64::new(0.0, 1.0), StubKind::Shunt).is_empty());
    }

    #[test]
    fn quarter_wave_200_on_50() {
        let q = quarter_wave(z_to_gamma(C64::new(4.0, 0.0)));
        let at_load = q.iter().find(|w| w.d.abs() < 1e-12).unwrap();
        assert!(at_load.at_vmax);
        assert!((at_load.z0t - 2.0).abs() < 1e-12); // 100 Ω section
                                                    // transformer input: z0t² / r = 1
        for w in q {
            assert!((w.z0t * w.z0t / w.r - 1.0).abs() < 1e-12);
        }
    }
}
