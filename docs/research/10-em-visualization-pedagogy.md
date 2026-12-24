# 10 — Niche EM visualisations and what makes simulations teach

Research note for the Wavelab roadmap. Search tool: Exa (web_search_exa / web_fetch_exa), no fallback needed.
35 searches; 4 full-page fetches plus about 25 sources read in depth from long search extracts. Every URL below was
opened or returned by a search. Anything not confirmed from a source is marked "(unverified)". Formulas marked
"(textbook, unverified here)" are standard results I did not re-check against a page in this session.

---

## 1. Summary

Two things are worth taking from this area. **Physics:** a group of "retarded-time" demos (kicked charge, oscillating
dipole field lines drawn from an exact flux function, Liénard–Wiechert beaming, Cherenkov and Smith–Purcell wavelets)
are cheap in closed form, run in real time on a CPU, and link straight to the Antennas tab. Poynting streamlines,
especially the "funnel" that shows a receiving dipole's effective area, make energy flow visible in a way few tools do.
Waveguide-in-nature demos (tweeks, microwave-oven modes, Bragg stacks as transmission lines) reuse code Wavelab
already has. **Pedagogy:** the evidence is consistent. Watching alone teaches almost nothing. Predicting before
seeing doubles the gain. Learners need to manipulate the content, not just control the pace. Linked representations
help only when the mapping between them is signalled. Randomised practice works when feedback comes at once. These
findings become concrete features: a predict gate, a challenge mode with seeded parameters, permalinks, a guided-lesson
side panel, and a library of misconception "confrontations".

---

## 2. Feature ideas, ranked (teaching value per effort)

### ===== DO NEXT (top 8) =====

#### 1. Predict–Observe–Explain gate (all tabs)
- *User sees/does:* before a reveal (a pulse hits a load, a stub is added, the array is steered), a card asks for a
  prediction: multiple choice, a sketch, or dragging a marker to where the user thinks the peak will be. The sim
  then runs, the prediction stays drawn as a ghost overlay, and one "why?" line appears.
- *Physics/math:* none. The card stores the predicted value (for example the first-bounce load voltage) and the
  model's value, and compares them within a tolerance.
- *Algorithm:* a `Prediction { prompt, kind: Choice|Marker|Number, truth: fn(&Scene)->Value }` struct attached to
  scene presets; it only blocks the play button. Trivial cost.
- *Effort:* S (framework) + S per prompt.
- *Check values (from studies):* Crouch et al.: correct explanations were 22% with no demo, 24% for observe (not
  significant), 30% for predict and 32% for predict-and-discuss. Predicting added only about 2 minutes per demo.
- *Sources:* https://works.swarthmore.edu/cgi/viewcontent.cgi?article=1202&context=fac-physics ;
  https://doi.org/10.1119/1.1707018

#### 2. Kicked / shaken charge: kinked field lines at c (new "Radiation" sub-view of Antennas)
- *User sees/does:* drag a point charge, or pick Step / Pulse / Oscillate / Circular orbit. Field lines bend and a
  kink shell races outward at c. Optional shading shows the 1/R (radiation) share of |E|. A readout shows the kink
  radius = c·(t − t_kick).
- *Physics/math:* Liénard–Wiechert field with κ = 1 − n̂·β, everything evaluated at the retarded time t_r:
  E = q/(4πε0) [ (n̂ − β)(1 − β²)/(κ³R²) + n̂×((n̂ − β)×β̇)/(c κ³ R) ].
  t_r solves |x − r(t_r)| = c(t − t_r). This is monotone for subluminal worldlines, so the root is unique; Newton
  derivative f′ = c − n̂·v.
- *Algorithm:* keep a ring buffer of the trajectory (position, velocity, acceleration) at 120 Hz. Interpolate
  position with cubic Hermite on (p, v); linear interpolation turns acceleration into delta spikes. Store acceleration
  explicitly. Warm-started Newton converges in about 2 iterations.
  Two cheap ways to draw the lines:
  (a) "light-signal construction": line k is the chain of points r_j + c·age_j·d̂_k(aberrated by v_j), with no field
  evaluation at all;
  (b) RK2 along Ê, step clamped near the charge. A 160×120 shading grid needs about 19k retarded solves per frame,
  which is comfortable on one wasm core (estimate).
  Tip from zmatt: trace lines from outside in (start beyond r = ct, where the field is still the old uniform one) for
  smoother lines.
- *Effort:* M.
- *Check values:* kink speed = c exactly. For β = a = 0, Coulomb is recovered exactly. Radiated power vs Larmor
  P = q²a²/(6πε0c³) and Liénard P ∝ γ⁶[a² − (v×a)²] (quantsim's sim compares both). For a uniformly moving charge the
  field points at the *projected present* position (zero apparent lag).
- *Sources:* https://quantsim.ai/em/m12/c12-1/sims/shell/index.html ;
  https://quantsim.ai/qft/m02/c2-4/sims/radiation/index.html ;
  https://github.com/deuterotheodore/electromagnetic-sandbox/ ;
  https://www.emergentmind.com/visualizations/radiating-charge ;
  https://zmatt.net/electromagnetic-radiation-from-accelerating-charges/ ;
  https://wiki.jlab.org/ciswiki/images/3/33/CASA_SynchrotronRadiation.pdf

#### 3. Exact oscillating-dipole field lines from a flux function (Antennas tab)
- *User sees/does:* an animated meridional slice. Near the dipole the lines follow the charges; around λ/4 to λ/2
  they pinch off into closed loops that travel outward. A zoom slider runs from 0.1λ to 3λ. Optional overlays: saddle
  points, loop centres, Poynting arrows, and shading for the 1/r share.
- *Physics/math:* contours of
  ψ ∝ sin²θ [cos(ωt − kr) + sin(ωt − kr)/(kr)], equivalently quantsim's ψ = Re[sin²θ(1/r − ik)e^{i(kr−ωt)}].
  E is tangent to ψ = const because E_ρ ∝ −(1/ρ)∂ψ/∂z and E_z ∝ (1/ρ)∂ψ/∂ρ. The "−j" factor matters: contours of
  ρH_φ alone come out with the wrong time phase. A two-dipole version (phase φ, movable) has a closed form
  (OVGU TET page), which feeds the array view.
- *Algorithm:* evaluate ψ on a 256² grid (a few trig calls per cell), then marching squares at equally spaced levels.
  Equal flux steps make line density faithful in 3-D flux terms. Note that in the meridional drawing density scales
  with ρ|E|, not |E|: label this. Find the equator zeros of E by bisection on (1 − x²)cos(x − ωt) + x sin(x − ωt) = 0.
  60 fps on one core in wasm (estimate).
- *Effort:* S–M.
- *Check values:* first null ring at ωt ≈ 45.8°, kr = √2 = 1.414 (r = 0.225λ). At ωt = 0 there is no null ring
  (Ebsworth). Far field: ψ ∝ sin²θ cos(ωt − kr), giving the sin²θ pattern consistent with the existing Hertzian
  pattern code.
- *Sources:* https://quantsim.ai/em/m12/c12-2/sims/lines/index.html ; https://github.com/c8501024/DipoleFieldLines ;
  https://benebsworth.com/lab/hertzian-dipole-detachment/ ;
  https://www.tet.ovgu.de/Lehre/Feldanimationen/Strahlungsfeld+des+Hertzschen+Dipols.html ;
  https://phy.ntnu.edu.tw/~changmc/Teach/CE/latex/20.pdf

#### 4. Receiving antenna as a Poynting-streamline funnel (effective area made visible)
- *User sees/does:* a plane wave comes from the left onto a small dipole with an adjustable "load/loss" parameter
  β ∈ [0,1]. Time-averaged Poynting streamlines bend into the dipole. Streamlines that end on it are coloured, and
  their upstream cross-section is the absorption aperture, drawn as a shaded patch and compared with 3λ²/8π. Toggle
  polarisation mismatch (rotate the dipole) and watch the funnel shrink.
- *Physics/math:* S̄ = ½Re(E×H*), E = E_inc + E_dip, induced p = α E_inc. From the Sci Rep paper:
  σ_ext = (6π/k²)β, σ_scat = (6π/k²)β², σ_abs = (6π/k²)(β − β²).
  Maximum σ_abs = 3π/(2k²) = 3λ²/(8π) at β = 1/2, the conjugate-match condition and exactly the Hertzian dipole's
  effective area. Dipole fields: E = (1/4πε0){k²(n×p)×n e^{ikr}/r + [3n(n·p) − p](1/r³ − ik/r²)e^{ikr}}
  (Jackson 9.18, textbook, unverified here).
- *Algorithm:* RK4 streamlines of S̄ in the dipole's equatorial and E-planes, 40–80 seeds, analytic field (no grid).
  Find the aperture boundary by bisecting the seed offset between "ends in the singularity" and "passes by", as in
  Sci Rep Fig. 5. Real time.
- *Effort:* M.
- *Check values:* σ_abs(β = 0.5)·k²/(6π) = 0.25. No absorption at β = 1: lines bend but none terminate. Energy flows
  into the dipole even from behind.
- *Sources:* https://ncbi.nlm.nih.gov/pmc/articles/PMC5684246/ ; https://doi.org/10.1070/pu1983v026n10abeh004523 ;
  https://pubs.aip.org/ajp/article/51/4/323/570367 ; https://doi.org/10.1109/map.2023.3260637 (Diao, Liu, Warnick:
  "Poynting streamline method" for receiving antennas, covering mismatch, loss, polarisation, mutual coupling)

