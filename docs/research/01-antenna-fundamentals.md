# 01 — Antenna fundamentals and what teaching tools show

Research for the Wavelab Antennas tab (Rust/egui, wasm, 2 cores, painter plots). Search tool: Exa (worked throughout; no fallback needed). 31 searches, 16 pages fetched or read in depth from long highlights.

## 1. Summary

Antennas v1 has the dipole, the ULA, and a scalar interference map. The next step that teaches most is a **thin-wire method-of-moments core** in `rf-core`: one Hallen/Pocklington solver, N ≤ ~200 unknowns, dense complex LU. Solves take milliseconds, so they can run each frame on a slider drag. That single core gives input impedance against length and frequency, real current distributions, mutual coupling, Yagi-Uda, folded dipoles, monopoles over ground and loops. Each of them can be checked against published numbers (Balanis 73.1 + j42.5 Ω; Orfanidis 3-element Yagi D = 8.18 dB, F/B = 18.69 dB). A MIT-licensed Rust port of NEC-2 also exists now (`nec2-rs`), so a full NEC engine can be added later without writing one.

Everything else in this file sits beside that core:
- the exact Hertzian-dipole near field: field lines from a flux function, wave impedance, null rings;
- closed-form antennas: loops, helix, LPDA, long wire, rhombic, Beverage, biconical, turnstile;
- ground reflection with Fresnel coefficients;
- the Chu limit and Q.

Every item comes with textbook check values a unit test can assert.

---

## 2. Feature ideas, ranked

Ranking = teaching value ÷ effort. Effort: S ≤ 1 day, M 2–5 days, L weeks.

### DO NEXT (top 8)

#### 1. Exact Hertzian-dipole fields: field lines that detach, wave impedance, the three terms
- **User sees/does:** An axial-plane view with E-field lines drawn as contours of a flux function. They are animated over ωt, so lines pinch off into closed loops and travel outward. A zoom slider runs from 0.05 λ to 3 λ. Shading shows the 1/r share of |E|. A draggable "observation radius" readout gives the 1/r³ : 1/r² : 1/r ratio, |Eθ/Hφ| and reactive/radiated power. Toggle the time-average Poynting vector against the instantaneous one (arrows), to show energy sloshing in the near zone.
- **Physics:** With p e^{jωt} along z, k = 2π/λ:
  - Eθ = (jkηI dl sinθ / 4πr)[1 + 1/(jkr) − 1/(kr)²] e^{−jkr}
  - Er = (ηI dl cosθ / 2πr²)[1 + 1/(jkr)] e^{−jkr}
  - Hφ = (jkI dl sinθ / 4πr)[1 + 1/(jkr)] e^{−jkr}
  - Field lines in the meridian plane are contours of ψ = Re[sin²θ (1/r − jk) e^{j(kr−ωt)}] (sign conventions vary). Flux of E through the circle swept by a point is ∝ ψ, so contours at equal steps give the correct line density (quantsim.ai sim).
  - E has zeros on the equator where (1 − x²)cos(x − ωt) + x sin(x − ωt) = 0, with x = kr. These are the saddles and loop centres.
  - Time-average S = (η|I dl|² k² sin²θ / 32π² r²) r̂, purely radial at every r (McDonald). The instantaneous S has inward parts.
- **Algorithm:**
  - Evaluate ψ on a 256×256 grid per frame (~65 k complex exponentials, < 2 ms in wasm). Draw contours with marching squares at fixed levels.
  - Find the zeros by bracketing and bisection.
  - Poynting arrows on a 24×24 grid.
  - Real time on 1 core, no GPU.
- **Effort:** M.
- **Check values:**
  - kr = 1: term ratio 1 : 1 : 1, |Eθ/Hφ| = η/√2 = 266.4 Ω, and reactive power equals radiated power.
  - kr = 0.3: ratio 11.1 : 3.33 : 1 and 1152.5 Ω. kr = 6.3: 367.5 Ω. kr = 12.5: 374.3 Ω.
  - First null ring at kr = √2 (r = 0.225 λ), at ωt = 45.8° after the charge peak. The last line lets go at ωt = 90° (benebsworth lab).
  - D = 1.5 (1.76 dBi), HPBW 90°, R_r = 80π²(dl/λ)² ≈ 789 (dl/λ)² Ω.
  - I verified the 266.4 and 1152.5 Ω values by hand from the bracket expressions.
- **Sources:** https://quantsim.ai/em/m12/c12-2/sims/lines/index.html , https://benebsworth.com/lab/hertzian-dipole-detachment/ , http://kirkmcd.princeton.edu/examples/nearzone.pdf , https://web.mit.edu/viz/EM/visualizations/light/DipoleRadiation/DipoleRadiation.htm

#### 2. Thin-wire MoM core (Hallen or Pocklington) with live current plot
- **User sees/does:** A dipole with sliders for length L/λ (0.1–3), radius a/λ (1e-4–1e-2) and segment count N. Live plots show |I(z)| and its phase against the sinusoidal assumption, Z_in, and the pattern from the solved current. A "convergence" button doubles N and shows Z_in stabilising.
- **Physics:**
  - Pocklington with the reduced kernel, pulse basis and point matching. Orfanidis `pockling.m` builds the kernel analytically per pulse and fills Z with `toeplitz`.
  - Delta-gap feed: E_m = V0/Δz at the centre sample.
  - Hallen's form, Σ∫G I dz' = C cos kz + (V/2jη) sin k|z|, is better conditioned.
  - Far field: Eθ ∝ sinθ Σ I_n Δz e^{jkz_n cosθ}.
- **Algorithm:**
  - Symmetric Toeplitz Z of size N ≤ 201. Fill is O(N) unique entries × 16-point Gauss-Legendre.
  - Complex LU is O(N³) ≈ 8 M flops at N = 201, about 5–20 ms in wasm. Levinson (Toeplitz) gives O(N²).
  - Real time on drag. Use a web worker only for frequency sweeps.
