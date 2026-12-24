//! Visual layers drawn inside the box.
//!
//! One file per layer; register in [`Layers::new`].

pub mod flow;
pub mod glyphs;
pub mod probe;
pub mod shells;
pub mod slices;

use egui::Ui;
use lab_ui::scene3d::{Camera, ColourBar, Scene};
use lab_ui::Palette;
use std::cell::Cell;

use crate::model::FieldSource;

/// Everything a layer may read.
pub struct LayerCtx<'a> {
    pub source: &'a dyn FieldSource,
    /// Box half size, wavelengths.
    pub half: f64,
    /// Box corners, wavelengths.
    pub min: [f64; 3],
    pub max: [f64; 3],
    /// Free-space wavelength, metres.
    pub wavelength_m: f64,
    pub pal: Palette,
    /// Changes whenever the field may.
    pub generation: u64,
    pub camera: &'a Camera,
    /// Emitter centre, wavelengths.
    pub emitter: [f64; 3],
    /// A pointer is down: prefer speed.
    pub interacting: bool,
    /// Main beam direction, if already known.
    pub beam: Option<[f64; 3]>,
    /// Element sums left this frame.
    pub budget: Cell<usize>,
}

impl LayerCtx<'_> {
    /// Element sums per frame, all layers.
    ///
    /// One point costs one per element.
    pub const BUDGET: usize = 200_000;

    fn cost(&self) -> usize {
        self.source.elements().len().max(1)
    }

    /// Field points a whole frame affords.
    pub fn points_per_frame(&self) -> usize {
        Self::BUDGET / self.cost()
    }

    /// Field points still affordable now.
    ///
    /// Heavy work above this waits.
    pub fn points_left(&self) -> usize {
        self.budget.get() / self.cost()
    }

    /// Book `points` field evaluations.
    pub fn spend(&self, points: usize) {
        let left = self.budget.get().saturating_sub(points * self.cost());
        self.budget.set(left);
    }
}

/// One switchable visual of the field.
///
/// Time `t` in periods: ωt = 2πt.
pub trait Layer {
    fn name(&self) -> &'static str;
    fn enabled(&self) -> bool;
    fn set_enabled(&mut self, on: bool);

    /// Own controls; true means rebuild.
    fn controls(&mut self, ui: &mut Ui, ctx: &LayerCtx) -> bool;

    /// Recompute caches after input changes.
    fn rebuild(&mut self, ctx: &LayerCtx);

    /// Per-frame work needing egui, e.g. textures.
    fn frame(&mut self, _ui: &Ui, _ctx: &LayerCtx, _t: f64) {}

    fn draw(&self, scene: &mut Scene, ctx: &LayerCtx, t: f64);

    /// Flat drawing on top of the scene.
    fn overlay(&self, _painter: &egui::Painter, _ctx: &LayerCtx) {}

    fn colour_bar(&self) -> Option<ColourBar> {
        None
    }

    /// Extra readout rows.
    fn readout(&self, _ctx: &LayerCtx) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Short caption for the view title.
    fn caption(&self) -> Option<String> {
        None
    }

    /// For presets that tune one layer.
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        None
    }
}

struct Slot {
    layer: Box<dyn Layer>,
    /// Generation of the last rebuild.
    built: Option<u64>,
    dirty: bool,
}

/// All layers, in drawing order.
pub struct Layers {
    slots: Vec<Slot>,
}

impl Default for Layers {
    fn default() -> Self {
        Self::new()
    }
}

impl Layers {
    pub fn new() -> Self {
        let list: Vec<Box<dyn Layer>> = vec![
            Box::new(slices::Slices::default()),
            Box::new(glyphs::Glyphs::default()),
            Box::new(flow::Flow::default()),
            Box::new(shells::Shells::default()),
            Box::new(probe::Probe::default()),
        ];
        Self {
            slots: list
                .into_iter()
                .map(|layer| Slot {
                    layer,
                    built: None,
                    dirty: true,
                })
                .collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn get(&self, i: usize) -> &dyn Layer {
        self.slots[i].layer.as_ref()
    }

    pub fn get_mut(&mut self, i: usize) -> &mut (dyn Layer + 'static) {
        self.slots[i].layer.as_mut()
    }

    /// Find by name.
    pub fn named_mut(&mut self, name: &str) -> Option<&mut (dyn Layer + 'static)> {
        self.slots
            .iter_mut()
            .find(|s| s.layer.name() == name)
            .map(|s| s.layer.as_mut())
    }

    /// Layer of type `T`, marked stale.
    pub fn find_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.slots.iter_mut().find_map(|s| {
            let found = s.layer.as_any_mut()?.downcast_mut::<T>()?;
            s.dirty = true;
            Some(found)
        })
    }

    /// One layer's checkbox and controls.
    pub fn ui(&mut self, i: usize, ui: &mut Ui, ctx: &LayerCtx) {
        let slot = &mut self.slots[i];
        let mut on = slot.layer.enabled();
        if ui.checkbox(&mut on, slot.layer.name()).changed() {
            slot.layer.set_enabled(on);
        }
        if on {
            ui.indent(("field3d_layer", i), |ui| {
                if slot.layer.controls(ui, ctx) {
                    slot.dirty = true;
                }
            });
        }
    }

    /// Rebuild stale layers, run frame hooks.
    pub fn update(&mut self, ui: &Ui, ctx: &LayerCtx, t: f64) {
        for s in &mut self.slots {
            if !s.layer.enabled() {
                continue;
            }
            if s.dirty || s.built != Some(ctx.generation) {
                s.layer.rebuild(ctx);
                s.built = Some(ctx.generation);
                s.dirty = false;
            }
            s.layer.frame(ui, ctx, t);
        }
    }

    pub fn draw(&self, scene: &mut Scene, ctx: &LayerCtx, t: f64) {
        for s in self.slots.iter().filter(|s| s.layer.enabled()) {
            s.layer.draw(scene, ctx, t);
        }
    }

    pub fn overlay(&self, painter: &egui::Painter, ctx: &LayerCtx) {
        for l in self.enabled() {
            l.overlay(painter, ctx);
        }
    }

    /// Colour bars of the enabled layers.
    pub fn colour_bars(&self) -> Vec<ColourBar> {
        self.enabled().filter_map(|l| l.colour_bar()).collect()
    }

    pub fn captions(&self) -> Vec<String> {
        self.enabled().filter_map(|l| l.caption()).collect()
    }

    pub fn readout(&self, ctx: &LayerCtx) -> Vec<(String, String)> {
        self.enabled().flat_map(|l| l.readout(ctx)).collect()
    }

    fn enabled(&self) -> impl Iterator<Item = &dyn Layer> {
        self.slots
            .iter()
            .filter(|s| s.layer.enabled())
            .map(|s| s.layer.as_ref())
    }
}
