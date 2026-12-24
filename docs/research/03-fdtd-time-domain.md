# 03 — Time-domain full-wave simulation (FDTD and relatives) for Wavelab

Research notes for the Wavelab roadmap (Rust + egui 0.37, native and wasm through glow/WebGL2, assume 2 CPU cores
and no GPU guarantee). Search tool: Exa (worked throughout; no fallback needed).

## 1. Summary

A 2-D Yee/FDTD "paint the geometry" sandbox is the single highest-value addition this area offers: one solver
(about 300 lines for TMz with CPML) shows radiation, interference, diffraction, refraction, Brewster/TIR, waveguide
cutoff, cavities and arrays *as they happen*, and the same time signals give spectra, S11, Q and patterns that tie
back to the Smith chart, Transmission-line and Antennas tabs. A browser grid of about 256×256 to 400×300 cells runs
interactively on one wasm core (single-thread wasm TMz kernels measure ~160–180 Mcell-updates/s); WebGL2
fragment-shader ping-pong takes it to 1000×1000-class grids where a GPU exists. FDTD is also unusually *testable*:
the grid's own dispersion relation, discrete cavity modes, Fresnel slabs and the CPML coefficients give exact
numbers for `rf-core` unit tests. Relatives (TLM, FDFD, BOR, scalar wave solvers, analytic field lines) fill niches:
exact steady-state CW patterns, axisymmetric antennas, and cheap visuals.

## 2. Feature ideas, ranked

Common core assumed by most items (build once, in `rf-core::fdtd`):
2-D TMz (Ez, Hx, Hy) and later TEz (Hz, Ex, Ey) Yee grid, f32 arrays, per-cell coefficient arrays (or a u8 material
ID + small lookup table), CPML on all edges, sources (hard, soft, TF/SF line), probes with ring buffers, running DFT
at chosen frequencies. Normalised units like Meep (c = 1, lengths in cells or in a, f = a/λ) keep the GUI
frequency-independent.

Core update equations (TMz, uniform Δ, Courant number S = cΔt/Δ, η0 = 377 Ω; Schneider ch. 3 and 8):

    Hx[i,j] -= (S/η0/μr) * (Ez[i,j+1] - Ez[i,j])
    Hy[i,j] += (S/η0/μr) * (Ez[i+1,j] - Ez[i,j])
    Ez[i,j]  = Ca*Ez[i,j] + Cb*((Hy[i,j]-Hy[i-1,j]) - (Hx[i,j]-Hx[i,j-1]))
    Ca = (1 - σΔt/2ε)/(1 + σΔt/2ε),   Cb = (S·η0/εr)/(1 + σΔt/2ε)

Stability: S ≤ 1/√D (1 in 1-D, 1/√2 in 2-D, 1/√3 in 3-D); with n_min < 1 (Drude ε∞ < 1) reduce S further.

---------------------------------------------------------------------------------------------------
### DO NEXT (top 8)
---------------------------------------------------------------------------------------------------

#### 1. 2-D TMz "wave sandbox" with painting, sources, CPML (the core)
- *User*: canvas with tools (brush/rectangle/ellipse/line) that paint εr, σ, PEC, PMC or absorber; drop point,
  line (plane-wave) or Gaussian-beam sources; play/pause/step; colour map of Ez (diverging) or time-averaged |E|²
  (dB); optional H arrows. Presets menu (Falstad-style) is the main entry point.
- *Physics*: Yee updates above; PEC = force Ez = 0 on cells (TMz) or zero tangential E (TEz); PMC = zero tangential
  H. Conductivity through Ca/Cb (exact semi-implicit averaging).
- *Algorithm*: 3 field arrays + coefficient arrays; O(N) per step, memory-bound (~30–40 B/cell/step). Run k steps
  per frame so the wave crosses the visible box in ~3–5 s. Real time in wasm on one core at 256×256 (≈65 k cells ×
  30 steps/frame ≈ 2 M updates/frame ≈ 12 ms at 160 Mcell/s); 400×300 at ~15 steps/frame. Render by writing an
  RGBA8 `ColorImage` into an egui texture each frame (one upload of w·h·4 bytes; fine at these sizes).
- *Effort*: M.
- *Check values*: plane wave in vacuum travels S cells per step on axis only when S = 1 in 1-D; 1-D phase-speed
  ratio c̃p/c = π/(Nλ·asin[(1/S)·sin(πS/Nλ)]) gives 0.9969 at Nλ = 20, S = 0.5 and 0.9873 at Nλ = 10, and exactly 1
  at S = 1 ("magic time step") (Schneider ch. 7). WaveBench measured 0.82 % vacuum wave-speed error and n = 2.030
  for an εr = 4 slab at its default settings, which is the scale of error to expect at ~10–15 cells/λ.
- *Sources*: https://eecs.wsu.edu/~schneidj/ufdtd/ , https://eecs.wsu.edu/~schneidj/ufdtd/chap3.pdf ,
  https://eecs.wsu.edu/~schneidj/ufdtd/chap7.pdf , https://github.com/RizgarOzan/wavebench ,
  https://github.com/SpaceEngineerSS/PhotonLab

#### 2. 1-D FDTD companion for the Waves-in-media and Transmission-line tabs
- *User*: same pulse as the existing analytic "Pulse" and "Two media" views, but stepped by a 1-D Yee grid; split
  view: analytic vs FDTD, with a slider for S and cells/λ. Show the magic time step (S = 1: perfect) and the
  ringing tail that appears behind a pulse when S < 1 or the pulse is under-resolved. A lossy slab and a
  PEC/PMC end reproduce bounce diagrams.
- *Physics*: Ez/Hy 1-D updates; hard source at node 0 acts as PEC once off (Schneider §3.5–3.6); Mur-1 or simple
  "copy last value" ABC is exact at S = 1 in 1-D.
- *Algorithm*: 1000–5000 nodes, trivially real time.
- *Effort*: S.
- *Check values*: reflection from εr = 4 half-space r = (1−2)/(1+2) = −1/3; Schneider ch. 7 gives the *exact
  FDTD* reflection/transmission coefficients for an interface on the grid (use those for tight tests, continuum
  Fresnel for loose ones). Ricker wavelet with Md = 1 has |f(t<0)| < 0.001 (ch. 5).
- *Sources*: https://eecs.wsu.edu/~schneidj/ufdtd/chap3.pdf , https://eecs.wsu.edu/~schneidj/ufdtd/chap5.pdf ,
  https://eecs.wsu.edu/~schneidj/ufdtd/chap7.pdf

#### 3. Numerical-dispersion explorer ("the grid is a crystal")
- *User*: polar plot of grid phase velocity vs propagation angle for chosen Nλ and S; live sandbox overlay where a
  point source rings show the square-ish distortion at coarse resolution; slider to the Nyquist limit (2 cells/λ)
  where waves stop moving.
- *Physics*: 2-D/3-D Yee dispersion relation
  [sin(ωΔt/2)/(cΔt)]² = Σ_i [sin(k_iΔ_i/2)/Δ_i]². Solve for |k| along angle φ with Newton iteration (no closed form
  except 1-D, Schneider ch. 7). Group velocity from dω/dk numerically.
- *Algorithm*: closed-form plot, microseconds. Pure `rf-core` function.
- *Effort*: S.
- *Check values*: 1-D numbers above; on-diagonal propagation is the fastest in 2-D Yee and at S = 1/√2 the
  diagonal is dispersion-free (from the relation; easy unit test). PhET found that a wave-speed of 1 on its
  lattice propagated "out as a diamond rather than a circle" — a nice anecdote for this panel.
- *Sources*: https://eecs.wsu.edu/~schneidj/ufdtd/chap7.pdf ,
  https://github.com/phetsims/scenery-phet/blob/main/js/Lattice.ts

#### 4. Absorbing-boundary shoot-out (PML demonstration)
- *User*: a pulse from a corner source; switch the boundary among PEC, PMC, "none" (zero field), Mur-1, sponge
  (graded damping, Falstad/PhET-style), split-field Berenger, CPML (κ, α sliders). A meter reports reflected energy
  in dB; a "show the layer" toggle colours σ(x). Add a "slow evanescent field" preset (waveguide below cutoff
  ending in the layer) where CPML with κ > 1 visibly beats classic PML.
- *Physics* (compact):
  - Mur-1: φ^{n+1}_0 = φ^n_1 + ((cΔt−Δ)/(cΔt+Δ))·(φ^{n+1}_1 − φ^n_0); good near normal incidence, second order
    degrades beyond ~30° (Mur 1981; ACES NS-Mur paper).
  - Split-field Berenger (TMz): Ez = Ezx + Ezy, each with its own σx or σy; 1 extra array.
  - UPML: material tensor s̄ = diag(1/sx, sx, sx) for an x-normal layer (3-D: diag(sysz/sx, sxsz/sy, sxsy/sz)),
    implemented with D and B auxiliaries.
  - CPML: replace ∂_w by (1/κ_w)∂_w + ψ_w with ψ_w^n = b_w ψ_w^{n−1} + a_w (∂_w F)^n,
    b_w = exp[−(σ_w/κ_w + α_w)Δt/ε0], a_w = σ_w (b_w − 1)/(σ_w κ_w + κ_w² α_w) (a_w = 0 when σ = α = 0).
    Grading σ = σmax ξ^m, κ = 1 + (κmax−1) ξ^m, α = αmax (1−ξ), σmax ≈ 0.8(m+1)/(ηΔ), m = 3.
