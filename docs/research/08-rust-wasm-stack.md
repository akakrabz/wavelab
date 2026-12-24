# 08 — The Rust + egui + WebAssembly stack for heavier simulation and 3-D

Research date: 2026-12-20. Search tool: Exa (web_search_exa / web_fetch_exa) worked throughout; some primary files
(egui and eframe changelogs, egui demo sources, eframe `epi.rs`, crates.io metadata) were read raw with curl from
GitHub / crates.io. Versions below were checked against crates.io or GitHub releases on that date.

## Summary

Wavelab can go much further without leaving its stack. The cheapest big wins are not new renderers. They are
(1) field heatmaps drawn as textures with perceptually uniform, colour-blind-safe colour maps; (2) a better painter
3-D (depth-sorted, shaded meshes); (3) shareable URL-hash scenes, PNG/CSV/SVG export and Touchstone / NEC / pattern-file
I/O; (4) keeping heavy maths off the UI thread with a web worker; (5) snapshot tests. GPU compute (WebGPU through
wgpu) is now on by default in Chrome, Edge, Safari 26 and Firefox on Windows and Apple-Silicon Macs, but not on Linux
Firefox, Firefox Android or older iPhones, so it must stay optional with a CPU or WebGL2 fallback. Wasm threads
need nightly Rust and cross-origin isolation, which also breaks iframe embedding in a notes site, so workers with
plain messages are the better default. A finished Rust NEC-2 port (nec2-rs, MIT, runs in the browser) is the most
useful single find: a ready reference solver for the Antennas tab.

## Current versions (checked 2026-12-20)

| Item | Latest | Note for Wavelab (on egui/eframe 0.37, glow) |
|---|---|---|
| egui / eframe / egui_glow / egui-wgpu | 0.38.1 (2026-12-14) | 0.37.0 was 2026-10-15. 0.34 made `wgpu` eframe's default renderer and `App::ui(&mut Ui, ..)` the entry point; 0.34.1 enabled the WebGL fallback in the wgpu backend. |
| egui_plot | 0.39.0 (egui 0.38); 0.38.0 is the egui 0.37 release | 0.35 added `Heatmap`, `FilledArea`, spans; 0.38 renders dense lines as bands. |
| egui_kittest | 0.38.1 | snapshot tests need `wgpu` + `snapshot` features. |
| wgpu | 31.0.1 (2026-12-05) | egui-wgpu 0.36+ uses wgpu 30. |
| glow | 0.18.0 | |
| wasm-bindgen / web-sys | 0.2.130 / 0.3.107 | |
| trunk | 0.22.2 (2026-11-18) | |
| gloo-worker | 0.7.0 (2026-11-15) | |
| wasm-bindgen-rayon | 1.3.0 | needs nightly + build-std. |
| three-d | 0.19.0 (depends on egui 0.34) | its egui feature lags egui. |
| egui_plot3d | 0.2.0 (egui 0.38); 0.1.0 (egui 0.36) | no 0.37 release. |
| rustfft / realfft | 6.4.1 / 3.5.1 | wasm SIMD path since 6.2. |
| faer / nalgebra / ndarray | 0.24.4 / 0.35.0 / 0.17.2 | |
| nec2 (nec2-rs) | 0.2.0 (2026-11-21) | MIT, nec2c port. |
| touchstone | 0.17.0 | MIT. |
| colorgrad / colorous | 0.9.0 / 1.0.16 | MIT-or-Apache / Apache-2.0. |
| egui-web-accesskit | 0.38.1 (0.37 branch exists) | MIT-or-Apache. |
| rerun / re_renderer | 0.47.0 | |

Facts from the Wavelab repo that matter below: `eframe` 0.37 with `default-features = false, features =
["default_fonts", "glow", ...]`, no `persistence` feature, release profile `opt-level = 2, strip = true`,
Trunk `data-wasm-opt="2"`, nginx serving gzip only.

---

## Capabilities, ranked (teaching value per unit effort)

### DO NEXT

#### 1. Field heatmaps as textures, with correct colour maps
- *What the user gets*: smooth animated |E|, Re{E(t)}, phase and dB maps (the interference map, near fields,
  standing-wave planes) at 60 fps on a phone, with a colour bar whose meaning is honest.
- *How in this stack*: keep an `egui::TextureHandle`; each frame (or each changed frame) fill a reusable
  `ColorImage` (e.g. 256×256 to 512×512) from the f32 field through a 256-entry LUT, call `handle.set(image,
  TextureOptions::LINEAR)`, draw with `painter.image(...)` into the plot rect. Separate the field evaluation (cached,
  complex phasor per pixel) from animation: the time step only needs Re{F·e^{jωt}} = Fr·cos ωt − Fi·sin ωt per pixel,
  two multiplies and an add, so the expensive Green's-function sum runs once per parameter change.
  Choose the map by data class (Crameri et al.): sequential (magnitude, intensity, dB): viridis, cividis or batlow;
  diverging (signed instantaneous field): vik or RdBu, with zero pinned to the map's centre; cyclic (phase): romaO
  or a cyclic CET map. `colorous` (Apache-2.0, no deps) has viridis, cividis, turbo, RdBu, sinebow; `colorgrad`
  0.9 adds custom gradients and Oklab blending. Crameri's maps are MIT data from Zenodo
  (doi 10.5281/zenodo.1243862): paste the 256×3 tables into `lab-ui` rather than depending on `prismatica`, which
  carries them but is GPL-3.0-only (Wavelab is MIT).
