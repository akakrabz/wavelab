# Wavelab

A lab for transmission lines, wave impedance, antennas and ultrasound. One tab each:
**Smith chart**, **Waves in media**, **Transmission line**, **Antennas**, **Field 3-D**, **Ultrasound**.
Rust + egui, native and WebAssembly from one code base.

## Run

```sh
cargo run -p wavelab                 # native window
cargo run -p wavelab -- --example 3  # Smith chart example (0–5)
cargo run -p wavelab -- --tab waves --preset 4   # open a tab on one of its examples
cargo run -p wavelab -- --tab trans --preset 6 --time 2.5   # frozen at t = 2.5
cargo run -p wavelab -- --tab ant --preset 8 --view wave    # steered array, wave map
cargo run -p wavelab -- --tab field --preset 3 --view top   # steered array's field in 3-D
cargo run -p wavelab -- --tab ultra --preset 18 --view 3-d --look golden --sun -150,14   # low warm sun
cargo test --workspace               # math, grid and plot tests
```

Flags: `--tab smith|waves|trans|ant|field|ultra`, `--preset N`, `--time T` (pauses the animations there),
`--view 3d` (waves), `--view parts` (line), `--view cuts|3d|wave` (antennas),
`--view beam|3-d|time|imag` (ultrasound) or
`--view front|top|side|iso`, `--cam YAW,PITCH` and `--layers slice,glyph,flow,shell,probe` (field),
`--theme dark|light`, `--tool NAME`, `--example N` (Smith chart, same as `--tab smith --preset N`).
`--preset`, `--view` and `--set` act only on the tab named by `--tab`.
Drawing: `--look NAME`, `--bg white|theme|#RRGGBB|#RRGGBB,#RRGGBB` (quote or drop the `#`), `--sun AZ,EL`,
`--ambient 0–1`, `--bare on` (only the central view); see [Render looks](#render-looks).
Numbers: `--notation auto|decimal|exponential|scientific|engineering` (three letters will do); see
[Number notation](#number-notation).

The web version takes the same options from the URL, so a page can link to a scene:
`https://sc.vops.ch/?tab=field&preset=3&view=iso&time=0.3`. Unknown keys and bad values are ignored.
`?look=paper&bare=on` suits an embedded frame.

## Web build

```sh
scripts/build-web.sh                 # → crates/wavelab/dist, plus .gz (and .br if brotli is installed)
cd crates/wavelab && trunk serve     # dev server on :8080, fast unoptimised build
```

Needs [Trunk](https://trunkrs.dev) (the script installs it from source if missing, which is slow; a release
binary on `PATH` is quicker). Trunk fetches the `wasm-bindgen` that matches `Cargo.lock` and the `wasm-opt`
pinned in `Trunk.toml`, unless they are on `PATH`.

`dist/` is plain static files with hashed names. For `sc.vops.ch`, copy it to the web root:

```nginx
server {
    listen 80;                      # or 443 ssl, with your certificate lines
    server_name sc.vops.ch;
    root /var/www/sc.vops.ch;

    gzip_static on;                 # sends the .gz copies
    # brotli_static on;             # if the ngx_brotli module is loaded

    # index.html names the hashed files: always revalidate it
    location / {
        try_files $uri /index.html;
        add_header Cache-Control "no-cache";
    }
    # hashed names never change: cache for good
    location ~ \.js$ {
        add_header Cache-Control "public, max-age=31536000, immutable";
    }
    location ~ \.wasm$ {
        types { }
        default_type application/wasm;   # required for streaming compilation
        add_header Cache-Control "public, max-age=31536000, immutable";
    }
}
```

The bundle uses the Cargo profile `web` (opt-level 3, fat LTO, one codegen unit) and SIMD (`.cargo/config.toml`),
then `wasm-opt -O2`. Measured 2026-12-22; frame = least main-thread ms in Chrome 158 with software WebGL on a
shared 2-core machine, so compare columns, not absolute values:

| Build | wasm | gzip | brotli | pulse frame | Field 3-D, all layers |
|---|---|---|---|---|---|
| **opt 3 + SIMD (default)** | 5.54 MB | 2.30 MB | 1.76 MB | 2.6–3.1 ms | 14.1–16.3 ms |
| opt 3 | 5.65 MB | 2.33 MB | 1.78 MB | 2.7–4.1 ms | 12.5–16.6 ms |
| opt `s`, `wasm-opt -Os` | 4.62 MB | 2.08 MB | 1.64 MB | 3.4–4.6 ms | 15.8–22.5 ms |

The table is from before the Ultrasound tab was merged; with it the default bundle is 6.2 MB, 2.55 MB gzip,
1.95 MB brotli.

SIMD gains are small and within noise on some scenes; it needs Chrome 91, Firefox 89 or Safari 16.4 (delete
`.cargo/config.toml` for older ones). For the smallest download set `opt-level = "s"` and `data-wasm-opt="s"`:
0.12 MB less over brotli. The profile must not use `strip = true`: `wasm-opt` then cannot tell which wasm
features are on and refuses the file.

## Using the chart

| Tool (key) | Does |
|---|---|
| Pointer (1) | select and drag points, drag background to pan, double-click adds a point |
| Add point (2) | click to drop a point |
| Compass (3) | click or drag: constant-\|Γ\| circle with its SWR |
| Move on line (4) | drag a point round its SWR circle; clockwise is toward the generator |
| Ruler (5) | drag between two places: angle between radials as a line length |

Scroll or pinch zooms about the cursor; the grid refines as you zoom. Right-drag pans.
The selected point gets its SWR circle, V max / V min, a radial to the rim scales
(angle of Γ, wavelengths toward generator, wavelengths toward load) and a full readout:
Γ, z, Z, y, Y, SWR, return loss, mismatch loss, reflected power, distances to V max / V min.
Calculators: move a point by a length, single-stub tuner (shunt or series, both solutions,
short and open stubs) and quarter-wave transformer, each drawn on the chart.

## Waves in media

A uniform plane wave from the exact γ = √(jωμ(σ + jωε)) and η = √(jωμ/(σ + jωε)); no
low-loss or good-conductor shortcut is used for the curves.

- **One medium**: animated E and |η|·H against z, the e^(−αz) envelope, the same medium
  with σ = 0 drawn dashed for comparison, δ and λ markers, and a second plot of amplitude
  and average power left. "Lossless (σ = 0)" toggles conduction without losing the value.
  Sliders for f, εr, μr, σ or σ/ωε directly.
- **Pulse**: a Gaussian burst summed from plane waves, each with its own γ and η, so it
  shrinks (and in a conductor spreads) as the real one would.
- **Two media**: normal incidence on a boundary: standing wave on the incident side,
  transmitted wave decaying on the other, Γ, τ, SWR, the power that crosses.
- **3-D view**: E vertical, H toward the viewer, E × H along +z.
- Readout: σ/ωε and its regime, α (Np/m, dB/m), β, λ, v_p, v_g, δ, δ/λ, loss per λ,
  η, the lag of H, the crossover frequency; the angle diagram of σ + jωε, γ and η; and
  what the regime's shortcut formulas would give next to the exact values.
- Examples: free space, dielectrics, moist soil, seawater at 1 GHz and 10 kHz, copper,
  pulses, air onto glass / seawater / copper.

## Transmission line

Generator, line and load, drawn as a circuit above the plots. Drag on a plot to move the probe.

- **Sinusoidal**: V and I along the line, animated, with their standing-wave envelopes,
  V max / V min positions, optional forward and reflected waves, and R(d), X(d) seen toward
  the load. Line loss in dB (one way). Readout: Γ, SWR, return and mismatch loss, Z in, V and I
  at both ends, power into the line, in the load and available; at the probe V, I, Z, Γ(d)
  and the phasor sum 1 + Γ(d). "Show on Smith chart" sends the load and the probe there.
- **Transient**: step or pulse into a lossless line with resistive ends. V and I along the
  line, a bounce diagram with each wave's amplitude and the voltage at each end between
  bounces, and V(t), I(t) at the generator, the load and the probe. Drag the diagram to scrub time.
- Examples: mismatched, matched, short, open, quarter-wave transformer, lossy line; step
  staircase, matched source into an open end, pulse on a short, RC-like charging, ringing.

## Antennas

Far-field patterns of one element or a uniformly spaced line of them: element pattern ×
array factor, AF = Σ aₙ e^(jnψ) with ψ = kd·cos γ + α. Currents are assumed (sinusoidal on
a thin dipole); there is no mutual coupling, loss or feed network, so gain equals directivity.

- **Elements**, along z: isotropic source, Hertzian dipole (sin θ), thin dipole of
  0.05–3 λ with F(θ) = [cos(kL/2·cos θ) − cos(kL/2)] / sin θ.
- **Array**: 1–32 elements, spacing 0.05–2 λ, phase step α or "steer γ₀" (sets
  α = −kd·cos γ₀), side by side along x or collinear along z, uniform or binomial amplitudes.
- **Cuts**: polar elevation cut (a plane through z at the chosen φ) and azimuth cut
  (θ = 90°) in field, power or dB with a floor. Main beam, half-power points with the
  HPBW and nulls are marked; drag on a cut to move its cursor.
- **Array factor against ψ**: |AF(ψ)| with the visible region α ± kd shaded and the
  full-height lobes at ψ = 2πm marked, grating lobes in orange. One element shows the
  pattern against θ instead.
- **3-D**: the surface r = pattern(θ, φ), coloured by level; drag to rotate.
- **Wave**: animated map of Re Σ aₙ·g(θₙ)·e^(j(ωt − kRₙ + nα))/Rₙ in a plane through the
  array, optionally × r. A scalar far-field-style model (one spherical wave per element,
  weighted by its pattern), not a near-field solution.
- Sketch of the dipole with its current, or of the array with a phase dial per element.
- Readout: D (linear, dBi) from a numerical integral over the whole sphere, effective
  area λ²D/4π, main-beam direction, HPBW, first side lobe and nulls in each cut, kd, α,
  visible region, steering angle, grating-lobe warning, values at the cursors, and for a
  single dipole the radiation resistance at the current maximum and at the feed.
- Examples: Hertzian, half-wave, full-wave and 1.5 λ dipoles; two sources in phase,
  antiphase and as a cardioid; 8 dipoles broadside and steered 30°; grating lobes at
  d = 1.5 λ; binomial taper; collinear dipoles at d = λ.

## Field 3-D

The emitter from the Antennas tab placed in a box a few wavelengths across, its field computed
everywhere in the box and animated in a rotatable 3-D view (`--tab field`).

- **Link**: the tab follows the Antennas tab's element, array and frequency (on by default);
  unlink to edit a local copy, or jump back with "Open Antennas tab". The status line names
  the configuration being simulated.
- **Emitter**: position inside the box (x, y, z in λ) and orientation. Local axes are the
  Antennas tab's (dipoles along z′, array along x′ or z′); the pose applies roll about z′,
  then tilt of z′ toward +x, then azimuth about z: R = Rz(az)·Ry(tilt)·Rz(roll). Wires are
  drawn to length with their feed gap; arrows show z′, the array axis and the main beam.
- **Box**: ±1 to ±12 λ with λ ticks, floor grid and shadows.
- **Field model** (`field3d::source`): the exact closed-form E and H of the assumed current on
  each element (`rf_core::nearfield`), near and far; isotropic elements give the scalar
  spherical wave only. No mutual coupling, loss or scattering.
- **Layers** (one file each in `crates/field3d/src/layers`), any mix:
  - *Field slice*: a component, |E|, time-average power or energy density on an axis plane.
  - *Vector glyphs*: E and ηH arrows, polarisation ellipses, or power arrows.
  - *Power flow*: packets moving at c along the lines of time-average Poynting flux; their
    density follows the radiated power.
  - *Wavefront shells*: crests of the far-field phase; the pattern painted on a sphere or the walls.
  - *Probe*: |E|, |E|/|H|, the phase between them, polarisation, and how all change with distance.
  Phasors are cached, a frame only multiplies by e^(jωt); a change shows a coarse field at once
  and refines it over the next frames.
- **View**: drag to orbit, right-drag or shift-drag to pan, scroll or pinch to zoom,
  double-click to reset; front, top, side and iso presets; perspective or orthographic.
- Readout: emitter, D, λ, box size in metres, emitter size D, reactive near-field radius
  max(λ/2π, 0.62√(D³/λ)), far-field distance 2D²/λ, farthest corner.
- Examples: Antennas-tab emitter centred; half-wave dipole; dipole tilted 45°; 8 dipoles
  steered 30°; two-element cardioid; emitter in a corner; and one per layer.
- Command line: `--tab field --preset N --time T --view front|top|side|iso --cam YAW,PITCH`
  (degrees), `--layers slice,flow`. `--preset` and `--view` apply only to the tab named by `--tab`.

## Ultrasound

A simulator for ultrasonic (scanned) phased arrays (`--tab ultra`), for design as much as for
learning. One set-up, four views. Default: 8×8 of 10 mm, 40 kHz transducers in air; everything is
adjustable, up to MHz probes in water, tissue or metal.

- **Array**: line, grid, hexagon or sunflower spiral; element count, pitch, diameter, frequency,
  drive voltage for the usual 40 kHz part. Warns when the pitch lets a grating lobe into the scan.
- **Drive**: flat, steer, focus, twin trap, vortex, bottle, two foci; exact or stepped phases;
  broken elements. **Scan**: sector, circle or raster.
- **Beam**: side and target-plane pressure maps, beam pattern with grating lobes, level along the
  beam, and the board from the front with every element's phase. Drag a map to aim, click an
  element to switch it off, "Copy drive table" gives phase and delay per element as CSV.
  Readout: dB SPL, gain, −6 dB width and depth, worst lobe, steering loss, exposure note.
- **3-D**: the board, three slices, −3/−6/−12 dB surfaces, converging wavefronts, the scan path.
- **Time domain**: a 2-D wave solver (staggered grid, absorbing edges) with obstacles to pick or
  paint; bursts, chirps, transducer ringing; the received echo and its range.
- **Imaging**: point scatterers, noise, limited bandwidth; sector, plane-wave, total-focusing, one-shot
  and x–y imaging built up line by line; resolution, image rate and grating-lobe ghosts.

Models: linear acoustics. Beam, 3-D and Imaging add up spherical waves × the directivity of a round
piston, with absorption (ISO 9613-1 in air). Imaging assumes single scattering. Time domain is
2-D: elements act as long strips and pressure falls as 1/√r, so use it for timing and shape, not
level. Near 150 dB SPL and above air is not linear and real levels are lower; metals carry
longitudinal waves only. `docs/research/11-ultrasonic-phased-arrays.md` has transducer data,
published designs, practical limits and a decision table.

`--tab ultra --preset N --view beam|3-d|time|imag --time T`.

Named settings of the open view, `--set KEY=VALUE`, as often as needed (`&set=` in a URL):

| View | Keys |
|---|---|
| Beam | `pane=map\|plane\|array\|pattern\|along`, `show=wave\|db\|spl`, `range`, `contrast`, `reach` (mm), `full` (Pa at full colour), `bar=rel`, `rays`, `near`, `outline` |
| 3-D | `slices=xz+yz+xy`, `show=wave\|db`, `range`, `opacity`, `levels=3+6+12` (any dB), `surface`, `phase`, `fronts`, `path`, `board`, `frame`, `aim`, `keys`, `bar=rel`, `zoom`; also `--cam YAW,PITCH` |
| Time domain | `at` (µs after the shot), `show=wave\|trail\|peak\|db`, `pane=map`, `obstacle`, `gain`, `cycles`, `hold`, `board`, `grid=fast\|normal\|fine` |
| Imaging | `method=sector\|planes\|total\|one\|slice`, `scene`, `map=heat\|grey`, `range`, `reach` (mm), `angle`, `cycles`, `band`, `snr`, `truth`, `ghosts`, `pane=map` |

Switches take `on` or `off`. `--steer DEG` turns the beam in the x–z plane.

Examples 18–21 are bat16, a 16-microphone 40 kHz receiver at 4.29 mm = λ/2, run backwards as an emitter
(reciprocity): the steered beam, every second element (d = λ, so a full grating lobe at −30°), its lone emitter
with two 25 mm rods in the time domain, and a one-shot image of the rods from the 16 echoes.

## Number notation

"Settings" in the top bar picks how every readout writes its numbers, for all tabs and one session:

| `--notation` | 0.0447 | 6.08e−4 | 2.09 µm |
|---|---|---|---|
| `auto` | 0.0447 | 6.08e−4 | 2.090 µm |
| `decimal` | 0.0447 | 0.000608 | 2.090 µm |
| `exponential` | 4.47e−2 | 6.08e−4 | 2.090e−6 m |
| `scientific` | 4.47×10⁻² | 6.08×10⁻⁴ | 2.090×10⁻⁶ m |
| `engineering` | 44.7×10⁻³ | 608×10⁻⁶ | 2.090 µm |

In `auto` and `decimal`, readings that pass through zero (Γ, z, y, voltages) keep their width: a small one rounds
to `0.0000` instead of growing digits. The other three show it. Rounding noise is zero in all of them. Angles,
dB levels, percentages, wavelength fractions, axes, sketches and input boxes always stay as they are.

## Render looks

"Render" in the top bar opens the settings, for all tabs and one session. The background (theme, white, a colour
or a gradient) also is the zero of every colour map; ink and lines turn dark or light with it. The light either
follows the camera, as ever, or is a sun fixed in the scene: drag it on the small sky map, where the centre is
overhead and the rim the horizon. A fixed sun casts soft shadows on the ground and, with haze, reddens when low
(Rayleigh optical depth over the Kasten–Young air mass). Fog, ink outlines, height rings and glassy or solid
surfaces are there too. The default look draws as before.

| `--look` | |
|---|---|
| `default` | theme colours, lamp beside the camera |
| `paper` | white page, soft light, thin ink: for documents |
| `studio` | grey sweep, key light, glossy |
| `golden` | sun 14° up: long shadows, red light |
| `noon` | sun 78° up: hard, short shadows |
| `blueprint` | white ink on blue, rings a wavelength apart |
| `phosphor` | P31 scope tube: green against amber |
| `xray` | rims only, everything see-through |

Pictures need no window, screen or graphics card (native only): `--shot FILE.png` waits until the scene is
refined, draws it on the CPU, prints the view's readout and exits.

```sh
wavelab --tab ultra --preset 18 --view 3-d --look paper --bare on \
        --size 420x320 --scale 6 --shot beam.png
```

`--size WxH` is in points (text is 10–13), `--scale N` in pixels per point: text, lines and field maps are
computed at that resolution, not enlarged. `--time T` picks the instant, 0 if left out; `--font FILE.ttf` sets the
text in another font. `--sun`, `--bg` and `--ambient` override the look.

## Layout

| Crate | Role |
|---|---|
| `crates/rf-core` | math only, no GUI: Γ ↔ z ↔ y, SWR, line rotation, stub and λ/4 matching (`reflection`, `line`, `matching`); plane waves, boundaries, pulses (`planewave`); generator–line–load steady state (`circuit`); bounce diagrams (`transient`); element patterns, linear arrays, directivity, cuts (`antenna`). |
| `crates/lab-ui` | shared pieces: painter-based `Plot` and `Polar`, number formatting with SI prefixes and a choice of notation, colour `Palette` with level and diverging maps, `render` (style, looks, sun, settings panel), pausable animation `Clock`, small widgets, `scene3d` (orbit `Camera`, depth-sorted `Scene` of triangles, lines, points, labels and textured quads; box, grid, rod, sphere, arrow, colour bar, gizmo, light, planar shadow). |
| `crates/smith-chart` | the Smith chart widget (`smith_chart::show`), its state and panels. |
| `crates/wave-sim` | Waves in media: `MediaState`, `view::show`, `panels`, `presets`. |
| `crates/tline-viz` | Transmission line: `LineState`, `steady`, `transient`, `schematic`, `panels`, `presets`. |
| `crates/antenna-sim` | Antennas: `AntennaState`, `view::show` (layout), `cuts`, `factor`, `solid`, `field`, `sketch`, `panels`, `presets`. |
| `crates/field3d` | Field 3-D: `FieldState`, `model` (`Pose`, `FieldSource` trait), `source` (exact fields), `layers` (one file per layer), `view`, `panels`, `presets`. |
| `crates/sonic-core` | acoustics, no GUI: `medium`, `array`, `law` (drive phases), `field` (piston sum, cached propagator), `metrics`, `trap` (radiation force), `scan`, `echo` (imaging), `fdtd` (2-D solver). |
| `crates/ultrasound` | Ultrasound: `Setup` shared by the `views` (`beam`, `space`, `pulse`, `image`), `panels`, `presets`. |
| `crates/wavelab` | the app: one tab per `Module`; `SmithModule`, `MediaModule`, `LineModule`, `AntennaModule`, `FieldModule`, `UltrasoundModule`; `TabFrame` draws the bars and side panels they share; `bench.rs` times every scene without a window; `shot` and `raster` draw pictures on the CPU. |

Adding a feature: write a crate with its own state and `ui` function, implement
`Module` for a small wrapper in `crates/wavelab/src` (`TabFrame` gives it the usual tool bar, status
lines and side panels), and push it in `WavelabApp::new`.
Tools talk through `module::Request` (a tool pushes a request, the first tool whose
`accept` returns true takes it and gets focus); "Show on Smith chart" is the first use.
Broadcast requests (`AntennaConfig`, sent by the Antennas tab at start and on every change)
go to every tab without changing focus; `ShowTab` switches tabs.

### Why immediate mode

The chart is redrawn from `SmithState` every frame. The grid is generated per frame for
the current zoom (`grid::build`): a line of value step `s` is drawn only where its
neighbours are at least 26 px away, using |dΓ/dz| = 2 / ((1+r)² + x²). So density
follows zoom with no cached geometry to invalidate, and tools are plain functions of
the state. Only arcs that intersect the view are tessellated.

## Roadmap

`docs/ROADMAP.md` indexes the research in `docs/research/` (eleven files: antennas, method of moments, FDTD,
waveguides and cavities, arrays, apertures, propagation, the Rust/wasm stack, microwave networks, teaching design, ultrasonic arrays)
and proposes a build order.

## Conventions

Γ = (Z − Z0)/(Z + Z0) is the voltage reflection coefficient. Moving `d` toward the
generator multiplies Γ by e^(−j4πd/λ) (clockwise); the Smith chart assumes a lossless line.
Phasors use e^(+jωt); a +z wave is e^(−γz). H is drawn as |η|·H so it shares E's scale, and
lags E by τ = ∠η. Line plots put the generator on the left and measure d back from the load;
the transient view uses z from the generator and time in one-way delays T. Animations are
slowed: time is shown in periods (or in T), not seconds.

Antennas: θ is measured from z and φ from x; dipoles lie along z. γ is the angle from the
array axis, so cos γ = cos θ for a collinear array and sin θ·cos φ for one along x. Element
n has phase nα and sits at (n − (N−1)/2)·d; the beam points where ψ = 0, cos γ₀ = −α/kd.
Patterns are normalized to their largest value over the whole sphere; D = 4π·U_max/∮U dΩ.
Radiation resistance follows from P = ½|I|²R with I the current maximum of the assumed
sinusoid, or the feed current I·sin(kL/2).
