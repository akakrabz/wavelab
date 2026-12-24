//! Everything the antenna lab remembers.

use lab_ui::scene3d::ShadowMap;
use lab_ui::{fmt, Clock};
use rf_core::{
    Antenna, ArrayAxis, Cut, CutReport, Direction, Element, LinearArray, Radiation, Taper, C0,
};
use std::rc::Rc;

use crate::field::Wave;
use crate::solid::Surface;

/// Which radiator each element is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementKind {
    Isotropic,
    Hertzian,
    Dipole,
}

/// The large view in the middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Two polar cuts.
    Cuts,
    /// 3-D pattern surface.
    Solid,
    /// Animated wave map.
    Wave,
}

/// How pattern values become lengths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scale {
    Field,
    Power,
    Db,
}

impl Scale {
    /// Plot length 0…1 of a normalized field.
    pub fn map(self, v: f64, floor_db: f64) -> f64 {
        let v = v.clamp(0.0, 1.0);
        match self {
            Scale::Field => v,
            Scale::Power => v * v,
            Scale::Db => (1.0 - 20.0 * v.log10() / floor_db).clamp(0.0, 1.0),
        }
    }

    /// A normalized field in this scale's words.
    pub fn text(self, v: f64) -> String {
        match self {
            Scale::Field => fmt::fixed(v, 3),
            Scale::Power => fmt::fixed(v * v, 3),
            Scale::Db => db_text(v),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Scale::Field => "field  |F| / max",
            Scale::Power => "power  |F|² / max",
            Scale::Db => "dB",
        }
    }
}

/// `20·log₁₀ v` with a unit.
pub fn db_text(v: f64) -> String {
    // below −180 dB is numerical dust
    if v < 1e-9 {
        "−∞ dB".into()
    } else {
        format!("{} dB", fmt::fixed(20.0 * v.log10(), 1))
    }
}

/// Plane of the wave map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plane {
    Xz,
    Xy,
}

/// One of the two polar cuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Elevation,
    Azimuth,
}

/// Which layers are visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Show {
    /// Array factor (or pattern) plot.
    pub factor: bool,
    pub sketch: bool,
    /// Small cuts beside 3-D and wave.
    pub side_cuts: bool,
    /// Beam, half-power and null marks.
    pub marks: bool,
    /// Wave map times distance r.
    pub compensate: bool,
}

impl Default for Show {
    fn default() -> Self {
        Self {
            factor: true,
            sketch: true,
            side_cuts: true,
            marks: true,
            compensate: true,
        }
    }
}

/// Pattern numbers for one set of inputs.
pub struct Solved {
    pub ant: Antenna,
    pub rad: Radiation,
    pub elev_cut: Cut,
    pub elev: CutReport,
    pub azim: CutReport,
}

impl Solved {
    fn new(ant: Antenna, elev_cut: Cut) -> Self {
        let rad = ant.radiation();
        // deeper than this is a null
        let floor = 1e-7 * rad.peak;
        Self {
            ant,
            rad,
            elev_cut,
            elev: ant.cut(&elev_cut, floor),
            azim: ant.cut(&Cut::AZIMUTH, floor),
        }
    }

    pub fn cut(&self, which: Which) -> (Cut, &CutReport) {
        match which {
            Which::Elevation => (self.elev_cut, &self.elev),
            Which::Azimuth => (Cut::AZIMUTH, &self.azim),
        }
    }

    /// Field relative to the global maximum.
    pub fn level(&self, d: Direction) -> f64 {
        self.ant.pattern(d) / self.rad.peak
    }

    /// Same along a unit vector; faster.
    pub fn level_along(&self, u: [f64; 3]) -> f64 {
        self.ant.pattern_unit(u) / self.rad.peak
    }
}

