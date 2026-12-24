//! Ultrasonic phased arrays, no GUI.
//!
//! SI units; phasors e^(+jωt), waves e^(−jkR).
//! Arrays lie in z=0, facing +z.

pub mod array;
pub mod echo;
pub mod fdtd;
pub mod field;
pub mod law;
pub mod medium;
pub mod metrics;
pub mod scan;
pub mod trap;

pub use array::*;
pub use field::*;
pub use law::*;
pub use medium::*;
pub use scan::*;

pub type C64 = num_complex::Complex<f64>;
/// Point or vector, metres.
pub type V3 = [f64; 3];

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn norm(a: V3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Unit vector: angle from +z, azimuth.
pub fn unit(theta: f64, phi: f64) -> V3 {
    let s = theta.sin();
    [s * phi.cos(), s * phi.sin(), theta.cos()]
}

/// Amplitude ratio in dB.
pub fn db(ratio: f64) -> f64 {
    20.0 * ratio.max(1e-30).log10()
}

/// Pressure amplitude to dB SPL.
///
/// RMS re 20 µPa, as in air.
pub fn spl_db(amplitude_pa: f64) -> f64 {
    20.0 * (amplitude_pa / 2f64.sqrt() / 20e-6).max(1e-30).log10()
}
