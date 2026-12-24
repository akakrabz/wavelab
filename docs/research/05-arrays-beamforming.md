# 05 — Antenna arrays, beamforming and pattern synthesis (classroom to niche)

Research tool: Exa (web_search_exa / web_fetch_exa) worked throughout; no fallback needed. Check values marked "(computed)" were produced by me in a Python cell (NumPy/SciPy `chebwin`, `taylor`, direct array-factor summation and numerical integration) and cross-checked against published values where one exists.

## 1. Summary

Arrays are the natural next step after Wavelab's v1 uniform-linear-array tab, and nearly everything here is cheap to compute: an array factor is a sum of N complex exponentials, so linear, planar, circular and conformal patterns, u–v grating-lobe diagrams, tapers, quantisation and squint all run live in wasm on 2 cores. The big teaching wins come from a few views working together: (1) the Schelkunoff z-plane, where you drag zeros on the unit circle and watch the visible arc, (2) a u–v (sine-space) map with the lattice's grating-lobe circles, (3) a synthesis panel that compares binomial, Dolph–Chebyshev, Taylor and Bayliss tapers with live SLL, HPBW, taper-efficiency and directivity readouts, and (4) a "real hardware" panel for phase-shifter bits, true-time delay vs phase steering, element failures and active reflection. Then there is a signal-processing layer (MVDR, MUSIC, ESPRIT, LMS on simulated snapshots) and a niche layer: Butler/Rotman beamformers, Van Atta retro-arrays, metasurfaces and RIS, time-modulated and frequency-diverse arrays, OAM, near-field focusing and radio-interferometry u–v coverage.

## 2. Feature ideas, ranked

Conventions used below: N elements, spacing d, k = 2π/λ, ψ = kd cos θ + β (θ from the array axis) or ψ = kd(sin θ − sin θ0) (θ from broadside). u = sin θ cos φ, v = sin θ sin φ. The visible region is u² + v² ≤ 1.

### DO NEXT (top 8)

#### 1. Schelkunoff z-plane / unit-circle explorer (interactive)
- *What the user sees and does:* A complex plane with the unit circle. The visible arc (|ψ| range) is highlighted, and draggable zeros sit beside a live polar/rectangular pattern. Sliders for d/λ and β turn the arc's length and centre. Presets: uniform (Nth roots of unity minus 1), binomial (all zeros at −1), Dolph, Taylor. A readout shows the weights, which are the polynomial coefficients. Moving a zero off the circle turns a null into a dip; a "flip to 1/z*" button shows that the power pattern is unchanged.
- *Physics/math:* AF(z) = Σ a_n zⁿ = a_{N−1} Π(z − z_i), with z = e^{jψ}. On the unit circle |AF| = |a_{N−1}| Π 2|sin((ψ − α_i)/2)|. The visible arc spans 2kd, centred at β. It covers the whole circle at d = λ/2 and overlaps itself (grating lobe) for d > λ/2 once it passes z = 1 twice. |z − z_i| = |z_i|·|z − 1/z_i*| on |z| = 1, so a zero and its reflection give the same power pattern (choosing all zeros inside gives the minimum-phase weight set).
- *Algorithm:* Expand the polynomial from its roots (O(N²); N ≤ 64 trivial). Evaluate the pattern at 2–4k points. Real time.
- *Effort:* S–M.
- *Check values:* Uniform N=6 at d=λ/4: only the zeros at ψ = ±60° are visible, giving nulls at θ = 48.2° and 131.8° from the axis. Schelkunoff design with d=λ/4 and nulls at θ = 0°, 90°, 180° → zeros at z = j, 1, −j → (z−j)(z−1)(z+j) = z³ − z² + z − 1, weights −1, 1, −1, 1 (Balanis Ex. 7.1). Visible span = 2kd: 90° of ψ at d = λ/8, 180° at λ/4.
- *Sources:* ohmwork.dev array-polynomials and schelkunoff-synthesis; Orfanidis ch19 §19.5; BYU ECEn 665 notes ln10; TU le428 chap7.

#### 2. u–v (sine-space) pattern map plus grating-lobe diagram for planar lattices
- *What the user sees and does:* A heat map of |AF(u,v)| in dB over the unit disk, drawn with the painter, plus an overlay of the lattice's reciprocal points (grating-lobe circles of radius 1 centred at every reciprocal-lattice point). The scan point (u0, v0) can be dragged. The "grating-lobe-free scan region" is shaded, as in MATLAB's Sensor Array Analyzer. Lattice choices: rectangular (dx, dy), triangular/hexagonal (lattice angle γ), circular aperture cut from a grid, random.
- *Physics/math:* AF(u,v) = Σ a_n exp(jk[x_n(u−u0) + y_n(v−v0)]). For a rectangular lattice the grating lobes sit at (u0 + pλ/dx, v0 + qλ/dy). For a triangular lattice with rows offset by dx/2 and spaced dy, the reciprocal lattice is also triangular. No visible grating lobe means no reciprocal-lattice point other than (0,0) lies within distance 1 + |scan| of the origin. The 1-D rule is the onset d = λ/(1 + |sin θ0|).
- *Algorithm:* A 256×256 grid × N = 256 elements is 16.8 M complex multiply-adds, about tens of ms in wasm on one thread (an estimate, unverified). A rectangular lattice with separable weights factors into AF_x(u)·AF_y(v), which costs O(N_x·grid + N_y·grid) and is instant. A uniform grid can also use a zero-padded 2-D FFT (arraybeam does this). Recompute on drag in a worker or rayon-style chunks; show a coarse 64² pass first.
- *Effort:* M.
- *Check values:* Onset d/λ = 0.6667 at 30°, 0.5858 at 45°, 0.5359 at 60° (computed). The USAFA demo trips its warning at 0.80λ/30°. For d = 1.5λ at broadside the lobes are at 0° and ±41.3° (ADI Part 2). Visibility table (MATLAB): λ/d ≥ 2 never; 1 ≤ λ/d < 2 for some scans; λ/d < 1 always.
- *Sources:* MathWorks plotGratingLobeDiagram and the Sensor Array Analyzer page; ADI Phased Array Patterns Part 2; USAFA ECE-495 demo; arraytool `pattern_uv`.

#### 3. Taper and synthesis workbench (uniform, binomial, Dolph–Chebyshev, Taylor n̄, Hann/Hamming/Blackman), with readouts
- *What the user sees and does:* Choose N, d, SLL and n̄, and see the weights as a stem plot and the pattern in dB. A table updates live: peak SLL, HPBW, the beam-broadening factor versus uniform, taper efficiency η_t = |Σa|²/(N Σ|a|²), and directivity. A toggle overlays two tapers. A warning appears when Dolph weights turn non-monotonic (edge spikes).
- *Physics/math:*
  - Uniform: AF = sin(Nψ/2)/(N sin(ψ/2)). HPBW ≈ 0.886 λ/(Nd) rad at broadside, broadening as 1/cos θ0 when scanned. First sidelobe → −13.26 dB as N → ∞.
  - Binomial: weights C(N−1, n), no sidelobes at d ≤ λ/2.
  - Dolph: AF = T_{N−1}(z0 cos(ψ/2)), with z0 = cosh(arccosh(R)/(N−1)) and R = 10^{SLL/20}.
  - Taylor: SF(v) = sinc(v) Π_{n<n̄}(1 − v²/u_n²)/(1 − v²/n²), where u_n = σ√(A² + (n − ½)²), A = arccosh(R)/π and σ = n̄/√(A² + (n̄ − ½)²). The aperture is I(p) = 1 + 2 Σ_{m<n̄} F_m cos(mπp), with F_m = [(n̄−1)!]²/((n̄−1+m)!(n̄−1−m)!) Π(1 − m²/u_n²). Sample I(p) at the element positions.
- *Algorithm:* All closed form, O(N·n̄). Find the SLL as the maximum outside the first nulls on a dense grid of about 10⁴–10⁵ points. Get directivity by 1-D trapezoid integration (item 5).
- *Effort:* M.
- *Check values (computed unless noted):*
  - Uniform PSL: N=8 −12.80 dB, N=10 −12.97, N=16 −13.15, N=64 −13.25, N=1000 −13.26. The sinc limit is −13.2615 dB. The HPBW constant 2x₃dB = 0.8859. ECE 444 L22 lists −12.8 dB/13.7° for 8 elements at d = 0.467λ.
  - Dolph–Chebyshev weights at d = λ/2, normalised to a centre value of 1 and listed edge → centre (PSL verified equal to the design value in every case):

| N | −20 dB | −30 dB |
|---|---|---|
| 5 | 0.5176, 0.8326, 1 | 0.3185, 0.7683, 1 |
| 6 | 0.5406, 0.7768, 1 | 0.2956, 0.6837, 1 |
| 7 | 0.5439, 0.6942, 0.9157, 1 | 0.2642, 0.5683, 0.8738, 1 |
| 8 | 0.5799, 0.6603, 0.8751, 1 | 0.2622, 0.5187, 0.8120, 1 |
| 9 | 0.6014, 0.6153, 0.8121, 0.9503, 1 | 0.2527, 0.4589, 0.7194, 0.9229, 1 |
| 10 | 0.6416, 0.5944, 0.7780, 0.9214, 1 | 0.2575, 0.4300, 0.6692, 0.8780, 1 |

  - Note the N=10, −20 dB row: the edge weight is larger than its neighbour (non-monotonic), which is the classic Dolph edge spike that McNamara's thesis tabulates for 2N = 20.
  - Balanis Ex. (N=10, 26 dB), edge-normalised: published 1, 1.357, 1.974, 2.496, 2.789; computed 1, 1.355, 1.968, 2.479, 2.769. The 0.7 % gap is probably the hand-rounded z0 = 1.0851 (my reading, unverified). A unit test should use a 1 % tolerance against the textbook, or exact values from its own Chebyshev expansion.
  - Dolph directivity N=10, d=λ/2: 9.62 (−20 dB) and 8.47 (−30 dB), against 10.0 for uniform (computed).
  - ECE 444 L22 eight-element table: Chebyshev −30 dB = 26, 52, 81, 100 % with a 1.28 broadening factor, η_t = 0.841. Taylor −30 dB n̄=4 = 29, 53, 82, 100 %, with the actual PSL only −28.3 dB on 8 elements.
  - Taylor (SciPy `taylor`, norm=True, half array edge → centre). N=16, −30 dB, n̄=4: 0.2523, 0.3223, 0.4436, 0.5888, 0.7323, 0.8555, 0.9459, 0.9939, PSL −30.05 dB. N=20, −25 dB, n̄=5: PSL −25.11 dB. N=10, −25 dB, n̄=2: PSL −23.01 dB (too few elements or too small an n̄ undershoots).
  - Taylor F_m for −20 dB, n̄=5: A = 0.9528, σ = 1.0870, F = 0.1300, 0.0217, −0.0243, 0.0130. This matches Ohmwork's worked Balanis Ex. 7.6, which gives a 7.9° beam for a 7λ line source.
  - Largest n̄ with a monotonic taper: 3 at −20 dB, 5 at −25, 7 at −30, 9 at −35, 11 at −40 (Ohmwork, quoting Hansen).
  - phased-array-modeling docs (1000 elements): −30 dB n̄=4 → 85 % efficiency, 1.27 beamwidth factor.
