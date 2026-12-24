//! Transmission-line circuit visualizer.
//!
//! Sinusoidal steady state and bounce transients.
//! [`show`] draws; [`panels`] holds the controls.

pub mod panels;
pub mod presets;
pub mod schematic;
pub mod state;
pub mod steady;
pub mod transient;

pub use presets::{Preset, PRESETS};
pub use state::{LineState, LoadKind, Mode, Show};

/// Draw the active mode.
pub fn show(ui: &mut egui::Ui, st: &mut LineState) {
    match st.mode {
        Mode::Steady => steady::show(ui, st),
        Mode::Transient => transient::show(ui, st),
    }
}
