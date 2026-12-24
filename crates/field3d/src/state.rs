//! Everything the Field 3-D tab remembers.

use lab_ui::scene3d::{Camera, CameraPreset, Scene, V3};
use lab_ui::{Clock, Palette};
use rf_core::{Antenna, Element, Radiation, C0};
use std::cell::Cell;
use std::rc::Rc;

use crate::layers::{LayerCtx, Layers};
use crate::model::{describe, FieldSource, Pose};
use crate::source::make_source;

/// Scene furniture to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Show {
    pub frame: bool,
    pub floor: bool,
    pub emitter: bool,
    pub gizmo: bool,
    /// Array and z′ arrows.
    pub arrows: bool,
}

impl Default for Show {
    fn default() -> Self {
        Self {
            frame: true,
            floor: true,
            emitter: true,
            gizmo: true,
            arrows: true,
        }
    }
}

/// Box half size limits, wavelengths.
pub const HALF_RANGE: std::ops::RangeInclusive<f64> = 1.0..=12.0;

pub struct FieldState {
    /// Emitter being simulated.
    pub antenna: Antenna,
    pub freq_hz: f64,
    /// Follow the Antennas tab.
    pub linked: bool,
    /// Last configuration the Antennas tab sent.
    pub from_antennas: Option<(Antenna, f64)>,
    pub pose: Pose,
    /// Box half size, wavelengths.
    pub half: f64,
    pub camera: Camera,
    /// Time in periods.
    pub clock: Clock,
    pub layers: Layers,
    pub show: Show,
    source: Option<(Antenna, Pose, Rc<dyn FieldSource>)>,
    generation: u64,
    radiation: Option<(Antenna, Radiation)>,
    pub(crate) scene: Option<Scene>,
}

impl Default for FieldState {
    fn default() -> Self {
        let half = 4.0;
        Self {
            antenna: Antenna::single(Element::Dipole { len_wl: 0.5 }),
            freq_hz: 300e6,
            linked: true,
            from_antennas: None,
            pose: Pose::default(),
            half,
            camera: default_camera(half),
            clock: Clock::new(0.4),
            layers: Layers::new(),
            show: Show::default(),
            source: None,
            generation: 0,
            radiation: None,
            scene: None,
        }
    }
}

/// Iso view framing a box.
pub fn default_camera(half: f64) -> Camera {
    let (yaw, pitch) = CameraPreset::Iso.angles();
    let mut c = Camera::new(V3::ZERO, yaw, pitch, 4.6 * half as f32);
    c.min_distance = 0.3;
    c.max_distance = 200.0;
    c
}

impl FieldState {
    /// Antennas tab sent its configuration.
    pub fn receive(&mut self, antenna: Antenna, freq_hz: f64) {
        self.from_antennas = Some((antenna, freq_hz));
        if self.linked {
            self.antenna = antenna;
            self.freq_hz = freq_hz;
        }
    }

    /// Turn the link on or off.
    pub fn set_linked(&mut self, on: bool) {
        self.linked = on;
        if let (true, Some((a, f))) = (on, self.from_antennas) {
            self.antenna = a;
            self.freq_hz = f;
        }
    }

    /// Free-space wavelength, metres.
    pub fn wavelength(&self) -> f64 {
        C0 / self.freq_hz
    }

    /// Resize the box, keeping the framing.
    pub fn set_half(&mut self, half: f64) {
        let half = half.clamp(*HALF_RANGE.start(), *HALF_RANGE.end());
        let k = (half / self.half) as f32;
        self.camera.distance *= k;
        self.camera.target = self.camera.target * k;
        self.half = half;
        let home = default_camera(half);
        let cur = self.camera;
        self.camera = home;
        self.camera.set_home();
        self.camera.target = cur.target;
        self.camera.yaw = cur.yaw;
        self.camera.pitch = cur.pitch;
        self.camera.distance = cur.distance;
        self.camera.projection = cur.projection;
        self.clamp_position();
    }

    /// Keep the emitter inside the box.
    pub fn clamp_position(&mut self) {
        for p in &mut self.pose.position {
            *p = p.clamp(-self.half, self.half);
        }
    }

    /// Field source, rebuilt on change.
    pub fn source(&mut self) -> (Rc<dyn FieldSource>, u64) {
        match &self.source {
            Some((a, p, s)) if *a == self.antenna && *p == self.pose => {
                (s.clone(), self.generation)
            }
            _ => {
                let s = make_source(&self.antenna, &self.pose);
                self.source = Some((self.antenna, self.pose, s.clone()));
                self.generation += 1;
                (s, self.generation)
            }
        }
    }