- *Sources:* ECE 444 L22; ohmwork Taylor line sources; antenna-theory.com dolph.php and dolph2.php; NPTEL lecture 8 (Balanis example); McNamara 1986 thesis (UCT); phased-array-antenna-model tapering theory; arraytool docs.

#### 4. Phase-shifter quantisation, element failures and amplitude errors ("real hardware" panel)
- *What the user sees and does:* Sliders for phase bits b (0 = ideal, 1–8), attenuator bits, random amplitude/phase error σ and element-failure percentage (fixed random seed, so raising the failure rate only adds failures). The user sees quantisation lobes appear at predicted angles, the sawtooth phase-error plot across the aperture, and a "dither phase" toggle.
- *Physics/math:* Steering phase α_n = −k x_n sin θ0, rounded to multiples of 2π/2^b. Beam-angle resolution is not the LSB: θ_res ≈ arcsin(LSB_phase/(πN)) for λ/2 spacing (ADI Eq. 2; state it as "approximately"). The worst case is when the error alternates 0, LSB/2. ADI gives those beam angles by its Eq. 3 (odd n < 2^b): for 2 bits they are ±14.5° and ±48.6°. The worst QSLL is about −7.5 dB at 2 bits, improving about 6 dB per bit and independent of aperture size. Random errors raise the mean sidelobe floor by about σ²/(η_t N) (Ruze-type estimate, unverified for exact form). Failed elements set a_n = 0.
- *Algorithm:* Trivial: recompute the weights, then reuse the AF evaluator.
- *Effort:* S.
- *Check values:* 2-bit, 30-element: −7.5 dB lobe near −50° when steered to +14.5° (ADI). For a 30-element array the 90° LSB still gives about 1° pointing resolution (ADI). John Hodge's simulator: 3-bit plus 15 % failures lift a −36.5 dB floor to −17.5 dB and cost 0.49 dB of directivity. Durbin's visualizer has the same controls.
- *Sources:* ADI Phased Array Antenna Patterns Part 3; john-hodge.com blog; jasondurbin.github.io PhasedArrayVisualizer.

#### 5. Exact directivity calculator, scan loss and beam broadening
- *What the user sees and does:* A readout of D (dBi) for the current array, compared with the approximations 2Nd/λ (broadside), 4Nd/λ (endfire) and 4πA cos θ0/λ² (large planar). A plot shows D vs scan angle with the element pattern cos^q θ, and HPBW vs scan.
- *Physics/math:* D = 4π|AF_max|²/∫|AF|²dΩ. For a linear array along z with an isotropic element, D = |Σa_n|²/Σ_m Σ_n a_m a_n* sinc(k d (m−n))·e^{jβ(m−n)} (closed form, with sinc(x) = sin x/x). This is exact and needs no grid, so it makes a good unit test. For a uniform array at d = λ/2, D = N exactly. Planar scan loss: projected aperture ∝ cos θ0, and the element pattern adds cos^q. HPBW(θ0) ≈ HPBW_broadside/cos θ0 until near endfire.
- *Algorithm:* Use the double-sum formula, O(N²), for linear arrays. For planar arrays, use a θ–φ grid with sin θ weighting, or a u–v grid with a 1/cos θ Jacobian (watch the singularity at the rim). Hodge integrates on 0.5° × 1°.
- *Effort:* S–M.
- *Check values:* Uniform N=10, d=λ/2: D = 10.000. Ordinary endfire N=10, d=λ/4: D = 10.000 (computed). Planar: an 8×8 uniform array has a 12.7° beamwidth and −13.5 dB sidelobes, and a 10×10 Taylor array loses 1.4 dB of directivity steered from broadside to 45° (Hodge, with a cos^1.2 element).
- *Sources:* ohmwork array-polynomials ("exact directivity"); radiance.ece.utoronto.ca ece1229 arraydir.pdf; john-hodge.com.

#### 6. Beam squint: true-time delay vs phase steering, with an instantaneous-bandwidth sweep
- *What the user sees and does:* Pick a centre frequency f0, a bandwidth and a scan angle. A waterfall or overlaid patterns over frequency show the beam walking (phase shifters) or staying put (TTD). Also a hybrid view: TTD at subarray level and phase inside each subarray, which shows "subarray squint" and the grating-like lobes that follow from it.
- *Physics/math:* With phase steering, the phase is fixed at f0: sin θ(f) = (f0/f) sin θ0. Squint is Δθ ≈ −(Δf/f0) tan θ0, larger below f0 and zero at broadside. With TTD, τ_n = x_n sin θ0 / c, so there is no squint. Rule of thumb for the bandwidth before the beam moves by half its HPBW: B/f0 ≈ HPBW/(2 tan θ0) (derived here from the squint formula, not checked against a source). For subarrays with TTD at each subarray centre and phase inside, the error is periodic across subarrays, giving lobes at the subarray grating positions.
- *Algorithm:* Evaluate the AF at M frequencies (M ≈ 32–64). Cheap.
- *Effort:* S.
- *Check values:* ADI Part 2 example: X-band 10 GHz ± 1 GHz, 32 elements at λ/2. Squint is zero at θ0 = 0. A lower frequency deflects the beam further from boresight. MATLAB's plotGratingLobeDiagram takes f0 ≠ f so the squint can be estimated.
- *Sources:* ADI Part 2; Microwaves & RF Part 5; MathWorks plotGratingLobeDiagram.

#### 7. Adaptive beamforming and DOA lab (Bartlett, MVDR/Capon, MUSIC, root-MUSIC, ESPRIT) on simulated snapshots
- *What the user sees and does:* Place up to 5 sources (angle, power, coherent or not) and noise SNR, and set the snapshot count K and array N/d. Live spatial spectra appear on one plot: Bartlett, MVDR and MUSIC. An eigenvalue "scree" plot shows the signal/noise split; root-MUSIC roots are drawn in the z-plane (re-using item 1); ESPRIT estimates are marked as ticks. Drag two sources together to watch which method resolves them first; make them coherent to watch MUSIC fail until forward-backward averaging or spatial smoothing is switched on.
- *Physics/math:* x(t) = A s(t) + n(t), R̂ = (1/K) X Xᴴ.
  - Bartlett: P(θ) = aᴴ R̂ a.
  - MVDR: w = R⁻¹a/(aᴴR⁻¹a), P(θ) = 1/(aᴴR⁻¹a).
  - MUSIC: P(θ) = 1/(aᴴ E_n E_nᴴ a).
  - root-MUSIC: roots of Σ_l c_l z^l, with c_l the l-th diagonal sum of E_nE_nᴴ; take the M roots inside and closest to the unit circle.
  - LS-ESPRIT: E_2 = E_1 Φ, eig(Φ) = e^{jkd sin θ_i}.
  - Source count by eigenvalue gap or MDL/AIC.
- *Algorithm:* N ≤ 32: a Hermitian eigendecomposition (Jacobi or nalgebra) at N=16 is microseconds, and K ≤ 1000 snapshots is cheap. Re-randomise noise each frame for "live" jitter. Root-finding through a companion-matrix eigen solve, degree 2N−2.
- *Effort:* M.
- *Check values:* phased-array-modeling doctest: 8 elements at λ/2, sources at −10° and 25°, SNR 20 dB, 200 snapshots → root-MUSIC and ESPRIT both [−10.0, 25.0]. LS-ESPRIT variance for one source is about N(N+1)/(6(N−1)) × CRB = 1.7 at N=8 (same docs). MUSIC needs N > M sources (PySDR).
- *Sources:* PySDR Beamforming & DOA chapter (CC BY-NC-SA 4.0) and 2D beamforming chapter; phased-array-antenna-model `doa` module; morriswmz doatools.py; amgadsalama/doa esprit.py.

