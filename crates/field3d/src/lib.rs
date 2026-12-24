//! An emitter's fields in a 3-D box.
//!
//! [`show`] draws; [`panels`] holds controls.
//! Layers live in [`layers`], one per file.

pub mod layers;
pub mod model;
pub mod panels;
pub mod presets;
pub mod source;
pub mod state;
pub mod view;

pub use model::{describe, ElementGeom, FieldSource, Phasor3, Pose};
pub use presets::{Preset, PRESETS};
pub use state::FieldState;
pub use view::show;
