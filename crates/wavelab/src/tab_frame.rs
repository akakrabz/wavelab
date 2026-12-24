//! Bars and side panels every tab shares.

use egui::{
    CentralPanel, CollapsingHeader, Frame, Id, Panel, Rect, RichText, ScrollArea, Slider, Ui,
    UiBuilder, Visuals,
};
use lab_ui::render::{backdrop, RenderStyle};
use lab_ui::{Clock, Palette};

/// Panel switches and status of one tab.
pub struct TabFrame {
    /// Prefix of the panel ids.
    id: &'static str,
    controls: bool,
    readout: bool,
    /// Panels fitted to the window once.
    fitted: bool,
    /// About the loaded example.
    pub about: &'static str,
}

impl TabFrame {
    pub fn new(id: &'static str) -> Self {
        Self {
            id,
            controls: true,
            readout: true,
            fitted: false,
            about: "",
        }
    }

    fn id(&self, part: &str) -> Id {
        Id::unique((self.id, part))
    }

    /// Tool bar under the tabs.
    ///
    /// Call first: it fits the panels.
    pub fn bar<R>(&mut self, ui: &mut Ui, add: impl FnOnce(&mut Self, &mut Ui) -> R) -> R {
        if !self.fitted {
            // narrow windows start with panels closed
            let w = ui.available_width();
            self.readout = w >= 1000.0;
            self.controls = w >= 720.0;
            self.fitted = true;
        }
        if bare(ui) {
            // out of sight, but it answers
            let nowhere = Rect::from_min_size(ui.max_rect().min, egui::vec2(4000.0, 20.0));
            let mut ui = ui.new_child(UiBuilder::new().max_rect(nowhere).invisible());
            return add(self, &mut ui);
        }
        Panel::top(self.id("bar"))
            .show(ui, |ui| ui.horizontal_wrapped(|ui| add(self, ui)).inner)
            .inner
    }

    /// Buttons that open the side panels.
    pub fn toggles(&mut self, ui: &mut Ui) {
        ui.toggle_value(&mut self.controls, "Controls");
        ui.toggle_value(&mut self.readout, "Readout");
    }

    /// Two status lines at the bottom.
    pub fn status(&self, ui: &mut Ui, what: &str, how: &str) {
        if bare(ui) {
            return;
        }
        Panel::bottom(self.id("status")).show(ui, |ui| {
            ui.label(RichText::new(what).small());
            ui.label(RichText::new(how).weak().small());
        });
    }

    /// Left panel, `size` and least width.
    pub fn controls(&self, ui: &mut Ui, size: f32, least: f32, add: impl FnOnce(&mut Ui)) {
        if self.controls && !bare(ui) {
            side(ui, Panel::left(self.id("left")), size, least, add);
        }
    }

    /// Right panel, `size` and least width.
    pub fn readout(&self, ui: &mut Ui, size: f32, least: f32, add: impl FnOnce(&mut Ui)) {
        if self.readout && !bare(ui) {
            side(ui, Panel::right(self.id("right")), size, least, add);
        }
    }
}

/// Only the central view is wanted.
fn bare(ui: &Ui) -> bool {
    RenderStyle::of(ui.ctx()).bare
}

/// The view between the panels.
///
/// Its page follows the render style.
pub fn central(ui: &mut Ui, frame: Frame, add: impl FnOnce(&mut Ui)) {
    let pal = Palette::of(ui);
    // pictures bring their own margins
    let frame = if pal.look.bare {
        frame.inner_margin(0.0)
    } else {
        frame
    };
    if !pal.look.restyled() {
        CentralPanel::default().frame(frame).show(ui, add);
        return;
    }
    let page = ui.available_rect_before_wrap();
    backdrop(ui.painter(), page, &pal, [pal.bg; 2]);
    CentralPanel::default()
        .frame(frame.fill(egui::Color32::TRANSPARENT))
        .show(ui, |ui| {
            if ui.visuals().dark_mode != pal.dark {
                *ui.visuals_mut() = if pal.dark {
                    Visuals::dark()
                } else {
                    Visuals::light()
                };
            }
            ui.visuals_mut().override_text_color = Some(pal.ink);
            add(ui);
        });
}

fn side(ui: &mut Ui, panel: Panel, size: f32, least: f32, add: impl FnOnce(&mut Ui)) {
    panel
        .resizable(true)
        .default_size(size)
        .min_size(least)
        .show(ui, |ui| {
            // keep the chosen width: a panel that hugs its text
            // moves the view whenever a number changes
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.add_space(4.0);
                add(ui);
            });
        });
}

/// Examples menu; the index picked, if any.
///
/// `rule`: draw a separator before it.
pub fn examples(
    ui: &mut Ui,
    items: impl Iterator<Item = (&'static str, &'static str)>,
    rule: Option<usize>,
) -> Option<usize> {
    let mut pick = None;
    ui.menu_button("Examples", |ui| {
        for (i, (title, about)) in items.enumerate() {
            if rule == Some(i) {
                ui.separator();
            }
            if ui.button(title).on_hover_text(about).clicked() {
                pick = Some(i);
                ui.close();
            }
        }
    });
    ui.separator();
    pick
}

/// Play or pause, and speed.
pub fn play(ui: &mut Ui, clock: &mut Clock) {
    let label = if clock.playing { "Pause" } else { "Play" };
    if ui.button(label).clicked() {
        clock.playing = !clock.playing;
    }
    ui.add(
        Slider::new(&mut clock.speed, 0.02..=3.0)
            .logarithmic(true)
            .show_value(false)
            .text("speed"),
    );
}

/// Section of a side panel, open.
pub fn section<R>(ui: &mut Ui, title: impl Into<String>, add: impl FnOnce(&mut Ui) -> R) {
    CollapsingHeader::new(title.into())
        .default_open(true)
        .show(ui, add);
}
