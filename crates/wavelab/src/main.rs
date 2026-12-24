//! Wavelab: native and web entry points.

mod antenna_module;
mod app;
#[cfg(test)]
mod bench;
mod field3d_module;
mod line_module;
mod media_module;
mod module;
#[cfg(not(target_arch = "wasm32"))]
mod raster;
#[cfg(not(target_arch = "wasm32"))]
mod shot;
mod smith_module;
mod tab_frame;
mod ultrasound_module;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let start = app::StartOptions::from_args(std::env::args().skip(1));
    if let Some(file) = start.shot.clone() {
        match shot::take(start, file.as_ref()) {
            Ok(report) => print!("{report}"),
            Err(e) => {
                eprintln!("wavelab: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Wavelab")
            .with_inner_size([1360.0, 880.0])
            .with_min_inner_size([760.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Wavelab",
        options,
        Box::new(move |cc| Ok(Box::new(app::WavelabApp::new(&cc.egui_ctx, start)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;
    use eframe::web_sys;

    eframe::WebLogger::init(log::LevelFilter::Warn).ok();
    // eframe's own hook logs, then calls this
    std::panic::set_hook(Box::new(|info| {
        notice(&format!(
            "Wavelab stopped: {info}\nReload the page to restart."
        ));
    }));
    wasm_bindgen_futures::spawn_local(async {
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("wavelab_canvas"))
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("missing #wavelab_canvas");
        let result = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|cc| {
                    let query = &cc.integration_info.web_info.location.query_map;
                    let pairs = query
                        .iter()
                        .flat_map(|(k, vs)| vs.iter().map(move |v| (k.as_str(), v.as_str())));
                    let start = app::StartOptions::from_pairs(pairs);
                    Ok(Box::new(app::WavelabApp::new(&cc.egui_ctx, start)))
                }),
            )
            .await;
        match result {
            Ok(()) => notice(""),
            Err(e) => {
                let why = e.as_string().unwrap_or_else(|| format!("{e:?}"));
                log::error!("start failed: {why}");
                notice(&format!("Wavelab could not start: {why}"));
            }
        }
    });
}

/// Text over the canvas; empty hides it.
#[cfg(target_arch = "wasm32")]
fn notice(text: &str) {
    let el = eframe::web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("notice"));
    if let Some(el) = el {
        el.set_text_content(Some(text));
    }
}
