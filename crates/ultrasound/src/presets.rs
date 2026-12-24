//! Ready-made scenes.

use sonic_core::echo::Method;
use sonic_core::{ArraySpec, Law, Layout, Scan};

use crate::panels::PARTS;
use crate::setup::{Config, Setup};
use crate::views::image::{ImageView, Scene};
use crate::views::pulse::{Obstacle, PulseView, Quantity};
use crate::views::space::{Look, SpaceView};
use crate::views::{View, Views};

pub struct Preset {
    pub title: &'static str,
    pub about: &'static str,
    pub apply: fn(&mut Setup, &mut Views),
}

fn load(st: &mut Setup, v: &mut Views, view: &str, cfg: Config) {
    st.cfg = cfg;
    st.clock.t = 0.0;
    st.scan_time = 6.0;
    if let Some(space) = v.find_mut::<SpaceView>() {
        space.look = Look::default();
    }
    v.pick(view);
}

/// Focus in the x–z plane, millimetres.
fn focus(x: f64, z: f64) -> Law {
    Law::Focus {
        at: [x * 1e-3, 0.0, z * 1e-3],
    }
}

/// 10 mm, 40 kHz parts in air.
fn air(layout: Layout, pitch_mm: f64, law: Law) -> Config {
    Config {
        spec: ArraySpec {
            layout,
            pitch: pitch_mm * 1e-3,
            ..Default::default()
        },
        law,
        ..Default::default()
    }
}

const GRID8: Layout = Layout::Grid { nx: 8, ny: 8 };

/// A line of one MHz part.
fn line(part: usize, n: usize, law: Law) -> Config {
    let mut c = Config::default();
    PARTS[part].fit(&mut c);
    c.spec.layout = Layout::Line { n };
    c.law = law;
    c
}

/// 64 half-wave elements in tissue.
fn probe(law: Law) -> Config {
    line(2, 64, law)
}

/// The bat16 receiver, run backwards.
///
/// 16 small ports in a line, λ/2 apart.
fn bat16(deg: f64) -> Config {
    let law = Law::Steer {
        theta: deg.to_radians(),
        phi: 0.0,
    };
    let mut c = air(Layout::Line { n: 16 }, 4.29, law);
    c.spec.radius = 1.3e-3;
    c
}