pub struct AntennaState {
    pub kind: ElementKind,
    /// Dipole length in wavelengths.
    pub len_wl: f64,
    /// Hertzian length; only sets R.
    pub short_wl: f64,
    /// Only sizes in metres use it.
    pub freq_hz: f64,
    pub n: usize,
    pub spacing_wl: f64,
    /// Progressive phase α, degrees.
    pub phase_deg: f64,
    /// Beam angle from the axis, degrees.
    pub steer_deg: f64,
    pub axis: ArrayAxis,
    pub taper: Taper,
    pub view: View,
    pub scale: Scale,
    pub floor_db: f64,
    /// φ of the elevation cut, degrees.
    pub cut_phi_deg: f64,
    /// Cursor angle in each cut, degrees.
    pub cursor_el: f64,
    pub cursor_az: f64,
    /// The cursor moved last.
    pub active: Which,
    pub plane: Plane,
    /// Camera of the 3-D view, radians.
    pub yaw: f32,
    pub pitch: f32,
    /// Time in periods.
    pub clock: Clock,
    pub show: Show,
    pub(crate) solved: Option<Rc<Solved>>,
    pub(crate) surface: Option<(Antenna, Rc<Surface>)>,
    pub(crate) wave: Option<Wave>,
    /// Shadow under the 3-D pattern.
    pub(crate) shade: ShadowMap,
}

impl Default for AntennaState {
    fn default() -> Self {
        Self {
            kind: ElementKind::Dipole,
            len_wl: 0.5,
            short_wl: 0.02,
            freq_hz: 300e6,
            n: 1,
            spacing_wl: 0.5,
            phase_deg: 0.0,
            steer_deg: 90.0,
            axis: ArrayAxis::X,
            taper: Taper::Uniform,
            view: View::Cuts,
            scale: Scale::Field,
            floor_db: -30.0,
            cut_phi_deg: 0.0,
            cursor_el: 60.0,
            cursor_az: 30.0,
            active: Which::Elevation,
            plane: Plane::Xy,
            yaw: 0.62,
            pitch: 0.42,
            clock: Clock::new(0.5),
            show: Show::default(),
            solved: None,
            surface: None,
            wave: None,
            shade: ShadowMap::default(),
        }
    }
}

impl AntennaState {
    pub fn element(&self) -> Element {
        match self.kind {
            ElementKind::Isotropic => Element::Isotropic,
            ElementKind::Hertzian => Element::Hertzian,
            ElementKind::Dipole => Element::Dipole {
                len_wl: self.len_wl,
            },
        }
    }

    pub fn array(&self) -> LinearArray {
        LinearArray {
            n: self.n.clamp(1, 32),
            spacing_wl: self.spacing_wl,
            phase: self.phase_deg.to_radians(),
            axis: self.axis,
            taper: self.taper,
        }
    }

    pub fn antenna(&self) -> Antenna {
        Antenna {
            element: self.element(),
            array: self.array(),
        }
    }

    /// Free-space wavelength, metres.
    pub fn wavelength(&self) -> f64 {
        C0 / self.freq_hz
    }

    /// Plane the wave map really uses.
    pub fn wave_plane(&self) -> Plane {
        // a z array lies only in x–z
        if self.axis == ArrayAxis::Z || self.n <= 1 {
            Plane::Xz
        } else {
            self.plane
        }
    }

    /// Pattern numbers, redone on change.
    pub fn solved(&mut self) -> Rc<Solved> {
        let ant = self.antenna();
        let cut = Cut::Elevation {
            phi: self.cut_phi_deg.to_radians(),
        };
        match &self.solved {
            Some(s) if s.ant == ant && s.elev_cut == cut => s.clone(),
            _ => {
                let s = Rc::new(Solved::new(ant, cut));
                self.solved = Some(s.clone());
                s
            }
        }
    }

    /// Set α to aim at `steer_deg`.
    pub fn apply_steer(&mut self) {
        let alpha = self.array().phase_for(self.steer_deg.to_radians());
        self.phase_deg = alpha.to_degrees();
    }

    /// The full-height lobe being steered.
    ///
    /// `m` and `cosγ₀`. Wide spacing gives
    /// several; the steer slider picks.
    pub fn steered_lobe(&self) -> Option<(i32, f64)> {
        self.array().lobe_near(self.steer_deg.to_radians())
    }

