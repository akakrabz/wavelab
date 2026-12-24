# Wavelab roadmap — ideas from the research swarm (2026-12-20)

Ten research files sit in `docs/research/` (about 78,000 words, ~260 ranked ideas, ~110 niche ideas, tool tables with
licences, pitfalls, sources). Each file ranks its own ideas as *do next / later / ambitious* and gives formulas, an
algorithm, an effort estimate and check values for unit tests. This page is the index and a suggested build order.

Numbers below are quoted from the research files. They were computed or sourced by the research agents and have **not**
been re-derived here; treat each as a test target to confirm when the feature is built. Third-party crates named here
were found by the agents; `nec2` and `ionotrace` were confirmed to exist on crates.io, nothing else was checked.

| File | Area | Ideas |
|---|---|---|
| `01-antenna-fundamentals.md` | wire antennas, figures of merit, near/far field, teaching tools | 25 + 12 niche |
| `02-method-of-moments.md` | induced EMF, Hallén/Pocklington, thin-wire MoM, NEC | 25 + 12 |
| `03-fdtd-time-domain.md` | Yee FDTD 1-D/2-D/3-D, PML, sources, GPU options | 27 + 12 |
| `04-cavities-waveguides.md` | guide and cavity modes, Q, fibres, eigen-solvers | 27 + 10 |
| `05-arrays-beamforming.md` | tapers, synthesis, u–v space, adaptive, DOA | 23 + 10 |
| `06-apertures-diffraction.md` | apertures, horns, patches, dishes, diffraction, PO/GO/UTD | 28 + 12 |
| `07-propagation-systems.md` | link budget, polarisation, Fresnel, ionosphere, radar | 27 + 11 |
| `08-rust-wasm-stack.md` | 3-D drawing, compute, numerics crates, export, testing | 26 + 11 |
| `09-microwave-networks.md` | matching, S-parameters, filters, couplers, TDR | 27 + 11 |
| `10-em-visualization-pedagogy.md` | unusual EM demos; what makes simulations teach | 27 + 12, 13 design rules |
| `11-ultrasonic-phased-arrays.md` | ultrasonic arrays: check values, published designs, limits, decision table | added 2026-12-22 |

## What several agents found independently

- **Exact Hertzian-dipole field lines** (files 01, 03, 10): contours of one closed-form flux function,
  [cos(kr − ωt)/kr + sin(kr − ωt)]·sin²θ, show loops pinching off. No solver needed. Checks: null ring at kr = √2,
  wave impedance 266.4 Ω at kr = 1.
- **A Rust NEC-2 port exists** (files 01, 02, 08): crate `nec2` (MIT, late 2026, tested against nec2c on 143 decks,
  builds for wasm). Use it as a reference solver and test oracle rather than a hard dependency: it is pre-1.0.
- **A 2-D FDTD "paint the geometry" sandbox** (files 01, 03, 04, 10) is the one feature that serves antennas, guides,
  cavities, diffraction and optics at once. About 256×256 cells at 60 fps on one wasm core is realistic.
- **Hand results to the Smith chart** (files 01, 02, 04, 09): impedance-vs-frequency loci, cavity Q circles,
  matching networks. The `Request` channel between tabs already exists.
- **Shareable scenes and predict-first prompts** (files 08, 10): a scene encoded in the URL hash; a prediction step
  before each reveal. The cited study found that watching a demo alone gave no significant gain.

## Suggested build order

### A. Antennas tab, next steps (small, build on v1)
1. Exact dipole field lines and the three field terms, with a kr slider — 01 §1, 03 §5, 10 §3.
2. Dipole input impedance vs length and radius from the induced-EMF closed form; send the locus to the Smith chart —
   02 §1, 01 §3. Check: 73.08 + j42.52 Ω for the thin half-wave dipole.
3. Mutual impedance and a coupled array (equal voltages ≠ equal currents), then a three-element Yagi — 02 §2, 01 §4.
   Check: Orfanidis design, D = 8.18 dB, F/B = 18.69 dB, Z = 9.15 + j1.57 Ω.
4. Taper workbench (binomial, Dolph–Chebyshev, Taylor) and the Schelkunoff unit-circle view with draggable zeros —
   05 §1, §3. Dolph weights differ from textbook tables by up to 0.7 %; use ~1 % test tolerance.
5. Ground: image theory, monopole, dipole above ground with height lobes — 01 §5, 07 §4.
6. "Real hardware" panel: phase-shifter bits, failed elements, beam squint — 05 §4, §6.
7. Figures-of-merit dashboard and field-region overlay (reactive / Fresnel / far) — 01 §7, §15; 06 §8.

### B. Solvers in `rf-core`
8. Thin-wire Galerkin MoM (triangle basis, delta gap); current plot beside the sinusoidal assumption; convergence lab
   and an average-gain-test badge — 02 §3–§8. Check: NEC-2 manual example 1, 82.70 + j46.31 Ω. Native complex LU
   took 6 ms at N = 300; wasm timings in the file are estimates.
