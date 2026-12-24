# 04 — Waveguides, cavities and resonators: modes, dispersion, Q

Research file for the Wavelab roadmap. Search tool: Exa (web_search_exa / web_fetch_exa), worked throughout; no fallback needed.
31 distinct searches, about 15 sources read in depth (full fetch or long extracts), about 60 sources consulted.
Numbers marked "(unverified)" were not confirmed from a source opened in this session. Numbers marked "(derived)" follow
by arithmetic from a sourced formula and should be re-checked by the unit test that asserts them.

## 1. Summary

Guided waves and resonators are the natural "next chapter" after Wavelab's transmission-line and Smith-chart tabs: the
same β, Z, Γ and standing-wave ideas reappear, but with cutoff, dispersion and discrete modes. Almost everything here
has closed-form fields (sines, Bessel functions), so it renders in real time in wasm with painter-drawn heat maps and
arrows, and nearly every feature has textbook check values (WR-90 cutoffs, pillbox TM010 Q and R/Q, fibre V = 2.405,
Superfish benchmark runs). The highest-value pieces: a rectangular/circular waveguide mode explorer with mode chart,
dispersion and the "two bouncing plane waves" view; a cavity tab with energy sloshing, Q from wall loss and ring-down;
a cavity-coupling Q circle drawn on the existing Smith chart; a slab/fibre graphical solver; and a small 2-D
finite-difference eigen-solver that lets students paint any cross-section (ridge, L, coax) or any flat cavity
(microwave billiard) and see its modes. Niche hooks: microwave-oven mode counting, bead-pull, Brillouin diagrams of
coupled cavities, Schumann resonances, quantum-chaos billiards.

## 2. Feature ideas, ranked

Ranking = teaching value per unit effort for an ECE 329 → 350/450 student. Effort: S ≤ 1 day, M 2–5 days, L weeks.

---------------------------------------------------------------------------------------------------------------------
### DO NEXT (top 8)
---------------------------------------------------------------------------------------------------------------------

### 2.1 Rectangular waveguide mode explorer (TE/TM, cross-section + side view + two-plane-wave view)

- **User sees/does:** picks a guide (WR-90 preset, or a, b, εr), a mode (m, n, TE/TM) and f. Three linked panels:
  cross-section (|E| heat map + E arrows, H dashed), side view (x–z) animated in time, and a "zig-zag" panel showing
  the two plane waves at ±θ whose sum is the mode. Readouts: fc, λg, vp, vg, Z_TE/Z_TM, θ. Below cutoff the side view
  shows exponential decay and Z becomes reactive.
- **Physics/math:** TE_mn: Hz = A cos(mπx/a) cos(nπy/b) e^{-jβz}; TE10: Ey = −(jωμa/π) A sin(πx/a) e^{-jβz},
  Hx = (jβa/π) A sin(πx/a) e^{-jβz}, Hz = A cos(πx/a) e^{-jβz} (Pozar 3.89). k_c = π√((m/a)²+(n/b)²),
  f_c = k_c/(2π√(με)), β = √(k²−k_c²), Z_TE = kη/β, Z_TM = βη/k, vp·vg = v². Zig-zag: sin θ = f_c/f, β = k cos θ,
  vg = v cos θ, vp = v / cos θ, λg = λ / cos θ (emfieldsandwaves 7.2.7). TM_mn needs m,n ≥ 1; TE00 does not exist.
- **Algorithm:** closed form, evaluate on a 64×32 grid per frame plus ~200 arrows; trivially real time in wasm.
  Draw two plane-wave panels and their sum to make the decomposition visible (pa3fwm does exactly this in WebGL).
- **Effort:** S–M.
- **Check values:** WR-90 (22.86 × 10.16 mm): TE10 6.557 GHz, TE20 13.114, TE01 14.754, TM11 16.145 GHz
  (Ellingson/LibreTexts). At 10 GHz: λg = 39.7 mm, vp = 1.324c, vg = 0.755c, Z_TE = 499 Ω (rfengineer.net). At
  f = 2 fc: θ = 30°, vg/v = 0.866, λg/λ = 1.155 (emfieldsandwaves). Pozar Ex. 3.1 Teflon K-band guide
  (a = 1.07 cm, b = 0.43 cm) at 15 GHz: β = 345.1 m⁻¹.
- **Sources:** https://phys.libretexts.org/Bookshelves/Electricity_and_Magnetism/Electromagnetics_II_(Ellingson)/06%3A_Waveguides/6.10%3A_Rectangular_Waveguide-_Propagation_Characteristics ,
  https://rfengineer.net/waveguides/ , https://www.emfieldsandwaves.com/waveguides/parallel-plate-waveguides/727-the-zig-zag-picture-two-plane-waves/ ,
  https://pa3fwm.nl/tools/waveguide.html , http://moonbounce.dk/onewebmedia/Pozar_Microwave%20Engineering%282012%29.pdf

### 2.2 Mode chart and dispersion (ω–β) diagram, shared by all guide types

- **User sees/does:** (a) a mode chart: horizontal bars of fc for every mode up to N·fc10, with the single-mode band
  shaded and the "recommended band" (1.25–1.89 fc per microwaves101) marked; drag f and see which modes propagate.
  (b) a Brillouin/dispersion diagram ω vs β for each mode with the light line ω = vβ; slopes give vp (chord) and vg
  (tangent) at a draggable point. Also b/a slider: watch TE01 overtake TE20 when b > a/2.