    /// Bump the change counter, e.g. box size.
    pub fn touch(&mut self) {
        self.generation += 1;
    }

    /// Pattern numbers, cached.
    pub fn radiation(&mut self) -> Radiation {
        match &self.radiation {
            Some((a, r)) if *a == self.antenna => *r,
            _ => {
                let r = self.antenna.radiation();
                self.radiation = Some((self.antenna, r));
                r
            }
        }
    }

    /// Largest emitter dimension D, wavelengths.
    pub fn size_wl(&self) -> f64 {
        let arr = &self.antenna.array;
        let span = (arr.n.max(1) - 1) as f64 * arr.spacing_wl;
        let len = match self.antenna.element {
            Element::Dipole { len_wl } => len_wl,
            _ => 0.0,
        };
        match arr.axis {
            rf_core::ArrayAxis::Z => span + len,
            rf_core::ArrayAxis::X => span.hypot(len),
        }
    }

    /// What the status line names.
    pub fn summary(&self) -> String {
        describe(&self.antenna)
    }

    /// Context for the layers this frame.
    pub fn ctx<'a>(
        &self,
        source: &'a dyn FieldSource,
        generation: u64,
        pal: Palette,
        camera: &'a Camera,
        interacting: bool,
    ) -> LayerCtx<'a> {
        let h = self.half;
        LayerCtx {
            source,
            half: h,
            min: [-h; 3],
            max: [h; 3],
            wavelength_m: self.wavelength(),
            pal,
            generation,
            camera,
            emitter: self.pose.position,
            interacting,
            beam: self
                .radiation
                .as_ref()
                .filter(|(a, _)| *a == self.antenna)
                .map(|(_, r)| self.pose.dir(r.beam.unit())),
            budget: Cell::new(LayerCtx::BUDGET),
        }
    }

    /// `--view` camera presets.
    pub fn set_view(&mut self, name: &str) {
        if let Some(p) = CameraPreset::from_name(name) {
            self.camera.look(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rf_core::{ArrayAxis, LinearArray, Taper};

    fn array() -> Antenna {
        Antenna {
            element: Element::Dipole { len_wl: 0.5 },
            array: LinearArray {
                n: 8,
                spacing_wl: 0.5,
                phase: -std::f64::consts::FRAC_PI_2,
                axis: ArrayAxis::X,
                taper: Taper::Uniform,
            },
        }
    }

    #[test]
    fn link_follows_and_unlinks() {
        let mut st = FieldState::default();
        st.receive(array(), 1e9);
        assert_eq!(st.antenna, array());
        assert_eq!(st.freq_hz, 1e9);
        st.set_linked(false);
        st.antenna = Antenna::single(Element::Isotropic);
        st.receive(Antenna::single(Element::Hertzian), 2e9);
        assert_eq!(
            st.antenna,
            Antenna::single(Element::Isotropic),
            "local copy kept"
        );
        st.set_linked(true);
        assert_eq!(st.antenna, Antenna::single(Element::Hertzian));
        assert_eq!(st.freq_hz, 2e9);
    }

    #[test]
    fn source_cache_and_generation() {
        let mut st = FieldState::default();
        let (a, g1) = st.source();
        let (b, g2) = st.source();
        assert!(Rc::ptr_eq(&a, &b));
        assert_eq!(g1, g2);
        st.pose.tilt_deg = 45.0;
        let (_, g3) = st.source();
        assert!(g3 > g2);
    }

    #[test]
    fn box_resize_keeps_emitter_inside() {
        let mut st = FieldState::default();
        st.pose.position = [3.5, -3.5, 0.0];
        let d = st.camera.distance;
        st.set_half(2.0);
        assert_eq!(st.pose.position, [2.0, -2.0, 0.0]);
        assert!((st.camera.distance - d * 0.5).abs() < 1e-4);
        st.set_half(100.0);
        assert_eq!(st.half, 12.0);
    }

    #[test]
    fn sizes() {
        let mut st = FieldState::default();
        assert!((st.size_wl() - 0.5).abs() < 1e-12);
        st.antenna = array();
        assert!((st.size_wl() - 3.5f64.hypot(0.5)).abs() < 1e-12);
        assert_eq!(st.summary(), "8 half-wave dipoles, d = 0.5 λ, α = −90°");
    }
}
