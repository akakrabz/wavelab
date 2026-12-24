//! Plane waves in lossless and lossy media.
//!
//! [`show`] draws the animation; [`panels`] the controls.
//! All act on one [`MediaState`].

pub mod panels;
pub mod presets;
pub mod state;
pub mod view;

pub use presets::{Preset, PRESETS};
pub use state::{MediaState, Scene, Show, Signal, View};
pub use view::show;