- *Performance*: 512² = 262 k pixels × (2 mul + LUT) is about 1 ms in wasm; texture upload of 1 MB per frame is fine
  on WebGL2. The cost is the field evaluation after a parameter drag: N sources × 262 k pixels × (sqrt + sincos)
  is ~20–40 ms for N = 8 (estimate), so drop to a 128² preview while dragging and refine when idle (see #5).
- *Effort*: S–M. *Risk*: low.
- *Acceptance checks*: LUT endpoints equal the published table rows (e.g. vik[0] = (0, 18, 97), batlow[0] =
  (1, 25, 89) from the v8 tables); diverging map returns the centre colour for value 0 at any symmetric range;
  greyscale (luminance) of a sequential map is monotonic over 256 entries (Crameri's printability test).
- *Sources*: Crameri, Shephard, Heron 2020; colorous README; colorgrad docs; bugis tables (shows Crameri v8 values
  and licence); prismatica docs (licence check on crates.io).

#### 2. Better painter 3-D: depth-sorted, shaded, coloured meshes
- *What the user gets*: the 3-D radiation pattern as a lit, colour-mapped surface (gain in dB on colour and radius),
  orbit with drag, pinch to zoom, toggle wireframe, cut planes shown in place, array element positions as dots.
- *How in this stack*: stay with `egui::Mesh` (positions in screen space, per-vertex `Color32`, u32 indices) built
  each frame from a cached (θ, φ) grid: project with a 4×4 view-projection in f64, back-face cull, sort triangles
  by mean view-space depth (painter's algorithm), shade with Lambert + ambient folded into vertex colour, add
  `Shape::mesh`. egui has no depth buffer (eframe's `WebOptions::depth_buffer` is documented as unused by the
  WebGL context), so sorting is mandatory and intersecting surfaces can show artefacts. `egui_plot3d`
  (MIT-or-Apache) does exactly this with a cache keyed by a revision number, picking with barycentric
  weights, colour bars and contour extraction; it targets egui 0.36 and 0.38 only, so either bump Wavelab to 0.38 or
  read its code as a reference.
- *Performance*: 90 × 180 grid = 32 k triangles; sort + projection ≈ 2–4 ms in wasm (estimate); egui tessellation
  of a prebuilt mesh is cheap. Cache the mesh between frames when the camera has not moved.
- *Effort*: M. *Risk*: low.
- *Acceptance checks*: for a Hertzian dipole the surface radius at θ = 90° equals the max and at θ = 0 equals 0;
  a cube test mesh viewed along +z shows only the +z face after culling; sort is stable (no flicker) when two
  triangles have equal depth.
- *Sources*: egui_plot3d docs and README; eframe `epi.rs` (0.37) for `depth_buffer`.

#### 3. Shareable scenes: URL-hash deep links and saved state
- *What the user gets*: "copy link" puts the full scene (tab, preset, sliders, camera) into the URL; a homework
  helper or TA can send it; reload restores the last session.
- *How in this stack*: give each module state `#[derive(Serialize, Deserialize)]` with `#[serde(default)]`; encode a
  versioned struct `{v: 1, tab, state}` as JSON → deflate (optional) → base64url, write it with
  `web_sys::History::replace_state_with_url` on change (debounced 300 ms), read it at start from
  `frame.info().web_info.location.hash`; eframe already updates `location.hash` on `hashchange` and repaints. Enable
  eframe's `persistence` feature for localStorage save of the last session (`App::save`, `eframe::get_value` /
  `set_value`; 0.38 adds fallible `try_get_value`, and fixed "web not saving on tab close"). Keep a hash-decode
  failure non-fatal (fall back to defaults and show a toast).
- *Effort*: S–M. *Risk*: schema drift; mitigate with the version field and serde defaults.
- *Acceptance checks*: round trip `decode(encode(s)) == s` for every preset; a hash from version 1 still loads
  after a field is added; URL stays under ~2 kB for every preset (browsers accept far more, chat apps truncate).
- *Sources*: eframe `Location` / `WebInfo` docs; eframe `events.rs` (hashchange handler); eframe changelog 0.35–0.38;
  eframe_template `app.rs`.

#### 4. Export: PNG, CSV, SVG, on web and native
- *What the user gets*: "save plot as PNG" (for a lab report), "export data as CSV" (to check in MATLAB/Python),
  "export SVG" (vector figure).
- *How in this stack*: PNG: `ui.request_screenshot(|img| ...)` (callback API, present in egui 0.37,
  `Context::request_screenshot`; replaced the old `Event::Screenshot` loop in PR #8489), crop the `ColorImage` to the
  plot rect × `pixels_per_point`, encode with `png` (pure Rust). CSV: build a `String`. Saving: on web, a Blob +
  object URL + `<a download>` click via `web-sys` (a dozen lines) or `rfd::AsyncFileDialog::save_file()` whose
  `FileHandle::write` triggers a browser download (no dialog on wasm); spawn async work with
  `wasm_bindgen_futures::spawn_local`, never `block_on`. SVG: add a second backend to `lab-ui::Plot` that records
  the same primitives (polyline, circle, text, filled polygon) and serialises them; this is easier than converting
  egui shapes after the fact.
- *Effort*: S (PNG, CSV), M (SVG). *Risk*: low.
- *Acceptance checks*: PNG dimensions = rect × ppp; CSV of the Smith-chart load sweep re-parses to the same Γ to
  1e-12; SVG validates (xmllint) and polyline point counts equal the plot's.
- *Sources*: egui PR #8489; egui `ScreenshotCallback` docs; rfd `AsyncFileDialog` docs and wasm notes; egui issue
  #1042 (spawn_local vs block_on); egui discussion #3571 (anchor download).

#### 5. Keep the UI responsive: frame-budgeted work plus one web worker
- *What the user gets*: dragging a slider never freezes; long jobs (MoM solve, 3-D pattern at fine resolution,
  frequency sweeps, FDTD) show progress and can be cancelled.
- *How in this stack*: two layers. (a) In-frame: a `Job` with a generation counter and a resumable iterator (rows of
  a field grid, frequencies of a sweep); each frame run it until ~6 ms have elapsed (`web_time::Instant` on wasm),
  then `ctx.request_repaint()`; a parameter change bumps the generation and restarts. Show the coarse result
  first, refine progressively (128² → 256² → 512²). (b) Off-thread: a second Trunk binary built with
  `<link data-trunk rel="rust" data-bin="worker" data-type="worker" data-loader-shim>` and `gloo-worker` 0.7
  (`Worker` trait; `spawner().callback(..).spawn_with_loader("/worker_loader.js")`; messages are bincode by default).
  The worker owns `rf-core` and answers `Solve{gen, params}` with `Result{gen, data}`; drop results whose
  generation is stale. Transfer large f32 grids as `Vec<f32>` (copied by structured clone; a few MB is fine).
  Native builds use `std::thread` behind the same trait.
- *Why not threads first*: see #19; workers with messages need no SharedArrayBuffer, no COOP/COEP headers and work
  inside an iframe.
- *Effort*: M. *Risk*: two wasm binaries (size ×~1.5 for the second one if it shares `rf-core`); calling
  `request_repaint` from a worker panicked in older eframe (issue #4368), so only touch egui on the main thread.
- *Acceptance checks*: with a synthetic 2 s job running, frame time on the main thread stays < 20 ms (measure in
  `logic`); stale results (lower generation) are never displayed; cancel stops the worker within one chunk.
- *Sources*: Trunk asset guide (`data-type="worker"`, `data-loader-shim`); gloo-worker docs and DeepWiki examples;
  voelklmichael blog "Egui with webworkers"; egui issue #4368.

#### 6. Snapshot and interaction tests with egui_kittest
- *What the user gets*: nothing visible, but regressions in plots, labels and the Smith chart are caught in CI.
- *How in this stack*: dev-dependency `egui_kittest = { version = "0.37", features = ["wgpu", "snapshot"] }`;
  `Harness::new_ui(|ui| smith_chart::show(ui, &mut state))`, query widgets by label through AccessKit
  (`harness.get_by_label("SWR")`), `click()`, `run()`, then `harness.snapshot("smith_matched")`. Configure
  `kittest.toml` (`threshold = 0.6`, `max_failed_pixels = 0` defaults); update with `UPDATE_SNAPSHOTS=true`
  (failing only) or `=force`; ignore `*.new.png` and `*.diff.png`; review diffs with kitdiff. In CI, run on Linux
  with Mesa lavapipe (the `sims` repo uses `VK_ICD_FILENAMES=.../lvp_icd.json` for its wgpu tests). Snapshots
  render through wgpu even if the app uses glow, which is fine for painter-only drawing; custom glow
  `PaintCallback`s would not appear. Since 0.35, `egui_mcp` / the `inspection` feature lets an agent drive a
  running app over port 5719, useful for scripted screenshots.
- *Effort*: S to start. *Risk*: snapshots flake across GPUs if MSAA or texture filtering differ (the kittest README
  lists the causes); keep images small and MSAA off.
- *Acceptance checks*: one snapshot per tab preset; one interaction test per calculator (e.g. stub tuner gives
  d/λ and l/λ matching the `rf-core` unit test).
- *Sources*: egui_kittest README and `SnapshotOptions` docs; egui 0.33 and 0.35 release notes; v0l/sims README.

#### 7. Touch, pinch and narrow-screen layouts
- *What the user gets*: the whole lab is usable on a phone: pinch to zoom plots and the Smith chart, two-finger
  rotate the 3-D pattern, controls in a bottom sheet instead of a side panel.
- *How in this stack*: use `ui.input(|i| i.zoom_delta())` (pinch on touch screens, ctrl-scroll fallback),
  `i.multi_touch()` for `rotation_delta`, `translation_delta`, `center_pos`; zoom about `center_pos`. Note from the
  egui docs: browsers pass multi-touch only for touch screens, not Mac trackpads. Layout: branch on
  `ui.available_width()` (e.g. < 600 pt → `Panel::bottom` with a collapsible header, larger `spacing.interact_size`).
  Wavelab's canvas already has `touch-action: none`. For iframe embedding (#13), `WebOptions::should_stop_propagation`
  and `should_prevent_default` decide whether wheel/touch scroll the host page.
- *Effort*: S–M. *Risk*: on-screen keyboard for number entry is fragile in eframe web (eframe README); prefer
  sliders and drag values with +/- buttons.
- *Acceptance checks*: kittest can inject `Event::Zoom(1.1)` and assert the chart zoom changed by 1.1×.
- *Sources*: egui `InputState` and `MultiTouchInfo` docs; eframe README (web limitations); eframe `epi.rs`.

#### 8. NEC-2 in the browser as a reference solver (nec2-rs)
- *What the user gets*: the Antennas tab can show "NEC-2 says" next to its closed-form dipole and array results:
  input impedance of a finite dipole vs length, mutual coupling, real patterns over ground. Advanced users can paste
  or export a NEC deck.
- *How in this stack*: `nec2 = "0.2"` (engine: `Geometry::wire(...)`, `Engine::fill_and_factor`, `excite`, `solve`)
  and `nec2-deck` (parse a deck, run, get the nec2c-format report plus numbers). Computation-only, no files, no
  threads, so it builds for wasm32; the author's own antenna modeller runs it in the browser via `nec2-wasm`. Use it
  (a) as a dev-dependency oracle in `rf-core` tests and (b) behind a "Solve with NEC-2" button in the worker (#5).
  Write a NEC deck exporter for Wavelab's dipoles and arrays (`GW`, `GE`, `EX 0`, `FR`, `RP`).
- *Performance*: a half-wave dipole with 21–51 segments solves in milliseconds; dense MoM is O(N²) fill +
  O(N³) LU; N ≤ 500 is interactive in a worker (see the LU estimate in #18).
- *Effort*: S (oracle tests), M (UI). *Risk*: API "will change before 1.0"; pin the version.
- *Acceptance checks*: assert Wavelab's results against the nec2c report values stored in the crate's fixtures
  (e.g. `tests/fixtures/decks/s1_dipole.nec`), not against textbook numbers: the textbook 73 + j42.5 Ω holds only for
  an infinitely thin λ/2 dipole, and a real-radius NEC model is resonant slightly shorter than λ/2. Pattern-integral
  checks: Hertzian-dipole directivity 1.5 (1.76 dBi), λ/2 dipole 1.64 (2.15 dBi).
- *Sources*: nec2-rs README (status table, packages, API); crates.io `nec2` 0.2.0.

#### 9. Shipping hygiene: size budget, brotli, wasm-opt, a CI build
- *What the user gets*: faster first load on campus Wi-Fi and phones.
- *How in this stack*: measure first. egui's own workspace uses `opt-level = 2` ("fast and small wasm, basically
  same as 's'") and `panic = "abort"`; for a compute-heavy app avoid `opt-level = "z"`, which trades speed. Try
  `lto = "fat"`, `codegen-units = 1` in a separate `[profile.web]`. Precompress in a Trunk `post_build` hook
  (`brotli -q 11 -k` on `*.wasm`) and enable `brotli_static on` (or `gzip_static`) in nginx; Wavelab's nginx serves
  only on-the-fly gzip. Track size per commit (a CI step that prints raw/gzip/brotli). Context: an issue measured a
  minimal eframe app growing from 604 kB (0.33) to 2.64 MB raw / 610 kB brotli (0.35) after the move to
  skrifa + vello_cpu font rendering; egui maintainers discuss browser-canvas text rendering to shrink it again.
- *Effort*: S. *Risk*: none. (One guide claims `strip = true` breaks wasm-bindgen; Wavelab builds with it, so treat
  that as unverified, but check that names survive if you profile.)
- *Acceptance checks*: CI fails if brotli size grows > 10 % without a note.
- *Sources*: egui issues #5828 and #8328; egui workspace `Cargo.toml`; Trunk guide; webassembly-wasm.com Trunk and
  LTO guides.

---

### LATER

#### 10. GPU colour mapping and real 3-D through a glow `PaintCallback`
- *What it enables*: 1–4 M-pixel animated fields and a true depth-buffered 3-D pattern with smooth shading, at no
  CPU cost per frame.
- *How*: `egui::PaintCallback { rect, callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| { ... })) }`
  as in egui's `custom_3d_glow` example; get `cc.gl` (the `glow::Context`) in `App::new`, build programs with
  `#version 300 es`. Upload the field (two R32F textures for Fr, Fi, or one RG32F) only when parameters change; the
  fragment shader computes Fr cos ωt − Fi sin ωt and samples a 256×1 colour-map texture. For 3-D with depth, render
  into your own framebuffer with a depth renderbuffer (the main WebGL canvas has none: `depth_buffer` is unused on
  web), then draw that colour texture as a quad. Restore GL state you change (egui expects its own blend and
  scissor state).
- *Effort*: M. *Risk*: only on glow; if Wavelab later switches to wgpu (eframe's default since 0.34) this code is
  rewritten as an `egui_wgpu::CallbackTrait` (`prepare` gets `Device`/`Queue`, `paint` gets the render pass,
  resources live in `callback_resources`). Sampling R32F with LINEAR needs `OES_texture_float_linear`; use NEAREST
  and interpolate in the shader, or RG16F (filterable in core WebGL2).
- *Acceptance*: shader output for a known field pixel equals the CPU path to 1/255; context loss handled.
- *Sources*: egui `examples/custom_3d_glow` and `egui_demo_app/src/apps/custom3d_wgpu.rs` (0.37); MDN WebGL best
  practices.

#### 11. Live 2-D FDTD as a WebGL2 ping-pong shader (fallback-safe)
- *What it enables*: the "waves hitting things" sandbox: TMz Yee grid, PML, draw a dielectric slab, watch reflection,
  a horn or a slot array radiate. Complements the analytic interference map.
- *How*: two RGBA32F (or RGBA16F) textures holding (Ez, Hx, Hy, ψ) + a material texture; each step renders a
  full-screen triangle into the other framebuffer; several steps per frame; draw through the colour-map shader of
  #10. Fallbacks: check `EXT_color_buffer_float`, else `EXT_color_buffer_half_float` (iOS historically supported only
  16-bit float render targets, which is why WebKit added `EXT_color_buffer_half_float` to WebGL2); declare `highp
  sampler2D` (iOS otherwise samples lowp); with RGBA8 only, encode signed values as v·0.5+0.5 or the wave goes
  static. A CPU path in the worker at 256² is the universal fallback (WaveBench measured a 2 kB wasm FDTD kernel at
  ~160 M cell-updates/s on a 320×220 grid in Node; PhotonLab runs its Rust FDTD in a worker).
- *Effort*: M–L. *Risk*: half-float precision limits long runs (energy drift); label as qualitative.
- *Acceptance*: free-space speed error < 1 % at 20 cells/λ; normal-incidence Γ on εr = 4 slab = −1/3 within 2 %;
  Courant S = c·Δt/Δx ≤ 1/√2 enforced.
- *Sources*: MDN WebGL best practices; WebKit bug 216010; mysimulator.uk ping-pong article; sunsided water-sim;
  MiniMax shader notes (RGBA8 encode trap); RizgarOzan/wavebench; PhotonLab.

#### 12. WebGPU compute as an optional accelerator
- *What it enables*: big FDTD grids (1024²+), dense pattern integrals, Monte-Carlo array tolerance studies.
- *Status*: WebGPU on by default in Chrome/Edge 113+ (Windows, macOS, ChromeOS), Chrome Android 12+ on
  Qualcomm/ARM (121) and Imagination (139), Chrome Linux on Intel Gen12+ (144) and NVIDIA Wayland (147), Safari 26 on
  macOS/iOS/iPadOS/visionOS 26, Firefox 141+ Windows, Firefox 145+/147 macOS Apple Silicon. Not by default: Firefox
  Linux and Android, Intel-Mac Firefox, Chrome Windows-on-ARM, Samsung Xclipse GPUs, iPhones that cannot run iOS 26.
  (gpuweb wiki, edited 2026-10-02.)
- *How*: needs the wgpu backend (eframe `wgpu` feature, which since 0.34.1 falls back to WebGL2 for rendering). The
  WebGL2 fallback has no compute stage or storage buffers; wgpu reports this by zeroing limits rather than failing,
  so check `adapter.get_downlevel_capabilities()` / limits and pick the CPU or #11 path. Readback is async only:
  `map_async` + await a channel or JS promise; `device.poll` does not block on WebGPU, and on the WebGL backend a
  blocking poll can hang the page. Keep data on the GPU and render it directly (no readback per frame).
- *Effort*: L. *Risk*: two GPU code paths plus CPU; mobile limits lower (request only needed limits).
- *Sources*: gpuweb Implementation Status wiki; threejsresources.com browser-support article (Nov 2026); wgpu
  README and v31 release notes; mediacoding.dev wgpu-on-web walkthrough; wgpu `repeated_compute` example;
  eugenehp/threers WebGL notes.

#### 13. Embedding in a Quartz / Obsidian notes site
- *What it enables*: course notes with live figures: `<iframe src="https://.../wavelab/#v1:...">` per concept, opened
  at the right tab, preset and view, optionally "embed mode" (no menus).
- *How*: accept parameters from both `?query` (`location.query_map`, good for embed=1, tab, preset) and `#hash`
  (scene state, #3). Quartz: raw HTML in Markdown requires the ObsidianFlavoredMarkdown option for HTML (one site
  documents flipping `enableInHtmlEmbed` and relying on rehype-raw); serve the app from its own path or domain.
  Obsidian desktop sanitises iframes in reading view for local HTML (the "HTML Embed" plugin exists for that), but
  remote iframes per the Obsidian help page work. Use `loading="lazy"` and a fixed aspect-ratio container. Give the
  embed a small first paint: the wasm is 1–3 MB, so show a static PNG poster with "click to run" when many embeds
  share a page.
- *Constraint*: threads (#19) inside an iframe need the whole frame chain cross-origin isolated plus
  `allow="cross-origin-isolated"`, i.e. the Quartz site would also need COOP/COEP. Another reason to stay
  thread-free.
- *Effort*: S. *Risk*: low.
- *Sources*: Quartz issue #60; utensil.tngl.sh note on `enableInHtmlEmbed`; Quartz "Obsidian compatibility" page;
  Obsidian help "Embed web pages"; Obsidian HTML Embed plugin page; web.dev COOP/COEP article.

#### 14. Touchstone .sNp import and export
- *What it enables*: load a measured antenna or filter S11 from a VNA (or from a NanoVNA) onto the Smith chart, show
  the trace vs frequency, match it with the stub tool; export Wavelab's matched networks for Qucs/ADS/scikit-rf.
- *How*: the `touchstone` crate 0.17 (MIT, from iancleary/rf-crates) or a 200-line parser: option line `# [Hz|kHz|MHz|GHz]
  [S|Y|Z|G|H] [DB|MA|RI] [R n]` (defaults GHz, S, MA, 50 Ω; case-insensitive), `!` comments, v1 2-port column order
  N11 N21 N12 N22 (the famous quirk), v2 keywords `[Version] 2.0`, `[Number of Ports]`, `[Two-Port Data Order]
  12_21|21_12`, `[Number of Frequencies]`, `[Reference]`, `[Network Data]`, `[End]`. Angles in degrees.
- *Effort*: S–M. *Risk*: malformed vendor files; be lenient.
- *Acceptance*: round-trip RI ↔ MA ↔ DB to 1e-12; a v1 s2p and its v2 `12_21` rewrite give identical S21.
- *Sources*: IBIS Touchstone 2.0 spec PDF; Bob Ross IBIS summit slides; Keysight Genesys format page; crates.io
  `touchstone`.

#### 15. Pattern files: export MSI Planet and FEKO .ffe, import both
- *What it enables*: compare Wavelab's array factor with a vendor antenna datasheet pattern, or with a FEKO/openEMS
  result; export patterns for propagation tools.
- *How*: MSI/Planet: text keys `NAME`, `MAKE`, `FREQUENCY`, `H WIDTH`, `V WIDTH`, `FRONT TO BACK`, `GAIN x dBi`, then
  `HORIZONTAL 360` and `VERTICAL 360` blocks of `angle loss_dB`, loss ≥ 0 relative to peak gain, angles clockwise;
  extensions .msi/.pln/.ant. FEKO .ffe: `##File Type: Far Field`, `##File Format: n`, per block `#Frequency:`,
  `#Coordinate System: Spherical`, `#No. of Theta Samples:`, `#No. of Phi Samples:`, `#Result Type: Gain|Directivity`,
  columns `Theta Phi Re(Etheta) Im(Etheta) Re(Ephi) Im(Ephi) Gain(Theta) Gain(Phi) Gain(Total)` (dB), `**` comments.
- *Effort*: S each. *Acceptance*: Hertzian dipole export, re-import, peak 1.76 dBi, HPBW 90°.
- *Sources*: Altair Feko help (.ffe and general format); Amphenol Procom Planet datafile description; MathWorks
  msiread page; perl RF-Antenna-Planet-MSI-Format README.

#### 16. Numerics crate choices that build for wasm32
- Complex numbers: `num-complex` 0.4 (already used).
- Special functions: `spec_math` 0.1.6 (zero dependencies, Cephes port: Bessel, Fresnel, Si/Ci, Shi/Chi, elliptic,
  exponential integrals) is the lightest fit for the finite-dipole radiation resistance (needs Si, Ci); `puruspe`
  0.4.4 (Jn, Yn, In, Kn, fractional order with derivatives, erf, Faddeeva, Lambert W; MIT-or-Apache); `special` 0.14
  (gamma, beta, erf, elliptic; libm-based, no_std). `scirs2-special` 0.6.5 has complex Bessel/Hankel, Fresnel with
  complex argument, Mathieu, spheroidal and Struve, but its default features pull Python interop; use
  `default-features = false` and check wasm size before adopting.
- Linear algebra: `nalgebra` 0.35 for small fixed-size 3-vectors / 4×4 camera maths; `faer` 0.24 for dense complex LU,
  QR, eigen; disable its `rayon` feature for wasm (the geode-fem spike found `faer/rayon` drags in `atomic-wait`,
  which fails on wasm32). faer's GEMM has hand-written x86/NEON kernels but no wasm SIMD128 kernel, so in wasm it
  runs scalar (see #18).
- FFT: `rustfft` 6.4 / `realfft` 3.5; enable the `wasm_simd` feature with `-C target-feature=+simd128` and use
  `FftPlannerWasmSimd` (1.5–2× for f32, 1.1–1.5× for f64 per the release note).
- Quadrature: `gauss-quad` 0.3.2 (Gauss–Legendre and friends, maintained); `quadrature` 0.1.2 is from 2017.
  Wavelab can also ship its own adaptive Gauss–Kronrod (G7K15) in 100 lines.
- ODE: `ode_solvers` 0.6 (RK4, Dopri5, Dop853) is enough; `diffsol` 0.20 (BDF, SDIRK, sparse) is heavier.
- Roots: `roots` 0.0.8 (2022, stale) — write Brent/Newton in `rf-core` instead.
- Optimisation: `argmin` 0.11 (has a `wasm-bindgen` feature for getrandom); `cobyla` 1.0.4 is pure Rust (port);
  NLopt bindings need a C library and are unsuitable for wasm32-unknown-unknown.
- Automatic differentiation: `num-dual` 0.16 (dual, hyper-dual, generic over float) for exact sensitivities
  (dZ_in/dL, d|AF|/dθ for beamwidth root finding); `hyperdual` 1.5.
- Sparse: `faer` sparse LU/Cholesky (used by geode-fem in wasm); `nalgebra-sparse` 0.12, `sprs` 0.11; eigen
  problems for cavity modes: build a small Lanczos/LOBPCG on faer or use dense eigen for N ≤ 2000.
- *Acceptance*: Si(1) = 0.946083070367183, Ci(1) = 0.337403922900968 (A&S tables); J0(2.404825557695773) ≈ 0;
  Fresnel C(1) = 0.779893400376823, S(1) = 0.438259147390355.
- *Sources*: crates.io metadata; puruspe, spec_math, scirs2-special, special docs; geode-fem spike; ldsc commit;
  RustFFT 6.2 announcement and PR #120; argmin Cargo.toml.

#### 17. Accessibility on web (AccessKit DOM mirror)
- *What it enables*: screen-reader users and keyboard-only users can use the panels and readouts; also improves
  kittest queries.
- *Status*: eframe web ignores `accesskit_update` (comment "not currently implemented" in `app_runner.rs`); eframe's
  own fallback is a speech-synthesis "screen reader" behind `web_screen_reader` + `options.screen_reader = true`.
  `egui-web-accesskit` (MIT-or-Apache, versions mirror egui, 0.37 branch exists) is an `egui::Plugin` that mirrors
  the AccessKit tree into an ARIA DOM overlay over the canvas, with a lazy mode activated on first focus.
- *How*: `cc.egui_ctx.add_plugin(WebAccessKitPlugin::new_lazy("wavelab_canvas"))`; give plots an alt-text label with
  the key numbers ("SWR 2.1, |Γ| 0.35 at 37°"); never encode meaning by colour alone (marker shapes too).
- *Effort*: S. *Risk*: young crate (created Nov 2026).
- *Sources*: eframe README (limitations); docs.rs eframe `app_runner.rs`; eframe Cargo.toml; egui-web-accesskit README;
  prajankya.dev post-mortem.

#### 18. Dense complex LU and FFT in wasm: what sizes are interactive
- *Measurement here* (native x86-64, 2.3 GHz Xeon, one core, naive row-major partial-pivot LU in plain Rust,
  opt-level 2, count 8n³/3 real flops): n = 100: 0.3 ms; 200: 2.4 ms; 400: 22 ms; 800: 0.24 s (5.8–9 Gflop/s;
  LLVM auto-vectorises the inner loop on x86).
- *Wasm estimate*: the geode-fem spike measured a faer-dominated sparse solve at 2.6× slower in wasm (V8, single
  thread) than native single thread, and `+simd128` gave no gain because faer/gemm have no wasm SIMD kernel; the ldsc
  project got 1.87× by hand-writing an f32x4 wasm kernel. So expect roughly n = 400 in 50–100 ms and n = 800 in
  0.5–1 s on a laptop, 2–4× more on a mid-range phone (estimate, unverified on device). Wire-antenna MoM with
  N ≤ 300 segments is interactive in a worker; Wavelab should cap N and show the estimate before solving.
- *FFT*: rustfft's wasm SIMD path gives 1.5–2× for f32; a 2-D 512² complex FFT is ~5 M butterflies-class work,
  low tens of ms in wasm (estimate).
- *Sources*: own native measurement (this file); geode-fem spike doc; ldsc commit ddb8efb; RustFFT forum post.

---

### AMBITIOUS

#### 19. Wasm threads with rayon (only for a standalone deployment)
- *How*: `wasm-bindgen-rayon` 1.3: pinned nightly (README tested `nightly-2025-11-15`), `rust-src`,
  `-C target-feature=+atomics,+bulk-memory` plus shared-memory link args, `-Z build-std=panic_abort,std`, wasm-bindgen
  `--target web`, `initThreadPool(navigator.hardwareConcurrency)`; the main thread cannot block, so run parallel
  sections from a worker. Requires `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy:
  require-corp` (or `credentialless`); GitHub Pages cannot send headers, so projects ship `coi-serviceworker`
  (one extra reload). On nginx (Wavelab's host) the headers are two lines.
- *Gain*: ≤ 2× on the assumed 2-core target. *Cost*: nightly toolchain in CI, iframe embedding breaks (#13),
  any third-party asset must carry CORP. Verdict: not worth it for Wavelab now.
- *Sources*: wasm-bindgen-rayon README; nxm-rs/nectar issue #48; webassembly-wasm.com SAB guide; web.dev COOP/COEP;
  MDN COEP.

#### 20. Switch eframe to the wgpu backend
- *What it enables*: one code path for WebGPU compute (#12), `CallbackTrait` rendering, kittest snapshots that match
  the app's renderer, wgpu screenshots. eframe made wgpu the default in 0.34 and its web backend falls back to WebGL2.
- *Cost*: larger wasm (wgpu + naga), any glow callbacks rewritten, retest on old iOS. Do it when #10/#12 are wanted,
  not before.
- *Sources*: eframe changelog 0.34–0.38; egui-wgpu changelog.

#### 21. three-d, re_renderer, kiss3d, bevy_egui: when a real 3-D engine is worth it
- three-d 0.19 (MIT, glow 0.17, WebGL2) has PBR, meshes, instancing; its `egui-gui` feature pins egui 0.34, and
  sharing eframe's glow context is possible but version coupling is the cost. re_renderer (Rerun, MIT-or-Apache,
  0.47) is wgpu-based, has line-strip and point-cloud renderers designed for WebGL (data in textures, one draw
  call), worth reading for "thick lines in 3-D" even if not adopted. kiss3d 0.47 and bevy_egui 0.43 are full
  engines; they would invert control (engine owns the loop) and are not a fit for a painter-first lab.
- *Sources*: three-d crates.io and docs; re_renderer docs and `lines.rs`; Rerun ARCHITECTURE.md; crates.io.

#### 22. Python / Jupyter bridge to `rf-core`
- *What it enables*: students check homework in a notebook with the same maths as the app (`import rfcore;
  rfcore.swr(z)`), and Wavelab tests can be cross-checked against scikit-rf.
- *How*: hub-and-spoke workspace: `rf-core` pure Rust; `rf-core-py` (PyO3 0.30 + maturin 1.16, numpy via
  rust-numpy) kept out of the default workspace members so CI need not link libpython; `rf-core-wasm` if JS ever
  needs it. JupyterLite would need an Emscripten build (`canvas-host-egui` shows egui running in a JupyterLite
  kernel worker via OffscreenCanvas, egui 0.31).
- *Effort*: M. *Sources*: iscc-lib architecture page; tpt-science README; finstack-quant README; Alex-PLACET/
  canvas-host-egui.

#### 23. glTF export of a 3-D pattern
- *What it enables*: open the pattern in Blender, a phone AR viewer, or a slide.
- *How*: write glTF 2.0 JSON with one mesh, POSITION/NORMAL/COLOR_0 accessors and a base64 data-URI buffer (or GLB);
  `gltf-json` 1.4.1 has typed structs. ~150 lines.
- *Acceptance*: validates with the Khronos glTF validator (unverified tool behaviour on vertex colours).
- *Sources*: crates.io `gltf-json`.

#### 24. PWA / offline
- *How*: eframe_template ships `sw.js` + `manifest.json` copied by Trunk. Its cache-first worker never revalidates,
  so users can be stuck on an old version: version the cache name with the build hash (Trunk filename hashing) or
  use network-first for `index.html`. Test on iOS Safari "Add to Home Screen".
- *Effort*: S. *Sources*: eframe_template `index.html`, `assets/sw.js`.

#### 25. i18n
- *How*: `rust-i18n` 4.2 (macro `t!`, YAML files) or `fluent` 0.17; keep physics symbols and units out of
  translation strings. Low priority for a UIUC audience; useful only if the notes go public.

#### 26. Hot reload and fast iteration
- *How*: Trunk `serve` rebuilds and reloads; for native, Wavelab's `--tab/--preset/--time` flags already give
  reproducible screens. Subsecond-style hot patching exists in the Rust ecosystem but is not needed (unverified for
  eframe 0.37).

---

## Niche and unusual ideas

1. **Phase-as-hue, magnitude-as-lightness complex map ("domain colouring")** for Γ(f) planes, E-field phasors, or the
   array factor over (u, v): cyclic map on arg, lightness on log|F|. Few EM teaching tools do it. S. Source: Crameri
   (cyclic maps for phase); colorous SINEBOW / cyclic RAINBOW.
2. **Visibility-region overlay in (u, v) space**: draw the array factor's periodic image over the u–v plane as a
   heatmap and the unit circle (visible region) on top; steering slides the circle; grating lobes enter visibly.
   Pure painter + #1 texture. S–M.
3. **"Explain this pixel" picking**: click a heatmap pixel and show the phasor sum of every source at that point as
   an arrow chain (tip-to-tail). egui_plot3d-style barycentric picking extends this to the 3-D pattern. S.
4. **Two-solver diff view**: closed-form finite-dipole pattern vs nec2-rs pattern, plotted as a difference in dB
   with a diverging map centred on 0. Teaches where the sinusoidal-current approximation fails (L > λ). M.
5. **NEC deck round trip in the URL**: put a short NEC deck in the hash (`#nec:` + base64) so a ham-radio deck from a
   forum opens directly in Wavelab's 3-D view. S after #3/#8.
6. **Kittest "golden figures" doubling as documentation**: the same snapshot PNGs that guard regressions are copied
   into the Quartz notes, so every figure in the notes is guaranteed to match the current app. S.
7. **Agent-driven screenshots with egui_mcp**: since egui 0.35, `EGUI_INSPECTION=1` exposes the AccessKit tree and
   input injection on port 5719; script "open preset 3, set f = 2.4 GHz, screenshot" for notes and bug reports
   (native only; no-op on wasm). S. Source: egui 0.35 release notes; eframe Cargo.toml.
8. **Colour-vision simulation toggle**: a view menu item that runs the frame through a deuteranopia/protanopia matrix
   (a full-screen colour transform on the final `ColorImage` from a screenshot, or in the glow shader) so the author
   can check every plot. S–M. Source: Crameri (CVD testing as a design check).
9. **Probe oscilloscope on any field**: drop up to N probes on the interference map or FDTD grid; each records
   Re{E(t)} and shows a live strip chart and its FFT (rustfft), as PhotonLab and WaveBench do. M.
10. **Device-aware grid size**: a 200 ms start-up micro-benchmark picks the default heatmap / FDTD resolution
    (PhotonLab does this), stored in persistence so later loads skip it. S.
11. **WebCodecs video export of an animation**: wgpu 31 added zero-copy `VideoFrame` interop; even on glow, frames
    from `request_screenshot` could be encoded via WebCodecs `VideoEncoder` through `web-sys` (API stable in web-sys
    per wgpu notes). M–L, unverified end to end.

---

## Existing tools and code worth studying

| Name | URL | Licence | Does well | Lacks / weak | Borrow |
|---|---|---|---|---|---|
| nec2-rs | github.com/CyberDev-space/nec2-rs | MIT | full NEC-2 in Rust, 143-deck parity tests vs nec2c, wasm build, warnings for bad models | API pre-1.0 | engine as oracle and optional solver; deck parser |
| egui_plot3d | github.com/boquila/egui_plot3d | MIT/Apache | painter-only 3-D plots, depth sort, picking, contours, colour bars, cache revision | no depth buffer; egui 0.36/0.38 only | projection, sorting, picking code |
| egui demo `custom_3d_glow` / `custom3d_wgpu` | github.com/emilk/egui (examples, egui_demo_app) | MIT/Apache | minimal correct PaintCallback / CallbackTrait patterns | toy triangle | callback plumbing |
| v0l/sims | github.com/v0l/sims | MIT | Rust solvers: wgpu FDTD with CPML and NF2FF, MoM, NEC decks, Touchstone, CPU fallback when no GPU, lavapipe CI | young, not on crates.io | GPU/CPU fallback pattern; CI with lavapipe; validation docs |
| WaveDudeRust | github.com/lajosbencz/WaveDudeRust | GPL-3.0 | wgpu + CPU engines, DRP stencils, CPML −74 to −104 dB, physics tests with tolerances, web build | GPL (read, do not copy) | test style, decision records |
| PhotonLab | github.com/SpaceEngineerSS/PhotonLab | MIT | Rust FDTD in a worker, CPML, TFSF, Drude, probes + spectra, share links, start-up benchmark, PWA | React UI, not egui | worker architecture, validation list |
| WaveBench | github.com/RizgarOzan/wavebench | MIT | WebGL2 RGBA32F ping-pong FDTD + wasm + JS backends sharing coefficients, measured PML and speed error | TypeScript/AssemblyScript | multi-backend cross-check idea |
| Falstad ripplegl-ts | github.com/pfalstad/ripplegl-ts | GPL-2.0+ | classic WebGL ripple tank, huge preset library | GPL; scalar wave only | preset ideas, UI conventions |
| Falstad EMWave2 | circuitjs1.falstad.com/emwave2 | (applet; licence not checked) | 2-D TM electrodynamics demos | old UI | setup list as a curriculum |
| draconitic-labs ripple-tank | github.com/draconitic-labs/ripple-tank | MIT | shared Rust engine for Qt desktop, worker-based wasm app and CLI | not EM | engine/front-end split |
| Rerun re_renderer | github.com/rerun-io/rerun | MIT/Apache | wgpu lines/points designed for WebGL (data-in-textures, single draw call) | heavy to adopt | thick 3-D line technique |
| three-d | github.com/asny/three-d | MIT | WebGL2/GL renderer with egui integration | egui feature pinned to 0.34 | shading code |
| egui-web-accesskit | github.com/Spodeian/egui-web-accesskit | MIT/Apache | ARIA mirror of egui AccessKit tree on web | new | drop-in plugin |
| eframe_template | github.com/emilk/eframe_template | MIT/Apache | persistence, PWA, Trunk setup | naive cache-first SW | starting config |
| min-sized-egui-wasm | github.com/0x53A/min-sized-egui-wasm | (not checked) | size tracking across egui versions | — | size methodology |
| touchstone (rf-crates) | github.com/iancleary/rf-crates | MIT | Touchstone parser + network analysis | young | parser or tests |
| geode-fem wasm spike | github.com/2AMLogic/klayout-tools (docs/design) | (not checked) | measured FEM in wasm: size, memory, 2.6× slowdown, SIMD128 no gain, faer/rayon trap | — | realistic performance expectations |

---

## Pitfalls

**Numerics and physics display**
- Rainbow/jet maps invent boundaries and hide variation; red–green at equal luminance fails for colour-blind users
  (Crameri et al.). A diverging map must be centred on zero, or a signed field is misread.
- Colouring a dB map needs a floor (e.g. −40 dB) shown on the colour bar; log of 0 produces −inf and NaN textures.
- Recomputing the full field every animation frame wastes 10–100× work; cache the complex phasor field and only
  apply e^{jωt}.
- f32 in GPU paths: phase kr for large r loses precision (kr ~ 1e4 rad keeps only ~3 decimal digits of phase in
  f32); compute phase in f64 on CPU or subtract a reference distance.
- Painter-sorted 3-D cannot show intersecting surfaces correctly; keep the pattern a single star-shaped surface, or
  split into convex pieces.
- MoM with too few segments per λ or segment length < wire radius gives wrong Z_in; nec2-rs emits `WARNING:` lines —
  surface them in the UI.

**Performance cliffs**
- Long synchronous work in `ui()` freezes the tab (no preemption on the main thread); budget each frame (#5).
- `opt-level = "z"` can slow numeric code; egui recommends 2 for wasm.
- faer in wasm runs scalar GEMM; `+simd128` alone gave no speed-up in a measured case; turning on `faer/rayon` breaks
  the wasm build.
- WebGPU readback: never block; on the wgpu WebGL backend a blocking `poll` can hang the page.
- Uploading a new large texture (different size) every frame reallocates; keep sizes fixed and use `set`.
- egui wasm size grew ~4× from 0.33 to 0.35 (font stack); budget size and precompress.

**Platform traps**
- `EXT_color_buffer_float` is not universal (iOS historically half-float only); RGBA8 fallback clamps negatives to
  zero; iOS needs `highp sampler2D`.
- Float32 blending is a separate extension (`EXT_float_blend`); avoid additive blending on f32 targets.
- WebGL context loss (tab in background, GPU reset): handle `webglcontextlost` or at least recover by recreating GL
  objects in callbacks.
- WebGPU on Safari requires the 26 OS releases; Safari 26 on older macOS does not expose it.
- SharedArrayBuffer needs cross-origin isolation for the whole frame chain; it silently fails behind one
  non-CORP asset; GitHub Pages cannot set headers.
- `request_repaint` from a web worker panicked in older eframe (issue #4368); only the main thread touches egui.
- eframe web text entry and the on-screen keyboard are weak on mobile (eframe README); prefer sliders.
- Screen readers see nothing on eframe web without an ARIA mirror (#17).
- Cache-first service workers pin users to old builds.

**UX traps**
- Hidden state in the URL that later fails to decode (schema change) must not crash; version and default.
- Pinch on Mac trackpads arrives as ctrl-scroll, not multi-touch; handle both via `zoom_delta()`.
- In an iframe, wheel events either scroll the host page or the plot; decide explicitly with
  `should_stop_propagation`.
- Snapshot tests that are too tolerant hide real changes; keep `max_failed_pixels` near 0.

---

## Sources

- https://github.com/emilk/egui/blob/main/CHANGELOG.md — egui versions 0.33–0.38.1, Plugin trait, kitdiff, skrifa, `App::ui`, egui_mcp.
- https://github.com/emilk/egui/releases — release dates and notes (0.34.0, 0.34.3, 0.35.0, 0.38.1).
- https://raw.githubusercontent.com/emilk/egui/main/crates/eframe/CHANGELOG.md — wgpu default (0.34), WebGL fallback (0.34.1), persistence fixes, `system_fonts`.
- https://github.com/emilk/egui/blob/main/crates/egui-wgpu/CHANGELOG.md — wgpu 28/29/30 upgrades per egui release.
- https://raw.githubusercontent.com/emilk/egui/0.37.0/examples/custom_3d_glow/src/main.rs — glow PaintCallback pattern.
- https://raw.githubusercontent.com/emilk/egui/0.37.0/crates/egui_demo_app/src/apps/custom3d_wgpu.rs — `CallbackTrait` prepare/paint, callback_resources.
- https://raw.githubusercontent.com/emilk/egui/0.37.0/crates/eframe/src/epi.rs — `WebOptions::depth_buffer` unused on WebGL, stop-propagation options.
- https://raw.githubusercontent.com/emilk/egui/0.37.0/crates/egui/src/context.rs — `request_screenshot` present in 0.37.
- https://github.com/emilk/egui/pull/8489 — callback-based screenshot API and migration.
- https://github.com/emilk/egui/pull/5438 — screenshots on eframe web.
- https://github.com/emilk/egui_plot/blob/main/CHANGELOG.md and https://crates.io/crates/egui_plot — versions, heatmap support.
- https://crates.io/crates/wgpu , https://github.com/gfx-rs/wgpu/releases/tag/v31.0.0 , https://github.com/gfx-rs/wgpu/blob/HEAD/CHANGELOG.md — wgpu 31, web backend notes, WebGL/WebGPU interop.
- https://github.com/gpuweb/gpuweb/wiki/Implementation-Status — WebGPU per browser/OS (edited 2026-10-02).
- https://threejsresources.com/webgpu/browser-support — Nov 2026 summary, Safari OS tie, mobile limits.
- https://caniuse.com/webgpu — version table.
- https://web.dev/blog/webgpu-supported-major-browsers — Nov 2025 cross-browser announcement.
- https://github.com/RReverser/wasm-bindgen-rayon — threads setup, nightly, build-std, `--target web`.
- https://github.com/nxm-rs/nectar/issues/48 — COOP/COEP on GitHub Pages, coi-serviceworker.
- https://www.webassembly-wasm.com/js-wasm-interop-memory-management/sharedarraybuffer-atomics-threading/ — isolation rules.
- https://web.dev/articles/coop-coep — iframe isolation needs whole chain + `allow="cross-origin-isolated"`.
- https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Cross-Origin-Embedder-Policy — require-corp vs credentialless.
- https://developer.chrome.com/blog/iframe-credentialless — credentialless iframes.
- https://shnatsel.github.io/state-of-simd-rust-2026/ — std::simd still nightly; wasm SIMD library support.
- https://doc.rust-lang.org/std/simd/ and https://github.com/rust-lang/rust/issues/86656 — portable_simd unstable.
- https://webstatus.dev/features/wasm-simd-relaxed — relaxed SIMD in Chrome 114, Firefox 146.
- https://github.com/2AMLogic/klayout-tools/blob/main/docs/design/geode-fem-wasm-webgpu-spike.md — faer in wasm: 2.6× slowdown, SIMD128 no gain, rayon trap, sizes.
- https://github.com/sharifhsn/ldsc/commit/ddb8efb90f94b9ba4d15b13f1bf37a9f9fbdc68d — hand-written wasm f32x4 GEMM, 1.87×.
- https://doi.org/10.21105/joss.06099 — faer decompositions and SIMD targets.
- https://github.com/cpmech/russell — pure-Rust sparse/dense stack that builds for wasm.
- https://users.rust-lang.org/t/release-rustfft-6-2-now-with-support-for-wasm-simd-acceleration/105675 — wasm SIMD speedups.
- https://docs.rs/rustfft/latest/rustfft/struct.FftPlannerWasmSimd.html — planner API.
- https://docs.rs/crate/puruspe/latest , https://docs.rs/spec_math/latest/spec_math/ , https://crates.io/crates/special , https://docs.rs/scirs2-special/latest/scirs2_special/ — special functions coverage.
- https://crates.io/crates/colorgrad , https://crates.io/crates/colorous , https://docs.rs/colorgrad/latest/colorgrad/preset/index.html — colour-map crates.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC7595127/ — Crameri et al. 2020, colour-map classes and checks.
- https://docs.rs/prismatica/latest/prismatica/ and crates.io metadata — 308 maps, GPL-3.0 licence.
- https://docs.rs/bugis/latest/src/bugis/colour_maps/crameri/tables.rs.html — Crameri v8 table values and MIT licence note.
- https://github.com/SpaceEngineerSS/PhotonLab — Rust FDTD in a worker, validation, start-up benchmark.
- https://github.com/v0l/sims — Rust solvers incl. wgpu FDTD, MoM, NEC, Touchstone; lavapipe CI.
- https://github.com/lajosbencz/WaveDudeRust — wgpu/CPU wave simulator, physics tolerances.
- https://github.com/RizgarOzan/wavebench — WebGL2 ping-pong + wasm FDTD, measured numbers.
- https://github.com/connorslade/wave-sim , https://github.com/trentfridey/rust-waves , https://github.com/nsjvidana/taser-em , https://github.com/MacCracken/bijli — other Rust wave/FDTD projects (survey only).
- https://developer.mozilla.org/en-US/docs/Web/API/WebGL_API/WebGL_best_practices — float render targets, highp on iOS, float blending.
- https://www2.webkit.org/show_bug.cgi?id=216010 — iOS half-float render targets in WebGL2.
- https://www.mysimulator.uk/content/articles/webgl2-advanced.html — ping-pong FBO pattern.
- https://sunsided.github.io/web-visual-fx/water-sim — WebGL2 wave equation, context loss, fixed clock.
- https://github.com/MiniMax-AI/skills/blob/main/skills/shader-dev/techniques/simulation-physics.md — RGBA8 signed-value trap.
- https://github.com/emilk/egui/blob/main/crates/egui_kittest/README.md , https://docs.rs/egui_kittest/latest/egui_kittest/struct.Harness.html , https://docs.rs/egui_kittest/latest/egui_kittest/struct.SnapshotOptions.html — kittest usage and tolerances.
- https://docs.rs/rfd/latest/rfd/struct.AsyncFileDialog.html , https://deepwiki.com/PolyMeilex/rfd/3.5-webassembly-implementation — rfd on wasm.
- https://github.com/emilk/egui/issues/1042 , https://github.com/emilk/egui/discussions/3571 — async dialogs and web downloads.
- https://github.com/emilk/egui/blob/main/crates/eframe/Cargo.toml , https://github.com/emilk/egui/blob/main/crates/eframe/README.md — features, web limitations.
- https://docs.rs/eframe/latest/wasm32-unknown-unknown/src/eframe/web/app_runner.rs.html — accesskit_update not implemented on web.
- https://github.com/Spodeian/egui-web-accesskit — ARIA mirror plugin.
- https://prajankya.dev/articles/egui-eframe-wasm-web/ — web post-mortem (accessibility).
- https://docs.rs/eframe/latest/wasm32-unknown-unknown/eframe/struct.Location.html , https://docs.rs/eframe/latest/wasm32-unknown-unknown/src/eframe/web/events.rs.html — URL hash/query, hashchange.
- https://docs.rs/egui/latest/egui/struct.InputState.html , https://docs.rs/egui/latest/egui/struct.MultiTouchInfo.html — pinch/rotate API.
- https://github.com/emilk/egui/issues/5828 , https://github.com/emilk/egui/issues/8328 — wasm size numbers.
- https://github.com/emilk/egui/blob/master/Cargo.toml — recommended release profile.
- https://trunk-rs.github.io/trunk/guide/assets/ — `data-type="worker"`, loader shim.
- https://www.webassembly-wasm.com/compilation-pipelines-toolchain-setup/rust-to-wasm-compilation-guide/building-a-rust-wasm-app-with-trunk/ and .../tuning-lto-and-codegen-units-for-wasm/ — Trunk hooks, brotli, LTO.
- https://github.com/Laugharne/egui_cross_platform_starter_kit — size settings summary.
- https://raw.githubusercontent.com/emilk/eframe_template/main/ (index.html, assets/sw.js, Cargo.toml, src/app.rs) — PWA, persistence.
- https://voelklmichael.github.io/Blog/egui-wasm-threads.html — egui + gloo-worker walkthrough.
- https://deepwiki.com/ranile/gloo/11.3-web-worker-examples , https://docs.rs/gloo-worker/latest/gloo_worker/ — worker API.
- https://github.com/emilk/egui/issues/4368 , https://github.com/emilk/egui/labels/web (issue #8554 OffscreenCanvas) — worker/offscreen status.
- https://github.com/Alex-PLACET/canvas-host-egui — egui on OffscreenCanvas in JupyterLite.
- https://github.com/jackyzha0/quartz/issues/60 , https://utensil.tngl.sh/garden/features/html-in-markdown/ , https://quartz.jzhao.xyz/features/obsidian-compatibility , https://obsidian.md/help/embed-web-pages , https://community.obsidian.md/plugins/html-embed , https://www.lapis.cafe/posts/technicaltutorials/quartz-html-embedding/ — embedding in Quartz/Obsidian.
- https://github.com/CyberDev-space/nec2-rs — NEC-2 in Rust, wasm.
- https://github.com/iancleary/rf-crates — touchstone crate.
- https://www.ibis.org/touchstone_ver2.0/touchstone_ver2_0.pdf , https://ibis.org/summits/feb08/ross1.pdf , https://docs.keysight.com/spaces/genesys2010/pages/7534177/Touchstone+Format — Touchstone syntax.
- https://help.altair.com/feko/topics/feko/user_guide/appendix/files_native_ffe_format_feko_r.htm , https://help.altair.com/feko/topics/feko/user_guide/appendix/files_native_general_format_feko_r.htm — .ffe format.
- https://amphenolprocom.com/app/uploads/2025/10/Description-of-Planet-antenna-datafile-GB.pdf , https://www.mathworks.com/help/antenna/ug/read-visualize-and-write-msi-planet-antenna-files.html , https://github.com/mrdvt92/perl-RF-Antenna-Planet-MSI-Format — MSI Planet format.
- https://docs.rs/egui_plot3d/latest/egui_plot3d/ , https://github.com/boquila/egui_plot3d — painter 3-D plotting.
- https://github.com/Gip-Gip/egui-plotter — plotters backend for egui (3-D example).
- https://docs.rs/re_renderer/latest/re_renderer/ , https://github.com/rerun-io/rerun/blob/main/ARCHITECTURE.md , https://docs.rs/re_renderer/latest/src/re_renderer/renderer/lines.rs.html — Rerun renderer design.
- https://crates.io/crates/three-d , https://docs.rs/three-d/latest/src/three_d/gui/egui_gui.rs.html — three-d + egui.
- https://mediacoding.dev/library/use-webgpu-from-rust-with-wgpu-targeting-the-web , https://wgpu.rs/doc/src/wgpu_examples/repeated_compute/mod.rs.html , https://github.com/eugenehp/threers/blob/main/docs/webgl.md , https://www.webassembly-wasm.com/production-wasm-workloads-and-deployment/graphics-games-and-simulation/driving-webgpu-from-rust-wasm/ — async readback, WebGL lacks compute.
- https://github.com/pfalstad/ripplegl-ts , https://github.com/Patr1ck2005/EM-Flow , https://circuitjs1.falstad.com/emwave2/ , https://github.com/draconitic-labs/ripple-tank — Falstad lineage and ports.
- https://lib.iscc.codes/architecture/ , https://github.com/tpt-solutions/tpt-science , https://github.com/jeickmeier/finstack-quant , https://gist.github.com/rljacobson/bc403201c0120415b35ad46ee8a78e69 — PyO3 + wasm hub-and-spoke pattern.
- https://raw.githubusercontent.com/argmin-rs/argmin/main/crates/argmin/Cargo.toml — argmin `wasm-bindgen` feature.
- crates.io API (https://crates.io/api/v1/crates/NAME) — every version number in the table above.
- Own measurement: naive complex LU timing, native x86-64 (code not kept), reported in #18.
