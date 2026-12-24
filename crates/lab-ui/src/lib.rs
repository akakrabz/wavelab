//! Pieces every Wavelab tool shares.
//!
//! Painter-based plots, number formatting,
//! series colours, render style and an animation clock.

pub mod clock;
pub mod fmt;
pub mod plot;
pub mod polar;
pub mod render;
pub mod scene3d;
pub mod theme;
pub mod widgets;

pub use clock::Clock;
pub use plot::{Legend, Plot};
pub use polar::Polar;
pub use render::{Look, RenderStyle};
pub use theme::Palette;
