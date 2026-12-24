//! Everything the line visualizer remembers.

use lab_ui::Clock;
use rf_core::{Bounce, LineCircuit, Load, Source, C0, C64};

/// Which analysis is on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Sinusoidal steady state, phasors.
    Steady,
    /// Step or pulse, bounce diagram.
    Transient,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadKind {
    Matched,
    Short,
    Open,
    Custom,
}

/// Which layers are visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Show {
    /// Forward and backward waves separately.
    pub parts: bool,
    pub envelope: bool,
    pub current: bool,
    pub impedance: bool,
}

impl Default for Show {
    fn default() -> Self {
        Self {
            parts: false,
            envelope: true,
            current: true,
            impedance: true,
        }
    }
}

pub struct LineState {
    pub mode: Mode,
    pub z0: f64,
    /// Generator voltage, peak or step height.
    pub vg: f64,
    /// Velocity as a fraction of c.
    pub vf: f64,
    pub show: Show,

    // sinusoidal steady state
    pub freq_hz: f64,
    /// Line length in wavelengths.
    pub len_wl: f64,
    /// One-way loss of the line, dB.
    pub loss_db: f64,
    pub rg: f64,
    pub xg: f64,
    pub load_kind: LoadKind,
    pub rl: f64,
    pub xl: f64,
    /// Probe position, 0 generator to 1 load.
    pub probe: f64,
    /// Time in periods.
    pub clock: Clock,

    // transient
    pub t_rg: f64,
    pub t_rl: f64,
    pub t_open: bool,
    pub pulse: bool,
    /// Pulse width in one-way delays.
    pub width: f64,
    /// Delays shown on the diagram.
    pub t_max: f64,
    /// Physical length for the delay readout.
    pub len_m: f64,
    /// Time in one-way delays.
    pub tclock: Clock,
}

impl Default for LineState {
    fn default() -> Self {
        Self {
            mode: Mode::Steady,
            z0: 50.0,
            vg: 1.0,
            vf: 0.66,
            show: Show::default(),
            freq_hz: 1e8,
            len_wl: 1.25,
            loss_db: 0.0,
            rg: 50.0,
            xg: 0.0,
            load_kind: LoadKind::Custom,
            rl: 100.0,
            xl: 50.0,
            probe: 0.6,
            clock: Clock::new(0.35),
            t_rg: 25.0,
            t_rl: 100.0,
            t_open: false,
            pulse: false,
            width: 0.4,
            t_max: 8.0,
            len_m: 3.0,
            tclock: Clock::new(0.6),
        }
    }
}

impl LineState {
    pub fn load(&self) -> Load {
        match self.load_kind {
            LoadKind::Matched => Load::Impedance(C64::new(self.z0, 0.0)),
            LoadKind::Short => Load::SHORT,
            LoadKind::Open => Load::Open,
            LoadKind::Custom => Load::Impedance(C64::new(self.rl, self.xl)),
        }
    }

    pub fn circuit(&self) -> LineCircuit {
        LineCircuit {
            z0: self.z0,
            len_wl: self.len_wl,
            loss_db: self.loss_db,
            vg: self.vg,
            zg: C64::new(self.rg, self.xg),
            load: self.load(),
        }
    }

    pub fn bounce(&self) -> Bounce {
        Bounce {
            z0: self.z0,
            rg: self.t_rg,
            rl: if self.t_open {
                f64::INFINITY
            } else {
                self.t_rl
            },
            vg: self.vg,
            source: if self.pulse {
                Source::Pulse { width: self.width }
            } else {
                Source::Step
            },
        }
    }

    /// Wavelength on the line, metres.
    pub fn wavelength(&self) -> f64 {
        self.vf * C0 / self.freq_hz
    }

    /// One-way delay of the transient line.
    pub fn delay(&self) -> f64 {
        self.len_m / (self.vf * C0)
    }

    /// Probe distance from the load, wavelengths.
    pub fn probe_d(&self) -> f64 {
        (1.0 - self.probe) * self.len_wl
    }

    /// Active animation clock.
    pub fn clock_mut(&mut self) -> &mut Clock {
        match self.mode {
            Mode::Steady => &mut self.clock,
            Mode::Transient => &mut self.tclock,
        }
    }
}
