//! One feature of the app, one tab.

use rf_core::C64;

/// A message from one tool to another.
#[derive(Clone, Debug)]
pub enum Request {
    /// Plot a load on the Smith chart.
    SmithLoad {
        z0: f64,
        z_load: C64,
        /// Distance to mark, toward the generator.
        toward_gen: f64,
    },
    /// Antennas tab configuration; broadcast.
    AntennaConfig {
        antenna: rf_core::Antenna,
        freq_hz: f64,
    },
    /// Switch to the tab with this title.
    ShowTab(&'static str),
}

impl Request {
    /// Goes to every tab, focus unchanged.
    pub fn is_broadcast(&self) -> bool {
        matches!(self, Request::AntennaConfig { .. })
    }
}

/// Each tool of the lab implements this.
pub trait Module {
    /// Tab title.
    fn title(&self) -> &'static str;

    /// Draw panels and content into `ui`.
    fn ui(&mut self, ui: &mut egui::Ui, out: &mut Vec<Request>);

    /// Once at startup: announce initial state.
    fn start(&mut self, _out: &mut Vec<Request>) {}

    /// Numbers to print beside a picture.
    fn report(&mut self) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Take a request; true if handled.
    fn accept(&mut self, _req: &Request) -> bool {
        false
    }
}