9. Wire editor on that engine: folded dipole, loops, inverted-V; Yagi optimiser — 01 §6, 02 §15.
10. 1-D FDTD twin of the Waves and Transmission-line tabs (exact at Courant number 1) — 03 §2.
11. 2-D TMz sandbox with CPML, painted materials, sources and probes; then the absorbing-boundary comparison,
    cavity ring-down, slits, phased array with near-to-far-field pattern — 03 §1, §4, §6, §7, §9.

### C. New tabs
12. **Waveguides and cavities** — mode explorer with the two-bouncing-plane-waves view, ω–β chart, rectangular and
    pillbox cavities, Q circle on the Smith chart — 04 §2.1–§2.6. Checks: WR-90 cutoffs 6.557 / 13.114 / 14.754 GHz.
13. **Networks** — ladder/ABCD cascade with element arcs and sweep locus, L/Pi/T synthesis with forbidden regions,
    multisection transformers, S-parameter lab — 09 §1–§4. Check: Z_L = 20 + j40 Ω is matched by exactly 4 of the 8
    L-networks; Pozar Ex. 5.6 gives 91.7 / 70.7 / 54.5 Ω.
14. **Links and propagation** — link-budget waterfall fed by the antenna gain, two-ray lobing, Fresnel-zone path
    profile with knife edges, fading phasor sum — 07 §1, §4, §5, §7; 06 §3.
15. **Apertures** — aperture-to-far-field Fourier lab, Cornu-spiral Fresnel explorer, dish designer, patch designer —
    06 §1, §2, §4, §5. Checks: circular aperture HPBW 1.029 λ/D and −17.57 dB first side lobe.

### D. Extensions of existing tabs
16. Waves in media: oblique incidence (TE/TM, Brewster, total internal reflection, evanescent field), multilayer
    stacks, polarisation lab with a draggable Poincaré sphere — 07 §2, §3, §6.
17. Transmission line: several junctions, reactive and nonlinear loads, Bergeron view, TDR layer peeling; the
    "energy flows around the wires" circuit as a transient — 09 §5, §20; 10 §5.
18. Smith chart: immittance overlay, constant-Q arcs, double-stub tuner, Bode–Fano panel, stability/gain/noise
    circles — 09 §2, §6–§8.

### E. Platform and teaching layer (in parallel)
19. Scenes in the URL hash, saved state, PNG/CSV/SVG export — 08 §3, §4.
20. Colour maps as pasted MIT tables (the Crameri crate is GPL-3.0); animate only the e^{jωt} factor — 08 §1.
21. Snapshot tests with egui_kittest; one web worker for long solves (wasm threads would break an iframe embed in
    the notes site) — 08 §5, §6, §13.
22. Predict–observe–explain prompts, challenge mode with seeded parameters and hints by the second failed attempt,
    misconception cards — 10 §1, §6, §20, and the 13 design rules in §2b.
23. egui/eframe 0.38.1 is current (the app is on 0.37); upgrade notes in 08.

## Niche picks worth a look
- Microwave billiards: the 2-D cavity eigen-solver shows quantum-chaos level statistics — 04 §3.1.
- Tweeks and whistlers: waveguide cutoff and plasma dispersion as audio — 10 §13, 07 niche 1.
- Kicked charge with kinked field lines spreading at c (exact retarded fields) — 10 §2.
- Receiving antenna as a Poynting-streamline funnel; absorption area 3λ²/8π when matched — 10 §4.
- 3-D Smith chart on a sphere (passive north, active south) — 09 niche.
- Frequency-diverse-array "S pattern": show the textbook picture and the artefact argument side by side — 05 N2.
- Radio holography of a dish; Ruze "measure the surface error" exercise — 06 niche 1, 3.
- Falstad's applets are not Yee FDTD; the file explains what they do instead — 03 niche 5.

## Open-source code flagged for reuse or study (licences as reported)
`nec2` (MIT, NEC-2 in Rust) · `po_kernel` (MIT, physical-optics reflector kernel in Rust/wasm, validated against
GRASP) · PhotonLab (MIT, Rust→wasm 2-D FDTD) · `ionotrace` (MIT, ionospheric ray tracing) · `lib_jsl` (MIT, Friis,
two-ray, Hata, ITU-R P.676/P.838) · scikit-rf (BSD) · Orfanidis's MATLAB toolbox · J. Schneider's free FDTD book.
Check licence and maintenance before depending on any of them.

## Corrections the research turned up
- Two-ray model: 4·h_t·h_r/λ is the last maximum; the crossover to the d⁻⁴ law is 4π·h_t·h_r/λ (file 07).
- wasm timings for linear solves are scaled from native measurements, not measured in a browser (files 02, 08).