pub const PRESETS: &[Preset] = &[
    Preset {
        title: "8×8 air array, focused",
        about: "64 transducers of 10 mm at 40 kHz focused 10 cm above the board: a 14 mm spot.",
        apply: |s, v| load(s, v, "beam", Config::default()),
    },
    Preset {
        title: "8×8 air array, sector scan",
        about: "Focus swept ±34°. The grating lobe matches the beam near 25° and wins beyond.",
        apply: |s, v| {
            let c = Config {
                scan: Scan::Sector { half_angle: 0.6 },
                ..Default::default()
            };
            load(s, v, "beam", c);
        },
    },
    Preset {
        title: "Medical line array, 3 MHz",
        about: "64 elements at half-wave pitch in tissue: no grating lobes at any angle.",
        apply: |s, v| load(s, v, "beam", probe(focus(0.0, 30.0))),
    },
    Preset {
        title: "Hexagonal board, usable scan",
        about: "61 parts at 10.5 mm, 16 phase steps, swept ±14°: grating lobes stay about 6 dB down.",
        apply: |s, v| {
            let c = Config {
                scan: Scan::Sector { half_angle: 0.244 },
                phase_steps: 16,
                ..air(Layout::Hex { rings: 4 }, 10.5, focus(0.0, 150.0))
            };
            load(s, v, "beam", c);
        },
    },
    Preset {
        title: "Steered plane wave, 20°",
        about: "Not focused: the beam forms far away, with its grating lobe 2 dB down at −31°.",
        apply: |s, v| {
            let law = Law::Steer {
                theta: 20f64.to_radians(),
                phi: 0.0,
            };
            load(s, v, "beam", air(GRID8, 10.0, law));
        },
    },
    Preset {
        title: "16×16 board in 3-D",
        about: "256 parts focused at 20 cm: against 8×8 at that range, half the spot and 3.5 times the pressure.",
        apply: |s, v| {
            let grid = Layout::Grid { nx: 16, ny: 16 };
            load(s, v, "3-d", air(grid, 10.0, focus(0.0, 200.0)));
        },
    },
    Preset {
        title: "Raster scan in 3-D",
        about: "The focus draws lines over a plane 12 cm up, as in scanning or haptics.",
        apply: |s, v| {
            let c = Config {
                scan: Scan::Raster {
                    width: 60e-3,
                    height: 60e-3,
                    lines: 6,
                },
                ..air(GRID8, 10.0, focus(0.0, 120.0))
            };
            load(s, v, "3-d", c);
            s.scan_time = 12.0;
        },
    },
    Preset {
        title: "Sparse grid, steered",
        about: "64 parts 14 mm apart, aimed at 20°: a grating lobe rivals the beam.",
        apply: |s, v| load(s, v, "beam", air(GRID8, 14.0, focus(51.0, 140.0))),
    },
    Preset {
        title: "Sparse spiral, steered",
        about: "Same 64 parts and aim as the sparse grid: the lobes smear into a raised floor.",
        apply: |s, v| {
            let spiral = Layout::Spiral { n: 64 };
            load(s, v, "beam", air(spiral, 14.0, focus(51.0, 140.0)));
        },
    },
    Preset {
        title: "Coarse phases, 8 steps",
        about: "45° steps cost about 0.2 dB at the focus; 16 steps are enough for most builds.",
        apply: |s, v| {
            let c = Config {
                phase_steps: 8,
                ..air(GRID8, 10.0, focus(20.0, 150.0))
            };
            load(s, v, "beam", c);
        },
    },
    Preset {
        title: "Dead elements",
        about: "Seven of 64 silent: about 1 dB less at the focus, and higher side lobes.",
        apply: |s, v| {
            let c = Config {
                dead: vec![3, 18, 19, 27, 36, 45, 58],
                ..Default::default()
            };
            load(s, v, "beam", c);
        },
    },
    Preset {
        title: "Vortex in 3-D",
        about: "Phase turns once round the axis: a bright ring round a silent core.",
        apply: |s, v| {
            let law = Law::Vortex {
                at: [0.0, 0.0, 80e-3],
                charge: 1,
            };
            load(s, v, "3-d", air(GRID8, 10.0, law));
        },
    },
    Preset {
        title: "Focusing by delay",
        about: "Outer elements fire first, so every wavefront reaches the focus together.",
        apply: |s, v| {
            load(s, v, "3-d", air(GRID8, 10.0, focus(0.0, 100.0)));
            if let Some(space) = v.find_mut::<SpaceView>() {
                space.look = Look {
                    fronts: true,
                    planes: [false; 3],
                    levels: [false, true, false],
                    ..Look::default()
                };
            }
        },
    },
    Preset {
        title: "Twin trap",
        about: "Half the board in antiphase: two lobes that hold a light bead between them.",
        apply: |s, v| {
            let law = Law::Twin {
                at: [0.0, 0.0, 40e-3],
            };
            load(s, v, "beam", air(GRID8, 10.0, law));
        },
    },
    Preset {
        title: "Two foci",
        about: "Alternate elements serve two points 6 cm apart, each at about half the pressure.",
        apply: |s, v| {
            let law = Law::TwoFoci {
                a: [-30e-3, 0.0, 120e-3],
                b: [30e-3, 0.0, 120e-3],
            };
            load(s, v, "beam", air(GRID8, 10.0, law));
        },
    },
    Preset {
        title: "NDT array in steel, 45°",
        about: "64 elements at 5 MHz focus 20 mm deep at 45°, as for a weld; shear waves left out.",
        apply: |s, v| load(s, v, "beam", line(3, 64, focus(20.0, 20.0))),
    },
    Preset {
        title: "Imaging demo",
        about: "The 3 MHz line array sweeps ±34° and listens for echoes.",
        apply: |s, v| {
            let c = Config {
                scan: Scan::Sector { half_angle: 0.6 },
                ..probe(focus(0.0, 30.0))
            };
            load(s, v, "imag", c);
        },
    },
    Preset {
        title: "Burst on an obstacle",
        about: "16 small parts send a short 40 kHz burst, focused 10 cm away, past an obstacle.",
        apply: |s, v| {
            let row = Layout::Line { n: 16 };
            let mut c = air(row, 5.0, focus(0.0, 100.0));
            // small parts: no grating lobes
            c.spec.radius = 2.2e-3;
            load(s, v, "time", c);
        },
    },
    Preset {
        title: "bat16: 16-element line, 30°",
        about: "bat16 microphone ports, 4.29 mm = λ/2 apart, by reciprocity as sources: one beam at 30°.",
        apply: |s, v| load(s, v, "beam", bat16(30.0)),
    },
    Preset {
        title: "bat16: every 2nd element, 30°",
        about: "Half of bat16 silent: pitch 8.58 mm = λ, and a grating lobe as strong as the beam at −30°.",
        apply: |s, v| {
            let c = Config {
                dead: (0..16).filter(|i| i % 2 == 1).collect(),
                ..bat16(30.0)
            };
            load(s, v, "beam", c);
        },
    },
    Preset {
        title: "bat16: one emitter, two rods",
        about: "The bat16 emitter alone, two 25 mm rods 45 mm apart in range: two echoes come back.",
        apply: |s, v| {
            let mut c = air(Layout::Line { n: 1 }, 10.0, focus(0.0, 220.0));
            // −6 dB at ±37.5° needs ka = 3.6
            c.spec.radius = 5.0e-3;
            load(s, v, "time", c);
            if let Some(pulse) = v.find_mut::<PulseView>() {
                pulse.set_obstacle(Some(Obstacle::Rods));
                pulse.quantity = Quantity::Pressure;
            }
        },
    },
    Preset {
        title: "bat16: imaging two rods",
        about: "One shot, then beams formed on the 16 echoes: two rods at ±10° in 2 m of air.",
        apply: |s, v| {
            load(s, v, "imag", bat16(0.0));
            if let Some(image) = v.find_mut::<ImageView>() {
                image.choose(Scene::Rods, Method::One);
                // metres of range shown
                image.set("reach", "2000");
                image.set("angle", "50");
                // 16-cycle burst, wideband receivers
                image.set("cycles", "16");
                image.set("band", "0.1");
            }
        },
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_solve_and_choose_a_view() {
        let mut seen = [false; 4];
        for p in PRESETS {
            let mut s = Setup::default();
            let mut v = Views::default();
            (p.apply)(&mut s, &mut v);
            let sol = s.solve();
            let at = sol.law.target().unwrap_or([0.0, 0.0, 0.2]);
            let pa = sol.beam.pressure(at).norm();
            assert!(pa.is_finite() && at[2] > 0.0, "{}", p.title);
            seen[v.active] = true;
        }
        assert_eq!(seen, [true; 4], "each view has a scene");
        assert_eq!(probe(Law::Flat).medium, sonic_core::Medium::Tissue);
    }
}