- **Effort:** M (single wire); L once generalised to arbitrary wires (see #6).
- **Check values:**
  - λ/2, a = 0.001 λ, triangle basis, Δz = λ/60: Z_in ≈ 76.7 + j38.0 Ω (Purdue ECE 618 Dipole.m).
  - Induced-EMF ideal: 73.08 + j42.52 Ω.
  - nec2-wasm half-wave test deck (21 segments, 0.5 m, 1 mm radius, 299.8 MHz): 84.8 + j48.0 Ω. The difference shows the effect of the thickness and feed model, which is a teaching point.
  - The current at the feed must be finite for L = λ (no ∞ input resistance).
- **Sources:** https://www.mathworks.com/matlabcentral/mlc-downloads/downloads/submissions/4456/versions/1/previews/pockling.m/index.html , the Purdue MoM Dipole.m (MathWorks viewer link in the Sources list), https://www.npmjs.com/package/nec2-wasm

#### 3. Input impedance vs length and frequency (induced EMF + MoM overlay), with Smith-chart handoff
- **User sees/does:** R_in(L/λ) and X_in(L/λ) curves from 0.05 to 3 λ, and the same curves against frequency for a fixed wire, with resonance and antiresonance marked. A "send to Smith chart" button drops Z_in(f) as a locus on the existing Smith tab, so students can match it with stubs. This links Antennas to the tool they already use.
- **Physics:**
  - Balanis (8-60a,b), referred to the current maximum:
    - R_m = (η/2π){C + ln kl − Ci(kl) + ½ sin kl [Si(2kl) − 2Si(kl)] + ½ cos kl [C + ln(kl/2) + Ci(2kl) − 2Ci(kl)]}
    - X_m = (η/4π){2Si(kl) + cos kl [2Si(kl) − Si(2kl)] − sin kl [2Ci(kl) − Ci(2kl) − Ci(2ka²/l)]}
    - C = 0.5772.
  - At the feed: R_in = R_m / sin²(kl/2), X_in = X_m / sin²(kl/2).
  - Directivity of a dipole of any length: D0 = 2F_max / Q, where Q is the R_m bracket (Balanis 4-75).
- **Algorithm:** Si and Ci by series for x < 4 and auxiliary f, g rational approximations above that. Orfanidis has Si, Ci and Cin functions to port. Microseconds per point.
- **Effort:** S (closed form) + S (overlay MoM from #2).
- **Check values:**
  - λ/2: 73.1 + j42.5 Ω, D0 = 1.643 (2.156 dB), A_em = 0.13 λ², HPBW 78°.
  - λ: R_m = 199 Ω, D0 = 2.411 (3.82 dB), HPBW 47.8°.
  - λ/4: HPBW 87°. 3λ/4: 64°.
  - R_m at 0.1 / 0.25 / 0.5 / 1 / 1.5 λ = 0.19 / 6.72 / 73.1 / 199 / 105 Ω.
  - 1.25 λ: D0 ≈ 3.28.
  - Cin(2π) ≈ 2.435.
- **Sources:** https://jontalle.web.engr.illinois.edu/Public/BOOKS/Balanis-AntennaTheoryAnalysis_Design3rdEd.05.pdf , http://ohmwork.dev/learn/em3/induced-emf-self-impedance , https://www.electronics-engineering.com/en/radiation-resistance-dipole-73-ohm-proof-monopole-efficiency/ , https://cchgeu.ru/upload/iblock/29e/zeyes3wain7f8rphd73v6lcrhpp415qt/Balanis_Teoriya_Antenn.pdf , http://www.geocities.ws/schulerrw/ee540/ee540_Schuler.pdf

#### 4. Yagi-Uda designer (mutual-impedance method → MoM)
- **User sees/does:** Drag elements along a boom (reflector, driven, directors) and drag their lengths. The app shows live E/H-plane polar cuts, D, F/B, Z_in of the driven element and per-element current phasors (arrows). Presets: Orfanidis 3-element, Orfanidis 6-element (unoptimised and optimised), NBS 0.4–4.2 λ. A "gain vs boom length" chart plots the NBS points. Students see diminishing returns and learn dBd = dBi − 2.15.
- **Physics:**
  - Mutual impedance matrix Z_pq of parallel sinusoidal-current dipoles (induced EMF, Orfanidis `imped`/`impedmat`). Solve I = Z⁻¹V with V = [0,1,0,…].
  - g(θ,φ) = |Σ_p I_p [(cos(kh_p cosθ) − cos kh_p)/(sin kh_p sinθ)] e^{jkx_p sinθ cosφ}|².
  - D = 4π/∫∫g_n dΩ (Gauss-Legendre 16×16).
  - Upgrade to coupled Hallen (MoM #2) for accuracy.
- **Algorithm:** K ≤ 20 elements: a K×K solve plus 256 pattern evaluations, well under 1 ms. Coupled Hallen with M = 20 per half-element is ~400 unknowns, about 100 ms. Do that in a worker or on mouse release.
- **Effort:** M.
- **Check values:**
  - Orfanidis Ex. 22.6.2: L = [0.50, 0.48, 0.46], a = 0.003, d = [−0.125, 0, 0.125] (λ) gives D = 8.18 dB, F/B = 18.69 dB, Z2 = 9.15 + j1.57 Ω, Z11 = 73.07 + j41.37 Ω, Z12 = 60.47 − j0.97 Ω, Z13 = 36.25 − j25.53 Ω.
  - Ex. 22.6.3 (a = 0.003369):
    - unoptimised: L = [0.510, 0.490, 0.430×4], d = [−0.25, 0, 0.31, 0.62, 0.93, 1.24] gives 11 dB and F/B 9.84 dB;
    - optimised: L = [0.476, 0.452, 0.436, 0.430, 0.434, 0.430], d = [−0.25, 0, 0.289, 0.695, 1.018, 1.440] gives 12.54 dB and 17.6 dB.
  - NBS TN-688 (measured at 400 MHz, d/λ = 0.0085, reflector 0.482 λ at 0.2 λ): boom 0.4/0.8/1.2/2.2/3.2/4.2 λ gives 7.1/9.2/10.2/12.25/13.4/14.2 dBd.
  - Element-length tolerance about 0.003 λ. Boom correction is about +0.005 λ at D/λ = 0.0085.
  - Caveat: antenna-theory.com's copy of the table lists D1 = 0.442 for the 0.4 λ Yagi and gains of 9.25…16.35 (dBi), while the NIST PDF OCR shows 0.424. Montoya's notes also show 0.442. Test against the dBd column.
- **Sources:** http://snf-829109.vm.okeanos.grnet.gr/files/Ebooks/Electromagnetic%20Waves%20and%20Antennas%20S%20Orfanidis/ch22.pdf , https://nvlpubs.nist.gov/nistpubs/Legacy/TN/nbstechnicalnote688.pdf , https://antenna-theory.com/antennas/travelling/yagi3.php , http://montoya.sdsmt.edu/ee483_583/notes/yagi_uda_design.pdf

#### 5. Ground: image theory, monopole, and dipole-over-real-ground elevation patterns
- **User sees/does:** A height slider (h/λ) and a polarisation choice (vertical or horizontal). Ground choices: PEC, sea, wet, medium dry, very dry, custom εr/σ, plus frequency. The app shows the elevation pattern with takeoff angle, the −3 dB range and nulls. The image antenna is drawn ghosted below the ground line. A side plot shows |Γ_v|, |Γ_h| and their phase against grazing angle, with the pseudo-Brewster angle marked. A monopole mode shows Z = Z_dipole/2 and D doubled.
- **Physics:**
  - ε_g = εr − j60σλ.
  - Γ_h = (sinψ − √(ε_g − cos²ψ)) / (sinψ + √(ε_g − cos²ψ)).
  - Γ_v = (ε_g sinψ − √(ε_g − cos²ψ)) / (ε_g sinψ + √(ε_g − cos²ψ)).
  - E = E_free(direct) + Γ E_free(image) e^{−j2kh sinψ}.
  - PEC: Γ_h = −1, Γ_v = +1, so a horizontal dipole gives |sin(kh sinψ)| and its first lobe sits at sinψ = λ/4h.
- **Algorithm:** Closed form, 1-D in angle. Microseconds.
- **Effort:** S.
- **Check values:**
  - λ/4 monopole: Z = 36.5 + j21.25 Ω, D = 3.28 (5.15–5.17 dBi).
  - Horizontal λ/2 dipole at h = λ/2 over PEC: lobe at 30°. At λ/4: zenith.
  - Medium dry ground at 1 MHz (ε = 15 − j17.98): R_v = 0.453∠−156.9° at 5°, 0.687∠−10.4° at 90°, and a minimum of 0.214 at 11.8° (pseudo-Brewster, phase −90°). Lossless εr = 15 would give a Brewster angle of 14.5°.
  - ITU P.527 ground classes: sea 70/5 S/m, fresh water 80/0.003, wet 30/0.01, medium dry 15/0.001, very dry 3/1e-4.
  - Label the model's limit clearly: below 0.1 λ the far-field reflection model is poor, and there is no ground wave or near-field loss.
- **Sources:** https://w5pro.com/tools/pattern/ , http://ohmwork.dev/learn/em6/sommerfeld-half-space , https://www.waves.utoronto.ca/prof/svhum/ece422/notes/14-monopole.pdf , https://courses.grainger.illinois.edu/ece458/458sp20.pdf

#### 6. General wire editor on the MoM core: folded dipole, loops, inverted-V, delta loop
- **User sees/does:** A small wire table (ends, radius, segments) with templates. Results: Z_in, the current painted on the wire as a colour or ribbon, a 3-D pattern (the existing painter), and an average-gain-test readout.
- **Physics:**
  - Arbitrary-orientation thin-wire EFIE: triangle basis on connected segments (or NEC-style), with junction current continuity.
  - Folded dipole by the mode split: Z_in = 4Z_t Z_d / (2Z_d + Z_t), with Z_t = jZ0 tan(kl/2), Z0 = (η/π) cosh⁻¹(s/2a) and equivalent radius a_e = √(as). At l = λ/2, Z_in = 4Z_d.
  - Unequal radii (T-match): Z_in = 2Z_t(1+α)²Z_a / [2Z_t + (1+α)²Z_a].
  - N-element folded: Z ≈ N²Z_r.
- **Algorithm:** Dense N ≤ 500 complex LU. 500³ ≈ 125 Mflop, about 0.3–1 s in single-thread wasm. Run it in a web worker, re-solve on drag release, and show a cheap closed-form preview while dragging.
- **Effort:** L. Or M if `nec2-rs` is reused (#8).
- **Check values:**
  - Folded λ/2: ≈ 4 × 73 ≈ 292 Ω (Balanis says "about 300 Ω"). Three-wire: about 650 Ω.
  - Average gain test: lossless model in free space must give AGT 0.95–1.05 ("likely accurate"); below 0.8 or above 1.2 is "questionable" (EA4FSI).
  - Segmentation rules: at least 8–10 segments per λ/2, segment < λ/20 in critical zones, segment > 2–4 diameters, joined segment ratio ≤ 5.
- **Sources:** https://jontallen.ece.illinois.edu/uploads/537.F18/Papers/Public/0-Books/Balanis-AntennaTheoryAnalysis_Design3rdEd.05.pdf , https://doi.org/10.1002/9781394273119.ch2 , https://ipellejero.es/radio/articles/nec2-antenna-simulation/?lang=en

#### 7. Figures-of-merit dashboard on any pattern
- **User sees/does:** For whatever pattern is active (dipole, array, Yagi, helix…), one readout panel shows:
  - D (numerical), HPBW in both principal planes, F/B and front-to-rear;
  - first-null BW and sidelobe level;
  - beam solid angle with the Kraus estimate 41253/(θ_E θ_H) beside it, to show the error of the approximation;
  - effective area λ²D/4π, effective length;
  - radiation efficiency e_cd and mismatch e_r = 1 − |Γ|² into a chosen Z0, then G and realised gain.

  Hovering a number highlights its geometric meaning on the plot (the HPBW wedge, the back lobe).
- **Physics:**
  - D = 4πU_max/∫U dΩ. G = e_cd D. G_re = e_r G.
  - A_em = λ²D/4π. |ℓ_e|_max = λ/π for λ/2.
  - EIRP = P_t G_t. dBi = dBd + 2.15. ERP and EIRP differ by 2.15 dB.
- **Algorithm:** Gauss-Legendre 32×64 over the sphere, then root-find for the −3 dB points. Under 1 ms.
- **Effort:** S.
- **Check values:**
  - Balanis Table 4.2 (copper, 100 MHz, b = 3e-4 m, Z_c = 50):
    - λ/50: R_r 0.3158 Ω, e_cd 0.9188, G0 1.3782, Γ −0.9863, G_re 0.0374;
    - λ/2: D0 1.6409, G0 1.6331, Γ 0.18929, G_re 1.5746 (1.972 dB);
    - λ: D0 2.411.
  - Short dipole on 50 Ω at L = 0.1 λ: R_r ≈ 2 Ω, |Γ| = 0.92, VSWR 25.
- **Sources:** https://cchgeu.ru/upload/iblock/29e/zeyes3wain7f8rphd73v6lcrhpp415qt/Balanis_Teoriya_Antenn.pdf , https://livethisdream.github.io/ece444/module02/L07-simple-resonant-antennas/index.html

#### 8. Loops: small (magnetic dipole), large, and the transition at C ≈ λ
- **User sees/does:** A slider for C/λ from 0.05 to 2.5 and for N turns, with a ferrite μ_cer toggle. Plots show R_r and loss resistance (copper) and the resulting efficiency, the pattern (in-plane null for small loops versus axial beam near C = λ), and the near-field wave impedance (inductive, versus capacitive for the dipole).
- **Physics:**
  - Small loop: R_r = 20π²(C/λ)⁴ N² = 31 171 N² (S/λ²)², valid for any shape of area S. Uniform current holds while C < ~0.1 λ (a < 0.016 λ).
  - Ferrite: R_f = R_r μ_cer², with μ_cer = μ_fr / [1 + D_m(μ_fr − 1)].
  - Large loop with uniform current (a ≥ λ/2): U ∝ J1²(ka sinθ), R_r = 60π²(C/λ), D0 = 0.677 C/λ.
  - Fourier-series current (Storer) for C ~ λ: on-axis D peaks at about 4.5 dB at C ≈ 1.4 λ and is about 3.4 dB at C = λ. First antiresonance near C ≈ λ/2.
  - For the C ~ λ case, use MoM #6 rather than tabulated curves.
- **Algorithm:** Closed form, plus MoM for C ~ λ.
- **Effort:** S (closed form) / M (with MoM).
- **Check values:**
  - Balanis Ex. 5.1: a = λ/25 gives R_r ≈ 0.788 Ω for 1 turn and about 50.4 Ω for 8 turns. These come from the formula and are not quoted in the excerpt, so marked (unverified).
  - Small loop D0 = 1.5.
  - Loop C = λ: D(axis) ≈ 3.4 dB.
- **Sources:** https://jontalle.web.engr.illinois.edu/Public/BOOKS/Balanis-AntennaTheoryAnalysis_Design3rdEd.05.pdf , https://ecen665web.groups.et.byu.net/notes/ln7.pdf

---

### LATER

#### 9. Axial- and normal-mode helix
- **User sees/does:** Set N, C/λ and α (or S). The axial-mode (end-fire) pattern comes from array theory, with an AR on-axis readout and the Kraus formulas next to the computed values. An "out of validity range" warning appears outside 0.8 < C/λ < 1.15 and 12° < α < 14°. Normal-mode (C ≪ λ) toggle: AR = 2Sλ/C² (Kraus/Balanis normal-mode condition, unverified here).
- **Physics:**
  - D ≈ 15 N C_λ² S_λ, a deliberate upper estimate (King & Wong found it overestimates; Kraus's own "more realistic" figure is 12 C_λ² nS_λ).
  - HPBW ≈ 52°/(C_λ√(NS_λ)), FNBW ≈ 115°/(C_λ√(NS_λ)).
  - R ≈ 140 C_λ Ω with axial feed; 150/√C_λ with peripheral feed.
  - AR = (2N+1)/2N on axis, assuming the "increased directivity" (Hansen-Woodyard) phase velocity. With the ordinary end-fire phase velocity, AR = 1 (Kraus §7-8). The exact p formula is in Kraus Table 7-2; the OCR is garbled, so re-derive it before coding.
  - Pattern: an end-fire array of N one-turn elements, ψ = 360°[S_λ(1 − cosφ) + 1/(2N)] (Kraus Table 7-2, garbled OCR, so marked unverified).
- **Algorithm:** Closed form. MoM-of-helix (#6) for the honest version.
- **Effort:** S / M.
- **Check values:**
  - rftools example: N = 10, C_λ = 1.006, S_λ = 0.2402, α = 13.4° gives R ≈ 141 Ω.
  - 7-turn 13° helix: AR = 15/14 = 1.07.
  - Validity ranges per Kraus: beamwidth and D for 0.8 < C_λ < 1.15, 12° < α < 14°, n > 3; R for 0.8–1.2. Balanis uses 3/4 < C < 4/3.
- **Sources:** https://archive.org/stream/KrausAntennas19882ed/Kraus_Antennas_1988_2ed_djvu.txt , https://rftools.io/calculators/antenna/helical-antenna/ , https://www.antenna2.net/cebik/content/vhf/gh1.html

#### 10. Log-periodic dipole array: Carrel design + active-region animation
- **User sees/does:** Sliders for τ, σ (or α) and band f_min to f_max. The app shows the element layout and live N, boom length, B_ar and B_s. A frequency slider moves a highlighted "active region" (elements within ±10 dB of the peak current) along the array, and the pattern stays the same.
- **Physics:**
  - τ = l_{n+1}/l_n. σ = (1−τ)/(4 tanα).
  - B_ar = 1.1 + 7.7(1−τ)² cotα. B_s = B·B_ar.
  - L = (λ_max/4)(1 − 1/B_s) cotα. N = 1 + ln B_s / ln(1/τ).
  - Z_a = 120[ln(l_n/d_n) − 2.25]. Feeder s = d cosh(Z0/120).
  - Periodicity in ln f with period ln(1/τ).
  - Carrel's directivity chart is 1–2 dB too high (sinθ vs 1/sinθ error). Balanis corrected it.
- **Algorithm:** Closed form for the design. The current distribution needs the MoM (#6) with a transposed feed line, or the Kuo/Carrel matrix method (element Y in parallel with a feeder-line Y; not researched in depth).
- **Effort:** S (design) / L (true active-region currents).
- **Check values:**
  - Balanis Ex. 11.1 (54–216 MHz, 8 dB, σ = 0.157, τ = 0.865): α = 12.13°, B_ar = 1.753, B_s = 7.01, L = 5.54 m, N = 14.4 → 15. Longest element 1.9 cm tube: Z_a = 328 Ω.
  - Isbell: τ = 0.95, α = 10° gives 10.7 dB and 77.5 Ω.
- **Sources:** https://ohmwork.dev/learn/em3/log-periodic-design , https://hamwaves.com/lpda/doc/carrel.1961.pdf , http://montoya.sdsmt.edu/ee483_583/notes/LPDA2.pdf

#### 11. Traveling-wave antennas: long wire → V → rhombic → Beverage
- **User sees/does:** One tab with four modes.
  - **Long wire (terminated):** cone-shaped pattern with the main lobe angle readout.
  - **V:** two wires at ±A. Students align each wire's lobe with the axis.
  - **Rhombic:** set takeoff angle Δ and the app produces H, l and φ from the max-output and alignment designs. Separate panels show the angle, length and height factors.
  - **Beverage:** velocity factor VF and length. Shows the wave-tilt picture and directivity.
- **Physics:**
  - Long wire: F(θ) = cot(θ/2) sin[(πL/λ)(1 − cosθ)]. Nulls at cosθ = 1 − mλ/L. Main lobe cosθ_m ≈ 1 − 0.371 λ/L (from tan u = 2u, u = 1.1656).
  - Rhombic: |E| ∝ [sinφ/(1 − cosφ cosΔ)] sin²[(kl/2)(1 − cosφ cosΔ)] |sin(kH sinΔ)|.
    - Max output: H = λ/(4 sinΔ), l = λ/(2 sin²Δ), φ = Δ.
    - Alignment: l = 0.371 λ/sin²Δ.
  - Beverage: wave tilt W = 1/√(εr − j60λσ). V ∝ L sinc-type with X = (L/2)(β − k0 cosα), β = k0/VF. L_opt = λ/[2(1/VF − 1)].
- **Algorithm:** Closed form, plus the Fresnel ground from #5.
- **Effort:** S–M.
- **Check values:**
  - L = 4 λ: nulls at 41.41°, 60.00°, 75.52°, main lobe at 24.6°.
  - Rhombic for Δ = 20°: H = 0.731 λ, l = 4.27 λ (alignment 3.17 λ).
  - Beverage with VF = 0.9: L_opt = 4.5 λ (710 m at 1.9 MHz).
  - Orfanidis `traveling`, `vee` and `rhombic` functions exist for cross-checks.
- **Sources:** https://disassemble-channel.com/traveling-wave-antenna-rhombic-beverage/ , https://q82.uk/projects/cebik/books/Longwires%20and%20Rhombics.pdf , https://antenna2.github.io/cebik/content/wire/lw3.html , https://www.qrz.ru/schemes/contribute/arrl/chap13.pdf

#### 12. Biconical / discone as a "tapered transmission line"
- **User sees/does:** A cone half-angle slider shows Z_c = 120 ln cot(α_half/2), with a feed-line Z0 match. The app animates a spherical TEM wave travelling out between the cones. The finite-cone version reflects at the ends, and the impedance ripple shrinks as the cone angle grows. A discone mode shows its design rules and cutoff at slant ≈ λ/4.
- **Physics:**
  - Infinite bicone: Z_in = (η/π) ln cot(θ_c/2), real and frequency-independent. For small angles, ≈ (η/π) ln(4/α).
  - Finite cones: Schelkunoff terminating-admittance model, or a crude TL model with an end load.
- **Algorithm:** Closed form. A 1-D animated wave in r.
- **Effort:** S.
- **Check values:**
  - θ_c = 45° gives 120 ln cot(22.5°) = 120 ln 2.414 ≈ 105.7 Ω (computed by me from the formula).
  - Usual broadband half-angles 30–60°.
  - Discone: disc diameter = 0.7 × slant = 0.7 × λ_low/4. Rule A and the "0.7 × base" rule agree only at a 30° half-angle and differ by 1.73× at 60°.
- **Sources:** https://jontallen.ece.illinois.edu/uploads/537.F18/Papers/Public/0-Books/Balanis-AntennaTheoryAnalysis_Design3rdEd.05.pdf , https://ohmwork.dev/learn/em3/biconical-folded-dipoles , https://antennas.fubsypoly.com/discone-wideband/vol-2/ , https://en.wikipedia.org/wiki/Discone_antenna

#### 13. Polarisation of the antenna: turnstile, axial ratio, polarisation-loss factor
- **User sees/does:**
  - Two crossed dipoles with amplitude-ratio and phase sliders. The polarisation ellipse is drawn at directions picked on the 3-D pattern.
  - A heat map over the sphere shows axial ratio and sense, and LHCP/RHCP gain.
  - A receive-antenna orientation slider shows PLF = |ρ̂_t·ρ̂_r*|².
  - It ties in with the existing Waves-tab polarisation.
- **Physics:**
  - Turnstile with p0 (x̂ + jŷ): Eθ ∝ cosθ e^{jφ}, Eφ ∝ −j e^{jφ}, so |E|² ∝ 1 + cos²θ. The pattern varies only 3 dB over the sphere. Horizontal polarisation in plane, circular at the zenith, opposite senses up and down.
  - With λ/2 elements the in-plane pattern departs from a circle by about ±5%.
  - Over a ground plane at h = λ/4: the McDonald paper analyses it.
  - Orfanidis has an `ellipse` function.
- **Algorithm:** Closed form. Stokes parameters per direction.
- **Effort:** S.
- **Check values:**
  - Turnstile max/min = 2 (3 dB).
  - AR = 1 at θ = 0. Linear polarisation at θ = 90°.
- **Sources:** http://kirkmcd.princeton.edu/examples/turnstile.pdf , https://www.worldradiohistory.com/BOOKSHELF-ARH/Technology/Antennas-Terman-McGraw-Hill-Engineering-1953.pdf , http://ael.cbnu.ac.kr/lectures/graduate/antenna-engineering/lab-11-crossed-dipole/ta-crossed%20dipole%20review%20%EA%B3%B5%EB%B6%80%EC%9E%90%EB%A3%8C.pdf

#### 14. Q, bandwidth and the Chu limit for small antennas
- **User sees/does:**
  - A log-log plot of Q against ka with Chu's curve 1/(ka)³ + 1/(ka), the approximate 1/(ka)³, and the Thal/TE+TM curves.
  - Dots for the user's antennas: the short dipole from MoM Q_Z′, the small loop, and a helix.
  - A slider for the VSWR threshold converts Q into fractional bandwidth.
  - A "radiansphere" circle of radius λ/2π is drawn round the antenna in the near-field view (#1).
- **Physics:**
  - Q_Chu = 1/(ka)³ + 1/(ka) (McLean exact for the TM01 mode). It differs from the old approximation by a factor of ~4 near ka = 1.
  - Mixed TE+TM: Q ≥ 1/[2(ka)³] + 1/(ka) (Gustafsson's form, roughly).
  - Higher modes: Q2 = 18/(ka)⁵ + 6/(ka)³ + 3/ka.
  - Impedance-based estimate (Gustafsson, citing Yaghjian–Best): Q_Z′ = ω|Z′_in + j|X_in|/ω| / (2R_in), with Z′ = dZ/dω.
  - B ≈ (2/Q) Γ0/√(1 − Γ0²).
  - Harrington: D ≤ L² + 2L, with L ≈ ka.
  - Chu's circuit: series C = εa, shunt L = μa, R = η per TM01 mode. Wavelab can draw it.
- **Algorithm:** Closed form. dZ/dω by finite difference from the MoM sweep.
- **Effort:** S.
- **Check values:**
  - ka = 1: Q_Chu = 2.
  - ka = 0.5: 8 + 2 = 10.
  - ka = 0.1: 1010.
- **Sources:** http://ael.chungbuk.ac.kr/lectures/undergraduate/%EC%95%88%ED%85%8C%EB%82%98%EC%84%A4%EA%B3%84/ref/mclean(96)-small%20antenna%20legacy%20paper.pdf , https://doi.org/10.1007/978-981-4560-75-7_18-1 , https://lucris.lub.lu.se/ws/portalfiles/portal/199409560/Gustafsson_IEEEAps2024_AY80.pdf , https://doi.org/10.1109/ap-s/inc-usnc-ursi52054.2024.10686822

#### 15. Field regions overlay (reactive / Fresnel / Fraunhofer) with "pattern vs range"
- **User sees/does:** For a dipole of length D or a ULA, rings are drawn at 0.62√(D³/λ), 2D²/λ and λ/2π (short-dipole rule). A range slider recomputes the pattern at finite r by direct summation (not the far-field approximation). Students watch lobes form as r crosses 2D²/λ.
- **Physics:**
  - Finite-r field: E(r) = Σ elements of exact element fields (#1) at the true distance R_n.
  - Far-field phase error λ/16 (22.5°) at D/2 gives 2D²/λ. The π/8 fourth-order term gives 0.62√(D³/λ).
  - Balanis notes D must be > λ for these rules to apply.
- **Algorithm:** Sum over segments × angles: 100 × 360, trivial.
- **Effort:** S.
- **Check values:** D = 10 λ gives R_FF = 200 λ and R_react = 19.6 λ.
- **Sources:** https://catalogimages.wiley.com/images/db/pdf/9780470036341.excerpt.pdf , https://www.waves.utoronto.ca/prof/svhum/ece422/notes/07a-nearfar.pdf , https://www.antenna-theory.com/basics/fieldRegions.php

#### 16. Baluns and feed effects: common-mode current on coax
- **User sees/does:** A dipole with a third wire: the outside of the coax shield, running down to ground. Controls: feed-line length (λ/4 … λ/2 …) and a choke impedance R + jX at the feed. The current is painted on all three wires and the pattern skew is shown, with a "common-mode current / antenna current" readout. Toggle voltage balun vs current balun: a voltage balun does not stop common-mode current.
- **Physics:**
  - Model the shield outside as a wire tied to one arm at the feed. A choke is a series lumped impedance on that wire's first segment (a few kΩ, mostly resistive is good).
  - Worst case at a λ/2 line to ground. Rule of thumb: a common-mode current above ~¼ of the antenna maximum distorts the pattern noticeably.
- **Algorithm:** The MoM wire editor (#6) with a lumped load (Z_nn += Z_L).
- **Effort:** M (once #6 exists).
- **Check values:** Qualitative, from 4nec2 runs by G4KNO: with an unbalanced feed and a λ/2 line, about half the earthy-arm current flows on the braid. Also the Mühlhaus Yagi: no balun gives −0.5 dB gain and higher sidelobes. The Mühlhaus air-spaced λ/4 sleeve length is free-space, not coax-velocity.
- **Sources:** https://g4kno.com/antennas/balunsAndAntennas/balunNecessity/balunNecessity.html , https://sites.google.com/view/sp3l-hf-antennas/home-page/miscellaneous/simulating-common-mode-current-in-the-coaxial-feedline , https://muehlhaus.com/support/ham/yagi-balun , https://www.ae6ty.com/wp-content/uploads/2024/07/Modeling.pdf

#### 17. Reciprocity demonstrator (transmit pattern = receive pattern)
- **User sees/does:** Split view.
  - Left: transmit pattern of any wire antenna.
  - Right: a plane wave from a draggable direction induces V_oc via the MoM with EX-1 plane-wave excitation, or ℓ_e·E_inc for closed forms. The received power traces the same curve live.
  - Also: swap the source between ports of a 2-port pair and show Z12 = Z21.
- **Physics:**
  - V_oc = −ℓ_e(θ,φ)·E_inc.
  - Received power into a matched load = (λ²/4π) G S_inc.
  - Mutual impedance reciprocity.
- **Algorithm:** One LU factorisation reused for every incidence angle (back-substitution only): 360 angles × O(N²). Real time.
- **Effort:** S once #2 exists.
- **Check values:** The receive and transmit normalised patterns must match to solver precision. Z12 = Z21 from the Orfanidis matrix (60.47 − j0.97).
- **Sources:** the Orfanidis ch22 PDF; `pockling.m` (incident field E = E0 sinθ e^{jkmΔz cosθ} is in its header).

#### 18. Current-distribution gallery: standing vs travelling waves
- **User sees/does:**
  - The animated real part of I(z,t) on the wire, drawn as a ribbon of varying width, for: centre-fed dipoles of any length; end-fed λ/2; terminated long wire (pure travelling wave); open-ended long wire (standing wave, with pattern lobes both ways); loop.
  - The "open-circuited transmission line folding into a dipole" morph, a classic of ECE444 L7.
  - Toggle between the sinusoidal assumption and the MoM.
- **Physics:**
  - Standing: I = I_m sin[k(L/2 − |z|)].
  - Travelling: I0 e^{−jkz}.
  - TL morph: interpolate the conductor angle 0→90° while holding the current shape.
- **Algorithm:** Trivial.
- **Effort:** S.
- **Check values:** Current zero at the tips. Feed current = I_m sin(kL/2), zero at L = λ in the sinusoidal model and nonzero in the MoM.
- **Sources:** https://livethisdream.github.io/ece444/module02/L07-simple-resonant-antennas/index.html , https://falstad.com/antenna/directions.html

#### 19. Spiral and self-complementary antennas (Babinet/Mushiake)
- **User sees/does:**
  - Draw an equiangular spiral (a, δ) or an Archimedean spiral. Show its complement and the readout Z_in = η/2 = 188.5 Ω.
  - Frequency slider: the active ring (circumference ≈ λ) is highlighted, moving outward as f falls.
  - Limits: R_outer sets the low-frequency limit, the feed radius the high.
  - Show rotation-with-frequency for the equiangular spiral (Rumsey).
- **Physics:**
  - Z_metal · Z_complement = η²/4. Self-complementary gives η/2.
  - Equiangular: r = r0 e^{aφ}. Expansion ratio ε = e^{2πa} (ε = 4 at a = 0.221, 1.5 turns for 8:1).
  - Archimedean: λ_low ≈ πD. Second active ring at 3λ.
  - Measured equiangular ≈ 164 Ω over 6:1.
- **Algorithm:** Geometry + closed form. A full-wave planar spiral is out of scope (needs surface MoM). Label it "band theory approximation".
- **Effort:** S.
- **Check values:** 188.5 Ω (60π). ε = 4 ↔ a = 0.221.
- **Sources:** https://hdl.handle.net/10919/45941 , https://doi.org/10.1109/74.180638 , https://doi.org/10.1109/irecon.1957.1150565

#### 20. Mutual impedance explorer (two parallel/collinear dipoles)
- **User sees/does:** Drag a second dipole. Live Z12 (R and X) against separation, with the side-by-side and collinear curves. The driven-element impedance of a two-element array is Z1 = Z11 + (I2/I1)Z12. Links to the ULA in v1: "pattern multiplication ignores this".
- **Physics:** Induced EMF closed forms in Si/Ci (Orfanidis `imped`). Or MoM.
- **Algorithm:** Closed form. 200 points per curve.
- **Effort:** S.
- **Check values:** Z12(d = 0.125 λ, L = 0.5/0.48) = 60.47 − j0.97. Z13(d = 0.25 λ, 0.5/0.46) = 36.25 − j25.53 (Orfanidis Ex. 22.6.2; note the lengths differ).
- **Sources:** Orfanidis ch22 PDF.

#### 21. Antenna "lab bench" that runs NEC decks (reuse `nec2-rs`)
- **User sees/does:** Paste or load a `.nec` deck, or choose a template. The app runs it in a worker and shows impedance, SWR sweep, pattern, currents and AGT. Advanced users get the full NEC-2 feature set (Sommerfeld ground, TL cards, loads, patches) without Wavelab writing them.
- **Physics:** NEC-2 (thin-wire EFIE with an extended kernel option, Sommerfeld–Norton ground).
- **Algorithm:**
  - `nec2-rs` is a pure-Rust port of the public-domain nec2c, MIT licence, "no files, no threads" engine crate. It is checked against 143 nec2c decks and already compiles to wasm (`nec2-wasm`).
  - It could be a direct Cargo dependency of a Wavelab crate.
  - Known NEC limits to surface in the UI: no buried wires; GN 2 is poor within about 0.05 λ of the ground (necpp holds to about 0.01 λ, per nec2c-wasm notes); stepped-diameter weakness; no insulation.
- **Effort:** M (integration + UI). The engine is free.
- **Check values:** nec2-wasm README dipole deck gives 84.8 + j48.0 Ω.
- **Sources:** https://github.com/CyberDev-space/nec2-rs , https://www.npmjs.com/package/nec2-wasm , https://www.npmjs.com/package/nec2c-wasm , https://rftools.io/tools/antenna-sim/

#### 22. Effective area / Friis link playground
- **User sees/does:** Two antennas (any from the catalogue) and a distance slider. The app shows P_r = P_t G_t G_r (λ/4πR)² with PLF and mismatch. Swapping the antennas shows that the link is reciprocal. A warning appears when R < 2D²/λ.
- **Physics:** A_e = λ²G/4π. Hertzian dipole A_em = 3λ²/8π. λ/2 dipole A_em ≈ 0.13 λ².
- **Algorithm:** Closed form.
- **Effort:** S.
- **Check values:** A_em(λ/2) = 0.1307 λ². Hertzian 0.1194 λ².
- **Sources:** Balanis 4-92 (cchgeu PDF).

---

### AMBITIOUS

#### 23. 3-D Poynting energy-flow streamlines for transmit AND receive
- **User sees/does:** Streamlines of the time-averaged S for a receiving dipole in a plane wave. Lines bend into the antenna from an area much larger than the wire. Students see the effective aperture as a capture area, and adding load mismatch or loss shrinks it.
- **Physics:**
  - Total field = incident + scattered (dipole with polarisability α = α0 β).
  - σ_ext = (6π/k²)β, σ_sc = (6π/k²)β², σ_abs = (6π/k²)(β − β²).
  - Maximum absorption at β = ½ gives 3λ²/8π, which equals the Hertzian A_em: a lovely cross-check.
  - Integrate dr/ds = S(r) with RK4.
- **Algorithm:** Analytic fields. 200 streamlines × 500 RK4 steps ≈ 100 k field evaluations. Real time-ish in 2-D. In 3-D, precompute on release.
- **Effort:** M–L.
- **Check values:** σ_abs,max = 3λ²/8π (from the formulas, β = ½). Streamline capture area should converge to it.
- **Sources:** https://pmc.ncbi.nlm.nih.gov/articles/PMC5684246/ , https://iopscience.iop.org/article/10.1070/PU1983v026n10ABEH004523 , https://doi.org/10.1109/map.2023.3260637

#### 24. 2-D FDTD "radiating antenna" sandbox (Falstad-style), with wire antennas as current sheets
- **User sees/does:** A TM/TE 2-D grid. Draw conductors and sources. Display Ez/Hz, E lines, Poynting, energy and displacement current, like Falstad emwave1/2. Cavities and waveguides come along with it.
- **Physics:** Yee scheme. Courant limit Δt ≤ Δx/(c√2). PML or Mur boundaries.
- **Algorithm:**
  - 256² cells × 2 fields, ~60 steps per frame, ≈ 8 M updates per frame: fine in wasm on one core with f32. WebGL shaders would scale to 1024².
  - Shared with any "cavity/waveguide" roadmap item.
- **Effort:** L.
- **Check values:** Dispersion: numerical phase velocity < c, with the error ∝ (Δx/λ)². At 20 cells/λ the error should be under 1% (standard Yee result, unverified here).
- **Sources:** https://www.falstad.com/emwave1/ , https://hao.falstad.com/emwave1/directions.html , https://falstad.com/emwave2/index.html

#### 25. Optimiser on top of MoM
Nelder-Mead or coordinate search over element lengths and spacings, with goals for gain, F/B, SWR and reactance. This mirrors MMANA, xnec2c (SY-variable optimiser) and AntennaSim. Students watch the Yagi trade gain against F/B. Effort M once #4 or #6 exists. Run each evaluation in a worker. Check: reaching the Orfanidis optimised 6-element numbers (12.54 dB / 17.6 dB) from the unoptimised start is a nice integration test, though the reference used King's 3-term method. Sources: https://github.com/CyberDev-space/antenna-modeler , https://www.xnec2c.org/ , https://github.com/EA1FUO/AntennaSim

---

## 3. Niche and unusual ideas

1. **Null-ring locus plate.**
   - Plot ψ along the equator against kr with the drawn contour levels as horizontal lines. A level that cuts the curve once is an attached line; three times means a stub plus a free loop.
   - Loop centres ride the locus ±(kr)²/√((kr)⁴ − (kr)² + 1), which peaks at kr = √2.
   - Makes "when does a field line detach" quantitative. Effort S on top of #1.
   - Source: benebsworth.com lab.

2. **Antenna noise temperature by direction.**
   - Weight each pattern cell by T_sky(elevation) and T_earth, then show where noise enters, and T_ant and G/T. xnec2c added exactly this.
   - Effort S with any 3-D pattern. Check: an isotropic antenna in a uniform 290 K environment gives T_ant = 290 K × e_rad.
   - Source: https://www.xnec2c.org/

3. **Wheeler radiansphere and the Chu circuit drawn live.**
   - The ladder network of TM_n modes (series C, shunt L, R = η) with its impedance swept against ka.
   - Students see why Q explodes as ka → 0 and why higher modes are superdirective and lossy.
   - Effort S. Source: Gustafsson chapter (doi 10.1007/978-981-4560-75-7_18-1).

4. **King's three-term current versus sinusoidal versus MoM.**
   - Fit a solved MoM current to I(z) = A sin k(h − |z|) + B[cos kz − cos kh] + C[cos(kz/2) − cos(kh/2)] (Orfanidis `kingfit`/`king`).
   - Show how much of the reactance error lives in the B and C terms. Nobody visualises this.
   - Effort S after #2. Source: Orfanidis toolbox listing.

5. **Wave tilt and why a Beverage works on lossy ground.**
   - Animate the vertically polarised ground wave with its forward-tilted E vector (W = 1/√ε_c). Show the horizontal component the low wire picks up.
   - Contrast with a PEC ground, where a low horizontal wire cancels its own image (it becomes a transmission line).
   - Effort S. Source: disassemble-channel.com.

6. **Pseudo-Brewster "why verticals lose low angles" demo.**
   - Same as #5 in section 2, with an animated reflected ray whose phase is −90° at the pseudo-Brewster angle. A sea-water/desert toggle shows the takeoff angle collapsing.
   - Source: https://www.arrl.org/files/file/QEX_Next_Issue/2016/March-April2016/Zavrel.pdf (searched, not read in depth), ohmwork EM6.

7. **Discone rule audit.**
   - A mini-tool showing that the two circulating disc-size rules ("0.7 × slant" vs "0.7 × base") agree only at a 30° half-angle.
   - A nice lesson in reading design rules critically. Effort S.
   - Source: https://antennas.fubsypoly.com/discone-wideband/vol-2/

8. **LPDA transposed-vs-straight feed toggle.**
   - With the straight connection the beam points toward the long elements, with interference. With the transposed connection it points to the apex.
   - Show the per-element current phase progression (feeder phase velocity about 0.6c from capacitive loading).
   - Source: ohmwork LPDA lesson.

9. **"Isotropic antennas can't exist" sphere-combing demo.**
   - Animate the hairy-ball argument: any tangent E-field on a sphere must vanish somewhere, so every real antenna has a null.
   - The turnstile (3 dB variation) and double turnstile (about 0 dBi nearly everywhere) are the closest approaches.
   - Sources: ECE444 L7, CBNU crossed-dipole notes.

10. **Common-mode current "worst length" finder.**
    - Sweep the coax-to-ground length and plot the braid current. It peaks sharply at a λ/2 line to ground, which G4KNO says he had to tune carefully to see.
    - This explains why "some people have problems and others don't". Effort S after #16.

11. **Average-gain-test badge on every MoM result.**
    - Integrate the gain over the sphere for every result and print the AGT with EA4FSI's colour bands. Also show the power budget (rftools marks a mismatch above 2%).
    - It teaches model validation, which no undergraduate tool shows. Effort S.

12. **Superdirectivity trap.**
    - Two closely spaced end-fire dipoles (d → 0.05 λ) driven for maximum directivity: D rises toward Harrington's limit, while efficiency (with copper loss) and bandwidth collapse.
    - Ties #14 to the arrays of v1. Effort S–M with MoM.
    - Source: Gustafsson (D ≤ L² + 2L).

---

## 4. Existing tools worth studying

| Name | URL | Licence | Does well | Does badly / lacks | Borrow |
|---|---|---|---|---|---|
| Falstad Antenna applet | https://www.falstad.com/antenna/ | Free use; Java source in SwingJS repo (licence not checked) | 2-D waves from linear antennas and arrays; Schelkunoff zeros sliders; draw-your-own pattern → Fourier array; current/excitation graph with phase colour | Scalar 2-D only; no impedance; no units | Draw-a-pattern synthesis; phase-as-colour current graph |
| Falstad EMWave1/2 (TE/TM) | https://www.falstad.com/emwave1/ | as above; Java source linked from https://www.falstad.com/swingjs/examples/applets/EMWave1.html | Real 2-D FDTD-like sim: half/full-wave antennas, loop, cavities TE modes, Lloyd's mirror; shows E lines, Poynting, energy, displacement current | Not quantitative; resolution-limited | Display-mode menu (E/B/ρ/j/S/u); "add conductor with mouse" |
| PhET Radio Waves & EM Fields | https://phet.colorado.edu/en/simulations/radio-waves | PhET (CC-BY for sims) | "Wiggle the electron" manual mode, curve vs full field, static vs radiated field, strip chart | Conceptual only | UX research: start with little animation, a "wiggle-me" cue, short control labels (Adams et al.) |
| MIT TEAL Dipole Radiation | https://web.mit.edu/viz/EM/visualizations/light/DipoleRadiation/DipoleRadiation.htm | Free non-profit use with acknowledgement | Field lines moving along the Poynting flux; quasi-static, induction and radiation zones; λ/4 antenna | Canned videos, not interactive | Field-line motion = Poynting direction convention |
| quantsim.ai dipole lines | https://quantsim.ai/em/m12/c12-2/sims/lines/index.html | unknown | Exact ψ-contour field lines, saddles found by bisection, shading by 1/r share | Single sim | Algorithm for #1 |
| benebsworth Hertzian lab | https://benebsworth.com/lab/hertzian-dipole-detachment/ | unknown | Phase "stops", linked plates, numeric readouts with check values | Single sim | Check values; linked ψ-vs-kr plate |
| Ulaby/Ravaioli modules (Amanogawa) | https://em8e.eecs.umich.edu/jws/ulaby_modules.html , https://www.amanogawa.com/antenna.html | Proprietary (Pearson) | Hertzian dipole, linear dipole (directivity, R_r, X, R_in, X_in vs L), two-dipole and N-element arrays, line of sight | Java Web Start (dead tech); dated UI | Their "detailed linear antenna" plot set (D, R, X vs L with a reference marker) is exactly #3 |
| antenna-theory.com | https://www.antenna-theory.com/antennas/main.html | Proprietary text | Clear explanations, Yagi table, field regions | Static pages, few calculators | Narrative order |
| Ohmwork (EM3, EM6, S5) | https://ohmwork.dev/learn/em3/log-periodic-design | unknown | Textbook-checked lessons with small sims and worked examples (LPDA, induced EMF, Sommerfeld half-space, biconical) | JS required; scope unclear | Worked examples double as unit tests |
| ECE 444 (livethisdream) | https://livethisdream.github.io/ece444/module02/L07-simple-resonant-antennas/index.html | unknown | Lecture-as-web-page with derivations; TL-to-dipole story | Not a simulator | Pedagogy for #18 |
| USAFA ECE 315 Antenna Demo | https://usafa-ece.github.io/ece315-book/block3/L32/L32_Antenna_Demo.html | unknown | Dipole, monopole, dish, phased-array tabs; "accepted power vs length" | Simplified | "Power the antenna accepts" framing of mismatch |
| W5PRO pattern over ground | https://w5pro.com/tools/pattern/ | unknown | Fresnel ground with ITU constants; states limitations honestly; refuses h < 0.02 λ | Far-field only | Model-limit messaging; ground presets |
| rftools.io wire sim + helix calc | https://rftools.io/tools/antenna-sim/ | Proprietary SaaS | Instant (closed form) vs Standard (NEC) modes labelled; geometry validity checks; power-budget check | Paid tiers | "Instant vs solve" labelling; refusal-with-reason |
| MATLAB Antenna Toolbox / Antenna Designer | https://www.mathworks.com/help/antenna/ref/antennadesigner-app.html | Commercial | Gallery filterable by pattern, polarisation and bandwidth; design(freq); impedance, S11, current, 3-D/AZ/EL; optimiser; export to script | Costly; black-box MoM | Gallery filter by property; "design frequency scales antenna"; export to script → export the rf-core call |
| Orfanidis EWA toolbox | https://web.archive.org/web/20210412222802/http:/eceweb1.rutgers.edu/~orfanidi/ewa/ ; https://www.mathworks.com/matlabcentral/fileexchange/4456-electromagnetic-waves-antennas-toolbox | Free (author site; FEX BSD-style, not verified) | ~200 functions: dipole, traveling, vee, rhombic, king*, hallen, pockling, hcoupled, imped, yagi, horn, Dolph/Taylor, Si/Ci/Cin, Gauss-Legendre | MATLAB 5 style | Port Si/Ci, quadr, imped, yagi, pockling, hcoupled; the book has worked numbers |
| Balanis companion MATLAB | https://www.ece.mcmaster.ca/faculty/nikolova/antenna_dload/balanis/MatlabPrograms/chapter04/ ; https://github.com/MrGatuso/Antenna-Theory-4th-Balanis-MATLAB | Wiley (redistribution unclear) | DIPOLE.m, loop, Yagi-Uda, helix, Beverage, LPDA, MoM, Java applets | Old | Reference outputs for tests |
| PCAAD 7 (Pozar) | https://www.antennadesignassociates.com/pcaad7.htm | Commercial, $549 | 50+ quick routines: dipole/V/loop/Yagi/LPDA, dipole over ground, grating-lobe diagram, AR vs errors | Closed, Windows | Routine list = feature checklist |
| xnec2c | https://www.xnec2c.org/ , https://github.com/KJ7LNW/xnec2c | GPL-3.0 (C) | Interactive NEC2: click a frequency on the plot to recompute; currents colour-coded; near E/H; noise temperature; average gain; SY-variable optimiser; multi-process sweeps | GTK, fork(); Linux | Click-on-sweep-to-set-frequency; noise-temp view |
| nec2c | https://github.com/KJ7LNW/nec2c/ | Public domain (C) | Reference NEC-2 with Sommerfeld | CLI | Reference outputs |
| nec2-rs / nec2-wasm | https://github.com/CyberDev-space/nec2-rs | MIT (Rust) | Full NEC-2 incl. Sommerfeld, TL, NT, patches; tested vs nec2c; wasm build | Very new (Nov 2026), 0 stars, API unstable before 1.0 | Direct dependency candidate for Wavelab |
| necpp (NEC2++) | https://tmolteno.github.io/necpp/ | GPL-2 (C++) | Library API, Python bindings, geometry error detection, holds to about 0.01 λ near ground | GPL | Geometry checks |
| AntennaSim | https://github.com/EA1FUO/AntennaSim | GPL-3.0 | Browser NEC2 (wasm), 17 templates, animated current flow, near-field heat maps, Smith, NanoVNA .s1p overlay | GPL | Template list; .s1p overlay idea |
| antenna-modeler (CyberDevSpace) | https://github.com/CyberDev-space/antenna-modeler | MIT (TS + Rust) | MMANA-like table editor, loads/traps, ground, optimiser, plain-word model checks | In development | Pre-run checks with plain-language messages |
| EZNEC | (searched; https://antenna2.github.io/cebik/content/model/nec.html) | Now free (unverified here) | 3-D sliced patterns, AGT, trap loads; ARRL book figures | Windows | Slice-the-3-D-pattern UI |
| 4nec2 | (EA4FSI notes) | Freeware | Optimiser, sweeps, geometry checks (L_si ≤ 5 L_sj, radius < L_s/10) | Windows | Geometry rule set |
| MMANA-GAL | http://gal-ana.de/basicmm/en/?viewClass=Print&viewType=Print | Freeware basic / Pro paid | MININEC kernel; auto tapered segmentation; Yagi editor | MININEC ground limits | Tapered segmentation default |

---

## 5. Pitfalls

**Physics and modelling**
- **R_r referred to which current?** Balanis R_m is referred to the current maximum, so the feed value is R_m/sin²(kl/2). It is infinite at L = nλ in the sinusoidal model. Never plot ∞. Clamp it and label it "sinusoidal model fails here; see MoM".
- **73 Ω is not 73 + j0.** A λ/2 dipole has X = +42.5 Ω. Resonance occurs about 2–5% shorter, depending on radius. Show both.
- **Radius dependence.** R_m barely depends on a; X_m depends on it through Ci(2ka²/l) ≈ C + ln(2ka²/l). Thin-wire MoM is invalid when a is not ≪ segment length:
  - NEC needs segment > 8 radii (rftools);
  - 4nec2 needs radius < L_s/10;
  - Pocklington pulse/point matching oscillates at the ends if Δz < a.
- **Delta-gap feed sensitivity.** Pocklington with a delta gap does not converge in reactance as N → ∞; the gap capacitance grows. Hallen converges better. Show "Z vs N" honestly rather than hiding it. The sources reported MoM half-wave values from 76.7 + j38 to 84.8 + j48 Ω for different radii and feeds.
- **Kernel choice.** The reduced kernel (source on axis, field on surface) is ill-conditioned for fine segmentation. Orfanidis `pockling` monitors the condition number. Wavelab should print it.
- **Image theory sign.** A vertical electric current has a +1 image and a horizontal one −1, over PEC only. Over real ground use Γ_v and Γ_h per ray. Γ_v → −1 at grazing incidence for any finite ε, so verticals over real ground have a horizon null. Don't draw a PEC pattern labelled "real ground".
- **Far-field ground model at low heights.** Below about 0.1 λ, coupling changes the current and impedance (W5PRO flags, refuses < 0.02 λ). NEC's reflection-coefficient ground needs horizontal wires > λ/10. MININEC ground needs > λ/5. Sommerfeld goes down to λ/1000–λ/200.
- **Monopole gain.** D doubles because half the power goes nowhere below ground, not because the field is stronger. On a finite ground plane this is false; the edge diffraction tilts the beam up. Say "infinite PEC" on the label.
- **dBi vs dBd.** NBS gains are dBd measured over ground relative to a dipole at the same height. antenna-theory.com's version adds 2.15 dB. Mixing them is a 2.15 dB error, and ERP vs EIRP another 2.15 dB.
- **Kraus helix directivity** is an upper estimate (King & Wong), with validity windows. Show warnings outside 0.8–1.15 C_λ and 12–14°.
- **Carrel's LPDA chart** is 1–2 dB optimistic (corrected in Balanis). Cite the corrected version.
- **Directivity from beamwidths.** 41253/(θ_E θ_H) ignores sidelobes. Show the exact integral beside it.
- **Field-region formulas** require D > λ. For a short dipole use λ/2π.
- **Chu limit** is for the minimum sphere enclosing the whole antenna, including its image or ground plane where currents flow. The old approximate formula is about 4× off near ka = 1; use McLean's exact form.
- **Time-average vs instantaneous Poynting.** The instantaneous S has inward and θ-directed parts in the near zone. The time average is radial everywhere for a Hertzian dipole. Animations must say which they show.
- **Field-line density.** Arbitrary integrated streamlines don't encode magnitude. Use flux-function contours at equal levels (axisymmetric case) so density means strength. Falstad uses constant density with colour for strength; say so if copying it.

**Numerical**
- **Si/Ci accuracy.** Naive series lose precision for x > ~10. Use asymptotic f(x), g(x) rational approximations (Abramowitz & Stegun 5.2.38–39, standard; not fetched here). Unit-test: Cin(2π) = 2.4376, Si(2π) = 1.4182 (from the ECE444 page).
- **Pattern integration near θ = 0, π.** Dipole patterns have 0/0 at the poles. Special-case them (yagi.m excludes θ = 0, π) or use Gauss-Legendre nodes that avoid the endpoints.
- **Cancellation in array sums** at nulls. Do it in f64 and plot dB with a −60 dB floor.
- **Toeplitz shortcut** works only for a single straight uniformly segmented wire. Don't let it leak into the general solver.
- **Complex LU in wasm.** There's no LAPACK. A hand-written partial-pivot LU on `Complex<f64>` is fine to N ≈ 500 in about 1 s single-threaded. Beyond that, use a worker and show progress. `nec2-rs` avoids threads, so it is wasm-safe.

**Performance / UX**
- **Re-solve on drag.** The MoM for N > ~200 should solve on drag release; show the closed form during the drag, clearly labelled "approximation".
- **Start simple** (PhET findings): open with little or no animation and a cue for what to grab. Keep labels to one to three words. Students skip long labels and won't discover manual modes.
- **Don't overwhelm with the full field first.** PhET students preferred the "curve" view to the full 2-D field.
- **Refuse invalid inputs with a reason** (rftools, antenna-modeler): segment > λ/10, wire too fat, below ground. Avoid producing plausible-looking garbage.
- **Licensing.** Most NEC GUI code is GPL (xnec2c, necpp, AntennaSim, nec2c-wasm). `nec2-rs` (MIT) and nec2c (public domain) are the only permissive engines found. Wavelab's licence decides which can be linked.

---

## 6. Sources

- https://web.archive.org/web/20210412222802/http:/eceweb1.rutgers.edu/~orfanidi/ewa/ — Orfanidis EWA toolbox, full function list.
- https://www.mathworks.com/matlabcentral/fileexchange/4456-electromagnetic-waves-antennas-toolbox — FEX entry for the toolbox.
- https://thedailydialectics.com/sommerfeld-goubau/matlab — notes the Rutgers page is offline; ewa.zip has 207 functions.
- https://www.mathworks.com/matlabcentral/mlc-downloads/downloads/submissions/4456/versions/1/previews/pockling.m/index.html — Pocklington MoM source (kernel, Toeplitz, delta-gap, plane wave).
- https://viewer.mathworks.com/gncp/base64-W3siY29udGVudFR5cGVzIjpbIm13LmFkZG9uIl0sImtleSI6eyJpZCI6IjQ0NTYiLCJ2ZXJzaW9uIjoibGF0ZXN0IiwiZG9tYWluIjoiIn19LHsiY29udGVudFR5cGVzIjpbIm13LmFkZG9uLmZpbGVzIl0sImtleSI6WyJmaWxlcyJdfSx7ImNvbnRlbnRUeXBlcyI6WyJtdy5maWxlIl0sImtleSI6WyJ5YWdpLm0iXX1d — yagi.m source (D and F/B by quadrature).
- http://snf-829109.vm.okeanos.grnet.gr/files/Ebooks/Electromagnetic%20Waves%20and%20Antennas%20S%20Orfanidis/ch22.pdf — Orfanidis ch. 22: Yagi examples with Z matrix, currents, D, F/B.
- https://viewer.mathworks.com/gncp/base64-W3siY29udGVudFR5cGVzIjpbIm13LmFkZG9uIl0sImtleSI6eyJpZCI6IjE4MDgwOSIsInZlcnNpb24iOiJsYXRlc3QiLCJkb21haW4iOiIifX0seyJjb250ZW50VHlwZXMiOlsibXcuYWRkb24uZmlsZXMiXSwia2V5IjpbImZpbGVzIl19LHsiY29udGVudFR5cGVzIjpbIm13LmZpbGUiXSwia2V5IjpbIk1vTSIsIkRpcG9sZS5tIl19XQ%3D%3D — Purdue ECE 618 thin-wire MoM: Z_in = 76.7 + j38.0.
- http://www.geocities.ws/schulerrw/ee540/ee540_Schuler.pdf — student MATLAB dipole study; 1.25 λ D0 ≈ 3.28; MoM instability notes.
- https://jontalle.web.engr.illinois.edu/Public/BOOKS/Balanis-AntennaTheoryAnalysis_Design3rdEd.05.pdf — Balanis 3e: induced EMF, loops, ferrite, monopole table.
- https://jontallen.ece.illinois.edu/uploads/537.F18/Papers/Public/0-Books/Balanis-AntennaTheoryAnalysis_Design3rdEd.05.pdf — Balanis 3e: biconical, discone, folded dipole, T-match.
- https://cchgeu.ru/upload/iblock/29e/zeyes3wain7f8rphd73v6lcrhpp415qt/Balanis_Teoriya_Antenn.pdf — Balanis 4e: HPBW vs length, Table 4.2 (D, G, Γ, realised gain).
- https://archive.org/stream/AntennaTheoryAnalysisAndDesign3rdEd/Antenna+Theory+Analysis+and+Design+3rd+ed_djvu.txt — biconical (search hit only).
- https://archive.org/stream/AntennaTheoryAnalysisAndDesign2ndEd/Antenna+Theory+Analysis+and+Design+2nd+ed_djvu.txt — loop directivity 4.5 dB at 1.4 λ (search hit).
- http://www.pongsak.ee.engr.tu.ac.th/le428/balanis_problems_c5.pdf — loop R_r problem.
- https://ecen665web.groups.et.byu.net/notes/ln7.pdf — BYU loop notes.
- https://ieeexplore.ieee.org/document/9908154 — Storer Fourier-series loop current (abstract).
- http://ohmwork.dev/learn/em3/induced-emf-self-impedance — induced EMF; Z = 73.08 + j42.52.
- https://ohmwork.dev/learn/em3/log-periodic-design — LPDA geometry, Carrel steps, Ex. 11.1 numbers, Isbell table, feed phasing.
- https://ohmwork.dev/learn/em3/biconical-folded-dipoles — biconical impedance.
- http://ohmwork.dev/learn/em6/sommerfeld-half-space — ground ε, Fresnel, pseudo-Brewster worked numbers.
- https://ohmwork.dev/learn/s5/linear-wire-antennas — full-wave dipole D = 2.41, HPBW 47.8°.
- https://livethisdream.github.io/ece444/module02/L07-simple-resonant-antennas/index.html — ECE 444 L7: Cin/Si values, short dipole mismatch, TL-to-dipole story.
- https://www.waves.utoronto.ca/prof/svhum/ece422/notes/07-halfwave.pdf — R_rad = 73.128 Ω.
- https://www.waves.utoronto.ca/prof/svhum/ece422/notes/07a-nearfar.pdf — derivation of 2D²/λ and 0.62√(D³/λ).
- https://www.waves.utoronto.ca/prof/svhum/ece422/notes/14-monopole.pdf — image theory, monopole Z and D.
- https://www.electronics-engineering.com/en/radiation-resistance-dipole-73-ohm-proof-monopole-efficiency/ — R_m vs length table.
- https://quantsim.ai/em/m12/c12-2/sims/lines/index.html — flux-function field lines, saddle equation.
- https://benebsworth.com/lab/hertzian-dipole-detachment/ — null ring kr = √2 at 45.8°, wave impedances at several kr.
- http://kirkmcd.princeton.edu/examples/nearzone.pdf — exact dipole fields, Poynting in near zone.
- http://kirkmcd.princeton.edu/examples/turnstile.pdf — turnstile fields, 1 + cos²θ.
- https://web.mit.edu/viz/EM/visualizations/light/DipoleRadiation/DipoleRadiation.htm — TEAL dipole radiation animations.
- https://web.mit.edu/viz/EM/visualizations/guidedtour/Tour.htm — TEAL tour (radiation section, field-line motion).
- https://ramador.me/elementary-computational-physics-public/notebooks/03-electrodynamics/radiation.html — dipole 1/r vs near terms, ∫sin²θ dΩ = 8π/3.
- https://antenna-theory.com/antennas/travelling/yagi3.php — NBS table copy (dBi).
- https://web.archive.org/web/20201125031235/http:/www.antenna-theory.com/antennas/travelling/yagi.php — Yagi director spacing effect.
- https://nvlpubs.nist.gov/nistpubs/Legacy/TN/nbstechnicalnote688.pdf — NBS TN-688 Yagi design, gains in dBd, boom correction.
- http://montoya.sdsmt.edu/ee483_583/notes/yagi_uda_design.pdf — Yagi procedure notes (dBd vs dBi).
- https://mckinneyarc.org/wp-content/uploads/2020/12/marc-yagi-presentation-part-2.pdf — NBS curves (hit only).
- https://n4llz.com/guides/beams-and-specialized-antennas — NBS gain table restated.
- https://doi.org/10.1109/8.496253 and http://ael.chungbuk.ac.kr/lectures/undergraduate/%EC%95%88%ED%85%8C%EB%82%98%EC%84%A4%EA%B3%84/ref/mclean(96)-small%20antenna%20legacy%20paper.pdf — McLean exact Q.
- https://doi.org/10.1007/978-981-4560-75-7_18-1 — Gustafsson physical bounds chapter: Chu circuit, Q_n formulas, TE+TM bound.
- https://doi.org/10.1109/ap-s/inc-usnc-ursi52054.2024.10686822 and https://lucris.lub.lu.se/ws/portalfiles/portal/199409560/Gustafsson_IEEEAps2024_AY80.pdf — Q–B relation, Q_Z′, Harrington D limit.
- https://archive.org/stream/KrausAntennas19882ed/Kraus_Antennas_1988_2ed_djvu.txt — Kraus helix formulas, validity ranges, AR derivation.
- https://ocw.ump.edu.my/mod/resource/view.php?id=1701 — helix formula summary.
- https://beei.org/index.php/EEI/article/download/2055/1938 — helix formulas restated.
- https://rftools.io/calculators/antenna/helical-antenna/ — helix calculator with assumptions and example values.
- https://www.antenna2.net/cebik/content/vhf/gh1.html — Cebik helix ranges.
- https://hamwaves.com/lpda/doc/carrel.1961.pdf — Carrel 1961 LPDA report.
- http://montoya.sdsmt.edu/ee483_583/notes/LPDA2.pdf — LPDA procedure with B_ar formula.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC8473130/ — LPDA formulas (secondary).
- https://archive.org/details/DTIC_AD0264558 — Carrel DTIC record.
- https://q82.uk/projects/cebik/books/Longwires%20and%20Rhombics.pdf — Cebik/Stone long wires and rhombics.
- https://disassemble-channel.com/traveling-wave-antenna-rhombic-beverage/ — full derivations: long wire 0.371, rhombic designs, Beverage wave tilt and L_opt.
- https://www.qrz.ru/schemes/contribute/arrl/chap13.pdf — ARRL long-wire / Beverage chapter.
- http://vias.org/radioanteng/radio_antenna_engineering_03_21_03.html — travelling-wave lobe law.
- https://antenna2.github.io/cebik/content/wire/lw3.html — V beams.
- https://antennas.fubsypoly.com/discone-wideband/vol-2/ — discone rule audit.
- https://en.wikipedia.org/wiki/Discone_antenna — discone rules.
- https://doi.org/10.1109/tap.1980.1142400 — Thiele folded-dipole TL-mode accuracy.
- https://doi.org/10.1109/tap.1982.1142749 — Hansen folded/T-match ratio.
- https://hdl.handle.net/11511/24266 — folded dipole (1+a)² step-up.
- https://doi.org/10.1002/9781394273119.ch2 — folded dipole mode equations.
- https://muehlhaus.com/support/ham/yagi-balun — Yagi balun simulation, pattern distortion.
- https://www.ae6ty.com/wp-content/uploads/2024/07/Modeling.pdf — choke baluns modelled as inductors in NEC.
- https://g4kno.com/antennas/balunsAndAntennas/balunNecessity/balunNecessity.html — common-mode current on braid, 4nec2 results.
- https://sites.google.com/view/sp3l-hf-antennas/home-page/miscellaneous/simulating-common-mode-current-in-the-coaxial-feedline — how to model CM current and chokes; ¼ rule.
- https://antenna2.github.io/cebik/content/trans/cmp.html — common-mode picture show.
- https://w5pro.com/tools/pattern/ — dipole/vertical over Fresnel ground; ITU ground constants; model limits.
- https://courses.grainger.illinois.edu/ece458/458sp20.pdf — UIUC ECE 458 notes: R_v, R_h, pseudo-Brewster, ground-plane arrays.
- https://www.govinfo.gov/content/pkg/GOVPUB-D101-PURL-gpo2072/pdf/GOVPUB-D101-PURL-gpo2072.pdf — earth parameter table.
- https://www.arrl.org/files/file/QEX_Next_Issue/2016/March-April2016/Zavrel.pdf — pseudo-Brewster and verticals (hit only).
- https://un.uobasrah.edu.iq/lectures/11841.pdf — ground wave, R_H/R_V, ground constants.
- https://www.falstad.com/antenna/ and https://falstad.com/antenna/directions.html — Falstad antenna applet features.
- https://www.falstad.com/emwave1/ , https://hao.falstad.com/emwave1/directions.html , https://falstad.com/emwave2/index.html , https://www.falstad.com/swingjs/examples/applets/EMWave1.html — Falstad 2-D EM sims, display modes, source link.
- https://phet.colorado.edu/en/simulations/radio-waves — PhET Radio Waves.
- https://phet.colorado.edu/publications/physics%20teacher_finalwithpicts.pdf — PhET Radio Waves controls, concept test.
- https://phet.colorado.edu/publications/archive/PhET%20interview%20Paper%20Part%20II.pdf — PhET interface research (start-up, wiggle-me, labels).
- https://sites.evergreen.edu/motion/fields-from-moving-charges-in-class-activity/ — classroom activity using PhET.
- https://hampost.com/guides/antenna-modeling-software-eznec-mmana-4nec2 — EZNEC/MMANA/4nec2 comparison.
- https://antenna2.github.io/cebik/content/model/nec.html — EZNEC features.
- https://www.dg7ybn.de/Ant_soft/Ant_Software.htm — EZNEC segment limits.
- https://antennas.fubsypoly.com/antenna-modeling-software/vol-1/ — EZNEC notes.
- http://gal-ana.de/basicmm/en/?viewClass=Print&viewType=Print — MMANA-GAL limits and tapering.
- https://ipellejero.es/radio/articles/nec2-antenna-simulation/?lang=en — NEC-2 segmentation and ground rules; convergence and average gain tests.
- https://github.com/KJ7LNW/xnec2c and https://www.xnec2c.org/ — xnec2c features, GPL-3.
- https://www.qsl.net/5b4az/pages/nec2.html — nec2c background.
- https://github.com/KJ7LNW/nec2c/ — nec2c public domain.
- https://tmolteno.github.io/necpp/ — NEC2++.
- https://github.com/CyberDev-space/nec2-rs — Rust NEC-2 port, MIT, feature table.
- https://www.npmjs.com/package/nec2-wasm — wasm build, dipole test deck result.
- https://www.npmjs.com/package/nec2c-wasm — nec2c in wasm, GN 2 near-ground limit.
- https://www.npmjs.com/package/@necpp-engine/wasm — NEC2++ wasm, GPL.
- https://github.com/EA1FUO/AntennaSim and https://ea1fuo.github.io/AntennaSim/ — browser NEC2 app.
- https://cyberdev.space/en/blog/antenna-modeler-vs-mmana/ and https://github.com/CyberDev-space/antenna-modeler — MMANA-like browser modeller.
- https://rftools.io/tools/antenna-sim/ — web NEC tool: modes, validity checks.
- https://www.mathworks.com/help/antenna/ref/antennadesigner-app.html , https://www.mathworks.com/help/antenna/gs/antenna-design-and-analysis-using-antenna-designer-app.html , https://www.mathworks.com/help/antenna/antenna-catalog.html , https://www.mathworks.com/videos/explore-pick-iterate-three-steps-for-antenna-design-1504190498146.html , https://www.mathworks.com/help/antenna/getting-started.html — MATLAB Antenna Designer workflow and analyses.
- https://github.com/MrGatuso/Antenna-Theory-4th-Balanis-MATLAB , https://resources.learning.wiley.com/isbn/9781119178996 , https://bcs.wiley.com/he-bcs/Books?action=index&bcsId=9777&itemId=1118642066 , https://www.ece.mcmaster.ca/faculty/nikolova/antenna_dload/balanis/MatlabPrograms/chapter04/ , https://www.ece.mcmaster.ca/faculty/natalia/antenna_dload/balanis/MatlabPrograms/chapter10/ — Balanis companion programs and applets.
- https://www.antennadesignassociates.com/pcaad7.htm , https://antennadesignassociates.com/pcaadfaqs.htm , https://www.antennadesignassociates.com/aboutus.htm , https://www.tescaglobal.com/product/Personal-Computer-Aided-Antenna-Design-Software — PCAAD routines and scope.
- https://maxwell.sze.hu/~ungert/Radiorendszerek_satlab/Segedanyagok/Ajanlott_irodalom/antenna_theory_and_design_-_stutzman_,_thiele.pdf — Stutzman & Thiele preface (programs in App. G; MoM chapter).
- https://hdl.handle.net/10919/45941 — Archimedean/equiangular spiral thesis: Babinet 188.5 Ω, active rings, ε = 4.
- https://doi.org/10.1109/74.180638 — Mushiake self-complementary.
- https://doi.org/10.1109/aps.2013.6711727 — FI antenna impedance revisit (abstract).
- https://doi.org/10.1109/tap.1959.1144653 — Dyson equiangular spiral.
- https://doi.org/10.1109/irecon.1957.1150565 — Rumsey frequency-independent principle.
- https://ntrs.nasa.gov/api/citations/19670027843/downloads/19670027843.pdf?attachment=true — canted turnstile polarisation (hit).
- http://ael.cbnu.ac.kr/lectures/graduate/antenna-engineering/lab-11-crossed-dipole/ta-crossed%20dipole%20review%20%EA%B3%B5%EB%B6%80%EC%9E%90%EB%A3%8C.pdf — crossed dipole / double turnstile / batwing.
- https://www.worldradiohistory.com/BOOKSHELF-ARH/Technology/Antennas-Terman-McGraw-Hill-Engineering-1953.pdf — Terman/Kraus 1953 turnstile and superturnstile.
- https://www.antenna-theory.com/basics/fieldRegions.php , https://www.antenna-theory.com/antennas/main.html — field regions, basics.
- https://catalogimages.wiley.com/images/db/pdf/9780470036341.excerpt.pdf — Balanis ch. 1 field-region definitions.
- https://www.acmaustin.com/lecture_notes/antennas.pdf — field-region summary.
- https://www.amanogawa.com/antenna.html , http://amanogawa.com/archive/Products.html , https://em8e.eecs.umich.edu/jws/ulaby_modules.html , https://em8e.eecs.umich.edu/jws/ch9_old/mod9_3/DetailedAntenna.NEW — Ulaby/Amanogawa antenna modules and their plot set (source code).
- http://wireless.ictp.it/school_2007/lectures/Struzak/5Anten_theor_basics.pdf — ICTP notes linking Amanogawa applets.
- https://hdl.handle.net/10356/49694 — NTU Java beamforming tool thesis.
- http://cc.ee.ntu.edu.tw/~jfkiang/course_emw(demonstrations).html — NTU EM demos (Hertzian dipole, arrays, cavities).
- https://usafa-ece.github.io/ece315-book/block3/L32/L32_Antenna_Demo.html — USAFA antenna demo.
- https://iopscience.iop.org/article/10.1070/PU1983v026n10ABEH004523 — Paul & Fischer: energy flow into an absorbing dipole.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC5684246/ (and Nature mirror) — Poynting streamlines, σ_ext/σ_sc/σ_abs formulas.
- https://doi.org/10.1109/map.2023.3260637 — Poynting-streamline method for receiving antennas (Warnick et al.).
- https://doi.org/10.1109/jstqe.2008.931107 — power-flow streamlines into a nanogap.
- https://ieeexplore.ieee.org/document/1141824 , https://doi.org/10.1109/tap.1987.1144136 , https://ieeexplore.ieee.org/document/6347650 — monopole on finite ground plane.
- https://yadda.icm.edu.pl/yadda/element/bwmeta1.element.ieee-000005521179 , https://www.atlantis-press.com/article/25876200.pdf — student MoM dipole papers.
- https://pages.vassar.edu/magnes/advanced-electromagnetism-phys-341/maxwell-fagin/ — student Yagi modelling from Orfanidis.
- https://wiredwhite.com/calcs/dipole-yagi-antenna-calculator-length-impedance-and-pattern/ — web calculator using coupled Hallen for Yagis.
- https://hibp.ecse.rpi.edu/~connor/education/Fields/Appendices-Orf.pdf — Orfanidis appendices (function list).