#### 8. Hansen–Woodyard and endfire explorer (with superdirectivity warning)
- *What the user sees and does:* A slider for the extra phase lag δ (0 = ordinary endfire, π = H-W, and beyond). The user sees the visible arc stop short of z = 1 (in the z-plane view), the beam narrowing, the sidelobes rising and D(δ) with its peak. The back lobe blows up when d > λ/4(1 − 1/N).
- *Physics/math:* β = −(kd + δ/N). The rounded rule is δ = π; the long-array optimum is δ ≈ 2.92. D ≈ 1.805·4Nd/λ, with the spacing condition d ≤ (λ/4)(1 − 1/N). Peak loss at endfire |AF(0)| ≈ 2/π (−3.9 dB). Superdirective sub-λ/2 arrays: show a tolerance sensitivity (Σ|a|²/|Σa|²) blowing up.
- *Algorithm:* Use item 5's exact D.
- *Effort:* S.
- *Check values:* N=10, d=λ/4: ordinary D = 10.00 and H-W (δ = π) D = 17.79 (computed; matches Ohmwork's 17.79). The formula gives 18.05 (Balanis Ex. 6.5). HPBW is 69.4° → 38.6°, first SL −13.0 → −9.1 dB (Ohmwork exact). The Balanis figure caption says 74°/37°, −13.5/−8.9 dB, D 11/19. Note: some Balanis editions say 1.789, others 1.805.
- *Sources:* ohmwork endfire-superdirectivity; UH ECE 5318 H-W notes; archive.org Balanis 2nd ed. text; U of T arraydir.pdf; Milligan *Modern Antenna Design* (δ = −kd − 2.94/N).

---- line: everything above is "do next" ----

### LATER

#### 9. Bayliss difference pattern and monopulse tracking
- *What the user sees and does:* Sum (Taylor) and difference (Bayliss) patterns, the monopulse ratio Δ/Σ vs angle (an S-curve) and its slope at boresight. A target dot can be dragged, and the angle estimate updates with noise.
- *Physics/math:* Difference = odd aperture. Bayliss: g(x) = Σ B_l sin((l + ½)πx), with zeros of the derivative of the Taylor ideal pattern moved to equal-sidelobe positions. The polynomial fits for A and the first 4 zeros come from Bayliss (1968) tables (port them from arraytool or the OSTI report's procedure). Simple monopulse ratio: r = Re(Δ/Σ) ≈ k_m θ, with θ̂ = r/k_m. Two-squinted-beam form: Σ = (v1 + v2)/√2 and Δ = (v1 − v2)/√2 (Sherman & Barton).
- *Algorithm:* Closed form.
- *Effort:* M (Bayliss coefficient tables are fiddly).
- *Check values:* A uniform split aperture gives a difference null at boresight and first sidelobe ≈ −10 dB (unverified). Use the OSTI report's step-by-step design for regression.
- *Sources:* OSTI 2585548 (Bayliss taper procedure); Bayliss 1968 BSTJ; Sherman & Barton *Monopulse Principles* preview; UCL LCS 2005 small-array difference beams.

#### 10. Woodward–Lawson and Fourier synthesis of shaped beams (sector, cosec²)
- *What the user sees and does:* Draw a desired pattern (sector or cosec², or freehand in cos θ). The user sees the sample points, the sinc "composing functions" and their sum, and can switch odd/even sampling. Compare with Fourier (least-mean-square) synthesis and see the Gibbs ripple.
- *Physics/math:* Samples at u_m = mλ/(Nd) (odd) or (m − ½)λ/(Nd) (even). AF = Σ b_m sin[(N/2)kd(u − u_m)]/(N sin[(kd/2)(u − u_m)]). Weights a_n = (1/N) Σ b_m e^{−jk z_n u_m}. Fourier: a_m = (1/2π)∫A_d(ψ)e^{−jmψ}dψ, optionally windowed (Orfanidis §23).
- *Algorithm:* Inverse DFT, O(N²).
- *Effort:* S–M.
- *Check values:* 5λ line source, sector 45°–135°: 7 unit samples (m = 0, ±1, ±2, ±3), highest outside lobe −15.9 dB. A 10-element λ/2 array with odd samples has centre-out weights 0.5696, −0.0345, −0.1000, 0.1109, −0.0460 (Ohmwork).
- *Sources:* ohmwork woodward-lawson; Orfanidis ch. 23 (uobasrah mirror); TU le428 chap7; URSI RSL "Woodward–Lawson and Schelkunoff's root".

#### 11. Convex and least-squares synthesis (min-max sidelobe with nulls, any geometry)
- *What the user sees and does:* Specify the main-beam direction and width, the sidelobe mask and null directions, and hit "optimise" to see the min-max optimal pattern for an arbitrary (even random 2-D) array, beside Dolph for the ULA case (it should reproduce Dolph).
- *Physics/math:* Minimise t subject to |a(θ_i)ᴴw| ≤ t (θ_i in the sidelobe region), a(θ0)ᴴw = 1 and a(θ_null)ᴴw = 0. This is an SOCP (Lebret & Boyd 1997). The least-squares version, min ‖Aw − d‖² + λ‖w‖², is closed form.
- *Algorithm:* No SOCP solver in Rust/wasm is light. Options: (a) Lawson's iteratively-reweighted least squares for min-max (simple, converges), (b) port a small ADMM/first-order solver, (c) the `clarabel` Rust crate (Apache-2.0, an interior-point conic solver; check wasm build size, unverified). N ≤ 64 with 360 constraints solves in under 1 s in a worker (estimate).
- *Effort:* M–L.
- *Check values:* For a ULA with a symmetric sidelobe region the min-max solution equals the Dolph weights at the same first-null width (theory). CVX example: 30-element ULA at 0.45λ, target 60°, half beamwidth 10°.
- *Sources:* Lebret & Boyd paper (stanford.edu); CVX example ant_array_min_sidelobe; CVXPY ant_array_min_beamwidth; Vanderbei AMPL models.

#### 12. Mutual coupling, active element pattern, active reflection coefficient and scan blindness
- *What the user sees and does:* Two modes. (a) Dipole array: an induced-EMF mutual-impedance matrix gives the active impedance of each element versus scan, and an active-VSWR plot. (b) Infinite printed array: a slider for εr, h and d shows |Γ(θ)| with the blind angle predicted where a Floquet harmonic meets the TM₀ surface-wave β, plus a dip in the active element pattern.
- *Physics/math:* Γ_m(θ0) = Σ_n S_mn (V_n⁺/V_m⁺) = Σ_n S_mn e^{−jk(x_n − x_m) sin θ0}. Z_D = Σ_p Σ_q Z_{00,pq} e^{j(pβx + qβy)}. Active element gain G_e = G_i(1 − |Γ|²). Array gain = N·G_e(θ0). Blindness when |k0 sin θ + 2πm/d| = β_sw, which for m = −1 gives sin θ_b ≈ λ0/d − β/k0. For β, solve the TM₀ dispersion of a grounded slab (a 1-D root find; this ties into a waveguides tab). Dipole mutual impedances: closed-form induced-EMF (Si/Ci integrals) as in Orfanidis `imped`/`impedmat`.
- *Algorithm:* Dipole Z matrix O(N²) Si/Ci evaluations, then V = Z I solves. Instant for N ≤ 32. The slab root find is microseconds.
- *Effort:* M–L.
- *Check values:* Printed dipoles, εr = 2.55, h = 0.19λ0, d = 0.5λ0: TM₀ index 1.282 gives an E-plane blind angle ≈ 45.8°; Pozar's computed null is near 46° (Ohmwork citing Balanis Fig. 8.27). The HFSS Floquet guide example is blind at 27.5° in the E-plane.
- *Sources:* ohmwork patch-arrays-surface-waves; Pozar 1994 "The active element pattern"; Bhowmik 2019 thesis (OU); MathWorks infinite arrays page; Chungbuk scan-blindness notes; Orfanidis toolbox (imped, impedmat, hallen3).

#### 13. Circular and conformal arrays, phase modes
- *What the user sees and does:* A UCA with N, radius a, and either a steer or a phase-mode excitation; also an arc or cylinder of elements with a cos^q element pattern pointing along the local normal, so the user sees why only part of a conformal array is "lit" when it scans.
- *Physics/math:* AF(θ,φ) = Σ a_n exp(jka sin θ cos(φ − φ_n)), φ_n = 2πn/N. Phase mode m: a_n = e^{jmφ_n} → AF ≈ N j^m e^{jmφ} J_m(ka sin θ), plus residual terms from modes m ± qN (so |m| < N/2 is needed). Conformal: element factor in local coordinates (rotate n̂_n).
- *Algorithm:* Direct sum.
- *Effort:* S–M.
- *Check values:* The Bessel form reproduces the direct sum to <1 % when N ≫ 2ka (test). Mode-purity limit |l| < N/2 (Yao et al. 2016).
- *Sources:* ohmwork EM3 unit 4 "Circular arrays and phase modes"; IET OAM synthesis paper; Yao 2016 LAWP; MATLAB Sensor Array Analyzer (UCA, cylindrical, spherical).

#### 14. Butler matrix, Blass matrix and Rotman lens beamformers (multibeam networks)
- *What the user sees and does:* An N×N Butler drawn as hybrids, crossovers and fixed phases. Click an input port to see the output phase ramp, the beam, and all N beams overlaid with their −3.9 dB crossovers; switch to "add a taper" to see orthogonality break. Rotman lens view: the lens contour with focal points F1, F0, F2, ray paths and beam angle versus feed position.
- *Physics/math:* Butler is an FFT in hardware: progressive phase δ_k = ±(2k − 1)π/N, sin θ_k = (2k − 1)λ/(2Nd), with (N/2)log₂N hybrids. Orthogonal sinx/x beams cross at 2/π ≈ −3.9 dB; a cosine taper needs about −9.5 dB crossover. Rotman: three-focal-point path-length equations (NATO EN-SET-133 Eqs. 14–19), and sin β = sin φ · sin Θs/sin α. Blass: a series-fed coupler grid giving TTD beams.
- *Algorithm:* Butler = DFT of a one-hot vector; S-matrix composition with ideal 90° hybrids. Rotman: solve the quadratic for the array contour (closed form) and draw rays.
- *Effort:* M.
- *Check values:* 4×4, d = λ/2: beams at ±14.48° and ±48.59° (computed; the thesis gives 14.5°/48.6°). Note that these coincide with ADI's 2-bit worst-case quantisation angles, a nice cross-link. Crossover −3.9 dB, SLL −13.2 dB (Microwave Journal).
- *Sources:* Microwave Journal "The Versatile Butler Matrix"; NATO STO EN-SET-133-05 "Digital Antennas"; Bhowmik & Srivastava arXiv 1004.4821; Nguyen 2021 thesis; Guo et al. 2021 JMW review; Orfanidis `woodward` (Woodward-Lawson-Butler beams).

#### 15. Subarrays, partially connected hybrid beamforming and massive-MIMO beams
- *What the user sees and does:* Partition a 16×16 array into subarrays (2×2, 4×4, overlapped or not). Phase shifters sit inside each subarray and a digital weight per subarray; the user sees subarray grating lobes when the digital beam is steered beyond the analogue one. A "multi-user" mode forms 2–4 simultaneous beams (zero-forcing on line-of-sight users) and shows the per-user patterns.
- *Physics/math:* F = F_RF F_BB. F_RF is unit-modulus (phase-only) and block diagonal for partially connected arrays. Pattern = (subarray factor at the analogue steer) × (array factor of subarray centres with digital weights). With fully connected F_RF, about N_s RF chains approach fully digital performance (Zhang tutorial). Zero-forcing: W = Hᴴ(HHᴴ)⁻¹.
- *Algorithm:* Small matrices. Optionally an OMP hybrid decomposition (El Ayach 2014) on a 64-element array, which is cheap.
- *Effort:* M.
- *Check values:* A subarray of M elements at spacing d has its centres at Md, so a digital steer of Δu gives lobes at Δu ± qλ/(Md) weighted by the subarray pattern (analytic).
- *Sources:* MathWorks "Introduction to Hybrid Beamforming" and 5G "Model Hybrid Beamforming with CDL Channel"; Jun Zhang Globecom'18 tutorial; TelecommBook ch20.

#### 16. Thinned, random, density-tapered, minimum-redundancy and coprime arrays (with coarray view)
- *What the user sees and does:* Start with a filled 64-element line and thin it randomly, statistically (density ∝ Taylor taper) or to an MRA, nested or coprime set. Panels: the pattern with the 1/K mean-SLL line and the √(K ln K)-type peak estimate, the difference coarray stem plot (weight function w[l] = autocorrelation of the element indicator) with holes marked, and a "how many sources can MUSIC on the coarray find" readout.
- *Physics/math:* Random array: mean sidelobe power/main-lobe power = 1/K. Peak sidelobe follows Steinberg's statistics; 2-D peak is about 3 dB worse than 1-D. Optimised 1-D thinned arrays reach about 1.5/K (Holm). Coarray D = {n_i − n_j}, |D| ≤ N² − N + 1. Nested (N1, N2) gives L_u = N2(N1 + 1). Extended coprime gives a central ULA |k| ≤ N1N2.
- *Algorithm:* Autocorrelation O(N²). Patterns as before.
- *Effort:* S–M.
- *Check values:* MRA positions: N=5 {0,1,4,7,9} (coarray 19); N=6 {0,1,6,9,11,13} (27); N=7 {0,1,4,10,12,15,17} (35); N=8 {0,1,4,10,16,18,21,23} (47); N=9 {0,1,4,10,16,22,24,27,29} (59); N=10 {0,1,3,6,13,20,27,31,35,36} (73). A 20-sensor nested array identifies 109 uncorrelated sources. The 48-element random-Gaussian thinning example has mean −10 log 48 = −16.8 dB.
- *Sources:* Vaidyanathan & Kulkarni "Sparse Arrays: Fundamentals"; Liu & Vaidyanathan slides; Holm et al. "Sparse sampling in array processing"; Steinberg 1972; Skolnik, Sherman & Ogg 1964.

#### 17. LMS / Howells–Applebaum sidelobe canceller (time-domain animation)
- *What the user sees and does:* Main beam plus one or more auxiliary elements and a strong jammer. Press "adapt" to watch the weights converge (learning curve) and the null dig into the pattern frame by frame. A μ slider shows divergence beyond 2/λ_max and slow modes from eigenvalue spread.
- *Physics/math:* w(k+1) = w(k) + μ e*(k) x(k), with e = d − wᴴx. Convergence needs 0 < μ < 1/λ_max (Widrow's k_s form −1/e_max < k_s < 0); a practical bound uses the trace (total input power). Canceller output SNR ≈ reciprocal of the reference input SNR (Widrow 1979 review: −20 dB in → +20 dB out).
- *Algorithm:* Iterate 10–100 steps per frame.
- *Effort:* S.
- *Check values:* Steady state → Wiener solution R⁻¹p. The 16-element circular-array example in Widrow's review (jammer power 100 at 58°).
- *Sources:* Widrow et al. 1967 "Adaptive Antenna Systems"; Widrow 1979 review (Howells–Applebaum section); Gabriel 1976.

#### 18. MIMO radar virtual array
- *What the user sees and does:* Place TX and RX elements. The virtual array (all p_m + q_n) is drawn, along with the two-way pattern and a comparison of 1TX×8RX with 2TX×4RX.
- *Physics/math:* Virtual positions = sum coarray = TX ⊕ RX (convolution of locator functions). Two-way pattern = AF_TX·AF_RX for a coherent focused beam; MIMO processing gives the AF of the virtual array.
- *Effort:* S.
- *Check values:* TI: TX at 0 and 4d with RX at 0..3d → virtual 0..7d (8 elements). Richards notes the midpoint-vs-sum naming ambiguity (factor 2).
- *Sources:* TI SWRA554A "MIMO Radar"; Mark Richards "Virtual Arrays and Coarrays"; Kymopsis Radar Principles 14.

#### 19. Near-field focusing vs far-field steering (Fresnel/Rayleigh regions)
- *What the user sees and does:* A 2-D intensity map in front of a large array (x–z plane). Toggle "steer to angle" (planar phase) vs "focus at point (r, θ)" (spherical phase); the Rayleigh distance 2D²/λ and r_DF ≈ r_R/10 are marked. Drag the focus beyond r_DF to see the depth of focus become infinite.
- *Physics/math:* Field at r: E(r) = Σ a_n e^{−jk|r − s_n|}/|r − s_n|. Focus weights a_n = e^{+jk|r_f − s_n|}. Fresnel steering vector: phase −kd n cos θ + k n²d² sin²θ/(2r). 3-dB depth of focus = 2r²r_DF/(r_DF² − r²) for r < r_DF, with r_DF ≈ N²d² sin²θ/(2λ·1.6²).
- *Algorithm:* Grid 256×256 × N=128 = 8 M complex exp + sqrt per frame; precompute distances once per geometry and update only phases when the focus changes. OK in a worker; a GPU fragment shader is optional. This re-uses v1's "animated scalar interference map" machinery directly.
- *Effort:* M.
- *Check values:* 512 antennas at 100 GHz (d = λ/2): Rayleigh distance ≈ 400 m (Cui et al.). r_DF ≈ r_R/10, e.g. 350 m Rayleigh → 35 m focusing region (Liu et al.).
- *Sources:* arXiv 2305.17751 (Near-field communications tutorial); Ramezani & Björnson arXiv 2209.03082 and primer 2110.06661; Cui et al. arXiv 2109.10054; Kosasih arXiv 2306.12367.

#### 20. Reflectarray / transmitarray and RIS (generalised Snell's law) designer
- *What the user sees and does:* Choose feed position, beam direction and phase bits (1-bit coding, 2-bit, continuous). The user sees the required phase map (wrapped), the quantised map, and the resulting pattern with specular and quantisation lobes. A 1-bit RIS shows the mirror-image lobe at −θ_r. A plane-wave-illuminated RIS mode shows the generalised Snell law.
- *Physics/math:* Reflectarray: φ_i = k0[d_i − (x_i cos φ_b + y_i sin φ_b) sin θ_b] (feed path minus steering). Generalised Snell: n_t sin θ_t − n_i sin θ_i = (λ0/2π) dΦ/dx. Supercell period D_x = λ/|sin θ_r − sin θ_i|; possible Floquet directions are sin θ_i + mλ/D_x. 1-bit: φ ∈ {0, π} by sign(cos φ). Pattern: Σ Γ_mn e^{jφ_mn} e^{−jk0(r̂_in − r̂)·r_mn} times the element cos^q factors.
- *Algorithm:* As item 2.
- *Effort:* M.
- *Check values:* Normal incidence with θ_r > 30° gives only three propagating orders (specular, desired, −θ_r) (Díaz-Rubio et al.). The phase-gradient (local-reflection-coefficient) design is not a perfect anomalous reflector: parasitic orders appear, with efficiency loss growing with angle. Show it, then show the "perfect" non-local design as an advanced note.
- *Sources:* Yu et al. Science 2011; Díaz-Rubio et al. Sci. Adv. 2017 (PMC5553823); AIP NPE review 2022; arXiv 2604.25430 (1-bit RIS, Eqs. 1–5); Huang & Encinar formula via Headland thesis and Elahi 2023; reflectarray review (Fardapaper mirror).

### AMBITIOUS

#### 21. Radio-interferometry u–v coverage, dirty beam and CLEAN
- *What the user sees and does:* Drag antennas (VLA-Y, ALMA-like, random, MRA). Set declination, hour-angle range and latitude to see Earth-rotation u–v tracks, the dirty beam (FFT of the sampling), a model image, the dirty image and a few Högbom CLEAN iterations. Natural/uniform/robust weighting.
- *Physics/math:* (u, v, w) = baseline projected with H and δ (standard ENU→uvw rotation). Dirty beam = F⁻¹{S(u,v)·W}, dirty image = sky ⊛ dirty beam. The same coarray maths as item 16 (an interferometer is a sparse array measuring the coarray).
- *Algorithm:* Grid 256² or 512², FFT (rustfft is pure Rust, wasm OK). Baselines N(N−1)/2 × time samples (27 antennas → 351 baselines × 100 = 35 k points). CLEAN iterations are cheap. Run in a worker.
- *Effort:* L.
- *Check values:* Synthesised beam ≈ λ/B_max. Zero-spacing hole means total flux is lost (a teaching point).
- *Sources:* friendlyVRI (MIT); APSYNSIM (Onsala); Optica Viva interferometry lab (MIT); Instrument Explorer (cconroy20); Astraeus tool (thanosan23).

#### 22. Synthetic aperture (SAR) as an array
- *What the user sees and does:* A platform flies past point targets; the raw echo matrix shows hyperbolic range-migration streaks; back-projection focuses them. A slider for antenna length D shows the D/2 resolution paradox.
- *Physics/math:* R(u) = √(R0² + (u − x)²). Phase 4πR/λ. Synthetic aperture L = λR/D gives azimuth resolution D/2, independent of R and λ. The PRF constraint is a move of ≤ D/2 per pulse (i.e., array sampling). Two-way phase gives the factor 2, the same as the midpoint virtual array of item 18.
- *Algorithm:* Back-projection: pixels × pulses (128² × 256 = 4 M) per refocus, worker.
- *Effort:* M–L.
- *Check values:* Along-track width about 10 % wider than D/2 due to the beam taper (applets.co.uk measurement).
- *Sources:* applets.co.uk synthetic-aperture-radar; NOAA SAR manual ch. 1; UZH SAR theory page.

#### 23. Ultrasound / sonar analogy mode (wideband pulsed focusing)
- *What the user sees and does:* The same array engine with c = 1540 m/s and MHz pulses. The user sees transmit focusing, f-number, grating lobes from pitch > λ/2 and apodisation, with pulses travelling as wavefronts (time-domain sum of delayed pulses).
- *Physics/math:* p(r,t) = Σ a_n s(t − τ_n − |r − r_n|/c)/|r − r_n|. Focal width ≈ λF/D (eSDIva lesson 03).
- *Algorithm:* Time-domain sum on a grid; precompute distances. Worker.
- *Effort:* M.
- *Sources:* delay-and-sum.com (Apache-2.0); eSDIva (BSD-3); Field II; SIMUS/MUST (LGPL-3); QUPS (Apache-2.0).

## 3. Niche and unusual ideas

#### N1. Time-modulated array (TMA) harmonic-beam lab
- *Sees/does:* Each element gets a switch-timing bar (on-time ξ_n, offset o_n) in a "piano roll". The user sees patterns at f_c and at the harmonics f_c + q f0. Sideband radiation is wasted power, or exploited: Shanks-style harmonic beam scanning, where harmonic q points at sin θ = 2q/N, etc.
- *Math:* G_nq = ξ_n sinc(qπξ_n) e^{−jqπ(ξ_n + 2o_n)}. AF_q(θ) = Σ I_n G_nq e^{jkz_n cos θ}. SBL(q) = max|AF_q|²/max|AF_0|². The first-harmonic amplitude peaks at ξ = 0.5 (|a| = 1/π). Steering harmonic m by on-times: τ_on = (x_n u0 + y_n v0)/m − Δτ/2.
- *Effort:* S–M. *Check:* q = 0 term equals a static taper with a_n = ξ_n (exact). *Sources:* Maneiro-Catoira et al. 2017 (PMC5375876); Maldonado et al. IEEE 2024 (doc 10606437); Ball & Tennant 2020 (switch slew); Rocca et al. 2019 review.

#### N2. Frequency-diverse array "S-pattern", with the controversy shown
- *Sees/does:* Δf per element. A range–angle heat map shows the S-shaped beam that drifts in time with period 1/Δf. A second panel shows the corrected time-angle view (t′ = t − r/c), demonstrating that the "range-dependent beam" is largely a mis-modelling artefact.
- *Math:* AF = Σ w_m exp{−j2π[mΔf(t − r/c) + f0 m d sin θ/c]}. Maxima at Δf t + f0 d sin θ/c − Δf r/c = i. Periods: 1/Δf in time, c/Δf in range.
- *Effort:* S. *Check:* With Δf = 0 it reduces to a phased array. M = 10, f0 = 10 GHz, Δf = 3 kHz example (review). *Sources:* Ahmad et al. 2021 EURASIP review; Antonik UCL thesis; arXiv 2204.07256 (time-range FDA, challenging range dependence); Chen et al. IEEE 2019.
- Pedagogical value: a real, cited example of a published effect that fails once causality is respected. Use it to teach model hygiene.

#### N3. OAM / vortex beams from a UCA
- *Sees/does:* Set mode l. The user sees the helical phase map on a transverse plane, the doughnut intensity with an on-axis null, J_l(ka sin θ) rings, and mode impurity when |l| ≥ N/2 (spiral spectrum bar chart).
- *Math:* E ≈ (e^{−jkr}/r) N j^l e^{jlφ} J_l(ka sin θ). Pure modes need |l| < N/2; at even N, l = ±N/2 is a superposition.
- *Effort:* S. *Check:* On-axis null for l ≠ 0; spiral-spectrum purity for N = 8 is 7 pure modes. *Sources:* IET map.2016.0681; Shen & Ghasempour 2026 (PMC13021946); Li et al. 2020 (PMC7090009); Yao et al. 2016.
- Honest teaching point: in the far field a UCA OAM beam is a conical-null pattern, nothing magic; capacity equals ordinary spatial multiplexing.

#### N4. Van Atta and phase-conjugating retrodirective arrays
- *Sees/does:* A plane wave comes in from a draggable angle. The Van Atta pairs (equal-length lines between mirror elements) re-radiate back toward the source; compare with a plain flat reflector (specular) and a Pon phase-conjugating mixer array (which works for arbitrary element layouts). Break symmetry or line length to see the failure.
- *Math:* Element n re-radiates the signal received at −n: the phase gradient reverses, so the beam returns to θ_inc. Phase conjugation: an LO at 2ω_RF gives an IF at the RF frequency with conjugated phase.
- *Effort:* S. *Check:* A symmetric array with equal lines returns exactly to θ_inc for any θ_inc within the element pattern. *Sources:* Fusco & Buchanan IET 2013; US2908002A (Van Atta patent); NYCU bi-directional amplifier paper; UNB retrodirective overview.

#### N5. Holographic (leaky-wave, amplitude-only) beamforming
- *Sees/does:* A guided reference wave runs along a strip of tunable elements. The hologram M = (Re[Ψ_obj Ψ_ref*] + 1)/2 is computed and displayed, along with the resulting beam and its spurious conjugate/specular orders. Compare with a phased array of the same size.
- *Math:* Ψ_ref = e^{−jβ_s x} (β_s > k0, slow wave). Ψ_obj = e^{−jk0 x sin θ0}. Radiation from amplitude modulation gives the desired beam plus the −1 order (from the DC and conjugate terms). This is directly a Floquet-harmonic picture.
- *Effort:* S–M. *Check:* Beam angle from sin θ = β_s/k0 − λ/p for the hologram period p (derived; unverified against a specific source). *Sources:* Deng et al. arXiv 2112.06372; Pivotal Commware HBF white paper; Sazegar & Stevenson (Kymeta) APS 2020.

#### N6. Fractal (Cantor, Sierpinski) arrays with product-form patterns
- *Sees/does:* Build a Cantor array by iterating a generator. The pattern is a product of scaled generator factors; the user sees log-periodic multiband behaviour (same pattern at f × δ^p) and fast "recursive" computation.
- *Math:* C(ψ) = Π_p F(δ^p ψ) (Puente & Pous 1996).
- *Effort:* S. *Check:* The product formula equals direct summation (unit test). *Sources:* Puente-Baliarda & Pous 1996; Werner, Haupt & Werner 1999; Werner & Ganguly 2003.

#### N7. Retro-design game: "place the zeros to null the jammer"
- *Sees/does:* A game on top of item 1: jammers appear at random angles and the user drags zeros to null them while keeping main-beam gain within 1 dB. Score = SINR. Then reveal the MVDR answer.
- *Effort:* S. *Sources:* builds on Schelkunoff and PySDR MVDR.

#### N8. Coherent radar / phased-array "phase front" animation with element-level time delays (the classic Wikipedia GIF done right)
- *Sees/does:* Per-element Huygens wavelets with set phase delays. Wavefronts tilt as β changes, and grating-lobe wavefronts appear as a second tilted front when d > λ/2. Optionally draw near-field |E| (as phasedarray.mlago.dev does with C++→wasm).
- *Effort:* S (extends v1's interference map). *Sources:* phasedarray.mlago.dev (GPL-3); adrian154 WebGL simulator (MIT); XKMR electromagnetic-wave-sim.

#### N9. Chebyshev-filter/antenna duality panel
- *Sees/does:* The same weight vector shown as an FIR filter (|H(e^{jω})|) and as an array factor (|AF(ψ)|), with the ψ ↔ ω mapping and visible-region crop. Window ↔ taper equivalences (Hamming −40 dB, etc.).
- *Effort:* S. *Sources:* ADI Part 3 (rect ↔ sinc analogy); antenna-theory.com Dolph page; Orfanidis ch19 (DSP framing).

#### N10. Event Horizon Telescope / VLBI mode
- *Sees/does:* As in item 21, but stations on a rotating Earth with elevation limits, so the sparse u–v gives a black-hole-ring dirty image (Optica Viva and Instrument Explorer both do this).
- *Effort:* L. *Sources:* Optica Viva; Instrument Explorer.

## 4. Existing tools worth studying

| Tool | URL | Licence | Does well | Weak / lacks | Borrow |
|---|---|---|---|---|---|
| Phased Array Visualizer (J. Durbin) | https://jasondurbin.github.io/PhasedArrayVisualizer/ | Source viewable; non-commercial/educational only | Planar geometry, taper, phase/atten quantisation with dither, u–v/θφ maps, click-to-override element, aperture efficiency, new "illumination" mode (reflectarray, guided wave) | JS; directivity assumes a half-space; commercial use barred | UI layout: geometry plot, taper plot, 2-D map, cuts, metrics table; per-element override |
| phased-array-modeling (J. Hodge) + 3-D browser sim | https://github.com/jman4162/Phased-Array-Antenna-Model, https://john-hodge.com/blog/phased-array-3d-beam-steering-simulator/ | MIT | Python library: tapers (Taylor, Chebyshev, Bayliss), DOA (Bartlett/Capon/MUSIC/root-MUSIC/ESPRIT, MDL/AIC, CRB), coupling, scan blindness, quantisation, subarrays; the browser sim is validated against the library (0.001° HPBW) | Python; no z-plane; scalar (until v1.4 polarised) | Validation strategy; `pattern_summary` metrics; hemisphere sidelobe search (scan-plane cut can miss the peak: −43.7 vs −26.8 dB) |
| arraytool (S. R. Zinka) | https://github.com/zinka/arraytool | Not stated in README (unverified) | Zeros-first design: Dolph, Taylor, Bayliss, McNamara–Zolotarev sum/difference, Pritchard–Chebyshev; u and u–v patterns with lattice/visible-space marks | Python 2-era, stale since 2011 | Zolotarev and Bayliss zero formulas; the AF_zeros → A_frm_zeros pipeline (matches item 1) |
| arraybeam (rookiepeng) | https://github.com/rookiepeng/arraybeam | MIT | Clean API; FFT-accelerated 2-D patterns; explicit warning that separable sine space ≠ true direction cosines | Isotropic only | FFT path; sign conventions written down |
| PySDR DOA chapters (M. Lichtman) | https://pysdr.org/content/doa | CC BY-NC-SA 4.0 (code in repo) | Best plain-language intro to MVDR, MUSIC, eigenvalue source counting; real 3×5 array data | NC licence: read, don't copy text | Animations: MUSIC resolving a sweeping source; eigenvalue scree plot |
| Orfanidis EWA toolbox | https://www.mathworks.com/matlabcentral/fileexchange/4456 | BSD-style (license.txt) | 140–207 MATLAB functions: dolph, dolph2/3, taylor, binomial, sector, multibeam, woodward, chebarray, imped, impedmat, hallen3/4, gain2 | MATLAB; old | Port dolph/taylor/woodward/imped as rf-core reference implementations (BSD permits) |
| MATLAB Sensor Array Analyzer / Phased Array System Toolbox | https://www.mathworks.com/help/phased/ref/sensorarrayanalyzer-app.html | Commercial | ULA/URA/UCA/hex/concentric/spherical/cylindrical/arbitrary, subarrays, grating-lobe diagram with green scan-safe region | Paid; closed | The grating-lobe diagram design exactly; the f0 ≠ f squint option |
| Ohmwork EM3 | https://ohmwork.dev/learn/em3 | Proprietary course site | Small JS sims per concept (z-plane with visible arc, 4-element zero dragging, W-L sector), fully worked numerical examples with exact recomputation of textbook values | Small per-lesson widgets, not an integrated lab | Check values; lesson-sized "Play" instructions next to each widget |
| USAFA ECE-495 phased-array demo | https://usafa-ece.github.io/ece-495-ew/block01/L06_PhasedArraySimulator_Demo.html | Course page (licence not stated) | Live status panel tracks d ≤ λ/(1 + sin θ0); scripted walkthrough ("break it", "prove it is the steering") | Linear/planar basics only | Guided-experiment script format; live rule check |
| phasedarray.mlago.dev | https://github.com/arthurmlago/phased_array_website | GPL-3.0 | Near-field field/magnitude drawing computed in C++→wasm with a web worker | Narrow scope | Proof that the near-field map runs in wasm with a worker |
| BeamformingJS | https://github.com/amcrae/BeamformingJS | CC BY-NC-SA 4.0 | Arbitrary array shapes in a toy app | Basic | — |
| luumei phased-array-visualizer | https://github.com/luumei/phased-array-visualizer | MIT | 3-D pattern, "detailed vs simplified" modes | Simplified, labelled as such | Labelling approximations (matches Wavelab's rule) |
| CVX / CVXPY antenna examples | https://cvxr.com/cvx/examples/antenna_array_design/html/ant_array_min_sidelobe.html, https://www.cvxpy.org/examples/applications/ant_array_min_beamwidth.html | CVX example code (GPL-ish, unverified); CVXPY Apache-2.0 | Exact convex formulations for min-sidelobe, min-beamwidth (bisection), nulls, arbitrary 2-D layouts | Needs a solver | Problem formulations and test cases |
| doatools.py | https://morriswmz.github.io/doatools.py/ | MIT (unverified) | MUSIC/ESPRIT/sparse arrays/CRB | Python | Coarray-MUSIC reference |
| friendlyVRI / APSYNSIM | https://crpurcell.github.io/friendlyVRI/, https://github.com/onsala-space-observatory/APSYNSIM | MIT / "Other" | u–v coverage, dirty beam, CLEAN GUI with gain corruption; drag antennas live | Python/Tk/Matplotlib | Panel set: array → uv → beam → dirty → CLEAN |
| Optica Viva | https://iiogurt.github.io/Optica_Viva/ | MIT | Browser interferometry with EHT layout, Högbom CLEAN in a worker, no build step | Optics-focused | Worker architecture; 3-D Earth/baselines view |
| delay-and-sum.com, eSDIva, SIMUS/MUST, Field II | https://github.com/magnusdk/delay-and-sum.com, https://github.com/EstebanRivera08/eSDIva, https://www.biomecardio.com/MUST, https://www.field-ii.dk/ | Apache-2.0, BSD-3, LGPL-3, free-with-restrictions | Ultrasound focusing/apodisation, pulsed fields, URL-shareable state (delay-and-sum.com) | Acoustic only | URL-encoded state for sharing; eSDIva's 15-lesson sequence |
| Antenna-theory.com array pages | https://www.antenna-theory.com/arrays/weights/dolph.php | Copyright site | Clear worked Dolph example (N=6, −30 dB, ~60° beam) | Static | Example values |
| Analog Devices phased-array series + CN0566 Phaser | https://www.analog.com/en/resources/analog-dialogue/articles/phased-array-antenna-patterns-part3.html | Articles | Intuitive grating lobes, squint, quantisation lobes, with numbers | Not interactive | Quantisation-lobe and squint check values; hardware tie-in (Phaser kit with PySDR) |

## 5. Pitfalls

- **Angle conventions.** θ from the array axis (Balanis/Schelkunoff: ψ = kd cos θ + β) vs from broadside (radar/ADI: sin θ). Pick one per view and label the axis. Mixing them silently shifts every null.
- **Separable "sine space" is not the direction-cosine space.** Using u = sin(az), v = sin(el) as independent axes (arraybeam's warning) makes the region u² + v² > 1 look valid. Always mask outside the unit disk in u–v plots.
- **Visible region vs Nyquist interval.** For d < λ/2, part of the ψ circle is invisible. Fourier/W-L synthesis must specify the pattern there too, or the weights become superdirective (huge, alternating, tolerance-sensitive). Show Σ|a|²/|Σa|².
- **"−13.26 dB" is the N → ∞ limit.** Small arrays have higher first sidelobes (−12.8 dB at N=8). Tests must use N-specific values or a tolerance.
- **Dolph edge spikes.** For large N or modest SLL, Dolph weights rise at the edges (N=10, −20 dB already shows it). Taylor fixes this; on small N, Taylor misses its design SLL (−28.3 vs −30 on 8 elements; −23 dB for N=10, n̄=2 design −25).
- **Textbook rounding.** Balanis's N=10, 26 dB coefficients differ from exact values by up to 0.7 %. Never unit-test to 4 decimals against hand-worked tables.
- **Hansen–Woodyard needs d ≲ λ/4.** With d = λ/2 the back lobes exceed the main lobe. The 1.805 factor (1.789 in some editions) is a long-array limit; finite arrays give 17.79 not 18.05 at N=10.
- **Directivity integration.** An integrand on a uniform θ grid without the sin θ weight is wrong. A u–v grid needs the 1/cos θ Jacobian, which blows up at the rim; prefer the closed-form double sum for linear arrays and θ–φ quadrature for planar. State whether the element is isotropic or half-space (Durbin's tool adds +3 dB for a half-space assumption).
- **Peak-sidelobe search on a cut can miss the true peak.** Hodge's example reads −43.7 dB in the scan-plane cut against a hemisphere peak of −26.8 dB. Search the whole visible disk.
- **Phase-only steering is narrowband.** Label any wideband plot as "phase shifter" or "TTD". Quantisation lobes are deterministic (periodic error), not noise-like; random-error formulas don't apply to them.
- **Element pattern and mutual coupling.** Isotropic-element arrays show a mirror lobe at 180° − θ0 for linear arrays (the USAFA demo notes this) and no scan loss. Label "isotropic, no coupling" clearly, or multiply by cos^q θ with a ground plane.
- **Grating-lobe rule edge cases.** d ≤ λ/(1 + |sin θ0|) puts the grating-lobe peak at the horizon. In practice the lobe's skirt enters before the peak does, so warn a little early. At broadside d < λ is fine; "λ/2 always" is a conservative rule, not a law.
- **MUSIC/ESPRIT failure modes.** Coherent sources (multipath) collapse the signal subspace, so apply spatial smoothing or forward-backward averaging. Model order must be < N. Spacing > λ/2 gives ambiguous DOAs. Use a seeded RNG so a "live" plot doesn't flicker into false conclusions.
- **FDA "range-dependent beams"** are mostly a modelling error (ignoring t ∈ [r/c, r/c + T_p]). If shown, show both views.
- **Generalised Snell's law is not an exact design.** Phase-gradient metasurfaces leak into parasitic Floquet orders; efficiency falls at large deflection. 1-bit RIS always produces a symmetric parasitic beam.
- **OAM hype.** Far-field UCA OAM ≈ conical beams; there is no capacity beyond spatial multiplexing. Pure modes need |l| < N/2.
- **Near field.** Far-field AF is meaningless inside about 2D²/λ for large arrays; any "focus" view must use exact distances. Beamfocusing works only within about r_R/10.
- **Performance cliffs (wasm, 2 cores).** Full 2-D direct sums scale as grid × N. At 512² × 1024 elements, that is 268 M complex MACs, too slow for drag-time. Use separable factorisation, FFTs for lattices, progressive refinement and a worker, and cache sin/cos tables of element phase increments (multiply by a per-element phasor step instead of calling exp per point).
- **egui immediate-mode UX.** Don't recompute heavy maps every frame: hash the parameters and recompute on change, keep the previous texture while a worker computes, and show "computing…" rather than stalling the UI thread.

## 6. Sources

- https://pysdr.org/content/doa — MVDR/MUSIC equations, Python code, eigenvalue source counting, licence CC BY-NC-SA 4.0.
- https://github.com/777arc/PySDR — repo and licence; figure scripts.
- https://pysdr.org/content/2d_beamforming — 2-D array chapter with real 3×5 data.
- https://www.analog.com/en/resources/analog-dialogue/articles/phased-array-antenna-patterns-part1.html — beam steering ΔΦ = 2πd sin θ/λ worked example (95° at 10.6 GHz, 15 mm).
- https://www.analog.com/en/resources/analog-dialogue/articles/phased-array-antenna-patterns-part2.html — grating-lobe derivation, d_max, 1.5λ example (±41.3°), beam squint observations.
- https://www.analog.com/en/resources/analog-dialogue/articles/phased-array-antenna-patterns-part3.html — tapering, beam resolution vs LSB, quantisation lobes (±14.5°, ±48.6°, −7.5 dB, 6 dB/bit).
- https://www.mwrf.com/technologies/embedded/systems/article/21142402/analog-devices-phased-array-antenna-patterns-part-5beam-squint — squint repeat.
- https://www.mwrf.com/technologies/embedded/systems/article/21141406/analog-devices-phased-array-antenna-patterns-part-4grating-lobes — grating-lobe repeat.
- https://ez.analog.com/ez-blogs/b/engineerzone-spotlight/posts/understanding-grating-lobes-with-the-phaser-cn0566-exploration-kit — Phaser kit grating-lobe formula.
- https://hdl.handle.net/11427/21867 — McNamara 1986 thesis: Dolph tables for 2N = 10…60, edge-spike non-monotonicity.
- https://antenna-theory.com/arrays/weights/dolph.php and https://www.antenna-theory.com/arrays/weights/dolph2.php — Dolph method and N=6, −30 dB example (~60° beam).
- https://archive.nptel.ac.in/content/storage2/courses/117107035/module6/lecture8/lecture8.pdf — Balanis-style N=10, 26 dB Dolph example coefficients.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC11945874/ — SLL that maximises Dolph directivity vs N.
- https://research.ijcaonline.org/volume31/number4/pxc3875275.pdf — 20-element −35 dB Chebyshev amplitudes.
- https://github.com/zinka/arraytool, https://zinka.github.io/arraytool/tutorial.html, https://zinka.github.io/arraytool/planar.html, https://deepwiki.com/zinka/arraytool/2.1.2-distribution-generation-system — zeros-based synthesis library, Taylor example output.
- https://github.com/rookiepeng/arraybeam — MIT array library, FFT path and sine-space caveat.
- https://github.com/jman4162/Phased-Array-Antenna-Model and https://phased-array-antenna-model.readthedocs.io/en/stable/theory/tapering_theory.html and https://phased-array-antenna-model.readthedocs.io/en/stable/_modules/phased_array/doa.html — features, Taylor efficiency table, root-MUSIC/ESPRIT doctests.
- https://github.com/Nobuyuki-Takabayashi/psynth — small MIT synthesis repo.
- https://ohmwork.dev/learn/em3 (index), /taylor-line-source, /array-polynomials, /schelkunoff-synthesis, /endfire-superdirectivity, /woodward-lawson, /patch-arrays-surface-waves, /problem-set-6 — worked check values (Taylor F_m, H-W exact D, W-L weights, scan-blindness 45.8°), z-plane widget ideas.
- https://livethisdream.github.io/ece444/module03/L22-sidelobes-tapering/index.html — eight-element taper table, 0.886 λ/(Nd), broadening factors.
- https://www.ee.ucl.ac.uk/lcs/previous/LCS2004/20.pdf — small-array weighting.
- https://www.ee.ucl.ac.uk/lcs/previous/LCS2005/72.pdf — small-array difference beams.
- https://www.dst.defence.gov.au/sites/default/files/publications/documents/DST-Group-TR-3487.pdf — circular Taylor aperture, σ as beam-broadening factor.
- https://daskalakispiros.com/files/Ebooks/Electromagnetic%20Waves%20and%20Antennas%20S%20Orfanidis/ch19.pdf — visible region on unit circle.
- https://faculty.uobasrah.edu.iq/uploads/teaching/1593795879.pdf — Orfanidis ch. 23: sector design, Woodward–Lawson DFT method.
- https://ecen665web.groups.et.byu.net/notes/ln10.pdf — Schelkunoff unit-circle notes.
- http://www.pongsak.ee.engr.tu.ac.th/le428/chap7.pdf — Schelkunoff and W-L slides.
- http://cc.ee.ntu.edu.tw/~rbwu/rapid_content/course/AP/A5%B0%7D%A6C.pdf — NTU array slides.
- https://www.ursi.org/Publications/RadioScienceLetters/Volume3/RSL21-0035-final.pdf — W-L and Schelkunoff root.
- https://courses.egr.uh.edu/ECE/ECE5318/ece%205318%20hansen%20woodyard%20notes%200220.pdf — H-W directivity 19.855 example.
- https://archive.org/stream/AntennaTheoryAnalysisAndDesign2ndEd/Antenna+Theory+Analysis+and+Design+2nd+ed_djvu.txt — Balanis H-W section (1.789/1.805, Example 6.5).
- https://radiance.ece.utoronto.ca/ece1229/notes/arraydir.pdf — H-W derivation, U0 = 0.871/(Nkd).
- http://erewhon.superkuh.com/library/Electromagnetics/Modern%20Antenna%20Design_%20Thomas%20A%20Milligan_%202005.pdf — Milligan H-W δ = −kd − 2.94/N.
- https://doi.org/10.1109/8.310010 — Pozar, the active element pattern.
- http://ael.chungbuk.ac.kr/lectures/graduate/antenna-engineering/lab-12-antenna-mutual-coupling/%EA%B3%B5%EB%B6%80%EC%9E%90%EB%A3%8C-array-antenna-scan-blindness.pdf — scan blindness conditions.
- https://athena.ecs.csus.edu/~milica/EEE211/PROJ/GUIDEHFSSFloquet.pdf — HFSS Floquet example (blind at 27.5°).
- https://hdl.handle.net/11244/321405 — Bhowmik thesis: embedded element pattern, active reflection Γ_i = Σ S_ij V_j/V_i.
- https://www.mathworks.com/help/antenna/ug/infinite-arrays.html — scan element pattern formula.
- https://jasondurbin.github.io/PhasedArrayVisualizer/ and https://github.com/jasondurbin/PhasedArrayVisualizer — browser tool and licence.
- https://github.com/adrian154/phased-array-simulator — MIT WebGL demo.
- https://github.com/luumei/phased-array-visualizer — MIT 3-D demo.
- https://github.com/amcrae/BeamformingJS and https://amcrae.github.io/BeamformingJS/beamforming.html — CC BY-NC-SA toy.
- https://john-hodge.com/blog/phased-array-3d-beam-steering-simulator/ — validated browser sim, check numbers, hemisphere SLL pitfall.
- https://github.com/arthurmlago/phased_array_website — GPL-3 C++→wasm near-field drawing.
- https://usafa-ece.github.io/ece-495-ew/block01/L06_PhasedArraySimulator_Demo.html — guided demo, grating-lobe rule, M=8 anchors.
- https://github.com/XKMR/electromagnetic-wave-sim — 2-D JS EM wave sim with phased array placement.
- https://crpurcell.github.io/friendlyVRI/ and https://crpurcell.github.io/friendlyVRI/HELP.html — MIT VRI.
- https://github.com/onsala-space-observatory/APSYNSIM and https://launchpad.net/apsynsim/+download — APSYNSIM features and CLEAN GUI.
- https://github.com/iiogurt/Optica_Viva — MIT browser optics incl. EHT interferometry with CLEAN.
- https://www.mysimulator.uk/optics/radio-telescope-array-simulator-3d/ — 3-D radio array sim (CC BY 4.0 content).
- https://github.com/thanosan23/astraeus/blob/main/index.html — interferometry visualisation project.
- https://cconroy20.github.io/instex/ — Instrument Explorer u–v/dirty beam model description.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC5375876/ — TMA theory and G_nq formula.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC8880583/ — dual-beam TMA.
- https://doi.org/10.1109/tap.2020.2978894 — TMA switching slew harmonics.
- https://www.tandfonline.com/doi/full/10.1080/09205071.2019.1627251 — TMA review, SBL definition.
- https://ieeexplore.ieee.org/document/10606437 — TMA harmonic beam steering by on-times; max at Δτ = 0.5.
- https://doi.org/10.1186/s13638-021-02063-6 — FDA beampattern review, S-shape, periods.
- https://discovery.ucl.ac.uk/id/eprint/18746/1/18746.pdf — Antonik FDA thesis periodicity.
- https://arxiv.org/html/2204.07256v3 — time-range FDA; challenges range dependence.
- https://ieeexplore.ieee.org/document/8631015/ — FDA time-invariant models.
- https://ietresearch.onlinelibrary.wiley.com/doi/10.1049/iet-rsn.2017.0207 — FDA review.
- https://doi.org/10.1126/science.1210713 — Yu et al., generalised laws of reflection/refraction.
- https://doi.org/10.1007/s11432-022-3471-9 — 1-bit coding metasurfaces.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC5553823/ — limits of the generalised reflection law; three propagating orders.
- https://pubs.aip.org/tu/npe/article/5/2/025001/2844664/A-review-of-anomalous-refractive-and-reflective — generalised Snell formula.
- https://arxiv.org/html/2604.25430v2 — 1-bit RIS phase/AF equations.
- https://doi.org/10.1109/lawp.2016.2623808 — UCA OAM phase modes, |l| < N/2.
- https://digital-library.theiet.org/doi/pdf/10.1049/iet-map.2016.0681?download=true — UCA OAM Bessel formula.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC13021946/ — OAM sensing; measured 120 GHz UCA beams.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC7090009/ — UCA OAM degrees of freedom; even-N impure modes.
- https://digital-library.theiet.org/doi/pdf/10.1049/el.2016.0269?download=true — modified UCA OAM.
- https://www.microwavejournal.com/articles/1390-the-versatile-butler-matrix — Butler beams, −3.9 dB crossover, cosine taper −9.5 dB.
- https://www.sto.nato.int/publications/STO%20Educational%20Notes/RTO-EN-SET-133/EN-SET-133-05.pdf — Butler as FFT, Blass, Rotman equations.
- https://arxiv.org/pdf/1004.4821 — 4×4 Butler beam formula.
- https://ieeexplore.ieee.org/ielx7/6287639/9312710/09309215.pdf — Butler review for 5G.
- https://doi.org/10.20602/00006669 — Nguyen thesis: 4×4 Butler angles 14.5°/48.6°.
- https://doi.org/10.1109/jmw.2021.3072873 — multibeam networks review.
- https://web.stanford.edu/~boyd/papers/pdf/ant-pat.pdf — Lebret & Boyd convex synthesis.
- https://cvxr.com/cvx/examples/antenna_array_design/html/ant_array_min_sidelobe.html — CVX min-sidelobe code.
- https://www.cvxpy.org/examples/applications/ant_array_min_beamwidth.html — CVXPY min-beamwidth bisection.
- https://vanderbei.princeton.edu/ampl/nlmodels/antenna/index.html — AMPL antenna models.
- https://ask.cvxr.com/t/sample-code-for-the-linear-array-constrained-beam-pattern-synthesis/786/ — forum on cosec² example.
- http://homepage.ntu.edu.tw/~chunlinliu/Robustness/Robustness_Slides_SAM_2018.pdf — coprime array coarray slides.
- https://arxiv.org/abs/1705.00680 — thinned coprime arrays.
- https://par.nsf.gov/servlets/purl/10094556 — MRA robustness.
- https://homepage.ntu.edu.tw/~chunlinliu/Robustness/Robustness_Part_II_IEEE_TSP.pdf — sparse array geometries.
- https://doi.org/10.1002/9781394191048.ch1 — Vaidyanathan & Kulkarni: coarray, nested/coprime, MRA table.
- https://digital-library.theiet.org/doi/pdf/10.1049/iet-map.2012.0565?download=true — retrodirective arrays review (Van Atta, Pon).
- https://ir.lib.nycu.edu.tw/server/api/core/bitstreams/64ace369-8066-4152-95f4-74182686aa28/content — Van Atta with bi-directional amplifiers.
- https://cnsr.cs.unb.ca/Download/PDF/a3b.pdf — retrodirective systems overview.
- https://patents.google.com/patent/US2908002A — Van Atta patent.
- https://www.mathworks.com/matlabcentral/fileexchange/4456-electromagnetic-waves-antennas-toolbox — Orfanidis toolbox.
- https://viewer.mathworks.com/... (license.txt) — BSD-style licence text and file list.
- https://docest.com/doc/501823/matlab-toolbox — Orfanidis function list by category.
- https://thedailydialectics.com/sommerfeld-goubau/matlab — archive mirror of Orfanidis book/toolbox.
- https://ece.rutgers.edu/orfanidis — author page.
- https://www.mathworks.com/help/phased/ref/sensorarrayanalyzer-app.html — Sensor Array Analyzer capabilities.
- https://www.mathworks.com/help/phased/ref/plotgratinglobediagram.html — grating-lobe diagram definition, λ/d visibility table, f0 ≠ f squint.
- https://alessandromastrofini.it/2021/11/10/design-with-sensor-array-analyzer/ — SAA walkthrough.
- https://www.mathworks.com/help/phased/ug/plot-array-directivity-using-sensor-array-analyzer-app.html — SAA directivity.
- https://oulurepo.oulu.fi/bitstream/handle/10024/8269/nbnfioulu-201705302196.pdf?isAllowed=y&sequence=1 — thesis using SAA grating-lobe diagram.
- https://doi.org/10.1109/tap.1964.1138239 — Skolnik density-tapered arrays.
- https://doi.org/10.1109/tap.1972.1140162 — Steinberg random-array peak sidelobe.
- https://ieeexplore.ieee.org/document/1140493 — Steinberg random vs algorithmic arrays (1.1 dB σ).
- https://doi.org/10.1109/proc.1969.7392 — Agrawal & Lo random-array SLL distribution.
- https://nettarkivet.nb.no/search/20221027103108mp_/http:/www.folk.uio.no/sverre/papers/01_Sparse_array_Marvasti_chap19.pdf — Holm et al.: 1/K mean SLL, 1.5/K optimised, 2-D ×2.
- https://www.osti.gov/servlets/purl/2585548 — Bayliss taper design procedure and monopulse slope/ratio.
- https://hdl.handle.net/10211.3/132432 — amplitude-comparison monopulse thesis.
- https://doi.org/10.1002/j.1538-7305.1968.tb00056.x — Bayliss 1968.
- https://api.pageplace.de/preview/DT0400.9781608071753_A25417435/preview-9781608071753_A25417435.pdf — Sherman & Barton sum/difference equations.
- https://arxiv.org/html/2305.17751v3 — near-field tutorial: Rayleigh distance, depth of focus, r_DF ≈ r_R/10.
- https://arxiv.org/html/2209.03082 — near-field beamforming with ELAAs.
- https://arxiv.org/html/2109.10054v2 — near-field wideband; 512 antennas at 100 GHz → ~400 m.
- https://arxiv.org/html/2110.06661v2 — near-field primer, beam depth formula.
- https://arxiv.org/html/2306.12367v2 — beam depth for planar arrays.
- https://www.mathworks.com/help/phased/ug/introduction-to-hybrid-beamforming.html — hybrid F = F_BB F_RF, OMP.
- https://www.mathworks.com/help/5g/gs/model-hybrid-beamforming-with-cdl-channel.html — fully vs partially connected.
- https://telecommbook.com/book/mimo/ch20 — hybrid precoding chapter outline.
- https://eejzhang.people.ust.hk/document/Globecom18_HybridBeamforming.pdf — hybrid beamforming tutorial.
- https://www.mathworks.com/help/comm/ug/massive-mimo-hybrid-beamforming.html — massive MIMO hybrid example.
- https://github.com/amgadsalama/doa/blob/main/src/doa_methods/subspace/esprit.py — ESPRIT LS/TLS code.
- https://morriswmz.github.io/doatools.py/_modules/doatools/estimation/esprit.html — doatools ESPRIT.
- https://github.com/dengjunquan/DoA-Estimation-MUSIC-ESPRIT/blob/master/DoAEstimation.py — compact MUSIC/ESPRIT script.
- https://doi.org/10.1109/proc.1976.10095 — Gabriel adaptive arrays intro.
- https://isl.stanford.edu/~widrow/papers/j1967adaptiveantenna.pdf — LMS derivation and convergence bound.
- https://isl.stanford.edu/~widrow/papers/c1979areview.pdf — Howells–Applebaum sidelobe canceller.
- https://doi.org/10.1121/1.2144028 — Widrow 1967 record.
- https://doi.org/10.3390/app13074545 — reflectarray phase formula.
- https://thz-el.org/assets/theses/daniel-headland-2017.pdf — reflectarray/transmitarray design (Huang & Encinar eq.).
- https://kar.kent.ac.uk/63722/11/FINAL%20VERSION%20%281%29.pdf — equivalent distance delay (wideband reflectarray).
- https://dl.fardapaper.ir/fardap/uploads/2020/05/Fardapaper-Reflectarray-antennas-A-review.pdf — reflectarray review eqs.
- https://doi.org/10.1109/ieeeconf35879.2020.9329864 — Kymeta holographic metasurface.
- https://arxiv.org/abs/2112.06372 — reconfigurable holographic surfaces, hologram formula.
- https://pivotalcommware.com/wp-content/uploads/2019/10/HBF-vs-APA-White-Paper-2019.pdf — holographic beamforming white paper.
- https://arxiv.org/html/2506.19376v2 — recordable holographic metasurface.
- https://www.ti.com/lit/an/swra554a/swra554a.pdf — MIMO radar virtual array.
- https://radarsp.weebly.com/uploads/2/1/4/7/21471216/virtual_arrays_and_coarrays_part_2_-_virtual_arrays.pdf — Richards: VA vs coarray definitions.
- https://www.ti.com/lit/an/swra553a/swra553a.pdf — chirp/virtual channel note.
- https://kymopsis.com/mimo-radar-virtual-array/ — virtual array explainer.
- https://doi.org/10.1109/aps.1997.631722, https://doi.org/10.1109/map.2003.1189650, https://doi.org/10.1109/74.801513, https://doi.org/10.1109/8.496259 — fractal arrays (Werner, Haupt, Ganguly; Puente & Pous product formula).
- https://github.com/magnusdk/delay-and-sum.com — Apache-2.0 ultrasound wave sim.
- https://github.com/EstebanRivera08/eSDIva — BSD-3 ultrasound simulator and lessons.
- https://www.field-ii.dk/ — Field II.
- https://arxiv.org/abs/2102.02738 — SIMUS/MUST (LGPL-3).
- https://github.com/thorstone25/qups — QUPS (Apache-2.0).
- https://applets.co.uk/synthetic-aperture-radar/ — interactive SAR explanation, D/2, 0.886λ/D.
- https://earthdata.nasa.gov/s3fs-public/2024-06/noaasarmanual_ch01_pg001-024.pdf — NOAA SAR manual ch. 1.
- https://user.geo.uzh.ch/fpaul/sar_theory.html — SAR theory caveat on L_a/2.

Counts: 39 Exa searches, 6 full-page fetches; about 30 sources read in depth (full fetches plus long extracted highlights).
