//! Ready-made media and scenes.

use rf_core::Material;

use crate::state::{MediaState, Scene, Signal};

/// A scenario to load in one click.
pub struct Preset {
    pub title: &'static str,
    pub about: &'static str,
    pub apply: fn(&mut MediaState),
}

fn single(st: &mut MediaState, f: f64, m: Material) {
    st.scene = Scene::Single;
    st.signal = Signal::Sine;
    st.freq_hz = f;
    st.medium = m;
    st.auto_span = true;
    st.clock.t = 0.0;
}

fn boundary(st: &mut MediaState, f: f64, m1: Material, m2: Material) {
    st.scene = Scene::Boundary;
    st.freq_hz = f;
    st.medium1 = m1;
    st.medium = m2;
    st.auto_span = true;
    st.clock.t = 0.0;
}

pub const PRESETS: &[Preset] = &[
    Preset {
        title: "Free space, 1 GHz",
        about: "Lossless: constant amplitude, E and H in phase, η = 377 Ω.",
        apply: |s| single(s, 1e9, Material::VACUUM),
    },
    Preset {
        title: "Lossless dielectric, εr = 4",
        about: "Half the speed and wavelength of free space, η = 188 Ω.",
        apply: |s| single(s, 1e9, Material::new(4.0, 1.0, 0.0)),
    },
    Preset {
        title: "Imperfect dielectric, σ/ωε = 0.05",
        about: "Slow decay over many wavelengths; β and |η| barely change.",
        apply: |s| {
            let mut m = Material::new(4.0, 1.0, 0.0);
            m.sigma = m.sigma_for(1e9, 0.05);
            single(s, 1e9, m);
            s.auto_span = false;
            s.span_wl = 12.0;
        },
    },
    Preset {
        title: "Moist soil, 100 MHz",
        about: "σ = 0.01 S/m, εr = 10: σ/ωε ≈ 0.18, between the regimes.",
        apply: |s| single(s, 1e8, Material::new(10.0, 1.0, 1e-2)),
    },
    Preset {
        title: "Seawater, 1 GHz",
        about: "σ = 4 S/m, εr = 81: σ/ωε ≈ 0.9, gone in centimetres.",
        apply: |s| single(s, 1e9, Material::new(81.0, 1.0, 4.0)),
    },
    Preset {
        title: "Seawater, 10 kHz",
        about: "Now a good conductor: δ ≈ 2.5 m, why submarines use VLF.",
        apply: |s| single(s, 1e4, Material::new(81.0, 1.0, 4.0)),
    },
    Preset {
        title: "Copper, 1 GHz",
        about: "δ ≈ 2 µm; α = β; H lags E by 45°.",
        apply: |s| single(s, 1e9, Material::new(1.0, 1.0, 5.8e7)),
    },
    Preset {
        title: "Pulse in a lossless dielectric",
        about: "The burst keeps its shape and size.",
        apply: |s| {
            single(s, 1e9, Material::new(4.0, 1.0, 0.0));
            s.signal = Signal::Pulse;
            s.cycles = 3.0;
        },
    },
    Preset {
        title: "Pulse in a lossy medium",
        about: "The burst shrinks as it travels; compare with the dashed one.",
        apply: |s| {
            let mut m = Material::new(4.0, 1.0, 0.0);
            m.sigma = m.sigma_for(1e9, 0.12);
            single(s, 1e9, m);
            s.signal = Signal::Pulse;
            s.cycles = 3.0;
        },
    },
    Preset {
        title: "Air onto glass (εr = 4)",
        about: "Γ = −1/3, τ = 2/3: 11 % reflected, SWR 2.",
        apply: |s| boundary(s, 1e9, Material::VACUUM, Material::new(4.0, 1.0, 0.0)),
    },
    Preset {
        title: "Glass into air",
        about: "Γ = +1/3: E peaks at the boundary instead.",
        apply: |s| boundary(s, 1e9, Material::new(4.0, 1.0, 0.0), Material::VACUUM),
    },
    Preset {
        title: "Air onto seawater, 1 GHz",
        about: "Most reflects; the rest is absorbed within centimetres.",
        apply: |s| boundary(s, 1e9, Material::VACUUM, Material::new(81.0, 1.0, 4.0)),
    },
    Preset {
        title: "Air onto copper, 1 GHz",
        about: "Almost a perfect mirror: standing wave, surface current.",
        apply: |s| boundary(s, 1e9, Material::VACUUM, Material::new(1.0, 1.0, 5.8e7)),
    },
];