- *Algorithm*: ψ stored only in layers (TMz: 4 ψ arrays). 8–12 cells. Cost negligible.
- *Effort*: S (CPML + Mur + sponge), M with all five.
- *Check values*: with κ = 1, α = 0, m = 3, σmax = 3.2/(η0Δ), S = 0.99/√2: b = 0.106 at the back, 0.756 halfway,
  independent of Δ (ohmwork worked example). Measured reflection of that layer at 20 cells/λ: −85 dB (8 cells),
  −95 dB (12), −101 dB (15). PhotonLab and WaveBench both report ~87 dB for their PMLs. Theoretical normal-
  incidence reflection of a polynomial PML R = exp(−2σmax d/((m+1)ε0 c)) (Taflove form; unverified here, use only
  as a loose test).
- *Sources*: https://www.beamz.tech/docs/theory/cpml/ , https://ohmwork.dev/learn/em2/uniaxial-convolutional-pml ,
  https://docs.rs/ems/latest/ems/fdtd/struct.Cpml.html ,
  https://www.ece.mcmaster.ca/faculty/bakr/ECE757/PMLlecture_Berenger.pdf ,
  https://eecs.wsu.edu/~schneidj/ufdtd/chap11.pdf ,
  https://onlinelibrary.wiley.com/doi/10.1002/1098-2760(20001205)27:5%3C334::AID-MOP14%3E3.0.CO;2-A ,
  https://pure.manchester.ac.uk/ws/portalfiles/portal/54592373/FULL_TEXT.PDF ,
  https://journals.riverpublishers.com/index.php/ACES/article/download/15955/12975/48193

#### 5. Dipole radiating, field lines detaching (analytic first, FDTD second)
- *User*: Antennas-tab companion: exact E-field lines of a Hertzian dipole in the xz plane animate; loops pinch off
  at the saddle and fly away; shading shows share of the 1/r term. A second panel shows a TEz FDTD "dipole"
  (a short in-plane current element J_y driving Ex, Ey, Hz; in 2-D it is really a line of dipoles, so label
  the 1/√r far field) with E arrows for comparison.
- *Physics*: field lines are contours of the flux function
  C(r,θ,t) = [cos(kr−ωt)/(kr) + sin(kr−ωt)]·sin²θ (Orfanidis ex. 14.5.1; equivalent ψ = Re[sin²θ(1/r − ik)e^{i(kr−ωt)}]).
  Zeros of E on the equator: (1−x²)cos(x−ωt) + x sin(x−ωt) = 0, x = kr. Reconnection: no detachment until
  ωt_c ≈ 0.8 rad (Lekner, "The birth of radiation"; the closed form in the abstract was garbled in extraction,
  so take only the ≈ 0.8 value and re-derive it from the saddle equation before using it as a test).
- *Algorithm*: evaluate C on a 300×300 polar/cartesian grid per frame, marching squares at equal levels (equal
  flux spacing ⇒ line density means field strength). <2 ms. No FDTD needed for the main view.
- *Effort*: S (analytic), M (with FDTD twin).
- *Check values*: near zone lines follow static dipole (C → sin²θ/(kr) for kr ≪ 1); far zone |E| ∝ sinθ/r.
- *Sources*: https://webs.um.es/jmz/AmpElectroMag/bibliografia/Orfanidis/ch14.pdf ,
  https://quantsim.ai/em/m12/c12-2/sims/lines/index.html ,
  https://cloudflare.iopscience.iop.org/article/10.1088/1361-6404/aafee9/pdf ,
  https://web.mit.edu/viz/soft/visualizations/tealsim/downloads/TEAL_Physics_Math.pdf

#### 6. Phased-array steering in FDTD + near-to-far-field polar pattern
- *User*: N line sources (2-D) with spacing d and progressive phase Δφ; slider steers; grating lobes appear when
  d > λ/(1+|sinθ0|). A Huygens box drawn around the array produces a live polar far-field plot overlaid on the
  Antennas tab's analytic array factor.
- *Physics*: steering sinθ0 = −Δφ/(kd). 2-D NTFF (Schneider ch. 14): equivalent currents J = n̂×H, M = −n̂×E on
  the contour; running DFT at f0; far field
  E(ρ) = sqrt(j/(8πk)) e^{−jkρ}/√ρ {â_φ(ωμ0 N·â_φ + k L·â_z) − â_z(ωμ0 N·â_z − k L·â_φ)} with
  N, L = ∮ J or M · e^{jkρ' cos ψ} dℓ'. Correct the E/H half-step offset with a phase factor and average H in space.
- *Algorithm*: running DFT on ~4·L cells per frequency (cheap); NTFF sum O(L·Nangles) on demand. Real time.
- *Effort*: M.
- *Check values*: 2 elements at λ/2, Δφ = 0 ⇒ broadside null along the array axis; uniform 8-element array
  first-null at sinθ = λ/(Nd). WaveBench's 8-element ULA aimed at +25° peaked at +27° on its grid (shows typical
  FDTD bias; use ±3° tolerance at ~15 cells/λ).
- *Sources*: https://eecs.wsu.edu/~schneidj/ufdtd/chap14.pdf , https://doi.org/10.1109/8.155753 ,
  https://doi.org/10.1109/8.81453 , https://github.com/RizgarOzan/wavebench , https://www.falstad.com/antenna/

#### 7. Cavity ring-down and waveguide cutoff (with FFT and a small harmonic-inversion fitter)
- *User*: rectangular PEC cavity (2-D TMz) excited by a Gaussian/Ricker pulse; probe trace decays (if walls lossy or
  an aperture is opened); spectrum shows peaks; a table lists f, Q, and the analytic f_mn. Second preset: three
  parallel-plate guides of different widths (Falstad "Waveguides 1") with a frequency slider: below cutoff the
  field dies exponentially in the guide.
- *Physics*: 2-D TMz PEC box a×b: f_mn = (c/2)√((m/a)² + (n/b)²), m,n ≥ 1. Parallel plates (Ez ⊥ plane, plates at
  y = 0, a): f_c,m = mc/(2a). Q = ω/(2·decay rate) from fitted complex frequency.
  *Exact-grid test*: modes of a PEC box on the Yee grid satisfy the discrete dispersion relation with k_x = mπ/a,
  k_y = nπ/b exactly, so assert sin(πfΔt)/(cΔt) = sqrt(Σ sin²(k_iΔ/2)/Δ²) to ~1e−4 (needs long run or harminv).
- *Algorithm*: FFT (rustfft compiles to wasm) of 4–16 k samples; harmonic inversion: implement matrix pencil or
  Prony on a decimated window (complex SVD of a ~50×50 Hankel matrix) — "harminv-lite". Meep's docs explain why:
  FFT needs long runs for resolution and decay fitting is ill-conditioned; filter diagonalization finds Q of 10⁹ in a
  few hundred periods.
- *Effort*: M.
- *Check values*: Meep 2-D ring (n = 3.4, w = 1, r = 1, resolution 10): harminv frequencies 0.118, 0.147, 0.175 with
  Q ≈ 81, 316, 1677 (Meep tutorial output; test file ring-ll.cpp uses reference Re f = 0.11807, 0.14470, 0.14715,
  0.17525). Use as a cross-check for the fitter, not the solver (different grid details).
- *Sources*: https://meep.readthedocs.io/en/stable/Introduction/ ,
  https://github.com/NanoComp/meep/blob/master/python/examples/ring.py ,
  https://github.com/NanoComp/meep/blob/master/tests/ring-ll.cpp ,
  https://web.ics.purdue.edu/~pbermel/ece595/Lectures/ECE%20595%20-%20Lecture%2036.pdf ,
  https://falstad.com/emwave2/directions.html

#### 8. Oblique incidence: Brewster angle, total internal reflection, frustrated TIR (tunnelling)
- *User*: TF/SF plane-wave source at adjustable angle onto a dielectric half-space or slab; reflected-power readout
  vs analytic Fresnel curve; switch TMz/TEz to see that only one polarization has a Brewster null; above the
  critical angle the evanescent tail appears; add a second prism with gap g and watch the transmitted beam grow as
  g shrinks.
- *Physics*: θB = atan(n2/n1) (n = 1.5: 56.31°); θc = asin(n2/n1) (1.5 → 1: 41.81°); evanescent decay
  κ = k0√(n1² sin²θ − n2²). FTIR transmission through a gap: standard three-layer formula (Fabry–Perot with
  imaginary k). TF/SF: add/subtract incident fields on the box edge from an auxiliary 1-D grid; Schneider shows a
  "nearly perfect" TF/SF using a matched 1-D incident grid.
