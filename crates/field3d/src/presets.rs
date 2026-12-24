//! Ready-made scenes for the Field 3-D tab.

use lab_ui::scene3d::CameraPreset;
use rf_core::{Antenna, ArrayAxis, Element, LinearArray, Taper};

use crate::layers::slices::{Normal, Slices};
use crate::model::Pose;
use crate::state::{default_camera, FieldState};

/// A scene to load in one click.
pub struct Preset {
    pub title: &'static str,
    pub about: &'static str,
    pub apply: fn(&mut FieldState),
}

fn half_wave() -> Antenna {
    Antenna::single(Element::Dipole { len_wl: 0.5 })
}

/// Half-wave dipoles in a row along x′.
fn row(n: usize, spacing_wl: f64, phase_deg: f64) -> Antenna {
    Antenna {
        element: Element::Dipole { len_wl: 0.5 },
        array: LinearArray {
            n,
            spacing_wl,
            phase: phase_deg.to_radians(),
            axis: ArrayAxis::X,
            taper: Taper::Uniform,
        },
    }
}

/// Pose, box and view; optional local emitter.
/// Slice plane through the emitter.
fn slice(st: &mut FieldState, normal: Normal) {
    if let Some(s) = st.layers.find_mut::<Slices>() {
        s.set_enabled_plane(normal);
    }
    // arrows sit on the slice
    if let Some(g) = st.layers.find_mut::<crate::layers::glyphs::Glyphs>() {
        g.set_plane(normal, 0.0);
    }
}

fn scene(st: &mut FieldState, ant: Option<Antenna>, pose: Pose, half: f64, view: CameraPreset) {
    match ant {
        Some(a) => {
            st.linked = false;
            st.antenna = a;
        }
        None => st.set_linked(true),
    }
    st.pose = pose;
    st.half = half;
    st.camera = default_camera(half);
    st.camera.look(view);
    st.camera.set_home();
    st.clock.t = 0.0;
    slice(st, Normal::Y);
}

/// Switch on exactly the named layers.
fn only(st: &mut FieldState, names: &[&str]) {
    for i in 0..st.layers.len() {
        let on = names.contains(&st.layers.get(i).name());
        st.layers.get_mut(i).set_enabled(on);
    }
}

pub const PRESETS: &[Preset] = &[
    Preset {
        title: "Antennas-tab emitter, centred",
        about: "Whatever the Antennas tab is set to, at the centre of a ±4 λ box.",
        apply: |s| scene(s, None, Pose::default(), 4.0, CameraPreset::Iso),
    },
    Preset {
        title: "Half-wave dipole, centred",
        about: "Vertical λ/2 dipole: Ez in the x–z plane shows the doughnut forming within a wavelength.",
        apply: |s| scene(s, Some(half_wave()), Pose::default(), 4.0, CameraPreset::Iso),
    },
    Preset {
        title: "Dipole tilted 45°",
        about: "Same dipole leaned 45° toward +x: the nulls follow the wire axis.",
        apply: |s| {
            let pose = Pose {
                tilt_deg: 45.0,
                ..Default::default()
            };
            scene(s, Some(half_wave()), pose, 4.0, CameraPreset::Iso);
        },
    },
    Preset {
        title: "8 dipoles, steered 30°",
        about: "Antennas-tab example: d = λ/2, α = −90°; the beam leaves 30° off broadside.",
        apply: |s| {
            scene(s, Some(row(8, 0.5, -90.0)), Pose::default(), 5.0, CameraPreset::Iso);
            slice(s, Normal::Z);
        },
    },
    Preset {
        title: "Two-element cardioid",
        about: "Two half-wave dipoles λ/4 apart, fed 90° apart: waves add toward +x, cancel toward −x.",
        apply: |s| {
            scene(s, Some(row(2, 0.25, -90.0)), Pose::default(), 3.0, CameraPreset::Iso);
            slice(s, Normal::Z);
        },
    },
    Preset {
        title: "Emitter in a corner",
        about: "The Antennas-tab emitter near a corner of a ±4 λ box: free space, no walls.",
        apply: |s| {
            let pose = Pose {
                position: [-2.5, -2.5, -2.0],
                ..Default::default()
            };
            scene(s, None, pose, 4.0, CameraPreset::Iso);
        },
    },
    Preset {
        title: "Steered beam: power flow",
        about: "8 dipoles steered 30°: energy packets ride the Poynting streamlines into the two beams.",
        apply: |s| {
            scene(s, Some(row(8, 0.5, -90.0)), Pose::default(), 5.0, CameraPreset::Iso);
            slice(s, Normal::Z);
            only(s, &["Field slice", "Power flow"]);
        },
    },
    Preset {
        title: "Dipole: E arrows on the slice",
        about: "E loops around the wire in the near field and lies along θ̂ farther out.",
        apply: |s| {
            scene(s, Some(half_wave()), Pose::default(), 3.0, CameraPreset::Iso);
            only(s, &["Field slice", "Vector glyphs"]);
        },
    },
    Preset {
        title: "Cardioid: wavefront shells",
        about: "Shells are bright toward +x and vanish toward the null at −x.",
        apply: |s| {
            scene(s, Some(row(2, 0.25, -90.0)), Pose::default(), 4.0, CameraPreset::Iso);
            only(s, &["Wavefront shells", "Power flow"]);
        },
    },
    Preset {
        title: "Probe the near field",
        about: "Move the probe toward the dipole: |E|/|H| leaves 377 Ω and E, H drift out of phase.",
        apply: |s| {
            scene(s, Some(half_wave()), Pose::default(), 3.0, CameraPreset::Iso);
            only(s, &["Field slice", "Probe"]);
        },
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_load_and_solve() {
        for (i, p) in PRESETS.iter().enumerate() {
            let mut st = FieldState::default();
            (p.apply)(&mut st);
            let (src, _) = st.source();
            assert!(!src.elements().is_empty(), "{}", p.title);
            assert!(st.half >= 1.0 && !p.about.is_empty());
            let inside = st.pose.position.iter().all(|c| c.abs() <= st.half);
            assert!(inside, "preset {i}");
        }
        let mut st = FieldState::default();
        (PRESETS[3].apply)(&mut st);
        assert!(!st.linked);
        assert_eq!(st.antenna.array.n, 8);
        assert_eq!(st.layers.find_mut::<Slices>().unwrap().normal, Normal::Z);
        (PRESETS[0].apply)(&mut st);
        assert!(st.linked);
    }
}
