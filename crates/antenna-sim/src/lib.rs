//! Antenna patterns and uniform linear arrays.
//!
//! [`show`] draws the views; [`panels`] the controls.
//! All act on one [`AntennaState`].

pub mod cuts;
pub mod factor;
pub mod field;
pub mod panels;
pub mod presets;
pub mod sketch;
pub mod solid;
pub mod state;
pub mod view;

pub use presets::{Preset, PRESETS};
pub use state::{AntennaState, ElementKind, Plane, Scale, Show, Solved, View, Which};
pub use view::show;
