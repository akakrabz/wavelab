//! Interactive Smith chart for egui.
//!
//! Immediate mode: grid rebuilt every frame,
//! so density follows zoom, nothing cached.
//!
//! [`show`] draws the chart; [`panels`] the controls.
//! All act on one [`SmithState`].

pub mod chart;
pub mod fmt;
pub mod grid;
pub mod panels;
pub mod state;
pub mod view;

pub use chart::{show, ChartResponse};
pub use rf_core;
pub use state::{Marker, Options, Overlay, SmithState, Tool};
pub use view::{Transform, View};