- **Physics/math:** ω² = ω_c² + v²β² per mode; for parallel plate (TEM + TE_n/TM_n), rectangular, circular
  (k_c a = p'_nm for TE, p_nm for TM), coax (root of J'_m(ha)Y'_m(hb) − J'_m(hb)Y'_m(ha) = 0).
- **Algorithm:** table of Bessel zeros (precompute or Newton on J_n with series/asymptotic), sort, draw. Real time.
- **Effort:** S.
- **Check values:** WR-90 single-mode band 6.557–13.114 GHz; recommended 8.2–12.4 GHz (TD-00036, microwaves101).
  Circular guide radius 10 mm: TE11 8.7849 GHz, TM01 11.4743 GHz (planex2d, closed form 1.8412 and 2.4048).
- **Sources:** https://www.microwaves101.com/uploads/TD-00036K.pdf , https://www.microwaves101.com/encyclopedias/waveguide-mathematics ,
  https://planex2d.org/docs/examples/waveguide-cutoff.html , https://arxiv.org/abs/1111.4897

### 2.3 Wall loss and power handling (attenuation vs f, breakdown power)

- **User sees/does:** α_c(f) in dB/m for the chosen guide and metal (Cu, Al, brass, Ag), with the steep rise near
  cutoff; peak-power limit P_max(f) from air breakdown; dielectric loss α_d for filled guides. A "radar feed" preset
  computes loss of a 40 m run and heat dissipated.
- **Physics/math:** R_s = √(ωμ0/2σ). TE10: α_c = R_s(2bπ² + a³k²)/(a³ b β k η) Np/m (Pozar 3.96); equivalently
  α_c = R_s[1 + (2b/a)(fc/f)²]/(η b √(1−(fc/f)²)). α_d = k² tan δ/(2β). P_max = a b E_d²/(4 Z_TE), E_d ≈ 3 MV/m dry air.
  Circular-guide and higher-mode α_c from the general perturbation integral P_loss = (R_s/2)∮|J_s|² dl, α = P_loss/(2P).
- **Algorithm:** closed form; for arbitrary modes integrate |H_tan|² around the wall numerically (200 points). Real time.
- **Effort:** S.
- **Check values:** WR-90 copper: 0.140 dB/m at 8.2 GHz, 0.108 at 10 GHz, 0.097 at 12.4 GHz (rfengineer.net);
  WR-90 9.4 GHz: α_c 0.115 dB/m, P_max 0.99 MW; WR-284 2.8 GHz: fc 2.079 GHz, Z_TE 562.9 Ω, α_c 0.0212 dB/m,
  P_max 9.82 MW at full breakdown (emfieldsandwaves Table 7.3.2 / Worked ex. 7.3.1). Pozar Ex 3.1: R_s = 0.032 Ω,
  α_c = 0.050 Np/m = 0.434 dB/m at 15 GHz. Note 1 Np = 8.686 dB (rfMaxima found its own 8.868 typo, a classic bug).
- **Sources:** https://rfengineer.net/waveguides/ , https://www.emfieldsandwaves.com/waveguides/rectangular-waveguides/738-applications/ ,
  https://www.emfieldsandwaves.com/waveguides/rectangular-waveguides/worked-example-7-3-1/ , https://rfmaxima.sourceforge.net/WAVEGUIDE.html

### 2.4 Rectangular cavity: modes, energy sloshing, Q, ring-down, mode-count staircase

- **User sees/does:** box a×b×d, mode picker grid (like Falstad's embox: TE on top, TM below). 3-D painter view of E
  and H slices; a time animation where an energy bar chart shows U_E and U_H trading places every quarter period while
  the sum stays constant; Q from wall loss; a ring-down plot after the drive stops; a staircase N(f) of all modes vs
  Weyl's law (the microwave-oven / blackbody link).
- **Physics/math:** f_mnp = (c/2)√((m/a)²+(n/b)²+(p/d)²), at most one index zero. TE101 Q_c = (kad)³ b η /
  (2π² R_s) · 1/(2a³b + 2bd³ + a³d + ad³) (Pozar 6.3). Lossless standing wave: E ∝ sin ωt, H ∝ cos ωt, so
  U_E = U sin²ωt, U_H = U cos²ωt (time-averaged equal at resonance). Ring-down U(t) = U0 e^{−ω0 t/Q}.
  Weyl: N(f) ≈ 8πVf³/(3c³) − (a+b+d)f/c.
- **Algorithm:** closed form; enumerate modes with a triple loop up to f_max (thousands of modes, microseconds).
- **Effort:** M.
- **Check values:** 45×35×30 cm oven: lowest modes 0.543 (110), 0.601 (101), 0.659 (011), 0.738 (111, two modes),
  0.793 GHz (210); at 2.5 GHz Weyl gives ≈229 modes, direct enumeration 220 modes (144 triples), density ≈0.27 /MHz
  (mattogrady notes). 29×29×19 cm box: 71 modes below 2.45 GHz (illustrated-physics). Lossy walls lower every
  resonance: f = f0(1 − 1/(2Q_c)) (Pozar §6.7 via johmey notebook).
- **Sources:** https://falstad.com/embox/ , https://notes.mattogrady.com/courses/phys2055/rectangular-cavity-resonant-modes.html ,
  https://www.illustrated-physics.com/essays/the-oven-that-cooks-in-spots/ , https://quantsim.ai/em/m11/c11-3/sims/modes/index.html ,
  https://johmey.github.io/OneSimulation-Showcase/notebooks/cavity_resonator_q_factors.py

### 2.5 Pillbox (cylindrical) cavity with SUPERFISH-style field map, Q and R/Q

- **User sees/does:** radius R, length L, wall metal. An (r, z) half-plane map: Ez contours (field lines), H_φ as
  shaded magnitude, wall-current arrows; on-axis Ez(z) plot; numbers U, P_wall, Q0, R/Q, transit-time factor T,
  shunt impedance. Mode list TM010, TE111, TM011, TM110… with a mode-crossing chart vs L/R (TE111 drops below TM010
  for long cavities).
- **Physics/math:** TM010: Ez = E0 J0(2.405 r/R), B_φ = −(E0/c) J1(2.405 r/R); f = 2.405c/(2πR), independent of L.
  U = (ε0/2)πR²L E0² J1²(2.405) (peak-field convention), Q0 = (2.405 η / 2R_s) · 1/(1 + R/L).
  R/Q (linac convention, with transit factor) = 128 sin²(1.2024 h/a)/(h/a) Ω (JUAS; do not use the sin x ≈ x
  shortcut when 1.2024 h/a is not small).
  General TE_nml: f = (c/2π)√((p'_nm/a)² + (lπ/h)²); TM with p_nm.
- **Algorithm:** closed form; contour lines of r·B_φ (= flux function) give exact E-field lines for TM0 modes, as
  SUPERFISH plots. Real time.
- **Effort:** M.
- **Check values:** R = 1 m → 114.9 MHz. USPAS/Staples benchmark R = L = 10 cm copper: analytic 1148.3 MHz
  (Superfish 1147.4), with E0 = 1 MV/m: U = 3.746 mJ (SF 3.749), P = 1053 W (SF 1047.1; 526.8 W outer wall,
  263.3 W each end), H_wall = 1377 A/m, Q0 = 25 667 (SF 25 809). J1(2.405) = 0.5191. Ohmwork: a = d = 5 cm →
  2.295 GHz, Q = 18 100. JUAS exercise: f = 2.95 GHz, a/h = 0.5 → a = 38.92 mm, h = 77.85 mm, R/Q = 28.9 Ω.
  JUAS scaling example: copper 3030 MHz Q0 = 9625 → steel 814.5 MHz Q2 ≈ 3420 at the same R/Q = 65.56 Ω.
- **Sources:** https://uspas.fnal.gov/materials/11ODU/Proton_4.pdf , https://indico.cern.ch/event/216963/sessions/35853/attachments/347581/484635/juas2013_for_CAS.pdf ,
  https://indico.cern.ch/event/850755/contributions/3576072/attachments/1989256/3315849/JUAS2020exercises_solution.pdf ,
  https://cds.cern.ch/record/2280907 , https://ohmwork.dev/learn/em1/cavity-perturbation

### 2.6 Cavity coupling and the Q circle on the existing Smith chart

- **User sees/does:** a cavity (parallel RLC equivalent) coupled to a line by a probe/loop/iris with coupling
  coefficient β. Sweep f: S11 traces a circle on Wavelab's Smith chart. Slider β: under-coupled (circle misses the
  centre), critical (touches centre, |S11| = 0 at f0), over-coupled (encloses centre). Add a line length: circle
  rotates ("detuned short" vs "detuned open"). Tool: click three points (f0 and the ±45° points) to recover Q_L, then
  Q0 = Q_L(1+β); add a loop series inductance to show the inset "touching circle" correction.
- **Physics/math:** 1/Q_L = 1/Q0 + 1/Q_ext, β = Q0/Q_ext. Parallel resonator seen through ideal transformer:
  z_in = β / (1 + j2Q0 δ), δ = (f − f0)/f0; S11 = (z−1)/(z+1). Circle diameter d (chart radius = 1):
  β = 1/(2/d − 1) for small coupling reactance; NPL general form β = 1/(D/d − 1) with D the touching-circle diameter.
  Critical coupling = circle radius 0.25 of chart diameter, touches centre (Caspers).
- **Algorithm:** direct evaluation, ~500 points per sweep. Reuses Smith-chart crate. Real time.
- **Effort:** M (S if the Smith plot API accepts arbitrary curves).
- **Check values:** β = 1 ⇒ Q_L = Q0/2 and S11(f0) = 0; d = 1 (chart radius units) ⇔ κ = 1 (Brown/KIPDF eq. 16);
  JUAS 2020: f0 = 2.95 GHz, 3 dB bandwidth 150 kHz → Q0 = 19 667.
- **Sources:** https://eprintspublications.npl.co.uk/9304/3/MAT58.pdf , https://arxiv.org/abs/1201.4068 ,
  https://kipdf.com/q-factor-measurements-analog-and-digital-1_5afa3cff7f8b9a1f5c8b460b.html , https://arxiv.org/html/2105.14692

### 2.7 Dielectric slab and step-index fibre: graphical solution, b–V chart, LP mode gallery

- **User sees/does:** u–w plane with the TE branches w = u tan u, w = −u cot u (TM scaled by n2²/n1²) and the quarter
  circle u² + w² = V²; drag d, λ or n and watch intersections (modes) appear at cutoff. Linked panels: field profiles
  with evanescent tails, zig-zag ray with θ = arccos(n_eff/n1), universal b–V curves. Fibre tab: LP characteristic
  equation, LP_lm intensity images (cos lφ and sin lφ variants), mode count, single-mode cutoff wavelength.
- **Physics/math:** symmetric slab, V = (πd/λ0)√(n1²−n2²): TE_m: w = u tan(u − mπ/2), TM_m: w = (n2²/n1²) u tan(u − mπ/2).
  Asymmetric slab: κt = mπ + atan(w_s γ_s/κ) + atan(w_c γ_c/κ). Fibre (weakly guiding): U J_{l−1}(U)/J_l(U) =
  W K_{l−1}(W)/K_l(W), U² + W² = V², V = k0 a NA; cutoff V_c(LP_lm) = j_{l−1,m}; b = (W/V)². Mode count ≈ V²/2.
- **Algorithm:** bracketed Brent/bisection: slab mode m lies in [mπ/2, (m+1)π/2), so no root is skipped (Djellouli,
  emfieldsandwaves recipe); Bessel J, K via series + asymptotics (or Rust crate). Real time.
- **Effort:** M.
- **Check values:** slab V = 1.2: one TE mode at (u, w) = (0.819, 0.877); V = 3.5: TE0 (1.216, 3.282), TE1 (2.390,
  2.557), TE2 (3.391, 0.865) (emfieldsandwaves 7.6.5). 220 nm Si in SiO2 at 1550 nm: V = 2.820, TE0 N = 2.847782,
  TM0 N = 2.053320, TE1 appears at t = 245.1 nm (Photonica; quantsim gives 2.847488 with slightly different indices —
  a good lesson in index sensitivity). Fibre LP cutoffs: LP11 2.405, LP21 and LP02 3.832, LP31 5.136, LP12 5.520 (UMBC
  ENEE684 slides); single-mode for V < 2.405 (RP Photonics, Kudeki ECE 350 notes).
- **Sources:** https://www.emfieldsandwaves.com/waveguides/dielectric-waveguides/765-normalised-form-and-the-graphical-solution/ ,
  https://adamdjellouli.com/tools/waveguides/ , https://www.photonica.io/tools/waveguide-modes , https://quantsim.ai/optics/m09/c9-1/sims/modes/index.html ,
  https://userpages.cs.umbc.edu/simsek/ENEE684/Slides/Slides_Chapter04.pdf , https://www.rp-photonics.com/lp_modes.html ,
  https://courses.physics.illinois.edu/ece350/OpticalFiberNotes_Kudeki.pdf

### 2.8 Paint-a-cross-section 2-D finite-difference eigen-solver (ridge, double-ridge, L, coax, anything)

- **User sees/does:** a grid canvas; paint metal (and optionally dielectric) cells, or pick presets (WR-90, ridge
  guide, L-shape, coax, elliptical). Press Solve: the first 6–10 TE and TM cutoffs listed, each mode drawn as Hz/Ez
  heat map with transverse E arrows (∇t of the potential). Compare ridge vs plain WR-90 bandwidth.
- **Physics/math:** ∇t²ψ + k_c²ψ = 0 on the cross-section; TM: ψ = Ez, Dirichlet ψ = 0 on metal; TE: ψ = Hz,
  Neumann ∂ψ/∂n = 0. Transverse fields: E_t = −(jβ/k_c²)∇tEz (TM), E_t = (jωμ/k_c²) ẑ×∇tHz (TE). TE has one zero
  eigenvalue (constant) per connected region — drop it; a coax-like region with two conductors also has a TEM solution
  (Laplace, k_c = 0).
- **Algorithm:** 5-point Laplacian, cell-centred unknowns. TM: unknowns only at interior nodes (Dirichlet). TE: put
  Hz at cell centres and simply omit flux through metal faces (natural Neumann, no ghost points). Matrix symmetric
  (positive semi-)definite, n = 5k–20k unknowns. Need the smallest ~10 eigenpairs: shift-invert Lanczos (or LOBPCG)
  with a sparse LDLᵀ; simplest robust route is a banded Cholesky (bandwidth = grid width w; cost ≈ n·w²; for 100×100 that
  is ~10⁸ flops — sub-second in wasm (estimate)). faer (pure Rust, MIT, compiles to wasm32, simplicial/supernodal
  Cholesky) or the `lanczos` crate (nalgebra-sparse) are options. Run in a web worker or spread over frames; 2nd-order
  accuracy: Richardson-extrapolate two grids for the displayed number.
- **Effort:** M (presets, solver, drawing) to L (dielectric-loaded vector modes).
- **Check values:** WR-90 TE10/20/01 = 6.5571/13.1143/14.7536 GHz; circle r = 10 mm TE11 8.7849, TM01 11.4743 GHz;
  WR-90 with a 6 mm wide ridge leaving a 3 mm gap: lowest TE 3.7663 GHz, next 12.406 GHz, single-mode ratio 3.294 vs 2.0
  (planex2d, NGSolve p = 4 FEM; FD should converge to these). L-shaped Dirichlet membrane λ1 ≈ 9.6397 (unit square
  legs) (unverified here — Fox/Henrici/Moler value, the MATLAB logo).
- **Sources:** https://planex2d.org/docs/examples/waveguide-cutoff.html , https://crates.io/crates/faer , https://docs.rs/lanczos/latest/lanczos/ ,
  https://github.com/andeplane/fem-lab/blob/main/docs/research/02-webgpu-wasm-numerics.md , https://arxiv.org/html/2606.19213 ,
  https://github.com/lbolla/EMpy/blob/master/EMpy/modesolvers/FD.py

---------------------------------------------------------------------------------------------------------------------
### LATER
---------------------------------------------------------------------------------------------------------------------

### 2.9 Circular waveguide modes (TE11, TM01, TE01 low-loss family)

- **Sees/does:** Bessel-mode gallery in a round pipe; polarisation rotation of TE11 (two degenerate cos/sin states);
  α_c vs f for TE11 vs TE01 (TE0n attenuation falls with frequency — the historical long-haul millimetre-wave idea).
- **Math:** TE_nm: Hz = J_n(p'_nm ρ/a) cos nφ e^{−jβz}; TM_nm: Ez = J_n(p_nm ρ/a)…; f_c = p c/(2πa√εr).
  λ_c(TM01) ≈ 2.61a (Gerigk).
- **Algorithm:** closed form + Bessel zero table. **Effort:** S.
- **Check:** r = 10 mm: TE11 8.7849, TM01 11.4743 GHz (planex2d). TE0n falling-loss claim: textbook (unverified here).
- **Sources:** https://planex2d.org/docs/examples/waveguide-cutoff.html , https://arxiv.org/abs/1111.4897

### 2.10 Coax higher-order modes and the connector frequency limit

- **Sees/does:** coax (a, b, εr): TEM plus TE11 field (E lines = contours of Hz), exact vs estimate cutoff, a table of
  precision connectors (7 mm, 3.5, 2.92, 2.4, 1.85, 1.0 mm) with rated vs TE11 limits.
- **Math:** exact TE_m1 root of J'_m(ha)Y'_m(hb) − J'_m(hb)Y'_m(ha) = 0; estimate h_c ≈ 2/(a+b), λ_c ≈ π(a+b) (≤2.9%
  low for 1 < b/a < 8); TM01 h ≈ π/(b−a). Also Z0 = (η/2π) ln(b/a), optimum b/a for loss (3.59), power (√e),
  voltage (e).
- **Algorithm:** Newton on cross-product of Bessel J, Y (needs Y_m: series for small x, Hankel asymptotics). **Effort:** S.
- **Check:** 7 mm air line (2a = 3.04, 2b = 7.00 mm): estimate 19.0 GHz, exact 19.4 GHz; RG-58 TE11 ≈ 34 GHz,
  RG-213 ≈ 13 GHz (emfieldsandwaves 7.5.6). Pozar Ex 3.3 via the "µEng Matlab" page: fc(TE11) ≈ 18.8 GHz for
  0.0645"/0.205" with εr = 2.2.
- **Sources:** https://www.emfieldsandwaves.com/waveguides/coaxial-waveguides/756-higher-order-modes-and-the-upper-frequency-limit/ ,
  https://jgb2012.wixsite.com/microwave-eng-matlab/pozar-03-example-03 , https://my.eng.utah.edu/~cfurse/ece5320/lecture/L38/L38.pdf

### 2.11 Planar lines: microstrip / stripline / CPW calculators with dispersion and a field solver check

- **Sees/does:** pick geometry; get Z0, ε_eff (quasi-static) and ε_eff(f) curves; draw the quasi-static E field from a
  2-D Laplace FD solve and compare its Z0 with the closed form (shows where formulas are good to 1%).
- **Math:** Hammerstad–Jensen (as in Qucs msline.cpp): u = W/h, Z_hom = (η0/2π) ln(F/u + √(1+(2/u)²)),
  F = 6 + (2π−6) exp(−(30.666/u)^0.7528); ε_eff = (εr+1)/2 + ((εr−1)/2)(1+10/u)^(−ab), a = 1 + ln((u⁴+(u/52)²)/
  (u⁴+0.432))/49 + ln(1+(u/18.1)³)/18.7, b = 0.564((εr−0.9)/(εr+3))^0.053; Z0 = Z_hom/√ε_eff; thickness via
  Wheeler Δu. Dispersion: Kirschning–Jansen (P1…P4 polynomials in Qucs code) or HJ: ε(f) = εr − (εr−ε_eff)/(1+G f_n²).
  Stripline zero-thickness: Z0 = (94.25/√εr)/(w_eff/b + 0.441). CPW: Z0 = (30π/√ε_e) K'(k)/K(k), k = w/(w+2s),
  K/K' ≈ (1/π) ln(2(1+√k)/(1−√k)) for k ≤ 0.707.
- **Algorithm:** closed form; Laplace solver = SOR or CG on 200×100 grid (fast). Port code from Qucs (GPL — read for
  formulas, re-implement). **Effort:** M.
- **Check:** HJ accuracy better than 0.2–1% (Qucs doc); KJ dispersion < 0.6% over its range. Steer CPW example:
  GaAs h = 500 µm, w = s = 200 µm, εr = 12.85 → ε_e = 6.28, Z0 = 45.1 Ω.
- **Sources:** https://qucs.github.io/tech/node75.html , http://qucs.github.io/qucs-doxygen/qucs-core/msline_8cpp_source.html ,
  https://eng.libretexts.org/Bookshelves/Electrical_Engineering/Electronics/Microwave_and_RF_Design_II_-_Transmission_Lines_(Steer)/03%3A_Planar_Transmission_Lines/3.08%3A_Co-Planar_Waveguide ,
  https://eng.libretexts.org/Bookshelves/Electrical_Engineering/Electronics/Microwave_and_RF_Design_II_-_Transmission_Lines_(Steer)/03%3A_Planar_Transmission_Lines/3.07%3A_Stripline ,
  https://qucs.github.io/tech/node86.html , https://github.com/RFingAdam/lineforge/blob/main/docs/theory/analytical.md

### 2.12 Cavity perturbation and a virtual bead-pull

- **Sees/does:** drag a bead (metal sphere, dielectric sphere, needle, disc) or a tuning screw through a TE101 or TM010
  cavity; live Δf trace vs position; "pull" button records Δf(z) and reconstructs |Ez|² and R/Q; add VNA noise and
  finite Q so the student sees why the shift must exceed the bandwidth.
- **Math:** material: Δω/ω0 ≈ −∫(Δε|E0|² + Δμ|H0|²)dV / ∫(ε|E0|² + μ|H0|²)dV. Small metal sphere:
  Δω/ω0 = −3ΔV(ε0|E0|² − ½μ0|H0|²)/∫(ε0|E0|² + μ0|H0|²)dV; dielectric sphere replaces 1 by (εr−1)/(εr+2) on the E
  term. Slater (wall): Δω/ω0 = ∫_ΔV(μ|H0|² − ε|E0|²)dV / ∫_V(…). Loss: Δ(1/Q) gives ε''.
- **Algorithm:** closed-form fields, numerical integral once for the denominator. **Effort:** S–M.
- **Check (Ohmwork):** TM010 a = d = 5 cm (2.295 GHz, Q 18 100): 1 mm metal bead on axis −136 kHz; εr = 10 bead
  −102 kHz; 1 cm³ plunger at end-wall centre −10.8 MHz; thin rod r = 0.5 mm shifting −851 kHz and Δ(1/Q) = 2.0e−5 →
  εr = 3.00 − j0.054. Pozar Ex 6.8 screw at TE101 top-wall centre: Δω/ω0 = −2ΔV/V0. JLab bead-pull lecture: form
  factors for spheroids/needles.
- **Sources:** https://ohmwork.dev/learn/em1/cavity-perturbation , https://indico.jlab.org/event/98/contributions/7452/attachments/6308/8356/Bead-pull_Measurement_Principle_Lecture_Haipeng_v8.pdf ,
  https://www.scandidavia.com/assets/rfcourses/microwaveLab/Lectures/McGinnisLectures/RFcavLect.pdf

### 2.13 Coupled-cavity chain and Brillouin diagram (accelerator structures)

- **Sees/does:** N identical cells coupled with constant k; shows the N+1 normal modes (0 … π) as dots on the
  dispersion curve and their cell-amplitude patterns; overlay the continuous disk-loaded guide curve and the speed-of-
  light line; mark the 2π/3 travelling-wave and π standing-wave operating points; extended zone shows space harmonics.
- **Math:** half-cell-terminated chain: ω_n = ω0/√(1 + k cos(nπ/N)), n = 0…N (electric coupling; flip sign for
  magnetic). Coupling k ≈ (ω_π − ω_0)/ω0. Disk-loaded guide: ω = (2.405c/b)√(1 + κ(1 − cos(k_z L) e^{−αh})),
  κ = 4a³/(3π J1²(2.405) b² L), α ≈ 2.405/a. Floquet: E(z+L) = E(z) e^{−jβL}; harmonics β_n = β0 + 2πn/L.
- **Algorithm:** closed form; also eigenvectors of the tridiagonal coupling matrix (exact cos patterns). **Effort:** M.
- **Check:** band width (ω_π − ω_0) independent of N (Gerigk); phase velocity equals c where curve crosses the light
  line; uniform guide always has v_ph > c (no synchronism).
- **Sources:** https://arxiv.org/abs/1111.4897 , https://doi.org/10.22323/1.094.0007 , https://uspas.fnal.gov/materials/09UNM/Unit_4_Lecture_11_&_12_Traveling_Wave_Linacs.pdf ,
  https://indico.cern.ch/event/1607807/contributions/6774558/attachments/3224657/5748647/6_RFeng26_Mo23thFeb26.pdf

### 2.14 Periodically loaded line / Bragg stack: Floquet and stop bands from the TL tab

- **Sees/does:** a transmission line loaded every d with a shunt susceptance (or alternating Z sections); ABCD of one
  cell → Bloch βd vs f with pass/stop bands; |S21| of a finite N-cell section; Bloch impedance on the Smith chart.
- **Math:** cos(βd) = (A + D)/2 for unit-cell ABCD; shunt jB on line θ: cos βd = cos θ − (b/2) sin θ (normalised).
- **Algorithm:** 2×2 complex products, 1000 frequencies. Real time. Re-uses rf-core TL code. **Effort:** S.
- **Check:** stop bands centred where θ = nπ; |cos βd| > 1 ⇔ evanescent Bloch wave (standard result; unverified here).
- **Sources:** https://uspas.fnal.gov/materials/09UNM/Unit_4_Lecture_11_&_12_Traveling_Wave_Linacs.pdf (Floquet basis)

### 2.15 Fabry–Perot and ring resonators (optics bridge)

- **Sees/does:** mirror reflectance R and spacing d → Airy transmission vs frequency, FSR and FWHM marked, finesse and Q
  readouts; ring resonator all-pass/add-drop with coupling κ, showing critical coupling (zero through-port) — the
  optical twin of 2.6.
- **Math:** I_T/I_0 = (1−R)²/((1−R)² + 4R sin²(2πnd/λ)); F = π√R/(1−R); FSR = c/(nL) (L = round trip, 2d);
  Q = F·nL/λ = F·m. Ring: 2πR n_eff = mλ, FSR(λ) ≈ λ²/(2πR n_g).
- **Algorithm:** closed form. **Effort:** S.
- **Check:** R → 1: Δν ≈ c(1−R)/(2πnd) (Atvars JOSAB eq. 115); Q = F m.
- **Sources:** https://www.erachair.lu.lv/fileadmin/user_upload/lu_portal/projekti/fotonika-lv/ERA_Chair/Publications/2021_Atvars_JOSAB.pdf ,
  https://www.vollmerlab.com/speak-to-lord-rayleigh

### 2.16 Surface waves: Sommerfeld/Goubau line and grounded dielectric slab

- **Sees/does:** wire radius, conductivity, optional dielectric coat; solve complex β; plot radial E_z decay (Hankel
  tail) and the "90% power radius"; compare field extent uncoated vs coated (Goubau's point: the coating shrinks the
  field). Grounded-slab TM0 surface wave with no cutoff as the microstrip-substrate-mode warning.
- **Math:** Sommerfeld wire: β² = ω²ε0μ0 − ε0 γ_c γ J0(γ_c a) H1(γa) / (ε_c J1(γ_c a) H0(γa)), ε_c = ε0 − jσ/ω,
  γ = √(k0² − β²), γ_c = √(ω²ε_cμ0 − β²) (Schaich et al. 2021 eq. 2).
- **Algorithm:** complex Newton/Muller with careful branch choice (Im γ ≥ 0); complex Bessel/Hankel of large
  argument inside the metal (use asymptotics: γ_c a is huge). **Effort:** M.
- **Check:** low attenuation but very large field extent at low frequency (Goubau 1950 abstract); THz uncoated wires:
  lowest loss, coated: smallest field extent (Wiltse 2007). Numeric values: (unverified) — derive from the solver and
  compare with King & Wiltse tables if obtainable.
- **Sources:** https://pubs.aip.org/aip/jap/article/130/19/194902/1061983/Surface-wave-transmission-line-theory-for-single ,
  https://pubs.aip.org/aip/jap/article-abstract/21/11/1119/159455/Surface-Waves-and-Their-Application-to , https://doi.org/10.1109/aps.2007.4396582 ,
  https://www.nature.com/articles/s41598-020-77703-w

### 2.17 Leaky-wave antenna from a slotted waveguide (bridges to the Antennas tab)

- **Sees/does:** a long slot in the side wall of a TE10 guide; frequency slider scans the beam; polar pattern of the
  aperture; leakage α slider widens the beam; shows the two-plane-wave picture leaking at each wall bounce.
- **Math:** k_z = β − jα, β ≈ √(k0² − (π/a)²); beam sin θ0 = β/k0; HPBW ≈ 2α/(k0 cos θ0) (infinite aperture);
  finite aperture pattern P(θ) = |∫0^L e^{−jk_z z} e^{jk0 z sin θ} dz|²; radiated fraction 1 − e^{−2αL}.
- **Algorithm:** closed form; reuse Antennas polar plot. **Effort:** M.
- **Check:** θ0 → 90° (endfire) as β → k0; broadside impossible for uniform LWA unless β < α (Jackson AMTA 2026).
- **Sources:** https://courses.egr.uh.edu/ECE/ECE6341/Short%20Courses/AMTA%202026%20Introduction%20to%20Leaky%20Waves%20and%20LWAs.pdf ,
  https://people.unipi.it/filippo_costa/wp-content/uploads/sites/553/2019/07/Leaky-Wave-Antennas.pdf

### 2.18 Spherical cavity and Schumann resonances

- **Sees/does:** sphere radius slider; TM101 field (three degenerate orientations) and TE101; Q from walls. Switch to
  "Earth–ionosphere": thin spherical shell, ideal frequencies vs measured spectrum (peaks 7.8, 14, 20, 26, 33 Hz),
  Q ≈ 4–6, with a toy lossy-shell model that pulls the lines down.
- **Math:** sphere TM_np: [x j_n(x)]' = 0, lowest ka = 2.74371; TE: j_n(ka) = 0, lowest 4.493; Q_c δ/a =
  1 − 2/(ka)² for TM101. Schumann ideal: f_n = (c/2πa)√(n(n+1)).
- **Algorithm:** spherical Bessel zeros (closed form j_n), Legendre angular patterns. **Effort:** S.
- **Check:** ideal Schumann 10.6, 18.3, 25.9, 33.5 Hz; measured 7.8, 14.1, 20.3, 26.3, 32.5 Hz with Q 4.0–6.0 (Balser
  & Wagner, in Cole 1965); satellite fits Q ≈ 3.5, 4.5, 6.2, 7.7, 8.2 (Simões 2011).
- **Sources:** https://johmey.github.io/OneSimulation-Showcase/notebooks/cavity_resonator_q_factors.py , http://kirkmcd.princeton.edu/examples/hemisphere.pdf ,
  https://www.eecis.udel.edu/~weile/ELEG648Spring06/Resources/SphericalCoordinates.pdf , https://nvlpubs.nist.gov/nistpubs/jres/69D/jresv69Dn10p1345_A1b.pdf ,
  https://nvlpubs.nist.gov/nistpubs/jres/68D/jresv68Dn11p1177_A1b.pdf , https://agupubs.onlinelibrary.wiley.com/doi/full/10.1029/2011GL049668

### 2.19 Dielectric resonators and whispering-gallery modes

- **Sees/does:** DR puck (a, L, εr): TE01δ frequency estimate with validity box, sketch of the azimuthal E ring and
  axial H (magnetic-dipole-like far field), effect of a metal shield (raises f for TE01δ). WGM disc/sphere: mode number
  m from 2πRn = mλ vs the Lam asymptotic formula; FSR; field |E| hugging the rim (J_m with large m).
- **Math:** f_GHz = 34/(a√εr) · (a/L + 3.45), a, L in mm, ±2% for 0.5 < a/L < 2 and 30 < εr < 50 (Kajfez & Guillon).
  Lam: n x ≈ ν + α_s ν^{1/3}/2^{1/3} − P/√(n²−1) + …, ν = l + ½, α_1 = 2.33811, P = n (TE) or 1/n (TM).
- **Algorithm:** closed form; a cylindrical-DR FD axisymmetric solve is possible later (2.26). **Effort:** S–M.
- **Check:** WGM sphere r0 = 0.5 mm, n = 1.45, λ = 780 nm: simple m ≈ 6040, Lam m ≈ 6007 (Atvars). DR example
  a = 18.5 mm, L = 23 mm → 1.18 GHz isolated, 1.3 GHz in a 60×60×50 mm shield (Chan thesis; εr not stated in the
  extract — unverified).
- **Sources:** https://en.wikipedia.org/wiki/Dielectric_resonator , https://www.rftoolbox.ca/DielectricResonator.html ,
  https://pmc.ncbi.nlm.nih.gov/articles/PMC4786191/ , https://etheses.whiterose.ac.uk/id/eprint/2742/1/uk_bl_ethos_550802.pdf

### 2.20 Reentrant (klystron) cavity and the Helmholtz-resonator analogy

- **Sees/does:** reentrant cavity sketch with post radius r0, outer r1 (r2), height h, gap d; lumped LC estimate vs
  pillbox of the same outer size; field picture: E concentrated in gap (capacitor), H in the toroid (inductor).
  Side-by-side acoustic Helmholtz resonator (bottle) with the same lumped equation and a "play tone" button.
- **Math:** L = (μ0 h/2π) ln(r1/r0); C_gap = ε0 π r0²/d; fringing C_r = 4ε0 r0 ln(e√((r1−r0)² + h²)/(2d)) (Fujisawa as
  quoted by Bansiwal/Barroso); f0 = 1/(2π√(L(C_gap + C_r))). Crude shorted-coax form: λ0 = r1·√(2π² l/d · ln(r2/r1))
  (Barroso eq. 2, up to 40% error without fringing — itself a teaching point). Helmholtz: f = (c/2π)√(S/(V L')),
  L' = L + end corrections (≈1.7 r flanged both sides).
- **Algorithm:** closed form. **Effort:** S.
- **Check:** KEK PF 500 MHz optimised reentrant vs pillbox: R/Q 111 vs 107.5 Ω, Q 44 270 vs 41 630 (Jensen CAS).
  Helmholtz (Ra Inta): V = 0.00292 m³, neck 0.080 m, S = 0.00083 m², L_eff = 0.105 m, c = 343 m/s → 90 Hz (UNSW).
  Fujisawa lumped model: f within a few % (abstract).
- **Sources:** http://mtc-m16.sid.inpe.br/col/sid.inpe.br/marciana/2004/12.09.16.41/doc/reentrant.pdf , https://doi.org/10.14429/dsj.71.16814 ,
  https://doi.org/10.1109/tmtt.1958.1125205 , https://indico.cern.ch/event/115334/contributions/67605/attachments/50238/72254/Jensen_RF_Cavity_Design.pdf ,
  https://newt.phys.unsw.edu.au/jw/Helmholtz.html , https://euphonics.org/4-2-1-the-helmholtz-resonator/

### 2.21 Microwave oven mode explorer: hot spots, turntable rings, mode stirrer

- **Sees/does:** oven box and magnetron band (2.45 GHz ± tens of MHz); in-band modes listed; heat map |E|² on the
  plate plane as a weighted sum of in-band modes; turntable toggles azimuthal averaging (spots → rings, cold centre);
  stirrer = random small wall perturbations shifting mode frequencies → time-average of many patterns. "Chocolate
  speed-of-light" mini-lab: measure spot spacing and compute c (with the caveat that spacing is 2a/m per mode, not λ/2).
- **Math:** f_mnp as 2.4; Lorentzian weight per mode 1/(1 + (2Q(f−f_mnp)/f)²); stirred field E_mean = √(Σ E_i²/N)
  (Plaza-González in Yang & Chen review).
- **Algorithm:** closed form, ~10 modes × 128² grid per frame; turntable average = rotate and accumulate. Real time.
- **Effort:** M.
- **Check:** 71 modes < 2.45 GHz in 29×29×19 cm; seven distinct in-band triples 2.4–2.5 GHz (illustrated-physics).
  Chocolate experiment: spot spacing 6.3 cm → c ≈ 3.10e8 m/s, 3% error (Hajduk et al., OSTI).
- **Sources:** https://www.illustrated-physics.com/essays/the-oven-that-cooks-in-spots/ , https://pmc.ncbi.nlm.nih.gov/articles/PMC8464961/ ,
  https://doi.org/10.2172/1774223 , https://doi.org/10.1119/1.3329286

### 2.22 2-D photonic-crystal band solver and point-defect cavity

- **Sees/does:** square/triangular lattice of rods (ε, r/a); TM/TE bands along Γ–X–M–Γ with gap shading; remove a rod
  in a 5×5 supercell → defect level inside the gap and its field.
- **Math:** TM (Ez): ∇·∇Ez + (ω/c)² ε(r) Ez = 0 → plane-wave expansion Σ_G' |k+G||k+G'| ε⁻¹_{GG'} h_G' = (ω/c)² h_G
  (inverse-ε rule), or FD on the unit cell with Bloch-periodic boundaries.
- **Algorithm:** PWE with ~(2·5+1)² = 121 plane waves → dense 121×121 Hermitian eig per k-point (fast in wasm);
  supercell 5×5 needs ~1–3k plane waves → web worker or FD+Lanczos. **Effort:** L.
- **Check:** rods ε = 8.9, r = 0.2a: TM gap 0.3229–0.4433 (ωa/2πc), 31.4% (protis, matching Joannopoulos ch. 5);
  MPB rods ε = 12, r = 0.2: TM gap 0.2826–0.4193 (38.95%); 5×5 supercell defect level 0.378166 (MPB tutorial).
- **Sources:** https://mpb.readthedocs.io/en/stable/Python_Tutorial/ , https://legume.readthedocs.io/en/latest/examples/02_Plane_wave_expansion_2D_PhC.html ,
  https://bvial.info/code/notebooks/protis/ , https://hipercone.com/doc/emtl/English/html/pwe-en-sec.html

### 2.23 Pulse dispersion in a waveguide (links to "Waves in media → Pulse")

- **Sees/does:** a Gaussian RF burst launched into WR-90; watch it chirp and spread, envelope travelling at vg while
  carrier crests race at vp; near cutoff the pulse smears dramatically; group delay vs f plot.
- **Math:** sum of spectral components each with β(ω) = √(ω² − ω_c²)/v; τ_g(ω) = L dβ/dω = L/(v√(1−(ω_c/ω)²)).
- **Algorithm:** FFT (n = 4096) per parameter change, then animate; real time. Reuses existing pulse code. **Effort:** S–M.
- **Check:** WR-90 vg at 8.2 GHz ≈ 60% of c (microwaves101); group delay → ∞ at cutoff.
- **Sources:** https://www.microwaves101.com/encyclopedias/waveguide-mathematics , https://www.falstad.com/ripple/directions.html

### 2.24 Below-cutoff (evanescent) guide: attenuator, tunnelling and the screen-door

- **Sees/does:** short section of narrower guide between two normal guides; transmission vs length and f (photon-
  tunnelling analogue); microwave-oven door holes as cutoff guides.
- **Math:** α = √(k_c² − k²); attenuation 8.686·α dB/m; two-step mode-match with single-mode impedances Z_TE = jωμ/α.
- **Algorithm:** TL-like cascade of TE10 impedances (approximation; label it). **Effort:** S.
- **Check:** far below cutoff α → k_c = π/a, independent of f (direct from formula).
- **Sources:** https://phys.libretexts.org/Bookshelves/Electricity_and_Magnetism/Electromagnetics_II_(Ellingson)/06%3A_Waveguides/6.10%3A_Rectangular_Waveguide-_Propagation_Characteristics

---------------------------------------------------------------------------------------------------------------------
### AMBITIOUS
---------------------------------------------------------------------------------------------------------------------

### 2.25 2-D FDTD sandbox for guides and cavities (Falstad emwave2 / ripple-tank style)

- **Sees/does:** draw metal and dielectric, place sources; TE or TM 2-D Yee simulation; preset scenes: guides of
  different width (cutoff visible), off-centre feed exciting TE01+TE02, coupled cavities trading energy, cavity
  ring-down with Q read off the decay, iris-coupled filter.
- **Math:** Yee update for (Ez, Hx, Hy) or (Hz, Ex, Ey), Courant dt ≤ dx/(c√2), PML or Mur boundary; Q from log-slope
  of envelope or from a Lorentzian fit of the FFT (filter-diagonalisation for short records).
- **Algorithm:** 256² grid × 3 fields ≈ 200k cell-updates per step; ~10–20 steps per frame feasible single-threaded
  in wasm (estimate); a GPU path is optional. **Effort:** L.
- **Check:** ring-down Q of a square PEC+lossy-wall cavity vs closed form; waveguide fc vs width.
- **Sources:** https://falstad.com/emwave2/directions.html , https://www.falstad.com/ripple/directions.html , https://github.com/NanoComp/meep/

### 2.26 SUPERFISH-lite: axisymmetric (r, z) eigen-solver for body-of-revolution cavities

- **Sees/does:** draw a half-profile (nose cones, beam pipes, elliptical SRF cell); solve TM0 modes; field map,
  frequency, Q, R/Q, T, peak surface fields E_pk/E_acc and H_pk/E_acc; compare to pillbox.
- **Math:** for TM0n modes solve for ψ = r H_φ: ∂/∂r((1/(εr))∂ψ/∂r) + ∂/∂z((1/(εr))∂ψ/∂z) + (ω²μ/r)ψ = 0 with
  Neumann on metal (SUPERFISH formulation per Halbach & Holsinger); E-field lines are contours of ψ.
- **Algorithm:** FD on a body-fitted or staircase grid, ~20k unknowns, shift-invert around the pillbox estimate.
  Web worker. **Effort:** L.
- **Check:** pillbox R = L = 10 cm: 1147.4 MHz, Q 25 809, U 3.749 mJ at 1 MV/m peak (Superfish run in USPAS notes).
  Superfish uses peak fields but rms power and energy — reproduce its conventions explicitly.
- **Sources:** https://uspas.fnal.gov/materials/11ODU/Proton_4.pdf , https://beamdocs.fnal.gov/AD/DocDB/0048/004880/001/ReadMePoissonSuperfish.txt ,
  https://uspas.fnal.gov/resources/downloads.shtml

### 2.27 Vector mode solver for dielectric guides (rib/strip waveguides)

- **Sees/does:** rib or strip silicon guide cross-section; quasi-TE/TM modes, n_eff vs width, mode hybridisation.
- **Math:** full-vector FD (Fallahkhair–Li–Murphy) in transverse H; eigen-problem for β².
- **Algorithm:** 2n unknowns (Hx, Hy), shift-invert at (n_core k0)²; 100×100 → 20k unknowns, complex if PML.
  Port from EMpy/modesolver (read code, re-implement). **Effort:** L.
- **Check:** slab limit vs 2.7 values; EMpy examples.
- **Sources:** https://github.com/thomas-e-murphy/modesolver , https://github.com/lbolla/EMpy/blob/master/EMpy/modesolvers/FD.py ,
  https://arxiv.org/html/2503.17746

## 3. Niche and unusual ideas

### 3.1 Microwave billiards: quantum chaos with the 2-D eigen-solver
- **Sees/does:** reuse 2.8 on flat cavities (stadium, Sinai, rectangle with irrational sides); histogram nearest-
  neighbour spacings of the first ~300 TM0 eigenvalues after unfolding with Weyl; Poisson for rectangle, Wigner for
  stadium; show "scarred" eigenfunctions.
- **Math:** flat cavity height d below ν_max = c/2d supports only TM0 → (∇² + k²)Ez = 0, Ez = 0 on wall = 2-D quantum
  billiard. P_Poisson(S) = e^{−S}; P_GOE(S) = (π/2)S e^{−πS²/4}; Brody interpolation.
- **Algorithm:** 2.8 with 300×150 grid, ~300 eigenpairs (Lanczos with many vectors; precompute presets). **Effort:** M.
- **Check:** qualitative statistics; Stöckmann & Stein 1990 measured up to ~1000 levels in minutes.
- **Sources:** https://journals.aps.org/prl/abstract/10.1103/PhysRevLett.64.2215 , https://doi.org/10.1088/1751-8121/ac87e0 , https://arxiv.org/abs/nlin/0003055

### 3.2 "Listen to the cavity": ring-down as audio
- Map the cavity's resonance and Q to an audible tone (scale f by 10⁻⁶ keeping Q) so students hear Q = 18 000 (a long
  ring) vs Schumann Q ≈ 5 (a thud). Pairs with the acoustic Helmholtz resonator in 2.20. Math: x(t) = e^{−ω0t/2Q}
  sin ω0t. Effort S. Sources: https://euphonics.org/4-2-1-the-helmholtz-resonator/ , https://nvlpubs.nist.gov/nistpubs/jres/69D/jresv69Dn10p1345_A1b.pdf

### 3.3 Weyl staircase → blackbody
- From 2.4: show N(f) for a box at microwave then scale to optical (≈10¹⁷ modes in an oven-size box at visible
  frequencies per illustrated-physics) and overlay Rayleigh–Jeans/Planck energy per mode. A one-screen bridge from
  cavity modes to quantum physics. Effort S. Sources: https://www.illustrated-physics.com/essays/the-oven-that-cooks-in-spots/ ,
  https://physics2u.com/units/PU-305/L21.html

### 3.4 Graded-index fibre as a quantum harmonic oscillator
- Parabolic index profile ⇒ Helmholtz looks like a 2-D Schrödinger oscillator; modes in a ladder, total ≈ V²/4 (vs
  V²/2 step-index); modal dispersion compensation shown with rays curving back. Use 1-D shooting on the radial
  equation for arbitrary n(r). Effort M. Source: Kudeki ECE 350 notes footnote,
  https://courses.physics.illinois.edu/ece350/OpticalFiberNotes_Kudeki.pdf , https://www.rp-photonics.com/lp_modes.html

### 3.5 Shooting-method fibre solver for arbitrary radial profiles
- Integrate F'' + F'/r + (n²(r)k0² − l²/r² − β²)F = 0 outward (RK4, 2k steps), bisect β on the sign of the far-field
  growth; handles W-profiles, ring-core and graded fibres. Cheap, real time. Effort S–M.
  Source: https://www.rp-photonics.com/lp_modes.html

### 3.6 Spoof surface plasmons on a corrugated wire/strip
- Extend 2.16: corrugations slow the wave and confine it (spoof SPPs); a periodic-structure dispersion that bends over
  to an asymptote below the light line. Effort M (simple effective-surface-impedance model; label approximation).
  Source: https://www.nature.com/articles/s41598-020-77703-w

### 3.7 Gyrotron-style whispering-gallery modes in a round pipe
- Gallery of TE_{m,1} circular-guide modes with large m (fields crowd the wall) from Bessel-prime zeros; same physics
  as optical WGM in 2.19, showing the microwave/optical link. Effort S. Gyrotron usage itself: (unverified here).
  Source for Bessel-mode machinery: https://www.emfieldsandwaves.com/waveguides/coaxial-waveguides/756-higher-order-modes-and-the-upper-frequency-limit/

### 3.8 Earth–ionosphere waveguide and lightning spectrum
- Treat the 0–80 km gap as a parallel-plate guide bent round the Earth; the TEM-like zero-order mode, ELF propagation,
  and how a lightning impulse spectrum picks out Schumann lines. Model: Lorentzians at measured f_n and Q_n summed under
  a 1/f source. Effort S. Sources: https://agupubs.onlinelibrary.wiley.com/doi/full/10.1029/2011GL049668 ,
  https://nvlpubs.nist.gov/nistpubs/jres/68D/jresv68Dn11p1177_A1b.pdf

### 3.9 Evanescent directional coupler between two slabs
- Two identical slabs, coupling length L_c = π/(β_even − β_odd); power beats between guides (supermodes from 2.7
  solver on a 5-layer stack). Effort S–M. Source: https://adamdjellouli.com/tools/waveguides/

### 3.10 Accelerator "design a cavity" challenge
- Target f and maximise R/Q or minimise H_pk with the pillbox/nose-cone presets of 2.5 and 2.26; score sheet with
  JUAS-style scaling rules (Q·δ/λ invariant, R/Q geometry only). Effort S given 2.5. Source:
  https://indico.cern.ch/event/216963/sessions/35853/attachments/347581/484635/juas2013_for_CAS.pdf

## 4. Existing tools worth studying

| Name | URL | Licence | Does well | Lacks / does badly | Borrow |
|---|---|---|---|---|---|
| Falstad Cavity Modes / Waveguide Modes (embox, guide) | https://falstad.com/embox/ , https://www.falstad.com/embox/guide.html , source https://falstad.com/embox-java/EMBox.java | Source published; licence not stated on page (unverified) | Mode grid picker (TE top, TM bottom), superposition of modes, volumetric ray-marched view (Simpson along rays) | Arbitrary units, no Q/loss, no numbers for homework | Mode-grid UI, superposing modes, Java logic for TE/TM multipliers (calcModeMults) |
| Falstad 2-D Electrodynamics (emwave2) and Ripple Tank | https://falstad.com/emwave2/directions.html , https://www.falstad.com/ripple/directions.html | as above (unverified) | Presets: waveguides of varying width, off-centre feed exciting TE02, coupled cavities, cavity arrays | Qualitative only | Preset list for 2.25 FDTD sandbox |
| pa3fwm waveguide animation | https://pa3fwm.nl/tools/waveguide.html | unknown (unverified) | Free-space wave + two diagonal waves + sum, TE10/20/30, 3-D and 2-D | Rectangular TE only | The four-panel decomposition for 2.1 |
| Electromagnetic Fields and Waves interactive lab (G. Çınar) | https://www.emfieldsandwaves.com/lab/ | unknown (unverified) | Textbook-integrated sims with worked numbers: zig-zag, slab/fibre graphical solution, coax HOM, applications tables | Web JS, not open source as far as seen | Check values, "quick check" style prompts |
| Adam Djellouli waveguides & fibres tool | https://adamdjellouli.com/tools/waveguides/ | unknown | Exact slab TE/TM, LP fibre, b–V clickable, ray ↔ mode link, evanescent coupler, CSV/PNG export, pole-free root brackets | Optics only | Bracketing strategy, "experiments" presets |
| Photonica slab mode explorer | https://www.photonica.io/tools/waveguide-modes | unknown | Asymmetric slab, in-browser validation table vs closed forms | Slab only | Showing a live "checked against" table in the UI |
| quantsim.ai sims | https://quantsim.ai/em/m11/c11-3/sims/modes/index.html | unknown | Exact mode count vs Weyl with surface correction; slab solver with check_numbers.py | Small scope | Weyl correction term, published check scripts |
| Ohmwork EM1 lessons | https://ohmwork.dev/learn/em1/cavity-perturbation | unknown | Graduate-level derivations with numeric problems (bead pull, Slater) | Not a simulator | Problems as unit tests |
| planex2d / NGSolve | https://planex2d.org/docs/examples/waveguide-cutoff.html | NGSolve is LGPL (unverified) | High-order FEM cutoffs incl. ridge guide; validates vs closed forms | Python, not in-browser | Ridge check value, TE zero-eigenvalue handling |
| EMpy | https://github.com/lbolla/EMpy | licence not checked (unverified) | Semi- and full-vector FD mode solvers, PML | Python | Matrix assembly for 2.27 |
| T. E. Murphy modesolver | https://github.com/thomas-e-murphy/modesolver | not checked (unverified) | Fallahkhair–Li–Murphy vector FD, Yee variant | Python | Yee-grid formulation |
| MPB | https://mpb.readthedocs.io/en/stable/Python_Tutorial/ | GPL | Band structures, defect supercells, gap reporting | Desktop/CLI | Test cases for 2.22 |
| legume / protis | https://legume.readthedocs.io/en/latest/examples/02_Plane_wave_expansion_2D_PhC.html , https://bvial.info/code/notebooks/protis/ | not checked | Compact PWE examples reproducing Joannopoulos | Python | Minimal PWE algorithm |
| Meep | https://github.com/NanoComp/meep/ | GPL-2.0 | FDTD, cylindrical coords, Harminv resonances, PML, Bloch | Not for browser | Ring-down/Harminv workflow, symmetry tricks |
| openEMS | https://github.com/thliebig/openEMS | GPL-3.0 | EC-FDTD, cylindrical, lumped elements, Octave/Python | Desktop | Ports/excitation patterns |
| Poisson Superfish (LANL) | https://uspas.fnal.gov/resources/downloads.shtml | Free download; source not available (README) | Axisymmetric cavity eigenmodes, tuning, the field-map look | Windows, closed, odd peak/rms conventions | Output quantities (Q, R/Q, T, E_pk) and plot style for 2.5/2.26 |
| Qucs technical docs + msline.cpp | https://qucs.github.io/tech/node75.html , http://qucs.github.io/qucs-doxygen/qucs-core/msline_8cpp_source.html | GPL | Every classic microstrip/CPW model with dispersion, readable C++ | No visuals | Formula reference for 2.11 (re-implement, don't copy GPL code into a non-GPL crate) |
| lineforge | https://github.com/RFingAdam/lineforge/blob/main/docs/theory/analytical.md | not checked | Closed forms cross-validated against a bitmap field solver to 1% | — | The "closed form vs numerical within 1%" test philosophy |
| microwaves101 calculators/spreadsheets | https://www.microwaves101.com/calculators/ , https://www.microwaves101.com/download-area | free use | Practical calculators, waveguide loss spreadsheet to WR0.51, Uli's waveguide list | No fields/visuals | Waveguide size table (TD-00036) as preset data |
| amanogawa / Ulaby–Ravaioli companion apps | http://amanogawa.com/archive/Products.html | proprietary | Rectangular waveguide, multimode fibre apps tied to a textbook | Java era UI | Topic list |
| em.geosci + em-apps | https://em.geosci.xyz/apps.html , https://github.com/geoscixyz/em-apps | CC-BY 4.0 text, MIT code | Notebook apps linked to a structured open textbook | Geophysics focus, Binder-only | The "case history → app" organisation |
| RF Toolbox DR calculator | https://www.rftoolbox.ca/DielectricResonator.html | unknown | TE01δ estimate with validity | Tiny | Validity-range warnings |
| CST Studio (student), Lumerical MODE | — | commercial | Full 3-D eigenmode / mode solving | Not embeddable | Look of mode tables (n_eff, loss, polarisation fraction) |

## 5. Pitfalls

**Physics/teaching mistakes**
- TE00 and TM_m0/TM_0n do not exist; in cavities at most one index may be zero, and the triples (1,0,0) etc. carry no
  field (mattogrady). A mode-count that forgets the factor of 2 polarisations for all-nonzero triples is wrong by ~2×.
- "Phase velocity > c carries information" — always show vg and the zig-zag reason; vp·vg = v² only for hollow,
  homogeneously filled guides (not microstrip, not fibres).
- Microwave ovens do not use a water "resonance"; 2.45 GHz is not a resonance of water (illustrated-physics).
- Chocolate spot spacing is 2a/m for a given mode, not exactly λ0/2; loads shift modes (illustrated-physics).
- Pillbox TM010 frequency is independent of length, but TE111 falls below TM010 when the cavity is long; label the
  lowest mode correctly (CERN pillbox report: TE111 766 MHz vs TM010 776 MHz in a real cavity).
- R/Q conventions differ by 2 (circuit vs linac definition, with or without transit-time factor); Superfish reports
  peak fields but rms power and energy (USPAS). Always print the convention next to the number.
- Q_L vs Q0: a measured bandwidth gives Q_L; at critical coupling Q0 = 2Q_L (CERN pillbox report / NPL).
- Lossy walls shift resonance down by f0/(2Q_c) — tiny but nonzero; perturbational α_c blows up at cutoff where the
  exact complex-eigenvalue treatment stays finite (Ohmwork citing Jackson §8.6). Clamp or switch method near fc.
- Weakly-guiding LP modes are an approximation: warn when Δ is not ≪ 1 (Djellouli tool does this). LP01 has no cutoff.
- Coax TE11 estimate λc ≈ π(a+b) is within 2.9%; the dielectric filling (εr) must be included; support beads lower the
  practical limit (emfieldsandwaves).
- Dielectric-resonator formula only valid for 0.5 < a/L < 2 and 30 < εr < 50 (Kajfez); shielding shifts f.
- Schumann ideal formula overestimates by ~35% (10.6 vs 7.8 Hz): show the lossy reality, don't present the ideal as
  "the" answer.
- Np↔dB = 8.686 (rfMaxima shipped 8.868 for years).

**Numerical traps**
- TE FD problems: Neumann boundary gives a zero eigenvalue (constant mode) per region — filter it out; with
  shift-invert use a small negative shift (planex2d uses σ = −1e−3).
- Re-entrant corners (ridge, L-shape) have field singularities (planex2d notes E grows without bound at ridge
  corners); FD converges slower than O(h²) there — use Richardson only as a hint, display "≈".
- Smallest eigenvalues of a Laplacian are the hardest for plain Lanczos (clustered at the bottom of the spectrum
  relative to the largest); use shift-invert or LOBPCG with a preconditioner.
- Bessel-function roots: J'_n zeros (TE) vs J_n zeros (TM) are easy to swap; Y_n is singular at 0 (coax needs it,
  pipes must not use it). Complex Hankel functions inside metal (Sommerfeld wire) overflow — use scaled/asymptotic forms.
- Root bracketing in slab/fibre solvers: tan/cot poles create false roots; rewrite pole-free (u sin u − w cos u = 0) and
  bracket each mode's interval analytically (Djellouli).
- Mode degeneracy (square guide TE10/TE01, sphere TM101 ×3, circular cos/sin): eigen-solvers return arbitrary
  rotations of degenerate vectors — don't compare eigenvectors in tests, compare eigenvalues/energies.
- Photonic band gaps: false gaps from band crossings and band edges inside the Brillouin zone (MPB tutorial warning).
- Hammerstad–Jensen inputs: u = W/h ranges and thickness corrections have validity limits. Kirschning–Jansen's
  normalised frequency is fn in GHz·mm; Qucs computes it as frequency·h/1e6 with f in Hz and h in m (same thing).
  Unit slips here are silent; assert one KJ value in a test.

**Performance cliffs (wasm, 2 cores, no GPU)**
- Dense eigen-decomposition is O(n³): fine for n ≤ ~500 (PWE, coupled-cavity chains), not for FD grids (n ~ 10⁴).
  Use sparse/banded factorisation; run in a web worker or chunk across frames so egui stays responsive.
- faer gets no explicit SIMD on wasm32 (scalar code) per fem-lab research note — budget accordingly.
- Volumetric 3-D ray-marching (Falstad style) at 512² pixels × 15 samples each frame is ~4M field evaluations; precompute
  the field on a 32³ grid per mode and only re-weight by cos ωt per frame (Falstad does exactly this: mode tables
  xtable/ytable/ztable).
- FDTD: keep grids ≤ 256² and steps/frame adaptive; avoid per-cell allocation; f32 is enough for visuals.

**UX traps**
- Too many modes at once overwhelms: default to the dominant mode and reveal higher ones via the mode chart.
- Colour maps: use a diverging map for signed fields (Ez), sequential for |E|²; keep the walls drawn.
- Always show units and conventions (peak vs rms, Np vs dB, ω vs f) beside numbers; homework checkers depend on it.
- For animations, show both a frozen-phase mode and the time animation; reduced-motion option.

## 6. Sources

- https://falstad.com/embox/ — Falstad cavity modes applet description (TE/TM grid, JS port).
- https://www.falstad.com/embox/guide.html — Falstad waveguide modes applet.
- https://falstad.com/embox-java/EMBox.java — Falstad source: waveguide/cavity mode multipliers, ray-march renderer.
- https://hao.falstad.com/modebox-java/ModeBox.java — Falstad ModeBox source: precomputed mode tables, Simpson ray march.
- https://falstad.com/emwave2/directions.html — 2-D EM applet presets: waveguides, cavities, TM modes.
- https://www.falstad.com/ripple/directions.html — ripple tank presets: coupled cavities, waveguide mode excitation.
- https://www.falstad.com/mathphysics.html — list of Falstad applets.
- https://www.microwaves101.com/uploads/TD-00036K.pdf — Uli's waveguide list: WR-90 dimensions, fc = c/2a = 6.557 GHz.
- https://www.everythingrf.com/tech-resources/waveguides-sizes/wr90 — WR-90 TE20/TE01 cutoffs.
- https://phys.libretexts.org/…/6.10%3A_Rectangular_Waveguide-_Propagation_Characteristics — Ellingson WR-90 cutoffs incl. TM11.
- https://planex2d.org/docs/examples/waveguide-cutoff.html — FEM cutoffs WR-90, circular guide, ridge guide values.
- https://rfengineer.net/waveguides/ — WR-90 at 10 GHz (λg, vp, vg, Z) and copper loss vs f.
- https://www.emfieldsandwaves.com/waveguides/rectangular-waveguides/worked-example-7-3-1/ — WR-284 radar feed numbers.
- https://www.emfieldsandwaves.com/waveguides/rectangular-waveguides/738-applications/ — P_max, α_c table WR-284/90/75.
- https://www.emfieldsandwaves.com/waveguides/parallel-plate-waveguides/727-the-zig-zag-picture-two-plane-waves/ — zig-zag formulas.
- https://www.emfieldsandwaves.com/waveguides/coaxial-waveguides/756-higher-order-modes-and-the-upper-frequency-limit/ — coax TE11 exact/estimate, connectors.
- https://www.emfieldsandwaves.com/waveguides/dielectric-waveguides/765-normalised-form-and-the-graphical-solution/ — slab graphical solution, check points.
- https://www.emfieldsandwaves.com/lab/ — catalogue of the course's browser simulations.
- http://moonbounce.dk/onewebmedia/Pozar_Microwave%20Engineering%282012%29.pdf — Pozar: TE10 fields, α_c derivation, Ex 3.1, power capacity.
- https://rfmaxima.sourceforge.net/WAVEGUIDE.html — TE10 loss in Maxima; Np-to-dB typo note.
- https://indico.cern.ch/event/216963/…/juas2013_for_CAS.pdf — Caspers JUAS: pillbox, R/Q formula, Superfish scaling example.
- https://cds.cern.ch/record/2280907 — CERN pillbox characterisation: TE111/TM010, Q0 formula, critical coupling.
- https://uspas.fnal.gov/materials/11ODU/Proton_4.pdf — Staples USPAS: pillbox analytic vs Superfish benchmark, Q, U, P.
- https://indico.cern.ch/event/115334/…/Jensen_RF_Cavity_Design.pdf — CAS: KEK reentrant vs pillbox R/Q and Q.
- https://indico.cern.ch/event/850755/…/JUAS2020exercises_solution.pdf — pillbox design exercise with R/Q = 28.9 Ω.
- https://www.rp-photonics.com/lp_modes.html — LP mode theory, V < 2.405, mode count V²/2.
- https://www.rp-photonics.com/step_index_fibers.html — step-index fibre parameters.
- http://wiki.ilocater.nd.edu/…/Polarization%20SPIE%20Chapter%208.pdf — universal b–V curves.
- https://userpages.cs.umbc.edu/simsek/ENEE684/Slides/Slides_Chapter04.pdf — exact and LP characteristic equations, LP cutoff table.
- https://courses.physics.illinois.edu/ece350/OpticalFiberNotes_Kudeki.pdf — UIUC ECE 350 fibre notes (read in depth): V, NA, graded-index oscillator analogy.
- https://qucs.github.io/tech/node75.html — microstrip models (HJ, KJ) accuracy.
- http://qucs.github.io/qucs-doxygen/qucs-core/msline_8cpp_source.html — HJ and KJ code.
- https://doi.org/10.1109/mwsym.1980.1124303 — Hammerstad & Jensen 1980 abstract.
- https://digital-library.theiet.org/doi/10.1049/el%3A19820186 — Kirschning & Jansen 1982 abstract.
- https://qucs.github.io/tech/node86.html — CPW conformal mapping.
- https://eng.libretexts.org/…/3.08%3A_Co-Planar_Waveguide — Steer CPW formulas and GaAs example.
- https://eng.libretexts.org/…/3.07%3A_Stripline — stripline formulas.
- https://doi.org/10.1002/9781119944751.app7 — CPW appendix (Visser) with K/K' approximation.
- https://github.com/RFingAdam/lineforge/blob/main/docs/theory/analytical.md — stripline/CPWG closed forms, 1% cross-check policy.
- https://nvlpubs.nist.gov/nistpubs/jres/69D/jresv69Dn10p1345_A1b.pdf — Cole 1965 Schumann f and Q table.
- https://agupubs.onlinelibrary.wiley.com/doi/full/10.1029/2011GL049668 — satellite Schumann observations, Q values.
- https://ntrs.nasa.gov/api/citations/20120008699/downloads/20120008699.pdf — Schumann ground values.
- https://nvlpubs.nist.gov/nistpubs/jres/68D/jresv68Dn11p1177_A1b.pdf — Chapman & Jones: ideal 10.6/18.3/25.9/33.5 Hz, Q 4.7.
- https://arxiv.org/html/2604.12014v1 — FEM dielectric mode solver using ARPACK eigs.
- https://arxiv.org/html/2503.17746 — vectorial FD mode solver formulation.
- https://github.com/lbolla/EMpy/blob/master/EMpy/modesolvers/FD.py — FD mode solver code, shift-invert.
- https://github.com/thomas-e-murphy/modesolver — Murphy vector FD mode solver.
- https://lbolla.github.io/EMpy/waveguide-mode-solvers/ — EMpy solver capabilities.
- https://indico.jlab.org/event/98/…/Bead-pull_Measurement_Principle_Lecture_Haipeng_v8.pdf — bead-pull principles, form factors.
- https://ohmwork.dev/learn/em1/cavity-perturbation — perturbation formulas and worked bead/plunger/rod numbers (read in depth).
- https://www.scandidavia.com/assets/rfcourses/microwaveLab/Lectures/McGinnisLectures/RFcavLect.pdf — bead form factors.
- https://www.engr.colostate.edu/ECE581A3/Labs/RF%20Cavities.pdf — shaped beads, form-factor calibration.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC8464961/ — microwave heating modelling review: turntable, stirrers, averaged field.
- https://doi.org/10.1119/1.3329286 — 3-D standing waves in a microwave oven.
- https://doi.org/10.2172/1774223 — speed of light with chocolate in a microwave oven.
- https://doi.org/10.1080/08327823.2018.1440341 — rotating metal patch stirrer.
- https://iopscience.iop.org/article/10.1088/1757-899X/200/1/012052 — C++ multimode oven simulation.
- https://pubs.aip.org/aip/jap/article/130/19/194902/… — Sommerfeld wire fields and dispersion equation.
- https://pubs.aip.org/aip/jap/article-abstract/21/11/1119/159455/… — Goubau 1950 abstract.
- https://doi.org/10.1109/aps.2007.4396582 — Wiltse THz surface waves on wires.
- https://www.nature.com/articles/s41598-020-77703-w — planar Goubau line analytic model, spoof SPP mention.
- https://doi.org/10.1109/tap.1962.1137859 — King & Wiltse mm-wave surface waves.
- https://doi.org/10.22323/1.094.0007 — Zimmermann linacs: Floquet, Brillouin, 2π/3 mode.
- https://arxiv.org/abs/1111.4897 — Gerigk "Cavity types" (read in depth): TM01 fields, disk-loaded and coupled-chain dispersion.
- https://uspas.fnal.gov/materials/09UNM/Unit_4_Lecture_11_&_12_Traveling_Wave_Linacs.pdf — Floquet space harmonics.
- https://indico.cern.ch/event/1607807/…/6_RFeng26_Mo23thFeb26.pdf — disc-loaded guide pass/stop bands, forward/backward waves.
- https://conference-indico.kek.jp/event/84/…/Foundation_of_Linear_Accelerators-J.Gao-V1.pdf — mode patterns 0, 2π/3, π/2, π.
- https://mpb.readthedocs.io/en/stable/Python_Tutorial/ — MPB band/gap/defect numbers.
- https://legume.readthedocs.io/en/latest/examples/02_Plane_wave_expansion_2D_PhC.html — PWE example (Joannopoulos ch. 5).
- https://bvial.info/code/notebooks/protis/ — TM gap 0.3229–0.4433, 31.4%.
- https://bvial.info/gfem/tutorials/photonic-crystal.html — same gap via FEM.
- https://hipercone.com/doc/emtl/English/html/pwe-en-sec.html — EMTL PWE example.
- https://en.wikipedia.org/wiki/Dielectric_resonator — Kajfez TE01δ formula and validity.
- https://hdl.handle.net/10211.3/130566 — DR spurious modes thesis (formula provenance).
- https://www.rftoolbox.ca/DielectricResonator.html — DR calculator.
- https://etheses.whiterose.ac.uk/id/eprint/2742/1/uk_bl_ethos_550802.pdf — DR shielded vs isolated example.
- https://eprintspublications.npl.co.uk/9304/3/MAT58.pdf — NPL Q-factor measurement, Q circle, touching circle (read in depth).
- https://arxiv.org/html/2105.14692 — Q retrieval from reflection/transmission circles.
- https://arxiv.org/abs/1201.4068 — Caspers Smith chart: under/critical/over coupling circle sizes.
- https://arxiv.org/html/2005.05843v2 — external-Q circuit formulas.
- https://kipdf.com/q-factor-measurements-analog-and-digital-1_5afa3cff7f8b9a1f5c8b460b.html — 45° points method, κ from circle diameter.
- https://jgb2012.wixsite.com/microwave-eng-matlab/pozar-03-example-03 — Pozar Ex 3.3 coax TE11 numbers.
- https://my.eng.utah.edu/~cfurse/ece5320/lecture/L38/L38.pdf — coax TE11 kc = 2/(a+b), 5% margin.
- https://www.electronics-engineering.com/en/coaxial-cable-characteristic-impedance-maxwell-why-50-and-75-ohm/ — coax optima code.
- https://adamdjellouli.com/tools/waveguides/ — slab/fibre browser tool, solver strategy.
- https://www.photonica.io/tools/waveguide-modes — asymmetric slab tool with validation table.
- https://quantsim.ai/optics/m09/c9-1/sims/modes/index.html — slab solver values.
- http://amanogawa.com/archive/Products.html — amanogawa/Ulaby apps list.
- https://docs.rs/arpack/latest/arpack/symmetric/index.html — Rust ARPACK bindings (native).
- https://docs.rs/lanczos/latest/lanczos/ — Rust Lanczos crate.
- https://github.com/andeplane/fem-lab/blob/main/docs/research/02-webgpu-wasm-numerics.md — Rust/C++ sparse numerics in wasm survey.
- https://docs.rs/russell_sparse/latest/russell_sparse/ — pure-Rust (faer) sparse solver builds for wasm.
- https://arxiv.org/html/2606.19213 — Rust (faer) sparse/Lanczos benchmarks.
- https://crates.io/crates/faer — faer crate, MIT.
- https://www.eecis.udel.edu/~weile/ELEG648Spring06/Resources/SphericalCoordinates.pdf — spherical cavity TE/TM resonance conditions, 4.493.
- http://kirkmcd.princeton.edu/examples/hemisphere.pdf — sphere TM mode ka = 2.744.
- https://johmey.github.io/OneSimulation-Showcase/notebooks/cavity_resonator_q_factors.py — Q formulas for box, cylinder, sphere; wall-reactance shift.
- https://www.imperial.ac.uk/…/2015_05_PIER.pdf — lossy spherical cavity benchmark, βRa = 2.74370.
- https://www.erachair.lu.lv/…/2021_Atvars_JOSAB.pdf — FP and WGM resonance, FSR, finesse, Q formulas.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC4786191/ — Lam asymptotic WGM formula.
- https://doi.org/10.1002/lpor.201000025 — microsphere FSR.
- https://www.vollmerlab.com/speak-to-lord-rayleigh — ring/WGM condition, FSR with n_g.
- https://doi.org/10.1109/tmtt.1958.1125205 — Fujisawa reentrant cavity equivalent circuit.
- http://mtc-m16.sid.inpe.br/col/sid.inpe.br/marciana/2004/12.09.16.41/doc/reentrant.pdf — reentrant LC formulas.
- https://doi.org/10.14429/dsj.71.16814 — reentrant cavity L, C_r, C_g formulas.
- https://iopscience.iop.org/article/10.1088/0022-3727/16/11/011 — lumped parameters for re-entrant resonators (2.3% agreement).
- https://doi.org/10.1080/09205071.2024.2420066 — coaxial reentrant equivalent circuit.
- https://uspas.fnal.gov/resources/downloads.shtml — Poisson Superfish description and download.
- https://beamdocs.fnal.gov/AD/DocDB/0048/004880/001/ReadMePoissonSuperfish.txt — Superfish history, source availability.
- https://github.com/NanoComp/meep/ — Meep features and GPL licence.
- https://github.com/thliebig/openEMS/tree/master — openEMS features, GPLv3.
- https://www.openems.de/ — openEMS site.
- https://en.wikipedia.org/wiki/Comparison_of_EM_simulation_software — licences of Meep, MPB, Elmer, NEC.
- https://www.illustrated-physics.com/essays/the-oven-that-cooks-in-spots/ — oven mode count, turntable rings (read in depth).
- https://physics2u.com/units/PU-305/L21.html — Weyl mode count and oven.
- https://notes.mattogrady.com/courses/phys2055/rectangular-cavity-resonant-modes.html — oven worked example, index rules.
- https://quantsim.ai/em/m11/c11-3/sims/modes/index.html — Weyl formula with surface term.
- https://people.unipi.it/filippo_costa/…/Leaky-Wave-Antennas.pdf — Jackson/Caloz/Itoh LWA chapter.
- https://courses.egr.uh.edu/ECE/ECE6341/Short%20Courses/AMTA%202026%20Introduction%20to%20Leaky%20Waves%20and%20LWAs.pdf — beam angle, beamwidth, slotted waveguide.
- https://publications.tno.nl/publication/34607387/MmQIJo/ettore-2008-analysis.pdf — LWA beam angle.
- https://doi.org/10.1109/nrsc.2013.6587951 — LWA theory overview.
- https://pa3fwm.nl/tools/waveguide.html — two-diagonal-wave animation.
- https://em.curionode.com/guided-waves/rectangular-waveguide/ — WR-90 zig-zag at 49°, 10 GHz numbers.
- https://physics-sim-lab.vercel.app/experiments/waveguide-modes — generic waveguide simulator (feature baseline).
- https://journals.aps.org/prl/abstract/10.1103/PhysRevLett.64.2215 — Stöckmann & Stein microwave billiards.
- https://doi.org/10.1088/1751-8121/ac87e0 — microwave spectral statistics review: TM0 = 2-D Schrödinger.
- https://doi.org/10.1238/physica.topical.090a00212 — Richter billiards review.
- https://arxiv.org/abs/nlin/0003055 — generic billiards experiment, Brody distribution.
- https://em.geosci.xyz/content/introduction/introduction_about.html — em.geosci aims, CC-BY 4.0.
- https://em.geosci.xyz/apps.html , https://github.com/geoscixyz/em-apps — notebook apps, MIT.
- https://www.microwaves101.com/calculators/ , https://www.microwaves101.com/download-area , https://www.microwaves101.com/encyclopedias/resonant-cavities ,
  https://www.microwaves101.com/encyclopedias/waveguide-mathematics — calculators, loss spreadsheet, operating band rule, vg at 8.2 GHz.
- https://newt.phys.unsw.edu.au/jw/Helmholtz.html — Helmholtz example 90 Hz, end corrections.
- https://euphonics.org/4-2-1-the-helmholtz-resonator/ — Helmholtz derivation, end correction 1.7a.
- https://phys.libretexts.org/Bookshelves/Waves_and_Acoustics/Acoustics/01%3A_Fundamentals/1.06%3A_Flow-induced_Oscillations_of_a_Helmholtz_Resonator — Helmholtz LC analogy, Q.