#### 5. "The big misconception" circuit as a transmission-line transient (TL tab scenario)
- *User sees/does:* a preset "Long circuit": two parallel wires of length l and separation d, battery and switch in
  one wire, load opposite. Close the switch and watch three linked views: a top-down sketch with an expanding
  disturbance of radius ct, the load-voltage trace, and the existing bounce diagram. The trace has an early small
  step at t = d/c, a ramp, and jumps when reflections from the far ends arrive at t ≈ l/c. A "lumped L/R" overlay
  shows what ordinary circuit theory predicts.
- *Physics/math:* McDonald's empirical description: V_load(t) ≈ V(t − d/c)/(l/c − d/c) between d/c and l/c, ignoring
  ground reflections. Lumped model: L ≈ (μ0 l/π) ln(d/a), τ = L/R. For his example (d = 1 m, l = 20 m, R = 1.1 kΩ,
  a = 1 mm): L ≈ 5.5×10⁻⁴ H, τ ≈ 500 ns vs l/c = 66 ns. Ground-plane reflections at 2h/c caused the plateau in
  Veritasium's second video and in AlphaPhoenix's experiment.
- *Algorithm:* honest version: label the near-field coupling across the gap as an approximation (empirical ramp), and
  reuse the existing bounce-diagram engine for the TL part with Z0 = (η0/π) acosh(d/2a) (textbook, unverified here).
  The faithful version is item 23 (2-D FDTD).
- *Effort:* M.
- *Check values:* McDonald's numbers above. First response at exactly d/c.
- *Sources:* http://kirkmcd.princeton.edu/examples/transient.pdf ; https://arxiv.org/abs/2501.03896 ;
  https://www.youtube.com/watch?v=aqBDFO1bEs8 ; https://www.youtube.com/watch?v=2Vrhk5OjBP8 ;
  https://doi.org/10.1119/1.18112 (Jackson: surface charges play three roles, with Poynting plots) ;
  https://doi.org/10.1119/1.1819932 (Galili & Goihbarg: energy flows from both battery terminals, mainly near the
  wires)