- *Algorithm*: Gaussian beam (finite width) is visually best; measure with power-flux line monitors (running DFT
  of E and H on a line). Real time.
- *Effort*: M.
- *Check values*: R_TM(θB) = 0, R(θ>θc) = 1; normal incidence R = ((n−1)/(n+1))² = 0.04 for glass. PhotonLab
  tests "Fresnel reflection from glass and silicon" on every commit — same idea.
- *Sources*: https://eecs.wsu.edu/~schneidj/ufdtd/ (ch. 8 TF/SF) ,
  https://eecs.wsu.edu/~schneidj/journal-papers/perfect-tfsf.pdf ,
  https://docs.flexcompute.com/projects/tidy3d/en/stable/faq/docs/faq/how-do-i-avoid-reflections-from-the-simulation-edges.html ,
  https://www.flexcompute.com/tidy3d/learning-center/faq/

---------------------------------------------------------------------------------------------------
### LATER
---------------------------------------------------------------------------------------------------

#### 9. Slits, edges and screens (single/double slit, half-plane, Lloyd's mirror)
- *User*: plane wave onto a painted PEC wall with slits; a "screen" line shows time-averaged intensity vs analytic
  Fraunhofer curve; half-plane shows the shadow-boundary ripples.
- *Physics*: d sinθ = mλ maxima, a sinθ = mλ single-slit minima (PhET model doc).
- *Algorithm*: core sandbox + running |E|² average (exponential moving average like sishiya's WebGL page).
- *Effort*: S. *Check*: peak positions within one cell at ≥15 cells/λ.
- *Sources*: https://github.com/phetsims/wave-interference/blob/main/doc/model.md , https://falstad.com/ripple/directions.html

#### 10. Probes, spectra and S-parameters from time signals (1-D and 2-D)
- *User*: drag probes; oscilloscope + |FFT| panel; for a 1-D line with a slab or a stub, compute S11(f) and S21(f)
  and send them to the Smith chart tab; in 2-D, a two-port waveguide with a post/iris.
- *Physics*: S11(f) = F{V_ref}/F{V_inc} (run once empty for V_inc, as openEMS does with uf_ref/uf_inc); impedance
  Z(f) = F{V}/F{I} with I from ∮H·dl around a feed; time windowing and zero padding; divide spectra only where the
  source spectrum is > −40 dB.
- *Algorithm*: FFT; wasm fine.
- *Effort*: M. *Check*: quarter-wave slab εr = 4 between air: R = 0 at f where d = λ_d/2 and maximum
  R = ((εr−1)/(εr+1))² = 0.36 at d = λ_d/4 (standard Fabry–Perot); FDTD-exact slab formula from Schneider ch. 7.
- *Sources*: https://docs.openems.de/en/stable/python/openEMS/Tutorials/Simple_Patch_Antenna.html ,
  https://docs.openems.de/en/stable/concepts/ports.html , https://eecs.wsu.edu/~schneidj/ufdtd/chap5.pdf

#### 11. Dispersive media via ADE: Drude metal/plasma, Lorentz resonance, Debye water
- *User*: material picker "Drude (ωp, γ)", "Lorentz (Δε, ω0, δ)", "Debye (Δε, τ)"; presets: plasma below/above
  ωp (reflect vs transmit), skin depth in a metal, resonant absorber (Falstad "Dispersion 1–4" with superluminal
  phase velocity above resonance), microwave heating of water.
- *Physics* (polarization current J, Ampère ε0ε∞ ∂E/∂t = ∇×H − J):
  - Drude: J̇ + γJ = ε0ωp² E. With J at half steps:
    J^{n+1/2} = [(1−γΔt/2)/(1+γΔt/2)] J^{n−1/2} + [ε0ωp²Δt/(1+γΔt/2)] E^n.
  - Debye: τJ̇ + J = ε0Δε Ė: J^{n+1} = k J^n + β (E^{n+1}−E^n)/Δt, k = (1−Δt/2τ)/(1+Δt/2τ),
    β = ε0ΔεΔt/τ/(1+Δt/2τ).
  - Lorentz: J̈ + 2δJ̇ + ω0²J = ε0Δεω0² Ė: J^{n+1} = αp J^n + βp J^{n−1} + γp (E^{n+1}−E^{n−1})/(2Δt),
    αp = (2−ω0²Δt²)/(1+δΔt), βp = (δΔt−1)/(δΔt+1), γp = ε0Δεω0²Δt²/(1+δΔt).
- *Algorithm*: 1 extra array per Drude/Debye pole, 2–3 per Lorentz pole, only in dispersive cells.
- *Effort*: M. *Check*: Drude lossless: transmission ≈ 0 for f < fp, plasma cutoff; skin depth δ = √(2/(ωμσ)) in
  the low-frequency Drude limit; ADE reproduces three-resonance Lorentz half-space reflection within 0.1 % (Taflove,
  quoted by ohmwork). Tidy3D: if ε∞ < 1, reduce S below √ε∞.
- *Sources*: https://ohmwork.dev/learn/em2/dispersive-media , https://eecs.wsu.edu/~schneidj/ufdtd/chap10.pdf ,
  https://github.com/john-b-schneider/uFDTD/blob/master/fdtd-dispersive-material.tex ,
  https://pmc.ncbi.nlm.nih.gov/articles/PMC2763393/ , https://www.flexcompute.com/tidy3d/learning-center/faq/

#### 12. Mirrors and lenses: parabolic reflector focusing, ellipse foci, GRIN/Luneburg lens
- *User*: preset shapes; source at focus produces a plane wave (parabola) or refocuses at the other focus (ellipse);
  painted graded index.
- *Physics*: geometric focal points; Luneburg n(r) = √(2 − (r/R)²).
- *Algorithm*: core + subpixel smoothing (item 16) to avoid staircase scatter.
- *Effort*: S. *Check*: focus within ±1–2 cells of the geometric focus for 3–5λ apertures at 15 cells/λ
  (tolerance is an estimate; diffraction shifts the focus slightly toward the mirror for small apertures).
- *Sources*: https://falstad.com/ripple/directions.html , https://github.com/SpaceEngineerSS/PhotonLab

#### 13. Photonic crystal band gap, defect cavity and waveguide bend
- *User*: lattice tool stamps rods (r/a, ε); plane-wave pulse in, transmission spectrum out showing the stop band;
  remove one rod for a cavity mode; remove a row for a guide with a 90° bend.
- *Physics/check*: square lattice of ε = 8.9 rods, r = 0.2a: TM gap ωa/2πc ≈ 0.32–0.44, gap–midgap 31.4 %
  (Joannopoulos et al.; PWE re-computation 0.3229–0.4433). No TE gap — toggle TMz/TEz to show it.
- *Algorithm*: 10×10 lattice at 16–20 cells/a ≈ 200×200 cells; transmission via flux monitor DFT; real time.
- *Effort*: M.
- *Sources*: http://ab-initio.mit.edu/book/photonic-crystals-book.pdf , https://math.mit.edu/~stevenj/18.369/twodim-figs.pdf ,
  https://bvial.info/code/notebooks/protis/ , https://planex2d.org/docs/examples/photonic-crystal.html

#### 14. WebGL2 GPU backend (fragment-shader ping-pong) for big grids
- *User*: "Resolution: High" switch appears when float render targets are available; 1024×1024 at 60 fps.
- *Algorithm*: state in RGBA32F textures (r = Ez, g/b = Hx/Hy or ψ terms), two passes per step (H then E),
  materials in an R8 texture of IDs indexing a uniform coefficient table; requires `EXT_color_buffer_float`
  (iOS fallback to half floats with rescaling, per the mysimulator write-up). In eframe/glow: create textures and
  FBOs in `CreationContext::gl`, run passes and draw inside an `egui_glow::CallbackFn` paint callback
  (`custom_3d_glow` example); restore GL state. wgpu path would use `egui_wgpu::CallbackTrait::prepare` to encode
  compute passes. Never read back per step (a WebGPU host round trip costs 3.5–4 ms; FluxCell).
- *Numbers*: mysimulator: CPU JS 100×100 at 30 fps, 200×200 at 8 fps → WebGL 400×400 at 60 fps; sishiya runs
  1280×800 cells in plain WebGL2; FluxCell's fused WebGPU kernel 610–700 Mcell-steps/s on an Intel integrated GPU.
- *Effort*: M (shader + plumbing), L with feature parity (CPML, probes via small readbacks every N frames).
- *Sources*: https://www.mysimulator.uk/blog/behind-the-sim-01-em-waves.html ,
  https://dev.to/sishiya/solving-wifi-waves-on-075-cm-cells-in-webgl2-fdtd-and-correcting-for-a-coarse-grid-1lmm ,
  https://doi.org/10.31223/x56z5t , https://github.com/emilk/egui/blob/main/examples/custom_3d_glow/src/main.rs ,
  https://github.com/emilk/egui/blob/main/crates/egui_demo_app/src/apps/custom3d_wgpu.rs ,
  https://docs.rs/egui/latest/egui/struct.PaintCallback.html

#### 15. TEz mode, surface plasmons, conductor currents
- *User*: TE toggle; Drude metal film supports a bound surface wave; arrows show in-plane E and current in
  conductors (Falstad TE applet shows current in grey conductors).
- *Physics*: Hz/Ex/Ey updates; SPP exists only for TE in this 2-D convention (E in plane), ε_metal < −ε_d.
- *Effort*: M. *Check*: SPP wavevector k_spp = k0√(εmεd/(εm+εd)).
- *Sources*: https://www.falstad.com/emwave1/ , https://github.com/SpaceEngineerSS/PhotonLab

#### 16. Subpixel smoothing toggle (staircase vs smoothed)
- *User*: a dielectric disk resonator; toggle smoothing; mode frequency jumps as the disk radius slider moves
  without smoothing, varies continuously with it.
- *Physics*: per-pixel tensor ε̃⁻¹ = P⟨ε⁻¹⟩ + (1−P)⟨ε⟩⁻¹, P = n̂n̂ᵀ (Farjadpour 2006); in 2-D TMz only Ez sees ε
  and it is tangential to in-plane interfaces → plain arithmetic mean ⟨ε⟩ is correct for TMz; TEz needs the tensor.
  Restores second-order convergence except at sharp corners.
- *Algorithm*: one-time preprocessing per geometry edit (supersample each pixel 4×4).
- *Effort*: M. *Check*: convergence order ≈ 2 with smoothing vs ≈ 1 without (resolution doubling test).
- *Sources*: https://math.mit.edu/~stevenj/papers/FarjadpourRo06.pdf , https://doi.org/10.1364/ol.34.002778 ,
  https://math.mit.edu/~stevenj/papers/KottkeFa08.pdf

#### 17. Moving sources: Doppler and Cherenkov
- *User*: drag a speed slider; below c/n the waves bunch (Doppler); above, a Mach cone appears.
- *Physics*: J = −qv δ(x − vt); cone cosθ = 1/(nβ). Meep's example uses n = 1.5, v = 0.7 (nβ = 1.05 ⇒ θ ≈ 17.8°).
  Interpolate the source between cells (bilinear "restriction"); pixel-jumping produces counter-propagating
  artefacts (Meep paper Fig. 5).
- *Effort*: S. *Sources*: https://github.com/NanoComp/meep/blob/master/python/examples/cherenkov-radiation.py ,
  http://ab-initio.mit.edu/~oskooi/papers/Oskooi10.pdf , https://arxiv.org/pdf/0905.2831

#### 18. Time reversal ("un-ring the bell")
- *User*: pulse from a hidden source scatters off random rods; press "reverse": the recorded boundary signals are
  replayed backwards and the wave refocuses on the source.
- *Physics*: lossless FDTD is time-reversible: negate H (or swap update order and sign of Δt); with loss, flip σ's
  sign (compensates loss but is unstable for strong conductors). Alternative: record Ez on a closed contour, play
  E(T−t) as soft sources.
- *Algorithm*: keep two full snapshots or record contour (L × T floats, e.g. 1000 × 4000 = 16 MB f32 — trim T).
- *Effort*: S (full reversal by negating H), M (contour replay).
- *Sources*: https://doi.org/10.1109/75.248513 , http://www.cs.man.ac.uk/~fumie/tmp/TRFDTD.pdf ,
  https://royalsocietypublishing.org/rsta/article/374/2069/20150156/66013/From-Loschmidt-daemons-to-time-reversed

#### 19. 2-D scattering width / radar cross-section with NTFF
- *User*: TF/SF box around a painted object; polar bistatic scattering width; compare PEC cylinder with the
  analytic series.
- *Physics*: item 6 NTFF; time-domain 2-D version (Luebbers 1992) yields wideband results by FFT.
- *Effort*: M. *Sources*: https://doi.org/10.1109/8.155753 , https://eecs.wsu.edu/~schneidj/ufdtd/chap14.pdf

#### 20. Lossy walls and coarse grids done honestly (WiFi-in-a-flat preset)
- *User*: floor plan; router; walls of concrete/drywall/glass; coverage map in dB.
- *Physics*: ITU-R P.2040 εr, σ; at 5 GHz a 0.75 cm grid has only ~3 cells/λ in glass, so wall loss came out
  14.4 dB vs ~3 dB analytic; sishiya fixes by bisecting effective (εr, σ) per material until a 1-D strip test
  matches analytic slab transmission, and labels it "grid correction".
- *Effort*: M. *Check*: their corrected concrete 23.01 dB at 5.2 GHz (18 cm) vs analytic 23.0 dB.
- *Sources*: https://dev.to/sishiya/solving-wifi-waves-on-075-cm-cells-in-webgl2-fdtd-and-correcting-for-a-coarse-grid-1lmm ,
  https://github.com/RizgarOzan/wavebench , https://jasmcole.com/2024/10/18/a-decade-of-wifi/

#### 21. Rayon/web-worker CPU parallelism
- *User*: invisible; faster sandbox on 2+ cores.
- *Algorithm*: split rows into 2 bands with a barrier between H and E passes. On wasm: `wasm-bindgen-rayon`
  needs nightly, `+atomics,+bulk-memory`, `build-std`, `--target web`, and COOP/COEP headers
  (`Cross-Origin-Embedder-Policy: require-corp`, `Cross-Origin-Opener-Policy: same-origin`); the main thread must not
  block, so the solver lives in a worker. Expect <2× on 2 cores (memory bound). SIMD128 (`-C target-feature=+simd128`,
  universally supported since 2021) typically gives 2–3× on element-wise f32 loops by autovectorisation.
- *Effort*: M (worker + SharedArrayBuffer + Trunk/nginx headers). Do SIMD first (S).
- *Sources*: https://github.com/RReverser/wasm-bindgen-rayon , https://web.dev/articles/webassembly-threads ,
  https://v8.dev/features/simd ,
  https://www.webassembly-wasm.com/webassembly-core-concepts-browser-runtime/wasm-simd-vectorized-computation/autovectorizing-loops-for-wasm-simd/ ,
  https://github.com/andeplane/fem-lab/blob/main/docs/research/02-webgpu-wasm-numerics.md

---------------------------------------------------------------------------------------------------
### AMBITIOUS
---------------------------------------------------------------------------------------------------

#### 22. Negative-index (metamaterial) slab, causally
- *User*: Drude ε and Drude μ slab tuned to n = −1 at f0; point source on one side; refocusing inside and behind
  the slab; pulse view shows the causal build-up and the narrowband nature.
- *Physics*: εr(ω) = 1 − ωp²/(ω(ω − jγ)), same for μr with magnetic current M; n = −1 when ωp = √2·ω0 (lossless);
  Cummer used ωp = √2·2π·10¹⁰ s⁻¹ at 10 GHz, loss 10⁷ s⁻¹, Δx = λ/92, 10⁵ steps. Nondispersive DNG is non-causal;
  "perfect lens" is only for lossless ε = μ = −1, and the grid's discrete dispersion detunes it (Chen et al. 2005).
- *Algorithm*: two ADE fields; long runs (~10³ periods) → precompute or GPU; teach with a pulsed short version.
- *Effort*: L. *Sources*: https://journals.aps.org/pre/abstract/10.1103/PhysRevE.64.056625 ,
  https://people.ee.duke.edu/%7Ecummer/reprints/028_Cummer03_APL_PerfectLensSimulations.pdf ,
  https://doi.org/10.1364/opex.13.010840 , https://doi.org/10.1109/tmtt.2005.845188

#### 23. Body-of-revolution FDTD for real antennas (monopole, horn, dipole impedance)
- *User*: draw a half cross-section (ρ, z); choose m (m = 0 for a dipole fed axially, m = 1 for plane-wave/horn
  feeds); get the 3-D pattern and Z_in at 2-D cost.
- *Physics*: fields ∝ cos mφ / sin mφ; six components on a 2-D (ρ, z) grid with ±m H/(rΔρ) terms (Hadi et al.).
  Courant must shrink near the axis for |m| > 1: Meep uses S ≈ min[0.5, 1/(|m|+0.5)] or zeros fields within |m|
  pixels of the axis.
- *Algorithm*: e.g. 200×400 cells ≈ 80 k cells × 6 components: real time on CPU.
- *Effort*: L. *Check*: half-wave dipole Z ≈ 73 + j42.5 Ω (thin-wire limit; NEC-3 gives 72.2 Ω near resonance in
  the Uppsala thin-wire paper).
- *Sources*: https://ieeexplore.ieee.org/document/7731391 , https://doi.org/10.1109/tap.2016.2633069 ,
  https://www.mdpi.com/2079-9292/13/23/4814 , https://meep.readthedocs.io/en/latest/Python%5FTutorials/Cylindrical%5FCoordinates/ ,
  https://meep.readthedocs.io/en/stable/Python_User_Interface/

#### 24. Small 3-D FDTD (64³–96³) dipole/patch with NTFF to the 3-D pattern
- *User*: pick dipole, loop or patch; run ~1–3 s; the Antennas tab's 3-D painter shows the FDTD pattern next to
  the analytic one.
- *Physics*: 3-D Yee, S ≤ 1/√3; 3-D NTFF: E_θ = jk e^{−jkr}/(4πr)(ηN_θ + L_φ), E_φ = jk e^{−jkr}/(4πr)(ηN_φ − L_θ)
  with N, L = ∯ J_s, M_s e^{jk r'·r̂} dS'. Lumped port: resistor + voltage source in one Ez edge (openEMS warns it
  only suits small two-conductor feeds).
- *Algorithm*: 96³ ≈ 0.9 M cells × 6 fields f32 = 21 MB; ~2000 steps ≈ 1.8 G updates ≈ 10–20 s on one wasm core
  (estimate from WaveBench throughput) → run in a worker with a progress bar, or GPU.
- *Effort*: L. *Sources*: https://arxiv.org/pdf/1311.0854 , https://eecs.wsu.edu/~schneidj/ufdtd/chap9.pdf ,
  https://docs.openems.de/en/stable/concepts/ports.html ,
  https://docs.openems.de/en/stable/python/openEMS/Tutorials/Simple_Patch_Antenna.html

#### 25. Thin-wire antennas and feeds in FDTD
- *User*: wire tool (radius a ≪ Δ) in 3-D/BOR; Z_in(f) curve vs MoM.
- *Physics*: Umashankar–Taflove: near-wire H_φ, E_ρ ∝ 1/ρ; modify the looping-H and radial-E coefficients by
  κ(a,Δ) ~ ln(Δ/a) factors ("modified assigned material parameters"); Holland-type wire equations
  C ∂V/∂t = −∂I/∂ξ, L ∂I/∂t = E_ξ − ∂V/∂ξ, L = (μ/2π) ln((r0+a)/(2a)). Delta-gap feed: voltage across one cell;
  one-cell gap error depends on Δ (Watanabe & Taki give an infinitesimal-gap model). Current from ∮H·dl round the gap.
- *Effort*: L. *Check*: Z(λ/2 dipole) ≈ 73 + j42.5 Ω; "basic FDTD gives results ... independent of the wire radius"
  (Railton) — show this failure on purpose.
- *Sources*: https://ucalgary.scholaris.ca/server/api/core/bitstreams/dce93172-268c-45d9-8851-4331ef54cce1/content ,
  https://uu.diva-portal.org/smash/get/diva2:108223/FULLTEXT01.pdf , https://doi.org/10.1109/tap.2004.835126 ,
  https://doi.org/10.1109/75.663515 ,
  https://onlinelibrary.wiley.com/doi/10.1002/(SICI)1098-2760(19990520)21:4%3C261::AID-MOP8%3E3.0.CO;2-K

#### 26. FDFD steady-state view ("skip the transient")
- *User*: a "CW steady state" button solves the same painted scene at one frequency instantly; good for
  high-Q cavities where FDTD would ring for Q periods.
- *Physics*: (−∇·(1/μ)∇ − ω²ε)Ez = jωJz with SC-PML; 5-point sparse matrix.
- *Algorithm*: sparse LU of 40 k unknowns takes ~0.04–0.8 s in Python/scipy (pyoptics); in wasm use a banded or
  nested-dissection LU or an iterative solver (BiCGSTAB + ILU) for ≤ 250×250. Not real time but interactive.
- *Effort*: L. *Sources*: https://aeberspaecher.github.io/pyoptics/notebooks/230_fdfd_basics.html ,
  https://github.com/fancompute/ceviche/

#### 27. TLM mode ("Huygens on a mesh")
- *User*: switch the sandbox to TLM and watch pulses scatter node to node with the ½, −½ rule.
- *Physics*: 2-D shunt node: incident 1 V → reflected −½ back, ½ to each other port; connect step swaps pulses with
  neighbours; stubs add permittivity/loss. Equivalent to FDTD at its stability limit (Simons & Bridges 1991);
  2-D TLM wave speed is c/√2 of the link-line speed.
- *Effort*: M. *Sources*: https://vtechworks.lib.vt.edu/server/api/core/bitstreams/e1948a64-08b7-4892-89d1-4358da7c4ff8/content ,
  https://doi.org/10.1109/22.102983 , https://mediatum.ub.tum.de/node?id=601502

## 3. Niche and unusual ideas

1. **Discrete-cavity exact test as a lesson.** Show students that the grid has its own exact eigenfrequencies:
   sin(ωΔt/2)/(cΔt) = sqrt(Σ sin²(mπΔ/2a)/Δ²). Plot grid vs continuum f_mn; error grows ~ (1/Nλ)². Effort S.
   Source: https://eecs.wsu.edu/~schneidj/ufdtd/chap7.pdf
2. **Live Courant blow-up.** Slider allows S up to 0.8 in 2-D; above 1/√2 a checkerboard at the Nyquist wavenumber
   grows exponentially (the PNGine wave sample suggests exactly this exercise). Clamp and reset button. Effort S.
   Source: https://hugodaniel.com/pages/pngine/docs/samples/wave-simulation/
3. **"Birth of radiation" timeline.** Mark ωt on a dial: no reconnection until ωt_c ≈ 0.8; loops formed between
   ωt_c and 1 die away; only loops formed in 1 < ωt < π/2 escape (Lekner). Effort S on top of item 5.
   Source: https://cloudflare.iopscience.iop.org/article/10.1088/1361-6404/aafee9/pdf
4. **GPR B-scan builder (gprMax-style).** Move a TEz source/receiver pair along the surface over a buried pipe;
   stack traces into a B-scan showing the diffraction hyperbola; Debye soil. Teaches time-of-flight and why GPR
   images look like hyperbolas. Effort M. Source: https://docs.gprmax.com/en/latest/inc_README.html
5. **Ripple-tank trick explained.** Falstad's Java ripple tank does not use a plain leapfrog: it rotates each
   cell's (value, quadrature) pair about the neighbour average by a fixed angle per step, with per-medium angles —
   a phasor-rotation integrator. And Falstad's EM applets step the vector potential Az with a damping sponge and
   a periodic smoothing filter. Offer a "what other simulators do" panel comparing those, PhET's lattice
   (wave speed 0.5, Mur-like edges) and true Yee. Effort S.
   Sources: https://hao.falstad.com/ripple-java/Ripple.java , https://hao.falstad.com/emwave2-java/EMWave2.java ,
   https://github.com/phetsims/scenery-phet/blob/main/js/Lattice.ts
6. **Coarse-grid honesty meter.** PhotonLab shows a warning when cells per local wavelength drop too low; extend it
   with the dispersion formula to print the expected phase error per wavelength travelled (e.g. 1.12°/λ at 20
   cells/λ, S = 0.5). Effort S. Sources: https://github.com/SpaceEngineerSS/PhotonLab ,
   https://eecs.wsu.edu/~schneidj/ufdtd/chap7.pdf
7. **Superluminal phase, subluminal front.** Lorentz medium above resonance: phase velocity > c while the pulse
   front never outruns the vacuum front (Falstad "Dispersion 3"). Overlay a vacuum light-cone line. Effort S after
   ADE. Source: https://falstad.com/emwave2/directions.html
8. **Equivalence-principle box.** Draw the NTFF contour, then "zero the inside and keep only J, M on the box": run a
   second simulation driven only by the recorded surface currents and show the outside is identical while the
   inside is null. Effort M. Source: https://eecs.wsu.edu/~schneidj/ufdtd/chap14.pdf
9. **Hear the cavity.** Map probe signal (scaled so the fundamental is ~440 Hz) to WebAudio; different cavity shapes
   "sound" different; Q becomes audible decay. Effort S (unverified: no source tried this for EM; idea only).
10. **Kerr nonlinearity / harmonic generation.** WebFDTD's D = εE + χ³|E|²E toggle; a strong pulse self-steepens
   and a third harmonic appears in the spectrum. Keep χ³ small for stability. Effort M.
   Source: https://engtool.net/RSoft-Photonics/fullwave/
11. **Anisotropic PML failure gallery.** Show Tidy3D's documented divergence causes: a structure entering the PML at
   an angle, dispersive material in the PML, evanescent sources too close. Effort S.
   Source: https://www.flexcompute.com/tidy3d/learning-center/faq/
12. **Moving mirror Doppler.** Falstad ripple tank's moving wall reflects up-shifted waves when approaching. In FDTD
   move a PEC column one cell every k steps and measure reflected frequency by FFT. Effort S.
   Source: https://falstad.com/ripple/directions.html

## 4. Existing tools worth studying

| Name | URL | Licence | Does well | Lacks / weak | Borrow |
|---|---|---|---|---|---|
| Understanding the FDTD Method (Schneider), book + C code | https://eecs.wsu.edu/~schneidj/ufdtd/ , https://github.com/john-b-schneider/uFDTD | CC BY-SA 4.0 | Clear 1-D→3-D derivations, TF/SF, ADE, PML, NTFF, exact grid R/T; all in normalised (S, Nλ) units | Plain C, no GUI | Update forms, Ricker, test values (port, keep attribution; SA applies to text) |
| Meep | https://meep.readthedocs.io/en/stable/ | GPL | Subpixel smoothing, harminv, cylindrical m, Cherenkov example, docs | Heavy C++/Python, offline | Units, harminv idea, test numbers (do not copy code into MIT/Apache app) |
| openEMS | https://docs.openems.de/en/stable/intro.html | GPL-3 (CSXCAD LGPL-3) | EC-FDTD, graded/cylindrical meshes, lumped ports, NF2FF, patch tutorial | Scripted, no live view | Port/S11 workflow (uf_ref/uf_inc), end criterion −40 dB |
| ems (Rust, clean-room openEMS) | https://github.com/KarpelesLab/ems | MIT | Pure Rust FDTD: CPML, Drude/Lorentz/Debye, Mur, cylindrical, ports | Early; CPU only | Readable Rust CPML API and defaults (m = 3, 8 cells) |
| gprMax | https://docs.gprmax.com/en/latest/inc_README.html | GPL-3 | Debye soils, fractal media, subgrids, GPU/Metal, B-scans | No GUI by design | GPR scenario and materials |
| flaport/fdtd | https://github.com/flaport/fdtd | MIT | Small readable 3-D Python FDTD, Courant defaults 1/√D | Slow, basic | Object/detector API shape |
| fdtd-z | https://github.com/spinsphotonics/fdtdz | MIT | Systolic "diamond" GPU scheme, ~100× Meep | Dielectric only, no loss/dispersion, no x-y PML | Lesson: bandwidth limits everything |
| Tidy3D docs | https://www.flexcompute.com/tidy3d/learning-center/faq/ | proprietary solver (docs public) | Practical rules: ≥10–20 steps/λ, PML vs absorber, divergence checklist, TF/SF API | Cloud-only | Error checklist text, UX of sources |
| PhotonLab | https://github.com/SpaceEngineerSS/PhotonLab | MIT | Rust→wasm 2-D FDTD in a worker, CPML, TF/SF, Drude, drawing tools, start-up benchmark picks grid size, validation page | React front end | Closest analogue to Wavelab; port ideas and test list |
| WaveBench | https://github.com/RizgarOzan/wavebench | (licence not checked) | WebGL2 RGBA32F + 2 KB wasm kernel; published MC/s benchmarks and physics tests | Fixed grid, split PML | Benchmark table, test list |
| taser-em | https://github.com/nsjvidana/taser-em | Apache-2.0 | Rust 1/2/3-D GPU FDTD (UPML, smoothing) via shaders | Very new | Rust GPU kernel structure |
| photonoxide | https://github.com/tachsin/photonoxide | Apache-2.0 | Pure Rust FDFD + FDTD, CPML, smoothing, wgpu kernel, validation report | Photonics-oriented | FDFD in Rust (item 26) |
| sims (sims-field) | https://github.com/v0l/sims | MIT | Rust Yee FDTD with CPML, lumped ports, Debye, NTFF, wgpu harness | Tiny project | NTFF/port code |
| bijli | https://github.com/MacCracken/bijli | GPL-3.0-only | Rust 1/2/3-D FDTD, CPML, NF2FF | GPL | Do not copy |
| Falstad Ripple Tank | https://www.falstad.com/ripple/ , https://github.com/pfalstad/ripplegl-ts | GPL-2+ | Presets, draw walls/media, probes, 3-D view, Doppler, phased arrays | Scalar waves, nonphysical damping | Preset list and UX |
| Falstad EM applets (TM/TE, antenna) | https://www.falstad.com/emwave2/ , https://www.falstad.com/emwave1/ , https://www.falstad.com/antenna/ | GPL (source on site) | Huge preset catalogue incl. skin effect, resonant media, cavities, waveguides | Vector-potential scheme with filter; not quantitative | Preset ideas |
| PhET Wave Interference | https://github.com/phetsims/wave-interference/ | sim code GPL-3, common code MIT | Polished pedagogy, slits, FFT diffraction screen | Scalar lattice, artificial aperture rescaling | Pedagogical flow |
| webgl-fdtd (Drysdale) | https://github.com/timdrysdale/webgl-fdtd | (not checked) | FDTD on Evan Wallace's WebGL water renderer | Old WebGL1 | Pretty 3-D height-field view |
| RobinKa maxwell-simulation | https://github.com/RobinKa/maxwell-simulation | (not checked) | WebGL kernels, readable TS | — | Shader layout |
| WebFDTD (engtool) | https://engtool.net/RSoft-Photonics/fullwave/ | proprietary web app | WebGPU 2-D with TF/SF, dispersive poles, Kerr, S-params | — | Feature checklist |
| ceviche | https://github.com/fancompute/ceviche/ | (MIT, unverified) | Compact FDFD/FDTD in numpy, autograd | Python | FDFD operator construction |
| Taflove & Hagness, Computational Electrodynamics (3rd ed.) | (book; cited by ems docs) | commercial | Reference for CPML grading, ADE, NTFF | — | Formulas |

## 5. Pitfalls

Numerical
- **Courant**: S ≤ 1/√D in vacuum; dispersive media with ε∞ < 1 need S < √ε∞·(1/√D) (Tidy3D). BOR with |m| > 1 needs
  S ≈ 1/(|m|+0.5) or axis zeroing (Meep).
- **Resolution**: ≥ 10 cells per *material* wavelength minimum, ≥ 20 for quantitative work (Tidy3D, Meep says ≥ 8).
  The coarse-grid WiFi case (3 cells/λ in glass) gave 11 dB of fake wall loss.
- **Staircasing** degrades FDTD to first order at slanted interfaces; smoothing restores second order (not at sharp
  corners). A geometry slider without smoothing makes results jump.
- **Gaussian sources have DC**: they leave static charge in the grid; use Ricker or modulated Gaussian (Schneider ch. 5).
  Hard sources reflect (they act as PEC once the waveform ends); use soft/additive sources or TF/SF.
- **PML** fails for evanescent and very slow fields unless κ > 1 and α > 0 (CFS); structures entering the PML must
  be translation-invariant; dispersive media inside PML can diverge (Tidy3D). Place sources ≥ a few cells away.
- **Point sources in 2-D** are line currents: fields fall as 1/√r and 2-D patterns differ from 3-D ones; label it.
- **NTFF**: E and H are staggered in space and time; average H spatially and apply e^{−jωΔt/2} phase correction,
  otherwise patterns are slightly wrong (Schneider ch. 14).
- **Spectra**: divide by the source spectrum only where it is strong; FFT resolution needs long runs; use harmonic
  inversion for Q; harminv can miss modes orthogonal to the source or report spurious peaks (Meep intro).
- **Negative index**: nondispersive DNG is non-causal; the grid's discrete dispersion detunes ε = μ = −1, so "perfect
  lenses" never focus perfectly in FDTD (Chen et al.).
- **Time reversal** with flipped σ is unstable for strong conductors.
- **f32** is fine for fields; accumulate DFTs and energies in f64.

Physics-teaching mistakes seen in other sims
- Nonphysical damping sponges and smoothing filters (Falstad EM applet) and artificially rescaled apertures (PhET
  diffraction screen) — fine for intuition, but Wavelab's rule is "physically correct or labelled". Label any sponge.
- Showing ripples on a scalar lattice and calling them EM waves: say which component is drawn (TMz Ez).
- Phase velocity vs group velocity: in Lorentz media show both.

Performance
- FDTD is memory-bound: fuse the H and E loops per row band; keep coefficients as a u8 material ID + LUT in cache;
  avoid per-cell branches (paint PEC as Cb = 0, Ca = 0 instead of `if`).
- Rayon on wasm requires nightly + atomics + COOP/COEP headers; without cross-origin isolation SharedArrayBuffer is
  unavailable. Ship a single-thread build as the default and detect threads at runtime (wasm-feature-detect).
- WebGL2 float render targets need `EXT_color_buffer_float`; some mobile Safari versions need half-float fallback.
  GPU→CPU readback per step kills frame rate (3.5–4 ms per round trip in WebGPU); read probes every N frames.
- Texture upload of a 1000×1000 RGBA8 image each frame is 4 MB — fine on desktop, slow on phones; render on GPU if
  the solver is on GPU.

UX
- Flicker: fine moving stripes can violate WCAG flash limits; sishiya measured and kept flashing area < 6 %.
- Start-up auto benchmark to choose grid size (PhotonLab) avoids stalls on phones.
- Provide "pause while drawing" (Falstad Ctrl-draw) so painting doesn't spray waves.

Realistic budgets (estimates, derived from cited measurements)
| Platform | Measured basis | Practical interactive grid (2-D TMz + CPML) |
|---|---|---|
| wasm, 1 core, desktop | WaveBench wasm kernel 160–180 Mcell-updates/s (Node) | 256×256 at ~30 steps/frame or 400×300 at ~15 steps/frame, 60 fps |
| wasm, 2 cores (rayon) | memory-bound, expect ~1.5–1.8× (unverified) | 400×400 at ~15 steps/frame |
| wasm, phone | assume 1/3 desktop (unverified) | 192×192, or 30 fps |
| plain JS (naive) | mysimulator: 100×100 at 30 fps, 200×200 at 8 fps | avoid |
| WebGL2 fragment shader | mysimulator 400×400 @ 60 fps; sishiya 1280×800 grid | 512²–1024², many steps/frame |
| WebGPU compute | FluxCell 610–700 Mcell-steps/s on integrated GPU (shallow water, heavier kernel than Yee) | 1024² at ~10 steps/frame |
| 3-D CPU 96³ | same per-cell rate ÷ ~2 (6 fields) | ~10–20 s per run → worker + progress bar |

## 6. Sources

Books, chapters, lecture notes
- https://eecs.wsu.edu/~schneidj/ufdtd/ — Schneider book home: licence CC BY-SA 4.0, chapter list, citation.
- https://eecs.wsu.edu/~schneidj/ufdtd/ufdtd.pdf — full book TOC (TF/SF in 2-D and 3-D).
- https://github.com/john-b-schneider/uFDTD — LaTeX sources, licence.
- https://eecs.wsu.edu/~schneidj/ufdtd/chap3.pdf — read in full: 1-D Yee, Courant number, hard source, PMC/PEC ends.
- https://eecs.wsu.edu/~schneidj/ufdtd/chap5.pdf — Ricker wavelet, harmonic sources in (S, Nλ), DFT index mapping.
- https://eecs.wsu.edu/~schneidj/ufdtd/chap7.pdf — FDTD dispersion relation, phase-speed numbers, magic time step.
- https://eecs.wsu.edu/~schneidj/ufdtd/chap10.pdf — dispersive materials (ADE steps).
- https://github.com/john-b-schneider/uFDTD/blob/master/fdtd-dispersive-material.tex — Debye and Drude ADE updates.
- https://eecs.wsu.edu/~schneidj/ufdtd/chap11.pdf — PML/CPML recursive Ψ update.
- https://eecs.wsu.edu/~schneidj/ufdtd/chap14.pdf — 2-D NTFF formulas, staggering corrections.
- https://eecs.wsu.edu/~schneidj/ufdtd/Code/Chap8/ricker.c — Ricker source code in (time, location) form.
- https://eecs.wsu.edu/~schneidj/journal-papers/perfect-tfsf.pdf — nearly perfect TF/SF boundary.
- https://www.lmn.pub.ro/~daniel/ElectromagneticModelingDoctoral/Books/FIT-FDM/Schneider,%202012%20FDTD.pdf — older edition, Ricker.
- https://ohmwork.dev/learn/em2/uniaxial-convolutional-pml — read in full: UPML tensor, CFS stretch, CPML coefficients, measured dB.
- https://ohmwork.dev/learn/em2/dispersive-media — Debye/Lorentz/Drude ADE coefficients.
- https://www.beamz.tech/docs/theory/cpml/ — CPML recurrence and grading.
- https://www.ece.mcmaster.ca/faculty/bakr/ECE757/PMLlecture_Berenger.pdf — Berenger lecture: CPML derivation.
- https://docs.rs/ems/latest/ems/fdtd/struct.Cpml.html — CPML defaults (σmax formula, m = 3).
- https://webs.um.es/jmz/AmpElectroMag/bibliografia/Orfanidis/ch14.pdf — Orfanidis: dipole field lines contour formula.
- https://web.mit.edu/viz/soft/visualizations/tealsim/downloads/TEAL_Physics_Math.pdf — TEAL dipole flux function.
- https://phy.ntnu.edu.tw/~changmc/Teach/CE/latex/20.pdf — field-line function W for dipole.
- https://web.ics.purdue.edu/~pbermel/ece595/Lectures/ECE%20595%20-%20Lecture%2036.pdf — Meep ring harminv output.
- https://nanohub.org/courses/NPM/f2016/asset/14707 — explanation of harminv Q values.
- http://ab-initio.mit.edu/book/photonic-crystals-book.pdf — Joannopoulos: TM gap 31.4 %.
- https://math.mit.edu/~stevenj/18.369/twodim-figs.pdf — gap 0.32–0.44.
- https://bvial.info/code/notebooks/protis/ — PWE gap 0.3229–0.4433.
- https://planex2d.org/docs/examples/photonic-crystal.html — FEM gap check 0.3224–0.4425.
- https://web.stanford.edu/group/fan/publication/Joannopoulos_nature_386_143_97.pdf — alumina rod crystal.
- https://vtechworks.lib.vt.edu/server/api/core/bitstreams/e1948a64-08b7-4892-89d1-4358da7c4ff8/content — TLM node scatter/connect.
- https://mediatum.ub.tum.de/node?id=601502 — TLM foundations thesis.
- https://resources.system-analysis.cadence.com/blog/msa2021-using-the-transmission-line-matrix-method-to-solve-electromagnetic-problems — TLM overview.
- https://www.oreilly.com/library/view/numerical-analysis-in/9781118614006/Text/05_chapter1.xhtml — TLM book chapter stub.
- https://ucalgary.scholaris.ca/server/api/core/bitstreams/dce93172-268c-45d9-8851-4331ef54cce1/content — thin-wire models thesis.
- https://uu.diva-portal.org/smash/get/diva2:108223/FULLTEXT01.pdf — arbitrary thin wires, dipole Z.
- https://pure.manchester.ac.uk/ws/portalfiles/portal/54592373/FULL_TEXT.PDF — Mur first-order ABC derivation.
- https://home.cc.umanitoba.ca/~lovetrij/cECE4390/Notes/Mur,%20G.%20-%20Absorbing%20BCs%20for%20the%20Finite-Difference%20Approximation%20of%20the%20TD%20EM%20Eqs.%20-%201981pdf.pdf — Mur 1981.
- https://journals.riverpublishers.com/index.php/ACES/article/download/15955/12975/48193 — second-order Mur performance vs angle.

Papers
- https://onlinelibrary.wiley.com/doi/10.1002/1098-2760(20001205)27:5%3C334::AID-MOP14%3E3.0.CO;2-A — Roden & Gedney CPML.
- https://doi.org/10.1109/8.155753 — Luebbers 2-D time-domain NTFF.
- https://doi.org/10.1109/8.81453 — Luebbers 3-D time-domain NTFF.
- https://onlinelibrary.wiley.com/doi/10.1002/1098-2760(20001220)27:6%3C427::AID-MOP18%3E3.0.CO;2-9 — 2-D TD NTFF.
- https://doi.org/10.1109/8.650077 — fields exterior to 2-D FDTD space.
- https://arxiv.org/pdf/1311.0854 — NTFF formulas (N, L, E_θ, E_φ).
- https://math.mit.edu/~stevenj/papers/FarjadpourRo06.pdf — subpixel smoothing tensor.
- https://doi.org/10.1364/ol.34.002778 and https://math.mit.edu/~stevenj/papers/OskooiKo09.pdf — anisotropic smoothing.
- https://math.mit.edu/~stevenj/papers/KottkeFa08.pdf — perturbation theory for smoothing.
- https://doi.org/10.1364/ol.31.002972 — Farjadpour abstract.
- https://doi.org/10.1109/tap.2004.835126 — Railton thin wires, delta-gap feed.
- https://doi.org/10.1109/75.663515 — improved feed-gap model.
- https://ieeexplore.ieee.org/document/999136 — improved thin-wire model.
- https://onlinelibrary.wiley.com/doi/10.1002/(SICI)1098-2760(19990520)21:4%3C261::AID-MOP8%3E3.0.CO;2-K — accurate thin-wire dipoles.
- https://doi.org/10.1109/tap.2016.2633069 — BOR-FDTD dispersion/stability.
- https://ieeexplore.ieee.org/document/7731391 — BOR-FDTD update equations.
- https://www.mdpi.com/2079-9292/13/23/4814 — BOR-FDTD horn modeling.
- https://doi.org/10.1109/secon.2002.995588 — extended BOR-FDTD.
- https://doi.org/10.1109/22.102983 — TLM/FDTD equivalence.
- https://doi.org/10.1109/aps.1997.630102 , https://onlinelibrary.wiley.com/doi/10.1002/(SICI)1098-2760(19970620)15:3%3C158::AID-MOP11%3E3.0.CO;2-3 , https://doi.org/10.1121/1.419176 , https://ieeexplore.ieee.org/iel3/4810/13419/00615304.pdf — PSTD: 2 cells/λ vs 8–16 for FDTD.
- https://dl.acm.org/doi/10.1006/jcph.2002.7118 , https://doi.org/10.3970/cmes.2004.005.395 , https://doi.org/10.1109/ursi-emts.2010.5637389 , https://doi.org/10.1109/iceaa.2014.6903911 — DGTD.
- https://journals.aps.org/pre/abstract/10.1103/PhysRevE.64.056625 — DNG FDTD, causality, perfect lens limits.
- https://people.ee.duke.edu/%7Ecummer/reprints/028_Cummer03_APL_PerfectLensSimulations.pdf — n = −1 Drude parameters.
- https://doi.org/10.1364/opex.13.010840 — FDTD perfect-lens limitation.
- https://doi.org/10.1109/tmtt.2005.845188 — Drude DNG FDTD rationale.
- https://repository.upenn.edu/cgi/viewcontent.cgi?article=1233&context=ese_papers — ENG/MNG tunnelling FDTD.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC2763393/ and https://collections.lib.utah.edu/dl_files/d4/7b/d47b56f511442f71444e2b3cd9d5e3ec3d910df9.pdf — ADE scattered-field.
- https://www.mdpi.com/2079-4991/13/7/1180 — HIE-FDTD dispersive.
- https://doi.org/10.1109/75.248513 — time reversal in FDTD.
- http://www.cs.man.ac.uk/~fumie/tmp/TRFDTD.pdf — TR-FDTD with loss compensation.
- https://doi.org/10.1109/actea.2009.5227872 — TR in reverberation chambers.
- https://royalsocietypublishing.org/rsta/article/374/2069/20150156/66013/From-Loschmidt-daemons-to-time-reversed — Fink, TR physics.
- https://cloudflare.iopscience.iop.org/article/10.1088/1361-6404/aafee9/pdf — Lekner, birth of radiation.
- https://arxiv.org/pdf/0905.2831 — Cherenkov in photonic crystals, FDTD moving source.
- http://ab-initio.mit.edu/~oskooi/papers/Oskooi10.pdf , https://math.mit.edu/~stevenj/papers/OskooiRo10.pdf — Meep paper (Cherenkov, interpolated sources).
- https://doi.org/10.31223/x56z5t — FluxCell WebGPU throughput and readback cost.

Codes, docs, demos
- https://meep.readthedocs.io/en/stable/ , https://meep.readthedocs.io/en/stable/Introduction/ , https://meep.readthedocs.io/en/stable/FAQ/ , https://meep.readthedocs.io/en/stable/Python_User_Interface/ , https://meep.readthedocs.io/en/latest/Python%5FTutorials/Cylindrical%5FCoordinates/ — Meep licence, units, Courant 0.5, harminv, resolution rule, cylindrical m.
- https://github.com/NanoComp/meep/blob/master/python/examples/ring.py , https://github.com/NanoComp/meep/blob/master/tests/ring-ll.cpp , https://github.com/NanoComp/meep/blob/master/python/examples/cherenkov-radiation.py — reference values and examples.
- https://docs.openems.de/en/stable/intro.html , https://docs.openems.de/en/stable/concepts/ports.html , https://docs.openems.de/en/stable/python/openEMS/Tutorials/Simple_Patch_Antenna.html — openEMS features, licence, ports, S11, NF2FF.
- https://docs.gprmax.com/en/latest/faqs.html , https://docs.gprmax.com/en/latest/inc_README.html , https://docs.gprmax.com/en/latest/accelerators.html — gprMax.
- https://github.com/flaport/fdtd , https://fdtd.readthedocs.io/en/latest/fdtd.html , https://fdtd.readthedocs.io/en/latest/examples/00-quick-start.html — flaport fdtd.
- https://github.com/spinsphotonics/fdtdz , https://deepwiki.com/spinsphotonics/fdtdz/4.1-systolic-update-scheme , https://pypi.org/project/fdtdz/ — fdtd-z.
- https://www.flexcompute.com/tidy3d/learning-center/faq/ , https://docs.flexcompute.com/projects/tidy3d/en/stable/faq/docs/faq/how-do-i-avoid-reflections-from-the-simulation-edges.html , https://docs.flexcompute.com/projects/tidy3d/en/stable/api/_autosummary/tidy3d.Simulation.html , https://www.flexcompute.com/tidy3d/examples/notebooks/AutoGrid/ — Tidy3D rules.
- https://github.com/SpaceEngineerSS/PhotonLab — read in full: Rust/wasm 2-D FDTD app.
- https://github.com/RizgarOzan/wavebench — WebGL2 + wasm TMz benchmarks and tests.
- https://www.mysimulator.uk/blog/behind-the-sim-01-em-waves.html — CPU vs WebGL frame rates, float texture pitfalls.
- https://dev.to/sishiya/solving-wifi-waves-on-075-cm-cells-in-webgl2-fdtd-and-correcting-for-a-coarse-grid-1lmm — coarse-grid correction, flicker check.
- https://blog.bonzaisoftware.com/webgpu-2d-maxwell-light-simulation-demo/ — WebGPU RGB light FDTD.
- https://jasmcole.com/2024/10/18/a-decade-of-wifi/ — WebGPU WiFi FDTD.
- https://github.com/timdrysdale/webgl-fdtd , https://github.com/RobinKa/maxwell-simulation/blob/master/README.md — WebGL FDTD codes.
- https://engtool.net/RSoft-Photonics/fullwave/ — WebFDTD feature list.
- https://github.com/nsjvidana/taser-em , https://github.com/tachsin/photonoxide , https://github.com/v0l/sims , https://github.com/KarpelesLab/ems , https://github.com/MacCracken/bijli , https://github.com/su3co/lightsim , https://docs.rs/hephaestus-wgpu/latest/hephaestus_wgpu/application/fdtd/struct.WgpuFdtd3dOps.html — Rust FDTD crates.
- https://www.falstad.com/ripple/ , https://falstad.com/ripple/directions.html , https://github.com/pfalstad/ripplegl , https://github.com/pfalstad/ripplegl-ts , https://hao.falstad.com/ripple-java/Ripple.java — ripple tank presets, licence, algorithm.
- https://www.falstad.com/emwave2/ , https://falstad.com/emwave2/directions.html , https://www.falstad.com/emwave1/ , https://www.falstad.com/antenna/ , https://hao.falstad.com/emwave2-java/EMWave2.java , https://www.falstad.com/swingjs/examples/applets/EMWave2.html — Falstad EM applets and source.
- https://github.com/phetsims/scenery-phet/blob/main/js/Lattice.ts , https://github.com/phetsims/wave-interference/ , https://github.com/phetsims/wave-interference/blob/main/doc/model.md , https://phet-dev.colorado.edu/license.html — PhET lattice, model, licences.
- https://quantsim.ai/em/m12/c12-2/sims/lines/index.html — exact dipole field-line demo (marching squares on ψ).
- https://hugodaniel.com/pages/pngine/docs/samples/wave-simulation/ — WebGPU wave sample, stability exercise.
- https://www.ibiblio.org/e-notes/webgl/gpu/flat_wave.htm — WebGL 512² wave equation with 3 textures.
- https://github.com/oneirocosm/webgpu-wave-eqn , https://github.com/scttfrdmn/webgpu-compute-exploration — WebGPU wave examples.
- https://github.com/fancompute/ceviche/ , https://github.com/fancompute/ceviche/blob/master/ceviche/fdfd.py , https://github.com/fancompute/workshop-invdesign/blob/master/01_First_simulation.ipynb , https://aeberspaecher.github.io/pyoptics/notebooks/230_fdfd_basics.html — FDFD.
- https://github.com/emilk/egui/blob/main/examples/custom_3d_glow/src/main.rs , https://github.com/emilk/egui/tree/main/examples/custom_3d_glow , https://github.com/emilk/egui/blob/main/crates/egui_demo_app/src/apps/custom3d_wgpu.rs , https://docs.rs/egui/latest/egui/struct.PaintCallback.html , https://docs.rs/egui_glow/latest/egui_glow/painter/struct.CallbackFn.html — egui paint callbacks.
- https://github.com/RReverser/wasm-bindgen-rayon , https://docs.rs/wasm-bindgen-rayon/latest/wasm_bindgen_rayon/ , https://web.dev/articles/webassembly-threads , https://rustwasm.app/en/learn/multithreading — wasm threads.
- https://v8.dev/features/simd , https://www.webassembly-wasm.com/webassembly-core-concepts-browser-runtime/wasm-simd-vectorized-computation/autovectorizing-loops-for-wasm-simd/ , https://github.com/andeplane/fem-lab/blob/main/docs/research/02-webgpu-wasm-numerics.md , https://github.com/ohdearquant/lattice/pull/900 , https://stackoverflow.com/questions/77367914/simd-instruction-emulation-in-webassembly — wasm SIMD.

Search log: 37 Exa searches, 3 full-page fetches plus ~15 sources read through long extracted passages; about 120
URLs consulted in total.