    /// Make `steer_deg` follow α and d.
    ///
    /// Stays with the lobe being steered.
    pub fn sync_steer(&mut self) {
        // none visible: clamp to end-fire
        let clamped = -self.phase_deg.to_radians() / self.array().kd();
        let c = self.steered_lobe().map_or(clamped, |l| l.1);
        self.steer_deg = c.clamp(-1.0, 1.0).acos().to_degrees();
    }

    /// Direction under a cut's cursor.
    pub fn cursor(&self, which: Which) -> Direction {
        match which {
            Which::Elevation => Cut::Elevation {
                phi: self.cut_phi_deg.to_radians(),
            }
            .direction(self.cursor_el.to_radians()),
            Which::Azimuth => Cut::AZIMUTH.direction(self.cursor_az.to_radians()),
        }
    }

    /// `--view` names from the command line.
    pub fn set_view(&mut self, name: &str) {
        self.view = match name {
            "3d" | "solid" => View::Solid,
            "wave" | "waves" => View::Wave,
            _ => View::Cuts,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales() {
        assert_eq!(Scale::Field.map(0.5, -30.0), 0.5);
        assert_eq!(Scale::Power.map(0.5, -30.0), 0.25);
        assert!((Scale::Db.map(0.1, -40.0) - 0.5).abs() < 1e-12);
        assert_eq!(Scale::Db.map(0.0, -40.0), 0.0);
        assert_eq!(Scale::Db.map(1e-6, -40.0), 0.0);
        assert_eq!(Scale::Db.map(1.0, -40.0), 1.0);
        assert_eq!(Scale::Db.text(0.1), "−20.0 dB");
        assert_eq!(db_text(0.0), "−∞ dB");
    }

    #[test]
    fn steering_round_trip() {
        let mut st = AntennaState {
            n: 8,
            steer_deg: 60.0,
            ..Default::default()
        };
        st.apply_steer();
        assert!((st.phase_deg + 90.0).abs() < 1e-9);
        st.steer_deg = 0.0;
        st.sync_steer();
        assert!((st.steer_deg - 60.0).abs() < 1e-9);
        // out of range clamps to end-fire
        st.spacing_wl = 0.1;
        st.phase_deg = -120.0;
        st.sync_steer();
        assert_eq!(st.steer_deg, 0.0);
    }

    #[test]
    fn steering_keeps_its_lobe() {
        for d in [0.5, 0.8, 1.0, 1.5] {
            for g in [0.0, 30.0, 75.0, 120.0, 180.0] {
                let mut st = AntennaState {
                    n: 8,
                    spacing_wl: d,
                    steer_deg: g,
                    ..Default::default()
                };
                st.apply_steer();
                assert!(st.phase_deg.abs() <= 180.0 + 1e-9);
                // read-out names the slider's lobe
                let (m, c) = st.steered_lobe().unwrap();
                assert!((c - g.to_radians().cos()).abs() < 1e-9, "{d} {g} {m}");
                st.sync_steer();
                assert!((st.steer_deg - g).abs() < 1e-5, "{d} {g}");
            }
        }
        // −α/kd alone would say 112.6°
        let mut st = AntennaState {
            n: 8,
            spacing_wl: 0.8,
            steer_deg: 30.0,
            ..Default::default()
        };
        st.apply_steer();
        let plain = st.array().beam_cos().unwrap().acos().to_degrees();
        assert!((plain - 112.6).abs() < 0.1);
        assert_eq!(st.steered_lobe().unwrap().0, 1);
        // dragging d follows the same beam
        st.spacing_wl = 0.81;
        st.sync_steer();
        assert!((st.steer_deg - 30.0).abs() < 3.0);
    }

    #[test]
    fn solved_is_cached() {
        let mut st = AntennaState::default();
        let a = st.solved();
        let b = st.solved();
        assert!(Rc::ptr_eq(&a, &b));
        st.len_wl = 1.0;
        let c = st.solved();
        assert!(!Rc::ptr_eq(&a, &c));
        assert!((c.rad.peak - 2.0).abs() < 1e-9);
        assert!((a.level(Direction::new(std::f64::consts::FRAC_PI_2, 0.0)) - 1.0).abs() < 1e-9);
    }
}
