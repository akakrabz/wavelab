//! Views of the array; one file each.

pub mod beam;
pub mod image;
pub mod pulse;
pub mod space;

use egui::Ui;
use lab_ui::Palette;

use crate::setup::{Config, Solved};

/// A finite number.
pub(crate) fn num(s: &str) -> Option<f64> {
    s.trim().parse().ok().filter(|v: &f64| v.is_finite())
}

/// `on` or `off`.
pub(crate) fn on(s: &str) -> Option<bool> {
    match s.trim() {
        "on" | "1" | "true" | "yes" => Some(true),
        "off" | "0" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// What a view may read.
pub struct ViewCtx<'a> {
    pub cfg: &'a Config,
    pub solved: &'a Solved,
    /// Geometry, frequency or medium changed.
    pub geometry_gen: u64,
    /// Drive changed; also every scan step.
    pub drive_gen: u64,
    /// Animation seconds.
    pub t: f64,
    pub playing: bool,
    pub scan_phase: f64,
    pub pal: Palette,
    /// A pointer is down: prefer speed.
    pub interacting: bool,
}

/// One way to look at the array.
pub trait View {
    fn title(&self) -> &'static str;

    /// Hover text of the view button.
    fn about(&self) -> &'static str;

    /// Change a setting by name, as `--set` does.
    ///
    /// Unknown names and values are ignored.
    fn set(&mut self, _key: &str, _value: &str) {}

    /// Own controls in the left panel.
    fn controls(&mut self, ui: &mut Ui, ctx: &ViewCtx);

    /// Fill the central area.
    fn show(&mut self, ui: &mut Ui, ctx: &ViewCtx);

    /// Extra readout rows.
    fn readout(&self, _ctx: &ViewCtx) -> Vec<(String, String)> {
        Vec::new()
    }

    /// For presets that tune one view.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

pub struct Views {
    list: Vec<Box<dyn View>>,
    pub active: usize,
}

impl Default for Views {
    fn default() -> Self {
        Self {
            list: vec![
                Box::new(beam::BeamView::default()),
                Box::new(space::SpaceView::default()),
                Box::new(pulse::PulseView::default()),
                Box::new(image::ImageView::default()),
            ],
            active: 0,
        }
    }
}

impl Views {
    pub fn iter(&self) -> impl Iterator<Item = &dyn View> {
        self.list.iter().map(|v| v.as_ref())
    }

    pub fn current(&mut self) -> &mut dyn View {
        self.list[self.active].as_mut()
    }

    /// Activate by title prefix, any case.
    pub fn pick(&mut self, name: &str) {
        let name = name.to_lowercase();
        if let Some(i) = self
            .list
            .iter()
            .position(|v| v.title().to_lowercase().starts_with(&name))
        {
            self.active = i;
        }
    }

    /// Pass a named setting to the active view.
    pub fn set(&mut self, key: &str, value: &str) {
        self.current().set(key, value);
    }

    /// The view of type `T`.
    pub fn find_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.list
            .iter_mut()
            .find_map(|v| v.as_any_mut().downcast_mut::<T>())
    }
}
