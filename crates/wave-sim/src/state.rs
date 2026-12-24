//! Everything the wave simulator remembers.

use lab_ui::Clock;
use rf_core::{Interface, Material, PlaneWave, Pulse, PulseSpec};

/// What is being simulated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// A wave travelling in one medium.
    Single,
    /// Normal incidence on a plane boundary.
    Boundary,
}

/// Source waveform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Sine,
    /// Gaussian burst of the carrier.
    Pulse,
}

/// How the fields are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// E and H on one graph.
    Graph,
    /// E vertical, H in perspective.
    Oblique,
}

/// Which layers are visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Show {
    pub e: bool,
    pub h: bool,
    pub envelope: bool,
    /// Same medium with σ = 0.
    pub reference: bool,
    /// δ and λ markers.
    pub markers: bool,
    /// Incident and reflected parts.
    pub parts: bool,
    /// The power plot underneath.
    pub power: bool,
}

impl Default for Show {
    fn default() -> Self {
        Self {
            e: true,
            h: true,
            envelope: true,
            reference: true,
            markers: true,
            parts: false,
            power: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PulseKey {
    medium: Material,
    spec: PulseSpec,
    span: f64,
}

pub struct MediaState {
    pub scene: Scene,
    pub signal: Signal,
    pub view: View,
    pub freq_hz: f64,
    /// The medium; region 2 at a boundary.
    pub medium: Material,
    /// Incidence side of a boundary.
    pub medium1: Material,
    /// Last non-zero σ, for the toggle.
    pub sigma_memory: f64,
    pub sigma_memory1: f64,
    /// Pulse length in carrier periods.
    pub cycles: f64,
    pub auto_span: bool,
    /// Window length in wavelengths.
    pub span_wl: f64,
    /// Time in carrier periods.
    pub clock: Clock,
    pub show: Show,
    pulse: Option<(PulseKey, Pulse)>,
}

impl Default for MediaState {
    fn default() -> Self {
        Self {
            scene: Scene::Single,
            signal: Signal::Sine,
            view: View::Graph,
            freq_hz: 1e9,
            medium: Material::new(4.0, 1.0, 0.05),
            medium1: Material::VACUUM,
            sigma_memory: 0.05,
            sigma_memory1: 0.01,
            cycles: 3.0,
            auto_span: true,
            span_wl: 4.0,
            clock: Clock::new(0.35),
            show: Show::default(),
            pulse: None,
        }
    }
}

impl MediaState {
    pub fn wave(&self) -> PlaneWave {
        self.medium.wave(self.freq_hz)
    }

    pub fn interface(&self) -> Interface {
        Interface::new(&self.medium1, &self.medium, self.freq_hz)
    }

    /// Switch conduction off or back on.
    pub fn set_lossless(&mut self, lossless: bool) {
        if lossless {
            if self.medium.sigma > 0.0 {
                self.sigma_memory = self.medium.sigma;
            }
            self.medium.sigma = 0.0;
        } else if self.medium.sigma == 0.0 {
            self.medium.sigma = self.sigma_memory.max(1e-6);
        }
    }

    /// Window length in metres.
    pub fn span(&self) -> f64 {
        let w = self.wave();
        let wl = w.wavelength();
        if !self.auto_span {
            return self.span_wl * wl;
        }
        match self.signal {
            Signal::Sine => (6.0 * wl).min(5.0 * w.depth()),
            Signal::Pulse => {
                let full = (4.0 * self.cycles).max(8.0) * wl;
                if 6.0 * w.depth() < full {
                    (6.0 * w.depth()).max(2.0 * wl)
                } else {
                    full
                }
            }
        }
    }

    /// Windows left and right of a boundary.
    pub fn boundary_spans(&self) -> (f64, f64) {
        let i = self.interface();
        let left = (2.0 * i.w1.wavelength()).min(1.5 * i.w1.depth());
        let right = if self.auto_span {
            (2.0 * i.w2.wavelength()).min(5.0 * i.w2.depth())
        } else {
            self.span_wl * i.w2.wavelength()
        };
        (left, right)
    }

    /// The synthesized pulse, rebuilt on change.
    pub fn pulse(&mut self) -> &Pulse {
        let key = PulseKey {
            medium: self.medium,
            spec: PulseSpec {
                carrier_hz: self.freq_hz,
                cycles: self.cycles,
            },
            span: self.span(),
        };
        if self.pulse.as_ref().map(|(k, _)| *k) != Some(key) {
            self.pulse = Some((key, Pulse::new(&key.medium, key.spec, key.span)));
        }
        &self.pulse.as_ref().unwrap().1
    }
}
