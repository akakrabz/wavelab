//! Small widgets shared by the panels.

use egui::{Grid, Response, RichText, Slider, SliderClamping, Ui};
use std::ops::RangeInclusive;

use crate::fmt::{self, Notation};

/// Logarithmic slider shown with SI prefixes.
///
/// Values outside `range` stay until edited.
pub fn si_slider(
    ui: &mut Ui,
    value: &mut f64,
    range: RangeInclusive<f64>,
    unit: &'static str,
) -> Response {
    ui.add(
        Slider::new(value, range)
            .logarithmic(true)
            .clamping(SliderClamping::Edits)
            .custom_formatter(move |v, _| fmt::automatic(|| fmt::si(v, unit)))
            .custom_parser(fmt::parse_si),
    )
}

/// Choice of number notation, with live examples; true when it changed.
pub fn notation_picker(ui: &mut Ui) -> bool {
    const EXAMPLES: [f64; 3] = [0.0447, 6.08e-4, 4.7e7];
    let now = fmt::notation();
    let mut pick = now;
    Grid::new("notation")
        .num_columns(1 + EXAMPLES.len())
        .spacing([14.0, 5.0])
        .show(ui, |ui| {
            for n in Notation::ALL {
                ui.radio_value(&mut pick, n, n.name())
                    .on_hover_text(n.about());
                fmt::set_notation(n);
                for x in EXAMPLES {
                    ui.label(RichText::new(fmt::sig(x, 3)).monospace().weak());
                }
                ui.end_row();
            }
        });
    fmt::set_notation(pick);
    ui.label(RichText::new(pick.about()).small());
    pick != now
}

/// Two-column table of names and values.
pub fn table(ui: &mut Ui, id: &str, rows: &[(&str, String)]) {
    Grid::new(id)
        .num_columns(2)
        .spacing([10.0, 3.0])
        .show(ui, |ui| {
            for (name, value) in rows {
                ui.label(RichText::new(*name).weak());
                ui.label(RichText::new(value).monospace());
                ui.end_row();
            }
        });
}
