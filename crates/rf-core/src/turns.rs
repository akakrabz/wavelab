//! Fast sine and cosine of turns.
//!
//! No branches or calls: loops vectorise.
//! Phases `R/λ` need no 2π reduction.

use std::f64::consts::TAU;

/// 1.5·2⁵²: adding it rounds.
const ROUND: f64 = 6_755_399_441_055_744.0;
/// 1.5·2²³, the same for `f32`.
const ROUND_F: f32 = 12_582_912.0;

/// Nearest integer, for `|x| < 2⁵⁰`.
#[inline(always)]
pub fn nearest(x: f64) -> f64 {
    (x + ROUND) - ROUND
}

/// `(cos 2πx, sin 2πx)` to about 2⁻⁵².
///
/// For `|x| < 2⁴⁸`.
#[inline(always)]
pub fn cos_sin_turns(x: f64) -> (f64, f64) {
    let t = 4.0 * x + ROUND;
    // low bits: the quadrant
    let q = t.to_bits();
    let a = (x - 0.25 * (t - ROUND)) * TAU;
    // fdlibm kernels on ±π/4
    let z = a * a;
    let s = 1.589_690_995_211_55e-10;
    let s = s * z - 2.505_076_025_340_686_3e-8;
    let s = s * z + 2.755_731_370_707_006_8e-6;
    let s = s * z - 1.984_126_982_985_795e-4;
    let s = s * z + 8.333_333_333_322_49e-3;
    let s = s * z - 1.666_666_666_666_663_2e-1;
    let s = a + a * z * s;
    let c = -1.135_964_755_778_819_5e-11;
    let c = c * z + 2.087_572_321_298_175e-9;
    let c = c * z - 2.755_731_435_139_066_3e-7;
    let c = c * z + 2.480_158_728_947_673e-5;
    let c = c * z - 1.388_888_888_887_411e-3;
    let c = c * z + 4.166_666_666_666_66e-2;
    let c = 1.0 - (0.5 * z - z * z * c);
    // odd quadrants swap, two signs flip
    let (s, c) = (s.to_bits(), c.to_bits());
    let swap = (q & 1).wrapping_neg() & (s ^ c);
    let cos = (c ^ swap) ^ ((q.wrapping_add(1) & 2) << 62);
    let sin = (s ^ swap) ^ ((q & 2) << 62);
    (f64::from_bits(cos), f64::from_bits(sin))
}

/// `f32` twin, error near 1e-7.
///
/// For `|x| < 2¹⁹`; drawing only.
#[inline(always)]
pub fn cos_sin_turns_f32(x: f32) -> (f32, f32) {
    let t = 4.0 * x + ROUND_F;
    let q = t.to_bits();
    let a = (x - 0.25 * (t - ROUND_F)) * std::f32::consts::TAU;
    let z = a * a;
    let s = ((-1.951_529_6e-4 * z + 8.332_161e-3) * z - 1.666_665_5e-1) * z * a + a;
    let c = (2.443_315_7e-5 * z - 1.388_731_6e-3) * z + 4.166_664_6e-2;
    let c = c * z * z - 0.5 * z + 1.0;
    let (s, c) = (s.to_bits(), c.to_bits());
    let swap = (q & 1).wrapping_neg() & (s ^ c);
    let cos = (c ^ swap) ^ ((q.wrapping_add(1) & 2) << 30);
    let sin = (s ^ swap) ^ ((q & 2) << 30);
    (f32::from_bits(cos), f32::from_bits(sin))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_std() {
        let (mut worst, mut worst_f) = (0f64, 0f32);
        for i in -40_000..40_000 {
            let x = i as f64 * 1.234_567e-4;
            // std gets the exact fraction
            let (s, c) = ((x - x.round()) * TAU).sin_cos();
            let (cf, sf) = cos_sin_turns(x);
            worst = worst.max((c - cf).abs()).max((s - sf).abs());
            let y = x as f32;
            let (s, c) = (y as f64 * TAU).sin_cos();
            let (cf, sf) = cos_sin_turns_f32(y);
            worst_f = worst_f
                .max((c as f32 - cf).abs())
                .max((s as f32 - sf).abs());
        }
        assert!(worst < 4e-16, "{worst:e}");
        assert!(worst_f < 3e-7, "{worst_f:e}");
    }

    #[test]
    fn quarter_turns_are_exact() {
        for k in -8..=8 {
            let n = k as f64;
            assert_eq!(cos_sin_turns(n), (1.0, 0.0));
            assert_eq!(cos_sin_turns(n + 0.25), (0.0, 1.0));
            assert_eq!(cos_sin_turns(n + 0.5), (-1.0, 0.0));
            assert_eq!(cos_sin_turns(n - 0.25), (0.0, -1.0));
            assert_eq!(cos_sin_turns_f32(n as f32 + 0.5), (-1.0, 0.0));
        }
        assert_eq!(nearest(2.6), 3.0);
        assert_eq!(nearest(-1.2), -1.0);
        // far out: only x is rounded
        let (c, s) = cos_sin_turns(1e6 + 0.125);
        assert!((c - 0.5f64.sqrt()).abs() < 2e-16 && (s - c).abs() < 2e-16);
    }
}
