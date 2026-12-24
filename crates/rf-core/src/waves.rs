//! Sums of spherical waves, four at once.

use crate::{cos_sin_turns, C64};

pub(crate) const LANES: usize = 4;
pub(crate) type Lanes = [f64; LANES];

/// Centre and weight W of `W·e^{−jkR}`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wave {
    pub at: [f64; 3],
    pub coef: C64,
}

/// Four waves abreast, all with y=0.
///
/// Fixed-size arrays let the compiler vectorise.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Waves {
    pub x: Lanes,
    pub z: Lanes,
    pub re: Lanes,
    pub im: Lanes,
}

/// Waves in fours; spare lanes weigh nothing.
#[derive(Clone, Debug)]
pub(crate) struct Pack {
    pub fours: Vec<Waves>,
    /// Lanes worth computing: 1, 2 or 4.
    pub used: usize,
}

pub(crate) fn pack(list: &[Wave]) -> Pack {
    let fours = list
        .chunks(LANES)
        .map(|c| {
            let last = c.len() - 1;
            let at = |l: usize| c[l.min(last)].at;
            let coef = |l: usize| c.get(l).map_or(C64::new(0.0, 0.0), |w| w.coef);
            let lanes = [0, 1, 2, 3];
            Waves {
                x: lanes.map(|l| at(l)[0]),
                z: lanes.map(|l| at(l)[2]),
                re: lanes.map(|l| coef(l).re),
                im: lanes.map(|l| coef(l).im),
            }
        })
        .collect();
    Pack {
        fours,
        used: if list.len() > 2 { LANES } else { list.len() },
    }
}

/// Sum over the lanes.
#[inline]
pub(crate) fn total(re: Lanes, im: Lanes) -> C64 {
    C64::new(re.iter().sum(), im.iter().sum())
}

/// `Σ W·g(sin θ, cos θ)·e^{−jkR}/R`.
///
/// `turns` is 1/λ, units of `q`.
#[inline(always)]
pub(crate) fn scalar(
    waves: &Pack,
    q: [f64; 3],
    turns: f64,
    pattern: impl Fn(f64, f64) -> f64,
) -> C64 {
    if waves.used == 1 {
        scalar_lanes::<1>(waves, q, turns, pattern)
    } else {
        scalar_lanes::<LANES>(waves, q, turns, pattern)
    }
}

#[inline(always)]
fn scalar_lanes<const N: usize>(
    waves: &Pack,
    q: [f64; 3],
    turns: f64,
    pattern: impl Fn(f64, f64) -> f64,
) -> C64 {
    let y2 = q[1] * q[1];
    let (mut re, mut im) = ([0.0; LANES], [0.0; LANES]);
    for w in &waves.fours {
        for l in 0..N {
            let (dx, dz) = (q[0] - w.x[l], q[2] - w.z[l]);
            let across = dx * dx + y2;
            let r = (across + dz * dz + 1e-24).sqrt();
            let inv = 1.0 / r;
            let g = inv * pattern(across.sqrt() * inv, dz * inv);
            let (c, s) = cos_sin_turns(r * turns);
            re[l] += g * (w.re[l] * c + w.im[l] * s);
            im[l] += g * (w.im[l] * c - w.re[l] * s);
        }
    }
    total(re, im)
}
