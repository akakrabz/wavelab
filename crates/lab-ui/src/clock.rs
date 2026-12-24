//! Animation time that can pause.

/// Time advanced by frame deltas.
///
/// Uses egui time; runs on web.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    pub playing: bool,
    /// Units of `t` per real second.
    pub speed: f64,
    pub t: f64,
}

impl Clock {
    pub fn new(speed: f64) -> Self {
        Self {
            playing: true,
            speed,
            t: 0.0,
        }
    }

    /// Advance and ask for another frame.
    pub fn tick(&mut self, ui: &egui::Ui) {
        if self.playing {
            let dt = ui.input(|i| i.stable_dt).min(0.1) as f64;
            self.t += self.speed * dt;
            ui.ctx().request_repaint();
        }
    }

    /// Wrap `t` into `[0, period)`.
    pub fn wrap(&mut self, period: f64) {
        if period > 0.0 && self.t.is_finite() {
            self.t = self.t.rem_euclid(period);
        } else {
            self.t = 0.0;
        }
    }

    /// Play/pause button, speed slider, reset.
    pub fn controls(&mut self, ui: &mut egui::Ui, speed_range: std::ops::RangeInclusive<f64>) {
        ui.horizontal(|ui| {
            let label = if self.playing { "Pause" } else { "Play" };
            if ui.button(label).clicked() {
                self.playing = !self.playing;
            }
            if ui.button("Restart").clicked() {
                self.t = 0.0;
            }
        });
        ui.add(
            egui::Slider::new(&mut self.speed, speed_range)
                .logarithmic(true)
                .text("speed"),
        );
    }
}
