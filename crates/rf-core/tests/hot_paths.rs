//! Timings of the numeric hot paths.
//!
//! Run: `--test hot_paths -- --ignored --nocapture`.

use rf_core::{
    gauss_legendre, Antenna, ArrayAxis, Cut, Element, Emitter, LinearArray, NearField, Taper, C0,
};
use std::hint::black_box;

const DIPOLE: Element = Element::Dipole { len_wl: 0.5 };

fn row(element: Element, n: usize, spacing_wl: f64, phase_deg: f64, axis: ArrayAxis) -> Antenna {
    Antenna {
        element,
        array: LinearArray {
            n,
            spacing_wl,
            phase: phase_deg.to_radians(),
            axis,
            taper: Taper::Uniform,
        },
    }
}

/// Mean CPU µs per call: load-proof.
fn cpu_us(mut f: impl FnMut()) -> f64 {
    let now = || {
        let s = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
        let ns = s.split(' ').next().and_then(|v| v.parse::<f64>().ok());
        ns.unwrap_or(0.0) * 1e-3
    };
    f();
    let (t0, mut runs) = (now(), 0);
    while now() - t0 < 60_000.0 && runs < 200_000 {
        (0..32).for_each(|_| f());
        runs += 32;
    }
    (now() - t0) / runs as f64
}

/// Square plane through the emitter.
fn plane() -> Vec<[f64; 3]> {
    let at = |i: usize| (i as f64 - 31.5) * 0.12;
    (0..4096).map(|i| [at(i % 64), at(i / 64), 0.31]).collect()
}

#[test]
#[ignore = "timing report, run by hand"]
fn hot_paths() {
    let cases = [
        ("8 half-wave, x", row(DIPOLE, 8, 0.5, -90.0, ArrayAxis::X)),
        ("8 half-wave, z", row(DIPOLE, 8, 0.6, 0.0, ArrayAxis::Z)),
        (
            "8 of 1.25 λ, x",
            row(Element::Dipole { len_wl: 1.25 }, 8, 0.5, 0.0, ArrayAxis::X),
        ),
        (
            "8 Hertzian, x",
            row(Element::Hertzian, 8, 0.5, 0.0, ArrayAxis::X),
        ),
        ("1 half-wave", Antenna::single(DIPOLE)),
        ("32 half-wave, x", row(DIPOLE, 32, 2.0, 57.0, ArrayAxis::X)),
    ];
    let pts = plane();
    println!(
        "{:<18}{:>9}{:>11}{:>12}{:>10}",
        "case", "eh ns", "phasor ns", "radiation µs", "cuts µs"
    );
    for (name, ant) in cases {
        let mut em = Emitter::single(ant.element, C0);
        em.antenna = ant;
        let nf = NearField::new(&em);
        let eh = cpu_us(|| {
            for p in &pts {
                black_box(nf.eh(*p));
            }
        });
        let src = ant.sources();
        let ph = cpu_us(|| {
            for p in &pts {
                black_box(src.phasor(*p));
            }
        });
        let rad = cpu_us(|| {
            black_box(ant.radiation());
        });
        let cut = cpu_us(|| {
            black_box(ant.cut(&Cut::Elevation { phi: 0.3 }, 1e-7));
            black_box(ant.cut(&Cut::AZIMUTH, 1e-7));
        });
        let per = 1e3 / pts.len() as f64;
        println!(
            "{name:<18}{:>9.0}{:>11.0}{rad:>12.0}{cut:>10.0}",
            eh * per,
            ph * per
        );
    }
    let gl = cpu_us(|| {
        black_box(gauss_legendre(264));
    });
    println!("gauss_legendre(264) {gl:.0} µs");
}