#### 6. Challenge mode with seeded random parameters and an answer checker
- *User sees/does:* a "Challenge" toggle on each tab draws a problem from a template (for example "Match Z_L = 37 − j52
  Ω to 50 Ω with a single shunt stub; give d/λ and ℓ/λ"). Parameters are randomised from a seed shown on screen. The
  user types numbers or does it graphically on the Smith chart. The checker gives right/wrong plus a targeted hint
  keyed to common wrong answers (λ/2 periodicity, admittance vs impedance, sign of the stub). Streaks give mastery.
- *Physics/math:* uses rf-core. Each template = generator(seed) → (scene, truth, distractor_rules).
- *Algorithm:* deterministic PRNG (for example SplitMix64) seeded from URL or date. Tolerance-based compare. Known
  distractors computed by the same core with one deliberate error, so a wrong answer that matches a distractor gets a
  specific hint.
- *Effort:* M (framework) + S per template.
- *Check values (from studies):* PrairieLearn (UIUC): parameters re-randomised every attempt. Students averaged 6.0
  attempts per question. Exam score correlated with fraction correct (r = 0.51) but not with number of attempts.
  Students rarely persisted past about 3 failed attempts, so hints must arrive by attempt 2–3.
- *Sources:* https://lagrange.mechse.illinois.edu/pubs/WeHeZi2015/WeHeZi2015.pdf ;
  https://zilles.cs.illinois.edu/papers/chen_parameter_variation_aied_2019.pdf

#### 7. Shareable scenes (permalinks)
- *User sees/does:* "Copy link" encodes the whole tab state (tab, preset, sliders, time, seed, prediction state)
  into the URL fragment. Instructors paste links into homework. Native builds read the same string from the clipboard.
- *Algorithm:* serde → compact binary → base64url in `#s=`; version byte first. In wasm, read
  `window.location.hash` via web-sys. S.
- *Effort:* S.
- *Check values:* round-trip test of serialise → parse → identical scene hash.
- *Sources (precedent):* EMANIM permalinks and GIF export https://emanim.szialab.org/ ; Falstad `?rol=` /
  `startExample=` https://github.com/pfalstad/ripplegl

#### 8. Linked phasor ↔ waveform ↔ space view with lead/lag and "planes" confrontations (Waves tab)
- *User sees/does:* (a) a rotating phasor pair locked to two sinusoids; the user drags one phasor and the waveform
  shifts. A prompt asks "which one leads?" before the animation reveals it. (b) A plane wave drawn as an animated
  *vector field on a transverse grid* (arrows at many points of several cross-sections), next to the textbook
  single-sinusoid drawing. A probe asks the user to rank |E| at four points of one cross-section.
- *Physics/math:* phasor V = |V|e^{jφ}, v(t) = Re{V e^{jωt}}; E(r,t) = E0 cos(ωt − k·r).
- *Algorithm:* painter-only, trivial.
- *Effort:* S.
- *Check values (from studies):* Daniel (Swinburne ILDs): 85% of students summed rms voltages arithmetically.
  Leading vs lagging was the most common graphing error, probably because a snapshot makes the curve to the right
  look "ahead". Wilson & Beichner: 93% noticed the uniform wavefront with the animated vector field vs 47% with the
  traditional drawing. "Complete understanding" was 53% vs 20%. Ambrose et al.: students read the sinusoid as spatial
  extent.
- *Sources:* https://opus.lib.uts.edu.au/bitstream/10453/153842/2/Daniel_2012_Addressing%20student%20misconceptions.pdf ;
  https://doi.org/10.1119/perc.2018.pr.wilson ;
  https://journals.aps.org/prper/pdf/10.1103/PhysRevPhysEducRes.12.010135 ; https://doi.org/10.1119/1.19144 ;
  https://www.per-central.org/items/perc/4254.pdf

### ===== LATER =====

#### 9. Lorentz-force particle lab (cyclotron, E×B, grad-B, magnetic mirror, mass spectrometer)
- *User sees/does:* drop charged particles into presets. Live readouts of μ = mv⊥²/2B and the guiding centre. Drag
  the pitch angle below the loss cone and the particle escapes.
- *Physics/math:* the Boris push: v⁻ = vⁿ + (qE/m)Δt/2; t = (qB/m)Δt/2; v′ = v⁻ + v⁻×t; s = 2t/(1+t²);
  v⁺ = v⁻ + v′×s; vⁿ⁺¹ = v⁺ + (qE/m)Δt/2.
  Loss cone sin²θ_lc = 1/R_mirror; reflection where B = B0/sin²θ0. Loop field via elliptic integrals.
- *Algorithm:* O(N) particles, trivially real time. It preserves phase-space volume and the energy error stays
  bounded (Qin et al.). The Boris E×B drift is not exact for large Δt (Higuera–Cary), so cap Δt·ω_c ≤ 0.2.
- *Effort:* M.
- *Check values:* speed constant to about 1e-14 in pure B. r_L = mv/(qB). For R ≈ 2.2, θ_lc ≈ 42° (source says ≈43°).
  E×B drift = E×B/B².
- *Sources:* https://www.particleincell.com/2011/vxb-rotation/ ; https://bp-pub.pppl.gov/pub_report/2013/PPPL-4872.pdf ;
  https://nezahb-max.github.io/particle-dynamics.html ; https://arxiv.org/abs/1701.05605 ;
  https://cpoli.github.io/physicskit/api/gallery/plasma/single_particle/plot_02_boris_pusher.html

#### 10. Microwave-oven cavity mode explorer (waveguides/cavities lead-in)
- *User sees/does:* set the box dimensions. See modes near 2.45 GHz as bars under a Lorentzian with loaded Q. Pick
  modes to sum and see the floor hot-spot map. "Chocolate test": click two melted spots and get c = 2·spacing·f, with
  the built-in trap that adjacent spots can be a whole λ apart.
- *Physics/math:* f_mnp = (c/2)√((m/a)² + (n/b)² + (p/d)²). TE304: E_y ∝ sin(3πx/a) sin(4πz/d). Mode count
  ΔN ≈ 8πV f²Δf/c³.
- *Algorithm:* enumerate integer triples (≤ about 1000), closed-form maps. Real time.
- *Effort:* S–M.
- *Check values:* 32×20×30 cm box: λ = 12.24 cm, TE101 at 0.685 GHz, TE304 at 2.4449 GHz, six modes in 2.425–2.475
  GHz (estimate 5.4), hot spots 10.7 × 7.5 cm. Q_L = 100 excites 4–6 modes.
- *Sources:* https://www.emfieldsandwaves.com/waveguides/cavity-resonators/worked-example-7-8-1/ ;
  https://explorehall.com/en/experience/microwave-oven/ ; http://spiff.rit.edu/classes/phys283/lectures/three_d/hauck.pdf ;
  https://labs.randsim.com/blog/map-hot-cold/

#### 11. Skin and proximity effect in round wires
- *User sees/does:* a cross-section heat map of |J| with a frequency slider, R_ac/R_dc vs f, and a second conductor
  to show proximity crowding (same or opposite current).
- *Physics/math:* single wire, exact: J(r) ∝ J0(kr), k = (1 − i)/δ, δ = √(2/(ωμσ)),
  R_ac/R_dc = Re[ka J0(ka)/(2J1(ka))].
  Multi-conductor: filament method, Z_ii = R_i + jωL_i, Z_ij = jωM_ij, solve I = Z⁻¹U with total-current constraint.
- *Algorithm:* complex Bessel by series/asymptotics in rf-core. Filament method with N ≈ 400–800 cells → dense
  complex LU O(N³) ≈ 0.5 s for N = 800. Run in a worker, or precompute per frequency and cache (estimate).
- *Effort:* M.
- *Check values:* Cu, a = 1 mm: δ = 9.346 mm at 50 Hz, 0.209 mm at 100 kHz. R_ac/R_dc = 1.0000027 (50 Hz), 1.00109
  (1 kHz), 1.10052 (10 kHz), 2.66163 (100 kHz).
- *Sources:* https://planex2d.org/docs/examples/skin-effect.html ; https://github.com/tymancjo/Current-Density-Analyzer ;
  https://www.femm.info/doku/doku.php?id=proximityloss

#### 12. Bragg mirror / 1-D photonic crystal as cascaded transmission lines (TL + Smith chart cross-link)
- *User sees/does:* stack quarter-wave layers. See R(λ), the band diagram cos KΛ = ½Tr M, and the input impedance
  walking around the Smith chart layer by layer. Click a frequency inside the gap to see |E|² decaying inside.
- *Physics/math:* layer ABCD [[cos δ, jZ sin δ],[j sin δ/Z, cos δ]], δ = k0 n d. Bands from |½Tr M| ≤ 1.
  Quarter-wave gap Δω/ω0 = (4/π) arcsin((nH − nL)/(nH + nL)). Mⁿ via Chebyshev identity.
- *Algorithm:* 2×2 complex products at 1000 frequencies, real time.
- *Effort:* S (reuses TL math).
- *Check values:* nH = 2.3, nL = 1.38: gap 0.8393–1.1609 ω0, width 0.3216 (closed form 0.3217). 10 pairs give R > 0.99
  inside the gap.
- *Sources:* https://cpoli.github.io/physicskit/api/gallery/optics/interference/plot_photonic_crystal_band_gap.html ;
  https://github.com/A-Magpie/Photonic-Bandgap-TMM-Simulation ;
  https://quantsim.ai/optics/m10/c10-1/sims/bands/index.html ; https://ohmwork.dev/learn/em8/band-structure-lab

#### 13. Tweeks and whistlers: the Earth–ionosphere waveguide you can hear
- *User sees/does:* set the ionosphere height h (day/night) and the distance to the lightning. See and *hear*
  (Web Audio) a synthetic tweek: a spectrogram with a hook at f_c. A whistler mode with dispersion D. Ties to the
  waveguide cutoff and group velocity taught in ECE 329/450.
- *Physics/math:* f_cn = nc/(2h); v_g = c√(1 − (f_c/f)²); t(f) = (L/c)/√(1 − (f_c/f)²). Whistler t = D/√f,
  D ∝ ∫ f_p/√f_H ds.
- *Algorithm:* synthesise each frequency bin with its group delay (inverse STFT or a chirp sum), 48 kHz audio, tiny.
- *Effort:* S–M.
- *Check values:* h = 90 km → f_c ≈ 1.7 kHz; measured 1.65 ± 0.05 kHz → h = 91 ± 3 km. Night heights 83–92 km.
  Whistler D ≈ 30–100 s·Hz^½.
- *Sources:* https://doi.org/10.1071/ph670101 ; https://angeo.copernicus.org/articles/26/1451/2008/angeo-26-1451-2008.pdf ;
  https://joebarbere.github.io/jansky/notebooks/40_lightning_sferics/ ; https://doi.org/10.1071/ph640088 ;
  https://spark.iop.org/sferics-tweeks-and-whistlers

#### 14. Wavelet constructions: Cherenkov cone, Smith–Purcell, Mach analogy
- *User sees/does:* a charge moves at β through index n. Expanding circles (wavelets) form the cone only when βn > 1.
  Switch the medium to "grating" for Smith–Purcell: emission wavelength vs angle colours the rays.
- *Physics/math:* cos θ_c = 1/(nβ); threshold β = 1/n. Exact potential: solve (t − t_r)² = ρ² + (ξ + β′(t − t_r))²
  per pixel. Inside the cone there are two roots, outside none. Smith–Purcell λ = (a/m)(1/β − cos θ).
- *Algorithm:* closed-form circles + per-pixel quadratic, real time.
- *Effort:* S.
- *Check values:* water n = 1.333: β_thr = 0.7502; at β = 0.85, θ_c = 28.05°. n = 1.5, β = 0.9 → 42°.
- *Sources:* https://quantsim.ai/em/m16/c16-5/sims/cone/index.html ; https://physandbox.com/electricity/cherenkov-cone ;
  https://openworldlab.org/fun/electromagnetism/cherenkov ; https://arxiv.org/abs/1710.05358 ;
  https://arxiv.org/html/2208.02368v2

#### 15. Relativistic beaming polar plot (Larmor → Liénard → synchrotron)
- *User sees/does:* a γ slider. The doughnut of dipole radiation folds forward into a 1/γ searchlight. A second panel
  shows the observed pulse shortening to 1/(2γ³ω0) and the spectrum widening.
- *Physics/math:* dP/dΩ for circular motion ∝ [(1 − β cos θ)² − (1 − β²)sin²θ cos²φ]/(1 − β cos θ)⁵ (McDonald eq. 2);
  ω_c = (3/2)γ³c/ρ; spectrum peaks near 0.4γ³c/ρ.
- *Algorithm:* analytic polar curve, use the existing polar plot widget.
- *Effort:* S.
- *Check values:* γ = 1 gives the sin² doughnut. Half-power angle scales as 1/γ.
- *Sources:* http://kirkmcd.princeton.edu/examples/synchrad.pdf ;
  https://wiki.jlab.org/ciswiki/images/3/33/CASA_SynchrotronRadiation.pdf

#### 16. Cold-plasma waves: CMA diagram + dispersion + ionosphere cutoff
- *User sees/does:* pick a plasma (ionosphere, tokamak, plasmasphere). Drag the operating point on the CMA diagram;
  wave-normal surfaces update. Lower f below f_p and a pulse in the Waves tab reflects.
- *Physics/math:* R, L, P, S = (R + L)/2, D = (R − L)/2; An⁴ − Bn² + C = 0 with A = S sin²θ + P cos²θ,
  B = RL sin²θ + PS(1 + cos²θ), C = PRL. X = ω_pe²/ω², Y = |Ω_e|/ω.
- *Algorithm:* closed-form quadratic in n², real time.
- *Effort:* M.
- *Check values:* parallel n² = R or L; perpendicular O mode n² = P, X mode n² = RL/S. f_pe ≈ 8.98 MHz·√(n_e/10¹²
  m⁻³); f_ce ≈ 28 GHz/T.
- *Sources:* https://fibub.com/science/plasma-waves/ ;
  https://cpoli.github.io/physicskit/api/gallery/plasma/waves/plot_02_cma_diagram.html ;
  https://github.com/CMA-Lab/CMA-Diagram ; https://henry2004y.github.io/PlasmaWaves/cold.html

#### 17. Laplace relaxation capacitance extractor (microstrip/coax/two-wire)
- *User sees/does:* draw conductors on a grid and watch the potential relax (the sweeps are visible). Read C' and Z0
  for the line, and send Z0 to the TL tab.
- *Physics/math:* ∇²V = 0 (∇·εV in dielectric); Q from Gauss around the conductor; C' = Q/V;
  Z0 = 1/(c√(C' C'_air)) (textbook, unverified here).
- *Algorithm:* red-black SOR (ω ≈ 1.9) or multigrid on 256², about 200 sweeps, roughly 13M updates → tens of ms
  (estimate). Animate the iterations deliberately (pedagogically valuable).
- *Effort:* M.
- *Check values:* coax C' = 2πε/ln(b/a) (textbook, unverified here).
- *Sources:* method listed in quantsim EM 3.6 "Numerical electrostatics" https://quantsim.ai/em/ ; Falstad emstatic
  (GPL-2) https://github.com/pfalstad/emstatic

#### 18. Images and conformal-map explorer
- *User sees/does:* drag a charge near a grounded plane, corner (60°, 90°) or sphere, and watch image charges move.
  Conformal mode: draw in the w-plane and see the field in the z-plane (z = w², log map for coax-to-strip).
- *Algorithm:* closed form + streamline tracing (reuse item 2's tracer). S–M.
- *Check values:* force on charge near a plane = q²/(16πε0 d²) (textbook, unverified here).
- *Sources:* quantsim EM 3.2/3.4 https://quantsim.ai/em/

#### 19. Worked-example overlay with faded steps
- *User sees/does:* on any challenge, "Show me" plays a fully worked solution as annotated steps drawn *on the
  plot* (spatial contiguity). Next time one step is blanked for the user to fill, then two. Each step asks "which
  principle?" (a self-explanation prompt).
- *Effort:* M.
- *Check values (studies):* fading plus self-explanation prompts gave medium-to-large effects on near *and far*
  transfer with no extra time (Atkinson, Renkl & Merrill 2003). Learners learn most about the steps that were faded.
  Expertise reversal means advanced users should be able to skip.
- *Sources:* https://doi.org/10.1037/0022-0663.95.4.774 ; https://link.springer.com/article/10.1023/B:TRUC.0000021815.74806.f6 ;
  https://arxiv.org/abs/2307.06315

#### 20. Misconception confrontation library (one card per known difficulty)
- *User sees/does:* "Myth?" chips that launch a scene designed so the wrong idea predicts something visibly false.
  Examples: field lines are trajectories (release a massive charge on a curved line and watch it leave the line);
  lines can merge; "density doesn't mean magnitude"; field is zero between lines; energy flows inside the wire;
  rms voltages add; the sinusoid in a plane-wave drawing is spatial extent; the "bulb waits a full second".
- *Effort:* S each, sharing the POE framework of item 1.
- *Evidence:* Törnkvist et al.: about 85% of second-year EM students did not flag crossing lines. Bollen et al.: a
  majority misdrew line density, many confused field lines with equipotentials, 20–30% thought lines could merge.
  CSEM: calculus-based post-test only 47% (pre 31%). Planinić: induction was the hardest area.
- *Sources:* https://doi.org/10.1119/1.17265 ; https://doi.org/10.1103/physrevphyseducres.13.020109 ;
  https://doi.org/10.1119/1.1371296 ; https://pubs.aip.org/aapt/ajp/article-abstract/74/12/1143/1042171 ;
  https://journals.aps.org/prper/pdf/10.1103/PhysRevPhysEducRes.12.020102

#### 21. Guided-lesson layer ("quests")
- *User sees/does:* a collapsible side panel with a short sequence of steps. Each step sets a scene (permalink), asks
  one question or prediction, and unlocks the next. Steps can jump tabs (Smith chart → TL transient → antenna). The
  free-play sim stays fully usable: the lesson only *suggests*.
- *Algorithm:* lessons as data (RON/TOML): `[{scene, prompt, check, hint, explain}]`. Progress stored in local
  storage. M for the engine, S per lesson.
- *Effort:* M/L.
- *Evidence:* Belcher (TEAL): visualisations "must be embedded in a software framework for their interactive
  delivery"; guided inquiry is "essential". De Jong's guided-discovery principle, via the NAP report.
- *Sources:* https://meetings-archive.aps.org/mar/2007/j5/2/ ; https://www.nationalacademies.org/read/13078/chapter/4

#### 22. Field-representation switcher with honest encodings
- *User sees/does:* one control switches E (or S) between arrows (fixed points, proportional length capped with
  disclosure), field lines (equal-flux seeding), tracers with ghost trails, |·| colour map, and LIC texture. The
  Ciechanowski "Airfoil" sequence introduces one representation at a time, each tied to a familiar analogue, and
  warns "don't be misled by frozen arrows". A footnote states what line density means in 2-D.
- *Effort:* M.
- *Sources:* https://ciechanow.ski/airfoil/ ; https://github.com/deuterotheodore/electromagnetic-sandbox/ (flux
  quantisation and seeding rules)

### ===== AMBITIOUS =====

#### 23. 2-D FDTD playground (TMz/TEz Yee grid, PML, draw materials)
- Lets the user build the Veritasium circuit, waveguide bends, slits, a cloak, or a microwave oven and watch it run.
- *Algorithm:* Yee update about 10 flops per cell. 256² × 2 half-steps ≈ 1.3 Mflop per step, 20 steps per frame
  → about 1.6 Gflop/s. Borderline on a phone in wasm (estimate): use 192² + a web worker, or the WebGL path
  (precedents: Falstad ripplegl runs the simulation in shaders; Drysdale's WebGL-FDTD).
- *Effort:* L.
- *Sources:* https://github.com/pfalstad/ripplegl-ts (GPL-2) ; https://doi.org/10.1109/cleoe-eqec.2017.8087726 ;
  quantsim EM 11.5 https://quantsim.ai/em/

#### 24. Animated LIC / DLIC with Belcher–Olbert field-line velocity
- Texture that "flows" along field lines, moving in the direction of the Poynting vector (quasi-static definition,
  discrete sources only). Belcher (2008) said DLIC could not run in real time then. A WebGL LIC with hierarchical
  integration (16 steps each way) and IBFV at 512² / 30 fps show that a GPU path is now feasible. On CPU wasm use
  IBFV-style advected noise at 256² (estimate).
- *Effort:* L. *Caveat:* in radiation fields these line velocities can exceed c and are not physical (Belcher &
  Olbert): label them.
- *Sources:* https://arxiv.org/abs/0802.4034 ; https://web.mit.edu/8.02t/www/802TEAL3D/visualizations/resources/FieldLineMotion.pdf ;
  https://web.mit.edu/8.02t/www/802TEAL3D/visualizations/resources/DLICArticle.pdf ;
  https://www.scitepress.org/PublishedPapers/2012/38437/38437.pdf ; https://research-portal.uu.nl/ws/files/92891882/cgf.13992.pdf

#### 25. Transformation-optics cloak ray tracer
- Rays obey Hamilton's equations in the cloak medium:
  ε_r = μ_r = (r − R1)/r, ε_φ = μ_φ = r/(r − R1), ε_z = μ_z = (R2/(R2 − R1))²(r − R1)/r.
  H = f(x)(k·n·k − det n); refraction at r = R2 keeps tangential k and solves H = 0. RK4 in arc length, a few hundred
  rays, real time. Show the infinite phase velocity at the inner surface.
- *Effort:* M (niche, hence this tier).
- *Sources:* https://arxiv.org/abs/physics/0607205 ; https://arxiv.org/abs/physics/0607242 ;
  https://quantsim.ai/em/m19/c19-4/sims/raycloak/index.html

#### 26. Accessibility layer
- Keyboard focus for every slider and draggable, a text description of the current state ("reflection coefficient
  0.33 at angle −40°, VSWR 2.0"), optional sonification (pitch = |Γ|, tick at each bounce). PhET's parallel-DOM work
  shows description and sonification are complementary. Egui exposes an AccessKit integration (unverified for the
  wasm target).
- *Effort:* L.
- *Sources:* https://doi.org/10.1145/3192714.3192817 ; https://doi.org/10.1145/3313831.3376886 ;
  https://journals.sagepub.com/doi/10.1177/1064804618797399 ;
  https://css-tricks.com/bartosz-ciechanowskis-interactive-blog-posts/ (his sliders are unfocusable divs: a warning)

#### 27. Built-in learning evaluation
- Optional 6–10 item pre/post concept check per tab, written in the style of the EMCI/CSEM (do not copy secure
  items). Reports normalised gain g = (post − pre)/(1 − pre), logged locally and exportable for an instructor.
- *Effort:* M.
- *Sources:* https://doi.org/10.1119/1.1371296 (defines g) ; https://www.engr.colostate.edu/~notaros/Papers/APM_EM_Education_2021.pdf ;
  https://peer.asee.org/development-of-an-electromagnetics-course-concept-inventory.pdf

---

## 2b. Design rules from the education research (Part B)

1. **Never ship a reveal without a prediction step.** Observe-only demos produced no significant gain in
   explanations. Predicting nearly quadrupled the normalised improvement in explanations for about 2 minutes extra
   (Crouch et al.). Cheapest high-value feature (item 1).
2. **Let users manipulate the content, not just pause and replay.** Manipulating content beat pacing-only control
   (Plass et al., in the NAP report). Simulations help inferential/transfer outcomes more than factual recall
   (Cromley & Chen meta-analysis of Mayer's corpus, overall g = 0.37).
3. **Implicit scaffolding over instructions.** Narrow scope per tab. Sequence with tabs or presets. Open on a simple,
   interesting screen with one obvious first interaction. Put foundational controls at the top of panels. Choose
   slider ranges so extremes are illuminating. Offer "illuminating case" buttons (Podolefsky, Moore & Perkins).
   Begin simple, expose the full view later: *Radio Waves* overwhelmed students who started with the full-field view
   but was preferred once they had built up to it (Wieman et al.).
4. **Interface facts from 200+ PhET interviews:** click-and-drag beats mode switching. Students grab objects in the
   play area before touching the control panel. Pair each slider with a typed numeric box (sliders for exploring,
   numbers for homework). Students turn checkboxes *on* but rarely off, so give panels a close "x". Help text is
   rarely read. Every visual cue gets interpreted, so remove irrelevant decoration (Adams et al. Part II).
5. **Multiple representations only with signalled mapping.** When one representation constrains another (field
   lines ↔ arrows, Smith chart ↔ standing-wave plot), make them co-present and dyna-linked: hovering one highlights
   the corresponding point in the other. Learners find translating between representations hard (Ainsworth DeFT).
   Use shared colour per quantity across all tabs. Signalling and temporal/spatial contiguity have the largest
   meta-analytic support (Noetel et al.).
6. **Show the invisible, then reconnect to the measurable.** Ciechanowski pattern: demo first, then build from
   simple to real. Declare simplifications explicitly ("this model ignores…"). Slow time and highlight a few
   particles while fading the rest. Keep arrow lengths proportional while capping overlap, and say so. Offer a global
   pause. Introduce one representation at a time, each anchored to a familiar analogue.
7. **Ladder of abstraction.** Pair every concrete animation with a "step up" plot over a parameter (for example
   pattern vs scan angle, |Γ| vs frequency). Clicking the plot steps back down to that concrete case (Victor).
   Keep text readable without interaction; interaction is for going deeper (Victor, Explorable Explanations).
8. **Analogies help abstract EM waves.** Analogy-scaffolded instruction shifted 21% vs 7% of students to the correct
   answer on EM-wave items (Podolefsky & Finkelstein). Pair strings or water waves with TL pulses and rope with field
   lines (Belcher–Olbert's tension/pressure framing).
9. **Simulations can beat real equipment for concepts.** CCK users outperformed real-equipment users on circuit
   final-exam questions (0.593 vs 0.476) and built real circuits faster (Finkelstein et al.). Users "trust the
   simulation to be correct", which raises the bar on physical accuracy (Wieman). Matches the "physically correct or
   labelled" rule already in place.
10. **Feedback timing in practice.** Students give up after about 3 failed attempts, so the first hint must appear by
    attempt 2 and a worked step by attempt 3 (PrairieLearn data). Fade worked steps and ask "which principle?"
    (Atkinson/Renkl).
11. **Segment and let the learner pace.** Segmenting gives small-to-medium gains and reduces load (Rey et al.).
    Lessons should be short steps with "next" under learner control, not autoplay.
12. **Accessibility is design, not a retrofit.** Keyboard navigation and descriptions (PhET parallel DOM) and
    sonification help everyone and are essential for blind users (Tomlinson, Walker & Moore). On mobile: hit
    targets ≥ 44 px, avoid hover-only information, pinch-zoom on plots, a pause-all button for battery.
13. **Evaluate with validated instruments and g.** CSEM pre/post typically moves from 31% to 47% (g ≈ 0.23) under
    traditional teaching. Interactive engagement should beat that. Think-aloud with 4–6 students per feature catches
    most usability problems (PhET's protocol).

**Feature map:** cross-link tabs so that any quantity computed in one tab (Z0 from the capacitance solver, Γ from the
TL, the element pattern from Antennas) carries a "send to…" button. The guided-lesson layer (item 21) chains
permalinks (item 7). Challenge mode (item 6) reuses the POE gate (item 1) and worked overlays (item 19).
Misconception cards (item 20) are POE prompts with a fixed scene.

---

## 3. Niche and unusual ideas

1. **Feynman's "QED arrows" mirror.** Each mirror point adds a phasor exp(ik L(x)); the head-to-tail sum is a Cornu
   spiral. Cover the centre and almost no light arrives. Etch the ends into strips and they reflect one colour (a
   grating). *Check:* at 550 nm (playfulphysics setup) B = 1 for the whole mirror, 0.0009 for the left end only,
   1.53 for the etched end. S. https://playfulphysics.com/quantum-modern/mirror-sum-of-arrows ;
   https://alirad.space/demo/feynmanmirror/ ; https://www.eftaylor.com/software/OnePhotonExercises.pdf ;
   http://qed.wikina.org/animations/ . This bridges directly to the array-factor phasor sum in Antennas.
2. **Superluminal drag = numerical Cherenkov.** In the LW sandbox, dragging a charge faster than c breaks uniqueness
   of t_r and produces a shock cone. Turn the bug into a lesson: "why must t_r be unique?" S.
   https://github.com/deuterotheodore/electromagnetic-sandbox/
3. **Smith–Purcell "light from a grating with no light".** A slow electron over a grating radiates at
   λ = (a/m)(1/β − cos θ). Smith and Purcell (β ≈ 0.8) saw visible light at shallow angles (about 20°). S.
   https://arxiv.org/html/2208.02368v2
4. **Detached-loop topology counter.** In the dipole flux-function view, count closed loops per period and mark the
   null-ring birth (kr = √2 at ωt ≈ 45.8°). Few tools show *where* lines detach. S.
   https://benebsworth.com/lab/hertzian-dipole-detachment/
5. **Energy from both battery terminals.** A Poynting map of a DC loop: energy leaves both terminals and enters the
   resistor from the side (Galili & Goihbarg; Jackson; Morris & Styer's CircuitSurveyor, Java GPL-3). M.
   https://pubs.aip.org/aapt/ajp/article-abstract/80/6/552/1040637
6. **Schumann resonances.** The Earth–ionosphere spherical cavity (quantsim EM 11.3 lists it).
   f_n ≈ (c/2πa)√(n(n+1)) ≈ 10.6, 18.4… Hz ideal, about 7.8 Hz observed (unverified). Natural partner of tweeks.
   https://quantsim.ai/em/
7. **Angular momentum of circularly polarised light.** A half-wave plate flips the spin and receives torque
   τ = 2P/ω (Beth 1936). Animate E rotating through a wave plate with a torque gauge (unverified formula). EMANIM's
   birefringence presets are the visual model. S. https://emanim.szialab.org/
8. **Aharonov–Bohm as a phase picture.** Two-path interference around a solenoid. Fringe shift Δφ = qΦ/ħ with B = 0
   on the paths. Draw the vector-potential circulation and the phasor sum (unverified formula). S.
9. **Hertz's 1887 apparatus reconstruction.** Spark-gap dipole + loop receiver. Rotate the loop and see the
   induced-EMF lobes from the item-3 field (reconstruction, unverified dimensions). M.
10. **Meissner / London depth.** B(x) = B0 e^{−x/λ_L} in a slab, λ_L = √(m/(μ0 n e²)) (unverified). Compare with
    the skin effect (item 11): same diffusion-like decay, different physics (quantsim EM 6.4). S.
11. **Stealth by shaping.** 2-D physical-optics facet RCS: a flat plate's specular lobe vs a faceted diamond that
    throws the specular returns away from the radar (unverified approach). M.
12. **Tweek ear-training.** Play synthetic tweeks at different h and ask the user to estimate the ionosphere height
    from pitch (a challenge-mode template for item 13). S.

---

## 4. Existing tools worth studying

| Name | URL | Licence | Does well | Lacks / weak | Borrow |
|---|---|---|---|---|---|
| PhET (Radio Waves, Wave Interference, Capacitor Lab, CCK) | https://phet.colorado.edu | sims CC-BY; code open (licence not checked here) | research-tested interface rules, implicit scaffolding, accessibility (parallel DOM, sonification) | little upper-division EM; no Smith chart/TL transients | look-and-feel rules, startup simplicity, illuminating-case buttons |
| Falstad ripple tank (TS/WebGL) | https://github.com/pfalstad/ripplegl-ts | GPL-2+ | real-time 2-D waves in shaders, URL-loadable examples | scalar only, few quantitative readouts | example-file format, `?rol=` scene links, shader FDTD |
| Falstad emstatic / site licence | https://github.com/pfalstad/emstatic ; https://falstad.com/licensing.html | GPL-2+ (repo); site: non-commercial mods with credit | fast electrostatics with relaxation | old UI | relaxation-as-animation |
| quantsim.ai Electromagnetism (90 chapters, a sim each) | https://quantsim.ai/em/ | not stated (unverified) | every sim documents "The computation" and checks against Python | not interactive-lesson driven | the habit of a "what to notice / how computed" footer; check values |
| deuterotheodore electromagnetic-sandbox | https://github.com/deuterotheodore/electromagnetic-sandbox/ | not checked | exact LW with history buffer, Hermite interpolation, flux-quantised seeding, honest "known incompleteness" list | no detached loops | history-buffer design, seeding and two-pass balance |
| Emergent Mind "Radiating Charge" | https://www.emergentmind.com/visualizations/radiating-charge | not stated | light-signal field-line construction with aberration | single page | cheapest kink algorithm |
| MIT TEAL / TEALsim | https://web.mit.edu/8.02t/www/802TEAL3D/ ; https://meetings-archive.aps.org/mar/2007/j5/2/ | "liberal open source" (per abstract) | DLIC movies, field-line motion ∥ Poynting, studio pedagogy (Dori & Belcher, N = 811) | Java 3D era; movies not interactive | rope/tension narrative, energy-flow animations |
| CircuitSurveyor | https://pubs.aip.org/aapt/ajp/article-abstract/80/6/552/1040637 | GPL-3 (Java) | Poynting flow around circuits | dated | scenario for item 5 / niche 5 |
| EMANIM | https://emanim.szialab.org/ ; https://emanimclassic.szialab.org/ | Classic: public domain; web: free | polarisation, birefringence, dichroism presets with hints; permalinks, GIF export | only E shown; no boundaries | preset-plus-hint pattern, permalink |
| EM GeoSci em-apps | https://github.com/geoscixyz/em-apps | MIT | geophysics EM notebooks, case histories | Jupyter, stale deps | field-and-flux explanations for induction |
| Ciechanowski articles | https://ciechanow.ski/airfoil/ ; https://ciechanow.ski/sound/ | proprietary (study only) | demo-first, staged representations, time controls, declared simplifications | accessibility of sliders (CSS-Tricks note) | narrative sequencing, representation staging |
| Bret Victor essays | https://worrydream.com/ExplorableExplanations/ ; https://worrydream.com/LadderOfAbstraction/ | essays | reactive documents, step up/down abstraction | not EM | ladder-of-abstraction linking |
| PrairieLearn | https://lagrange.mechse.illinois.edu/pubs/WeHeZi2015/WeHeZi2015.pdf | open source (licence unverified) | randomised variants, mastery model, used at UIUC | not a simulator | question-generator pattern; a possible LMS bridge for the course |
| PhysSandbox / OpenWorldLab / playfulphysics | https://physandbox.com/electricity/cherenkov-cone ; https://openworldlab.org/fun/electromagnetism/cherenkov ; https://playfulphysics.com/quantum-modern/mirror-sum-of-arrows | not stated | short sims with "predict first", "what the model leaves out", worked answers | shallow | card text pattern: Predict / Try / What you should see / Leaves out |
| CMA-Diagram (Python), fibub plasma calc | https://github.com/CMA-Lab/CMA-Diagram ; https://fibub.com/science/plasma-waves/ | not checked | multi-species CMA + wave-normal surfaces | desktop/web only | Stix formulas, preset plasmas |
| CSD2 Current-Density-Analyzer | https://github.com/tymancjo/Current-Density-Analyzer | not checked | filament method for skin + proximity | Python, O(N³) | algorithm for item 11 |
| planex2d skin-effect example | https://planex2d.org/docs/examples/skin-effect.html | not checked | Bessel check values vs FEM | — | unit-test numbers |
| OneParticle (E. F. Taylor) / wikina QED animations | https://www.eftaylor.com/software/OnePhotonExercises.pdf ; http://qed.wikina.org/animations/ | free | sum-over-paths exercises | Windows executables | exercise sequence for niche 1 |
| OVGU TET Feldanimationen | https://www.tet.ovgu.de/Lehre/Feldanimationen/Strahlungsfeld+des+Hertzschen+Dipols.html | not stated | two-dipole flux function derivation | static | closed form for array field lines |

---

## 5. Pitfalls

- **Field-line density lies in 2-D.** Equal-angle seeding in a plane does not encode 1/r² flux. In meridional
  contour plots, density ∝ ρ|E|. Label it, or seed by flux (Fibonacci sphere in 3-D). Students already misread
  density (Bollen), so do not make it worse.
- **Field lines ≠ trajectories.** Any tracer-particle mode must visibly diverge from field lines for massive
  particles (Törnkvist). Don't animate "charges sliding along lines" in electrostatics.
- **Moving field lines are a convention.** The Belcher–Olbert velocity is non-unique, valid for discrete sources in
  quasi-statics, and can exceed c in radiation fields. Label it.
- **Retarded-time solver traps:** linear interpolation of history makes the acceleration term spiky. Clamp pointer
  jitter. Handle "before history" as uniform motion. Superluminal drags break root uniqueness (shock artefacts). Cap
  β < 0.95 by default.
- **Topology vs causality.** Choosing which lines to draw from *present* positions makes line topology change
  instantly even if geometry is retarded (deuterotheodore). Disclose, or seed from retarded positions.
- **Detached radiation loops** are invisible to charge-seeded tracers. Use the flux-function contour method for
  dipoles.
- **Boris pusher:** exact energy in pure B, but the E×B drift is wrong at large Δt·ω_c, so cap the step.
- **Skin-effect Bessel functions** of complex argument overflow for a/δ ≳ 20. Switch to the asymptotic form.
- **Microwave "chocolate test"** gives up to 2× error when two modes overlap. Teach it rather than hide it.
- **Veritasium circuit:** "lights after d/c" depends on the detection threshold and ground reflections. Present the
  ramp as approximate and say what is left out (McDonald).
- **Animation-only lessons** (DLIC movies) reduce students to passive viewers (Belcher admits this). Always attach a
  control or a prediction.
- **Over-guidance and expertise reversal:** forced step-throughs annoy advanced students. Lessons must be skippable
  and the sandbox always reachable.
- **Seductive detail:** decorative glow, sound or particles not tied to the learning goal reduce learning (Mayer
  coherence). Keep effects off by default or tie them to physics (colour = sign of radiation field).
- **Performance cliffs in wasm on 2 cores:** dense O(N³) solves (filament method), 256²+ FDTD with many steps per
  frame, and per-pixel LIC on CPU. Use workers, coarser grids during drag, and refine on release. egui repaints every
  frame while animating, so pause when the tab is hidden.
- **Randomised challenges:** random parameters can create degenerate cases (Z_L = Z0, matched stub of length 0) or
  numerically ill-posed ones. Generators need rejection rules and unit tests over many seeds (Chen et al. on
  parameter-variation difficulty).
- **Accessibility debt:** custom painter widgets are invisible to screen readers unless explicitly exposed;
  Ciechanowski's sliders are a cautionary example.

---

## 6. Sources (all opened or returned by search)

Pedagogy
- https://arxiv.org/abs/1306.6544 — Podolefsky, Moore, Perkins: implicit scaffolding strategies (scope, sequence, opening screen, ranges, illuminating cases).
- https://phet.colorado.edu/publications/archive/PhET%20interview%20Paper%20Part%20II.pdf — Adams et al.: interface guidelines from 200+ interviews (fetched).
- https://www.science.org/doi/10.1126/science.1161948 — Wieman, Adams, Perkins: PhET features, Radio Waves start-simple finding.
- https://journals.aps.org/prper/pdf/10.1103/PhysRevSTPER.6.020117 — engaged exploration with wave interference sim.
- https://doi.org/10.1063/1.4789712 — Paul, Podolefsky, Perkins: "guiding without feeling guided".
- https://pubs.rsc.org/rp/article/14/3/257/416444/Interactive-simulations-as-implicit-support-for — implicit support for guided inquiry.
- https://works.swarthmore.edu/cgi/viewcontent.cgi?article=1202&context=fac-physics — Crouch et al.: observe/predict/discuss data.
- https://www.inf.ufpr.br/alexd/REPRESENTACOES_EXTERNAS/Ainsworth_2006.pdf — Ainsworth DeFT: functions of multiple representations.
- https://lagrange.mechse.illinois.edu/pubs/WeHeZi2015/WeHeZi2015.pdf — PrairieLearn randomisation and persistence data.
- https://zilles.cs.illinois.edu/papers/chen_parameter_variation_aied_2019.pdf — parameter variation and item difficulty.
- https://journals.aps.org/prper/pdf/10.1103/PhysRevSTPER.1.010103 — Finkelstein et al.: CCK vs real equipment.
- https://doi.org/10.1119/1.1371296 — CSEM (Maloney et al.): 31% → 47%.
- https://pubs.aip.org/aapt/ajp/article-abstract/74/12/1143/1042171 — Planinić: induction the hardest CSEM area.
- https://doi.org/10.1119/1.17265 — Törnkvist et al.: confusion by representation (field lines).
- https://doi.org/10.1103/physrevphyseducres.13.020109 — Bollen et al.: vector-field representation difficulties.
- https://journals.aps.org/prper/pdf/10.1103/PhysRevPhysEducRes.12.020102 — Cao & Brizuela: review of field-line conceptions.
- https://doi.org/10.1119/1.19144 — Ambrose et al.: light as an EM wave, student difficulties.
- https://journals.aps.org/prper/pdf/10.1103/PhysRevPhysEducRes.12.010135 — visualising light waves; "sinusoid confines the field" misconception.
- https://www.per-central.org/items/perc/4254.pdf — Berger: students cannot say where the "planes" are in a plane wave.
- https://doi.org/10.1119/perc.2018.pr.wilson — Wilson & Beichner: animated vector field vs traditional plane-wave picture.
- https://doi.org/10.1103/physrevstper.3.010109 — Podolefsky & Finkelstein: analogical scaffolding for EM waves.
- https://peer.asee.org/development-of-an-electromagnetics-course-concept-inventory.pdf — Rowe & Smaill: EE EM misconception areas (phasors vs vectors, dB).
- https://peer.asee.org/electromagnetics-misconceptions-how-common-are-these-amongst-first-and-second-year-electrical-engineering-students.pdf — EE misconceptions survey.
- https://opus.lib.uts.edu.au/bitstream/10453/153842/2/Daniel_2012_Addressing%20student%20misconceptions.pdf — phasor ILDs: lead/lag, rms addition.
- https://www.engr.colostate.edu/~notaros/Papers/APM_EM_Education_2021.pdf — Notaroš: conceptual questions, EMCI.
- https://doi.org/10.2991/icetms.2013.124 — Smith-chart programming exercise in a microwave course.
- https://www.nationalacademies.org/read/13078/chapter/4 — NAP: design features (goals, scaffolding, user control, Plass content manipulation).
- https://doi.org/10.1016/j.edurev.2025.100730 — Cromley & Chen meta-analysis of Mayer principles.
- https://link.springer.com/article/10.1007/s10648-018-9456-4 — segmenting meta-analysis.
- https://link.springer.com/article/10.1007/s11423-020-09748-7 — signalling meta-analysis.
- https://journals.sagepub.com/doi/10.3102/00346543211052329 — Noetel et al. meta-meta-analysis of multimedia design.
- https://doi.org/10.1037/0022-0663.95.4.774 — Atkinson, Renkl, Merrill: fading + self-explanation.
- https://link.springer.com/article/10.1023/B:TRUC.0000021815.74806.f6 — Renkl et al.: how fading works.
- https://arxiv.org/abs/2307.06315 — worked examples in upper-division physics, expertise reversal.
- https://doi.org/10.1145/3192714.3192817 — PhET parallel DOM accessibility.
- https://doi.org/10.1145/3313831.3376886 — description + sonification study.
- https://doi.org/10.1145/3234695.3241009 — multimodal John Travoltage sim.
- https://journals.sagepub.com/doi/10.1177/1064804618797399 — sonic interaction design for PhET.
- https://worrydream.com/ExplorableExplanations/ — Victor: reactive documents, explorable examples.
- https://worrydream.com/LadderOfAbstraction/ — Victor: stepping up and down abstraction.
- https://learn-ui.com/chapters/explaining/explorable-explanations — analysis of Ciechanowski's method (fetched).
- https://joshuamorris.info/notes/2026/09/25/worth-wandering-bartosz-ciechanowski/ — commentary on his interactive models.
- https://ciechanow.ski/airfoil/ — staged flow representations, time slider, "frozen arrows" note (fetched).
- https://ciechanow.ski/sound/ ; https://ciechanow.ski/lights-and-shadows/ — openings, declared simplifications.
- https://css-tricks.com/bartosz-ciechanowskis-interactive-blog-posts/ — accessibility criticism of his sliders.
- https://doi.org/10.1207/s15327809jls1402_3 — Dori & Belcher: TEAL learning outcomes (N = 811).
- https://meetings-archive.aps.org/mar/2007/j5/2/ — Belcher: guided inquiry framework essential; TEALsim open source.

Physics and tools
- https://arxiv.org/abs/0802.4034 — Belcher & Koleci: animated textures, ideal representation mix, not real time then.
- https://web.mit.edu/8.02t/www/802TEAL3D/visualizations/resources/FieldLineMotion.pdf — Belcher & Olbert: field-line velocity ∥ Poynting, limits.
- https://web.mit.edu/8.02t/www/802TEAL3D/visualizations/resources/DLICArticle.pdf — Sundquist: DLIC.
- https://www.scitepress.org/PublishedPapers/2012/38437/38437.pdf — WebGL LIC with hierarchical integration.
- https://research-portal.uu.nl/ws/files/92891882/cgf.13992.pdf — IBFV/OLIC real-time web parameters.
- https://quantsim.ai/em/ — 90-chapter EM course with a sim per chapter (fetched).
- https://quantsim.ai/em/m12/c12-1/sims/shell/index.html — retarded shell sim, method notes.
- https://quantsim.ai/qft/m02/c2-4/sims/radiation/index.html — LW per-pixel Newton solve, Larmor/Liénard comparison.
- https://quantsim.ai/em/m12/c12-2/sims/lines/index.html — dipole flux function + marching squares.
- https://quantsim.ai/em/m16/c16-5/sims/cone/index.html — Cherenkov retarded-time quadratic.
- https://quantsim.ai/em/m19/c19-4/sims/raycloak/index.html — cloak ray tracer method.
- https://quantsim.ai/optics/m10/c10-1/sims/bands/index.html — Bragg bands method.
- https://github.com/deuterotheodore/electromagnetic-sandbox/ — LW sandbox design notes.
- https://www.emergentmind.com/visualizations/radiating-charge — light-signal field lines with aberration.
- https://alexchoi.me/demos/em_field_visualizer.html — 3-D LW visualiser.
- https://zmatt.net/electromagnetic-radiation-from-accelerating-charges/ — outside-in field-line tracing.
- https://playfulphysics.com/induction-waves/kicked-charge-kink — kicked-charge sim framing.
- https://imaginingphysics.com/accelerating-charge/index.html — contraction on/off comparison.
- https://github.com/c8501024/DipoleFieldLines — stream-function derivation and the −j pitfall.
- https://benebsworth.com/lab/hertzian-dipole-detachment/ — null-ring check values.
- https://www.tet.ovgu.de/Lehre/Feldanimationen/Strahlungsfeld+des+Hertzschen+Dipols.html — two-dipole flux function.
- https://phy.ntnu.edu.tw/~changmc/Teach/CE/latex/20.pdf — lecture notes: contours of W are E lines.
- https://doi.org/10.1119/1.1819932 ; https://doi.org/10.1119/1.18112 ; https://pubs.aip.org/aapt/ajp/article-abstract/80/6/552/1040637 — energy flow in circuits.
- http://kirkmcd.princeton.edu/examples/transient.pdf — McDonald: long-circuit transient numbers.
- https://arxiv.org/abs/2501.03896 — miniature Veritasium experiment.
- https://www.youtube.com/watch?v=aqBDFO1bEs8 ; https://www.youtube.com/watch?v=2Vrhk5OjBP8 ; https://www.youtube.com/watch?v=iph500cPK28 — response videos (search results).
- https://www.scielo.org.ar/scielo.php?pid=S2250-61012024000100105&script=sci_arttext — Spanish analysis of the problem.
- https://pubs.aip.org/ajp/article/51/4/323/570367 — Bohren: particle absorbing more than incident light.
- https://doi.org/10.1070/pu1983v026n10abeh004523 — Paul & Fischer: light absorption by a dipole, energy-flow lines.
- https://ncbi.nlm.nih.gov/pmc/articles/PMC5684246/ — Poynting streamlines, σ formulas, aperture finding.
- https://doi.org/10.1103/physrevb.70.035418 — energy flow around a Mie particle.
- https://doi.org/10.1109/map.2023.3260637 — Poynting streamline method for receiving antennas.
- https://www.particleincell.com/2011/vxb-rotation/ — Boris method steps.
- https://bp-pub.pppl.gov/pub_report/2013/PPPL-4872.pdf — why Boris is good (volume preserving).
- https://nezahb-max.github.io/particle-dynamics.html — magnetic mirror in browser, loss cone.
- https://arxiv.org/abs/1701.05605 — Higuera–Cary pusher, Boris drift error.
- https://cpoli.github.io/physicskit/api/gallery/plasma/single_particle/plot_02_boris_pusher.html — Boris check.
- https://github.com/CMA-Lab/CMA-Diagram ; https://fibub.com/science/plasma-waves/ ; https://henry2004y.github.io/PlasmaWaves/cold.html ; https://cpoli.github.io/physicskit/api/gallery/plasma/waves/plot_02_cma_diagram.html ; https://warwick.ac.uk/fac/sci/physics/research/cfsa/people/branke/plasmawavesanalyzer/help/ ; https://www.compxco.com/cma.html — cold-plasma tools and formulas.
- https://arxiv.org/abs/physics/0607205 — Schurig, Pendry, Smith: ray tracing in transformation media.
- https://arxiv.org/abs/physics/0607242 — Cummer et al.: cylindrical cloak parameters.
- https://resolver.tudelft.nl/uuid:769ac095-ae4e-45f5-ba76-344a89014121 ; https://library.wolfram.com/infocenter/Articles/7033/ — cloak simulation code references.
- https://github.com/pfalstad/ripplegl-ts ; https://github.com/pfalstad/ripplegl ; https://github.com/pfalstad/emstatic ; https://falstad.com/licensing.html ; https://www.falstad.com/wave2d-java/ ; https://github.com/pfalstad?tab=repositories — Falstad code and licences.
- http://qed.wikina.org/animations/ ; https://alirad.space/demo/feynmanmirror/ ; https://faculty.washington.edu/seattle/physics541/2012-path-integrals/sum-over-paths.pdf ; http://dtamayo.github.io/sandbox.html ; https://www.eftaylor.com/software/OnePhotonExercises.pdf ; https://playfulphysics.com/quantum-modern/mirror-sum-of-arrows — sum-over-paths demos.
- https://emanim.szialab.org/ ; https://emanimclassic.szialab.org/ ; https://szialab.org/software/ ; https://alternativeto.net/software/emanim-online/about/ — EMANIM.
- https://physandbox.com/electricity/cherenkov-cone ; https://www.mysimulator.uk/physics/2d-cherenkov-radiation-lab/ ; https://openworldlab.org/fun/electromagnetism/cherenkov ; https://tellurion.dev/playgrounds/_heroes/cherenkov-radiation-cone-3d/index.html ; https://elysiatools.com/en/visualizations/cherenkov-radiation — Cherenkov sims.
- https://arxiv.org/abs/1710.05358 ; https://arxiv.org/html/2208.02368v2 ; https://plab.nju.edu.cn/media/pdf/164.pdf — Smith–Purcell relation.
- https://wiki.jlab.org/ciswiki/images/3/33/CASA_SynchrotronRadiation.pdf ; http://kirkmcd.princeton.edu/examples/synchrad.pdf — Larmor, beaming, critical frequency.
- https://physandbox.com/electricity/skin-effect ; https://github.com/tymancjo/Current-Density-Analyzer ; https://planex2d.org/docs/examples/skin-effect.html ; https://www.mysimulator.uk/electromagnetism/skin-effect/ ; https://airinductsim.com/modules/field-solver-2d ; https://www.femm.info/doku/doku.php?id=proximityloss — skin/proximity.
- https://www.emfieldsandwaves.com/waveguides/cavity-resonators/worked-example-7-8-1/ ; https://explorehall.com/en/experience/microwave-oven/ ; http://spiff.rit.edu/classes/phys283/lectures/three_d/hauck.pdf ; https://labs.randsim.com/blog/map-hot-cold/ — microwave oven modes.
- https://em.geosci.xyz/ ; https://em.geosci.xyz/apps.html ; https://github.com/geoscixyz/em-apps ; https://github.com/geoscixyz/em/tree/main — EM GeoSci.
- https://doi.org/10.1071/ph670101 ; https://spark.iop.org/sferics-tweeks-and-whistlers ; https://joebarbere.github.io/jansky/notebooks/40_lightning_sferics/ ; https://doi.org/10.1071/ph640088 ; https://angeo.copernicus.org/articles/26/1451/2008/angeo-26-1451-2008.pdf — sferics, tweeks, whistlers.
- https://physandbox.com/optics/photonic-crystal-1d ; https://github.com/A-Magpie/Photonic-Bandgap-TMM-Simulation ; https://cpoli.github.io/physicskit/api/gallery/optics/interference/plot_photonic_crystal_band_gap.html ; https://ohmwork.dev/learn/em8/band-structure-lab — photonic crystals.
- https://doi.org/10.1109/cleoe-eqec.2017.8087726 — WebGL FDTD in the browser.
