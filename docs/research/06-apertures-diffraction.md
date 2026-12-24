# 06 — Apertures, patches, horns, reflectors, lenses; diffraction and high-frequency methods

Research method: Exa search and fetch (worked throughout, no fallback needed). 31 searches, 13 pages read in depth, plus long search excerpts from about 40 more. Check values marked "(verified here)" were recomputed with a small script (scipy) during this research; the script output is quoted beside them. Anything not confirmed by a source is marked (unverified).

## 1. Summary

This area takes Wavelab from "antennas as wires" to "antennas as apertures", and the step is mathematically cheap: one idea, that the far field is the 2-D Fourier transform of the aperture field, covers horns, dishes, slots, patches (as two slots), lenses, zone plates, near-field scanning and every optics demo. Most of it runs in real time in wasm on 2 cores. A 1-D pattern is a closed form (sinc, 2J1(u)/u, Fresnel integrals). A 2-D pattern is one 256² FFT, a few milliseconds. Reflector physical optics on a 100×100 surface grid is about 10⁴ points × 10³ directions = 10⁷ complex exponentials, under a second. The teaching hooks: the taper/spillover trade (the "10 dB rule"), Ruze's exponential gain loss, horn phase error with an optimum, Babinet/Booker duality (slot = 363 − j211 Ω), and diffraction physics (Cornu spiral, knife-edge −6 dB, Poisson spot, Talbot carpet, Gaussian beams). Each comes with exact check values for `rf-core` unit tests. Ray methods (GO, UTD, SBR) are possible but are the "ambitious" tier.

## 2. Feature ideas, ranked

### DO NEXT (top 8)

#### 1. Aperture → far-field Fourier lab (rectangular and circular, with tapers)
- *User sees/does:* picks an aperture (rectangle, circle, ring or annulus, triangle, user-painted mask) and an illumination (uniform, cosⁿ, (1−ρ²)ⁿ on a pedestal C, Taylor, Gaussian). The 2-D far field (u, v space) updates live, with E-/H-plane cuts in dB. Readouts: HPBW, first null, SLL, taper efficiency η_t, directivity 4πA·η/λ². A slider adds linear or quadratic phase (beam steering, defocus).
- *Physics:* E(kx, ky) = ∬ E_a(x′,y′) e^{j(kx x′+ky y′)} dx′dy′, with kx = k sinθ cosφ, ky = k sinθ sinφ, evaluated only inside the visible circle kx²+ky² ≤ k². Element factor: 1 or cosθ (ground-plane E/H planes), (1+cosθ)/2 (Huygens source, no ground plane). Taper efficiency η_t = |∬E_a dA|² / (A ∬|E_a|² dA) ≤ 1 (Cauchy–Schwarz). For (1−ρ²/a²)ⁿ: η = (2n+1)/(n+1)², pattern 2^{n+1}(n+1)! J_{n+1}(u)/u^{n+1}. With pedestal C, f_n is mixed with 2J1(u)/u (GMRT eq. 19.4.9).
- *Algorithm:* closed forms for the separable and circular cases; zero-padded 2-D FFT (256² to 512²) for arbitrary masks. Mapping (kx, ky) → (θ, φ) is a resample. About 5 ms per 256² complex FFT in wasm (unverified estimate); real time.
- *Effort:* M.
- *Check values:* uniform circle: half power at u = ka sinθ = 1.616, HPBW = 1.029 λ/D (58.9°·λ/D), first null at u = 3.832 (sinθ = 1.22 λ/D), first sidelobe −17.6 dB at u = 5.136, second −23.8 dB at u = 8.417 (ohmwork, citing Goodman's Table 4.1; verified here: u₃dB = 1.61634, coefficient 1.02899, SLL −17.570 dB). Uniform rectangle: E-plane half power at (kb/2) sinθ = 1.391, HPBW = 0.886 λ/L, SLL −13.26 dB at 4.494 (Nikolova L17; verified here −13.261 dB). Line-source tapers: cosine −23 dB / 1.19 λ/L / η 0.81; triangular −26.5 / 1.28 / 0.75; cos² −31.5 / 1.44 / 0.667 (ECE 444 L15). (1−ρ²): η 0.75, HPBW 72.7°·λ/D, SLL −24.6 dB (ohmwork). TE10 cosine aperture η = 8/π² = 0.81. MIT 6.661 table: P = 0 → 1.02 λ/D, 1.22 λ/D null, −17.6 dB, η 1.00; P = 1 → 1.27 λ/D, 1.63 λ/D, −24.6 dB, η 0.75.
- *Sources:* https://ohmwork.dev/learn/em1/aperture-radiation ; https://livethisdream.github.io/ece444/module03/L15-aperture-distributions/index.html ; https://www.ece.mcmaster.ca/faculty/nikolova/antenna_dload/current_lectures/L17_Aperture.pdf ; https://library.snls.org.sz/OCW/MIT%20OCW/ocw.mit.edu/courses/electrical-engineering-and-computer-science/6-661-receivers-antennas-and-signals-spring-2003/lecture-notes/lecture12.pdf ; https://www.gmrt.ncra.tifr.res.in/doc/WEBLF/LFRA/pdf/ch19.pdf

#### 2. Fresnel ↔ Fraunhofer explorer with Cornu spiral (edge, slit, strip)
- *User sees/does:* drags an observation point across the screen behind a straight edge, slit or strip. A Cornu spiral (Euler spiral) shows the chord between the two endpoints, and the intensity curve is drawn as the point moves. A Fresnel-number slider N_F = a²/(λz) morphs the pattern from a sharp shadow with edge ringing into the sinc² Fraunhofer pattern.
- *Physics:* u(w) = ((1−j)/2)·∫_{w1}^{w2} e^{jπt²/2} dt, with w = x√(2/(λz)). Intensity / open-beam intensity = ½|chord|². C(w) = ∫₀^w cos(πt²/2)dt, S(w) = ∫₀^w sin(πt²/2)dt; the spiral's limit points are (±½, ±½).
- *Algorithm:* Fresnel integrals by series plus continued fraction (Numerical Recipes 6.9) or an erf identity. O(1) per point; trivial cost.
- *Effort:* S.
- *Check values:* straight edge at the geometric shadow boundary: I/I₀ = 0.25 (−6.02 dB). Largest fringe I/I₀ = 1.370 at w = −1.217 on the lit side (verified here: 1.3704 at −1.2172). For He-Ne at z = 1 m, w = 1 is 0.5625 mm (quantsim).
- *Sources:* https://quantsim.ai/optics/m06/c6-3/sims/cornu/index.html ; https://quantsim.ai/em/m13/c13-4/sims/cornu/index.html ; https://www.falstad.com/diffraction/

#### 3. Knife-edge and Fresnel-zone path-clearance tool (links ECE 329 propagation to diffraction)
- *User sees/does:* side view of a radio link with a draggable obstacle and the first Fresnel ellipsoid drawn. Live readouts: ν, J(ν) and the field phasor. Toggles: exact Fresnel integral vs ITU approximation, and the "60 % clearance" rule.
- *Physics:* ν = h√(2(d1+d2)/(λ d1 d2)) = √2·h/F1, with F1 = √(λd1d2/(d1+d2)). J(ν) = −20 log(√([1−C(ν)−S(ν)]² + [C(ν)−S(ν)]²)/2). ITU approximation: J = 6.9 + 20 log(√((ν−0.1)²+1) + ν − 0.1) dB for ν > −0.78, else 0. Fresnel-zone radius R_n = √(nλd1d2/(d1+d2)).
- *Algorithm:* closed form; trivial.
- *Effort:* S.
- *Check values:* exact J(0) = 6.0206 dB, ITU formula 6.0329 dB (verified here). h/F1 = −0.6 gives ν = −0.85 and J = 0 (Waveshed). ITU-R P.526-16 eqs. 26–31.
- *Sources:* https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.526-16-202511-I!!PDF-E.pdf ; https://waveshed.io/tools/knife-edge-diffraction ; https://telecomcalculators.com/calculators/rf-wireless-propagation/knife-edge-diffraction/

#### 4. Parabolic reflector designer: f/D, feed cosⁿ, taper vs spillover, Ruze
- *User sees/does:* a to-scale dish cross-section with a cosⁿ feed pattern at the focus; the spilled part is shaded. A side panel plots η_s, η_t and their product against edge taper. A surface-RMS slider adds Ruze loss, and a gain-vs-frequency plot shows the peak at f = c/(4πε). Blockage disc and strut options.
- *Physics:* tan(θ0/2) = 1/(4 f/D). Path length FP + PA = 2f. Aperture radius ρ = 2f tan(θ′/2); spherical spreading means |E_a| ∝ F(θ′)/r = F(θ′)(1+cosθ′)/(2f). Spillover η_s = ∫₀^{θ0} |E|² sinθ dθ / ∫₀^π |E|² sinθ dθ; for a 2(n+1)cosⁿθ power pattern, η_s = 1 − cos^{n+1}θ0 (NPTEL). Illumination η_t = 2cot²(θ0/2)·|∫₀^{θ0} E tan(θ/2) dθ|² / ∫₀^{θ0} |E|² sinθ dθ (GMRT 19.4.13). Ruze: G = G0 exp(−(4πε/λ)²); loss in dB = 685.8 (ε/λ)². Gain peaks at f = c/(4πε), 4.34 dB below the error-free value. Blockage: field-aperture loss ≈ (1 − A_b/A)² in gain (standard result, unverified here). G = η(πD/λ)².
- *Algorithm:* 1-D quadrature; the pattern is a Hankel transform of E_a(ρ) (closed form for the pedestal model, or 200-point quadrature). Real time.
- *Effort:* M.
- *Check values:* f/D = 0.5 with cosⁿ feed: optimum edge taper 10.7 dB, η_s = 0.92, η_t = 0.89, product 0.82; spherical spreading alone puts the rim 1.9 dB down (ECE 444 L14). Optimum about −11 dB with product about 80 % (GMRT). Ruze at λ/16: −2.68 dB, about half the gain; λ/40 gives 0.906 (−10 %) (Baars et al. arXiv 0710.4244; verified here). λ/50 → 0.27 dB (ECE 444). GBT: f_ε ≅ c/(4πε), gain down by e (NRAO GBT memo 142). Worked case: 1 m dish at 12 GHz with η = 0.65 → 40.1 dBi, 2D²/λ = 80 m (ECE 444). GMRT f/D = 0.412 → θ0 = 62.5°.
- *Sources:* https://livethisdream.github.io/ece444/module02/L14-high-gain-antennas/index.html ; https://www.gmrt.ncra.tifr.res.in/doc/WEBLF/LFRA/pdf/ch19.pdf ; http://elearn.psgcas.ac.in/nptel/courses/video/108105114/lec28.pdf ; https://arxiv.org/html/0710.4244v2 ; https://library.nrao.edu/public/memos/gbt/GBT_142.pdf ; https://www.gb.nrao.edu/electronics/edir/edir57.pdf ; https://www.ece.mcmaster.ca/faculty/talia/antenna_dload/current_lectures/L19_Reflector.pdf

#### 5. Microstrip patch designer (transmission-line plus cavity model)
- *User sees/does:* enters f, εr and h, and gets W, εeff, ΔL and L drawn to scale with fringing fields. Dragging the inset or probe point shows R_in(y0) on the Smith chart, which reuses the existing tab. Readouts: bandwidth (VSWR < 2) and directivity; E- and H-plane patterns from the two-slot model; TMmn mode viewer (cosine field maps).
- *Physics:* W = (c/2f)√(2/(εr+1)). εeff = (εr+1)/2 + (εr−1)/2·(1+12h/W)^{−1/2}. ΔL = 0.412h·(εeff+0.3)(W/h+0.264)/((εeff−0.258)(W/h+0.8)), rule of thumb ΔL ≈ 0.5h. L = c/(2f√εeff) − 2ΔL. Cavity model: f_mn = (c/2√εr)·√((m/L)²+(n/W)²). R_in(y0) = R_edge cos²(πy0/L). Balanis: R_edge = 1/(2(G1+G12)). Quick rule: R_edge ≈ 90 εr²/(εr−1)·(L/W)². Near-resonance RLC with probe inductance: Z_in ≈ jX_p + R/(1+jQ(f/f0 − f0/f)) (Jackson). Probe reactance X_p = (η0 k0 h/2π)[−γ + ln(2/(k0 a√εr))]. BW = 1/(√2 Q). Circular patch: f11 = 1.8412c/(2π a_e √εr), with the Long–Shen a_e.
- *Algorithm:* closed form; G1 and G12 by 1-D numerical integration (Simpson, 200 points). Trivial cost.
- *Effort:* M.
- *Check values:* FR-4, 2.45 GHz, h = 1.6 mm: W = 37.23 mm, L = 28.81 mm; "0.49 λ0/√εr" gives 28.58 mm (verified here; the rule of thumb agrees within 1 %). The same example quotes G1 = 0.97 mS, G12 = 0.59 mS, R_in(0) = 321 Ω, 50 Ω inset at y0 = 10.7 mm, about 25 Ω/mm slope (rfengineer.net). The 90εr² rule gives 307 Ω here (verified here). Typical patch: εr = 2.2, h/λ0 = 0.02 → about 3 % BW; foam about 10 %; directivity 6–8 dB (Jackson).
- *Sources:* https://courses.egr.uh.edu/ECE/ECE5318/microstrip%20antennas%20overview.pdf ; https://rfengineer.net/antennas/patch-antenna-design/ ; https://prezaei.profile.semnan.ac.ir/downloads/file/2051 ; https://courses.egr.uh.edu/ECE/ECE5318/Introduction%20to%20Microstrip%20Antennas.pdf ; https://nrtechstudio.com/tools/patch-antenna-calculator/

#### 6. Babinet/Booker: slot vs dipole twin view
- *User sees/does:* a split screen with a dipole and its complementary slot. Fields and polarisation swap (E ↔ H) and Z_slot = η²/(4 Z_dip) is computed live from the existing finite-dipole impedance. An animation shows the complementary screens summing to "no screen".
- *Physics:* Z_s Z_d = η0²/4. Fields: E_slot ↔ H_comp swap with a factor η.
- *Algorithm:* one complex division; reuses the dipole code from the Antennas v1 work.
- *Effort:* S.
- *Check values:* dipole 73.13 + j42.54 Ω → slot 362.5 − j210.9 Ω (verified here). Begovich (1950) found 363 Ω for a centre-driven λ/2 slot; Booker (1946) quoted "about 485 ohms" at resonance (the value for a resonant dipole of about 73 Ω, i.e. 35 500/73). The two figures differ because of where "resonance" is taken; teach that distinction. antenna-theory.com example: a 65 + j15 dipole gives a capacitive slot.
- *Sources:* https://www.antenna-theory.com/antennas/aperture/slot.php ; https://doi.org/10.1109/jrproc.1950.233778 ; https://digital-library.theiet.org/doi/10.1049/ji-3a-1.1946.0150 ; https://www.radartutorial.eu/06.antennas/en/an38.en.html

#### 7. Pyramidal horn: phase error, optimum design and universal curves
- *User sees/does:* sets the waveguide size, horn length and aperture A×B. The aperture phase map shows the quadratic error; E/H patterns fill in (nulls vanish) as s and t grow. The directivity-vs-A curve at fixed R shows the optimum; an "Optimum horn for gain G" button solves the quartic.
- *Physics:* aperture field E = cos(πx/A)·exp(−jk(x²/2R_H + y²/2R_E)). Phase parameters t = A²/(8λR1), s = B²/(8λR2). ε_ph^E(s) = [C²(2√s) + S²(2√s)]/(4s). ε_ph^H(t) = (π²/64t){[C(p1)−C(p2)]² + [S(p1)−S(p2)]²}, with p_{1,2} = 2√t(±1 + 1/(8t)). D = (4π/λ²)·AB·ε_t·ε_ph^E·ε_ph^H, ε_t = 8/π². Optimum: A = √(3λR1), B = √(2λR2). Design quartic: A⁴ − aA³ + (3bGλ²/(8πε_a))A − 3G²λ⁴/(32π²ε_a²) = 0, starting guess A = 0.45λ√G, then check R_E = R_H.
- *Algorithm:* Fresnel integrals plus Newton on the quartic; patterns by 2-D quadrature or FFT of the quadratic-phase aperture. Real time.
- *Effort:* M.
- *Check values:* optimum s = 1/4, t = 3/8 → ε_E = 0.80, ε_H = 0.79, total 0.81 × 0.80 × 0.79 = 0.51 (Nikolova L18; Azari 2025). The polynomial fits ε_E ≈ 1.00329 − 0.11911s − 2.75224s² and ε_H ≈ 1.00323 − 0.08784t − 1.27048t² are handy as unit-test cross-checks. Horns are gain standards because these formulas match measurement.
- *Sources:* https://www.ece.mcmaster.ca/faculty/talia/antenna_dload/current_lectures/L18_Horns.pdf ; https://doi.org/10.1049/tje2.70071 ; https://www.scielo.br/j/jmoea/a/W55dcs49szn4vWTWVpjn4xt/?format=pdf&lang=en

#### 8. Far-field distance and "where am I?" near-field visualiser
- *User sees/does:* a large aperture (D slider) and an observation distance. The on-axis field from the exact Fresnel/Rayleigh–Sommerfeld integral is plotted against z, with reactive, radiating near-field and far-field zones shaded. The pattern at distance R is compared with the true far field (nulls fill in at R < 2D²/λ).
- *Physics:* edge path difference δ = √(R² + (D/2)²) − R ≈ D²/(8R); kδ ≤ π/8 gives R ≥ 2D²/λ. On-axis field of a uniform circular aperture: |u| ∝ |sin(πa²/(2λz))| (standard Fresnel-zone result).
- *Algorithm:* closed form on axis; off axis, a 1-D Hankel-type quadrature in ρ. Real time.
- *Effort:* S.
- *Check values:* 22.5° edge phase at 2D²/λ (Nikolova L08; NSI-MI). Goodman example: 2.5 cm aperture at 0.6 µm → z > 2 km (ohmwork).
- *Sources:* https://www.ece.mcmaster.ca/faculty/talia/antenna_dload/current_lectures/L08_Measure.pdf ; https://www.nsi-mi.com/library/technical-papers/1979/conceptual-analysis-of-measurement-on-compact-ranges

---- line: everything above = DO NEXT ----

### LATER

#### 9. Fresnel zone construction, Poisson/Arago spot, zone plate
- *User sees/does:* a circular aperture or disc. A draggable observation point on the axis shows the zones as phasor arcs (a vibration spiral). Opening one zone gives 4× intensity, two zones give zero. Swapping the aperture for a disc gives the Arago spot; turning it into a zone plate (amplitude, phase-reversal, quarter-wave) focuses.
- *Physics:* zone radii r_n = √(nλf + (nλ/2)²). Efficiency of a P-level phase zone plate = sinc²(1/P): 40.5 % (P = 2), 81 % (P = 4), 95 % (P = 8).
- *Algorithm:* 1-D radial integral; for 2-D views, a radial Hankel quadrature. Real time.
- *Effort:* S–M.
- *Check values:* zone-plate efficiencies 40.5 / 81 / 95 % (Garrett & Wiltse; verified here 0.4053 / 0.8106 / 0.9496). On axis behind an opaque disc in the paraxial limit, intensity = unobstructed (Arago spot; standard, unverified here).
- *Sources:* https://doi.org/10.1109/aps.1990.115507 ; https://www.thefreelibrary.com/The+Fresnel+zone+plate+antenna.-a09858917 ; https://opticspy.github.io/lightpipes/genindex.html

#### 10. Angular-spectrum / FFT beam propagator (the general engine)
- *User sees/does:* any 1-D or 2-D mask (slit, grating, lens phase, Gaussian) propagated to z, with an x–z "side view" built from many planes. Method switch: Fresnel (single-FFT), convolution, angular spectrum, band-limited angular spectrum. An aliasing warning appears when the sampling is violated.
- *Physics:* U(x,y,z) = F⁻¹{F{U0}·H}, H = exp(j2πz√(λ⁻² − u² − v²)), evanescent for u² + v² > λ⁻². Pad ×2 to linearise the convolution. Band-limit |u| < u_lim = 1/(λ√((2Δu z)² + 1)), Δu = 1/(2S) (Matsushima & Shimobaba 2009).
- *Algorithm:* 2 FFTs per plane; 1-D x–z carpets with 1024 points × 400 planes ≈ 400 FFTs, real time. 2-D at 512², about 10 planes per second (unverified estimate) → web worker.
- *Effort:* M.
- *Check values:* propagating a Gaussian reproduces w(z) to < 0.1 %; a lens phase plus z = f gives the Airy pattern (item 1).
- *Sources:* https://opg.optica.org/oe/fulltext.cfm?uri=oe-17-22-19662 ; https://doi.org/10.1364/josaa.29.001956 ; https://doi.org/10.1364/ao.48.006132

#### 11. Talbot carpet
- *User sees/does:* a grating period d and λ; an x–z intensity carpet; markers at z_T, z_T/2 (half-period shift), z_T/4 (doubled frequency); toggles for amplitude/phase grating, finite N periods, white light, and exact (Rayleigh) vs paraxial.
- *Physics:* u(x,z) = Σ c_m e^{j2πmx/d} e^{−jπλz m²/d²}, z_T = 2d²/λ. Exact revival: z_T = λ/(1 − √(1 − λ²/d²)). Fractional planes are Gauss sums.
- *Algorithm:* sum over 2M+1 orders (M ≈ 100) per pixel, or item 10's engine. Real time.
- *Effort:* S.
- *Check values:* d = 0.20 mm, λ 632.8 nm → z_T = 126.4 mm (OWL lab). For a 50 % ruling, contrast at period d ∝ cos(2πz/z_T), zero at z_T/4.
- *Sources:* https://sandboxphysics.com/labs/talbot-carpet/ ; https://openworldlab.org/fun/laser-lab/talbot ; https://elysiatools.com/en/visualizations/talbot-carpet-self-imaging ; https://charlesbethin.com/explorations/diffraction-lab/

#### 12. Gaussian beams, ABCD matrices and quasi-optics bench
- *User sees/does:* places a feed horn (waist w0), lenses and mirrors on an optical bench. The beam envelope w(z), radius R(z) and Gouy phase are drawn. Edge taper at each element and the coupling to a receiver horn are shown, with a "design a mm-wave relay" exercise.
- *Physics:* 1/q = 1/R − jλ/(πw²). q' = (Aq+B)/(Cq+D). w(z) = w0√(1 + (z/z_R)²), z_R = πw0²/λ. R(z) = z + z_R²/z. Gouy phase atan(z/z_R). Far-field divergence θ0 = λ/(πw0). FWHM = 1.18 θ0. Edge taper T_e(dB) = 8.686 (r_e/w)². Fundamental-mode coupling between two beams (standard Goldsmith formula, unverified here).
- *Algorithm:* 2×2 complex matrix products; trivial.
- *Effort:* S–M.
- *Check values:* corrugated horn: about 98 % of power in the fundamental Gaussian mode (Wylde 1984). θ_FWHM = 1.18 θ0 (Goldsmith Table 2.2).
- *Sources:* https://www.uobabylon.edu.iq/eprints/publication_3_31694_167.pdf ; https://doi.org/10.1049/ip-h-1.1984.0053 ; https://doi.org/10.1109/5.175252

#### 13. Reflector physical-optics engine (prime focus, offset, Cassegrain/Gregorian)
- *User sees/does:* an offset or dual reflector. The far field comes from surface-current integration, including a defocus slider (beam squint, scan loss), surface bumps and struts, and a cross-polar map at φ = 45°.
- *Physics:* J_s = 2n̂ × H_inc. E_far = −(jωμ/4π)(e^{−jkr}/r)∫(J − (J·r̂)r̂) e^{jk r̂·r′} dS′ (Rusch). The feed is a cos^q pattern. Cross-pol appears in the aperture when C_E ≠ C_H, maximum at φ = 45° (Nikolova L19).
- *Algorithm:* N_s surface points × N_d directions complex exponentials. 200² × 661 ≈ 2.6·10⁷ → about 0.1 s at 285 M iterations/s single-thread (po_kernel's native figure; wasm slower). Web workers in parallel.
- *Effort:* L (prime focus M).
- *Check values:* po_kernel vs GRASP: D = 1 m, F/D = 0.7, 26 GHz, q = 4.925 → peak 47.71 dBi, first sidelobe 21.41 dBi, first null ±1.010°.
- *Sources:* https://github.com/laniakea-technology/po_kernel ; https://www.ece.mcmaster.ca/faculty/talia/antenna_dload/current_lectures/L19_Reflector.pdf ; https://github.com/PyPO-dev/PyPO

#### 14. Corner reflector by image theory
- *User sees/does:* a 90°, 60° or 45° corner with a dipole at spacing S. The images are drawn and the array factor reuses the array code. A gain-vs-S curve shows the beam splitting for S > 0.7λ.
- *Physics:* number of images = 360°/α − 1. 90° array factor: AF = 2[cos(kS cosφ) − cos(kS sinφ)] (azimuth plane), valid in |φ| < 45°.
- *Algorithm:* trivial (array code).
- *Effort:* S.
- *Check values:* S = 0.5λ → about 10 dB over λ/2 dipole (12 dBi); S = 1.0λ → two lobes; recommended S = 0.25–0.7λ for 90° (Kraus 2nd ed.). Max-gain factor 16 with short dipole (Cornell ECE 303).
- *Sources:* https://archive.org/stream/KrausAntennas19882ed/Kraus_Antennas_1988_2ed_djvu.txt ; https://www.cdeep.iitb.ac.in/slides/A16/EE609/EE609-L21.pdf ; https://courses.cit.cornell.edu/ece303/Lectures/lecture36.pdf

#### 15. RCS of canonical shapes: sphere Mie series, plate, dihedral, trihedral
- *User sees/does:* σ/πa² vs ka on log-log axes, showing the Rayleigh (∝ (ka)⁴), resonance and optical regions; creeping-wave interference explained. A flat-plate RCS-vs-angle (sinc²) and corner-reflector calculators, in dBsm.
- *Physics:* PEC sphere Mie backscatter σ = (π/k²)·|Σ(−1)ⁿ(2n+1)(a_n − b_n)|² (standard Mie series, sign convention per code). Rayleigh PEC: Q_back = 9x⁴. Plate: σ = 4πA²/λ², tilted σ(θ) = 4π(ab)²/λ² · cos²θ · [sin(ka sinθ)/(ka sinθ)]². Cylinder 2πaL²/λ. Dihedral 8πa²b²/λ². Triangular trihedral 4πa⁴/(3λ²) (Knott quotes πℓ⁴/3λ² for aperture edge ℓ; check which edge is meant). Disc: σ = 16π|A cosθ J1(kd sinθ)/(λ kd sinθ)|²·… (Knott 11.19).
- *Algorithm:* Mie series with n_max ≈ x + 4x^{1/3} + 2, downward Riccati–Bessel recursion. Trivial at x < 1000.
- *Check values:* miepython PEC: Q_back(x = 0.099) = 8.630e−4; x = 100 → 0.99903; x = 10 000 → 0.9999998 (Wiscombe references). Rayleigh PEC Q_sca = 10/3 x⁴, g = −0.4. PO-SBR flat plate 1.5 m at 3 GHz: 38.0 dBsm; dihedral 41.0; trihedral 33.3 (PO-SBR-Python README).
- *Effort:* S–M.
- *Sources:* https://helitavia.com/skolnik/Skolnik_chapter_11.pdf ; https://miepython.readthedocs.io/en/stable/09_backscattering.html ; https://miepython.readthedocs.io/en/stable/miepython.html ; https://ohmwork.dev/learn/em4/rcs-simple-shapes ; https://www.rftoolbox.ca/RCS.html

#### 16. Planar near-field scanner → far field (with probe correction)
- *User sees/does:* a simulated array (with a dead element option) is "scanned" on a plane at z0 with step Δ. The FFT gives the plane-wave spectrum, then the far field; the valid-angle cone and truncation error are shown. Back-propagation (holography) locates the dead element. Settings for undersampling, scan too small, probe pattern.
- *Physics:* f(kx,ky) = FFT of E_t on the plane. f_z = −(kx f_x + ky f_y)/k_z. E_θ = C(f_x cosφ + f_y sinφ), E_φ = C cosθ(−f_x sinφ + f_y cosφ), C = jk e^{−jkr}/(2πr). Δ ≤ λ/2. Valid angle θ_max = atan((L − D)/(2z0)). Back-projection multiplies by e^{+jk_z z0} over the propagating region only.
- *Algorithm:* one 2-D FFT of 64²–256²; real time.
- *Effort:* M.
- *Check values:* NF2FF: 8λ × 6λ uniform aperture at 94 GHz, 16λ scan at 6 mm → 27.94 dBi vs 27.93 analytic. A 5 % cross-pol component is recovered 26.0 dB down. Scan until the field is −35 dB down (TUM thesis).
- *Sources:* https://nf2ff.sourceforge.net/ ; https://eprintspublications.npl.co.uk/335/1/des123.pdf ; https://mediatum.ub.tum.de/doc/1252148/1252148.pdf

#### 17. Compact range and quiet-zone ripple
- *User sees/does:* an offset paraboloid collimating a feed. The quiet-zone amplitude and phase ripple come from edge diffraction (PO or UTD), with serrated vs straight vs rolled edges compared.
- *Physics:* quiet zone about 50–60 % of reflector aperture; targets < 1 dB ripple and taper, about 10° phase; serrations 3–5λ at lowest frequency (Nikolova L08; MWJ).
- *Algorithm:* 2-D PO line integral over the reflector profile (cheap); edges by UTD (item 25).
- *Effort:* M.
- *Check values:* those spec numbers; a 0.007λ surface deviation gives a 0.5 dB field error (Picard, citing Johnson 1973).
- *Sources:* https://www.ece.mcmaster.ca/faculty/talia/antenna_dload/current_lectures/L08_Measure.pdf ; https://www.microwavejournal.com/articles/25907-basic-rules-for-anechoic-chamber-design-part-two-compact-ranges-and-near-field-measurements ; https://doi.org/10.5772/9023

#### 18. Circular polarisation from a patch: truncated corners and dual feed
- *User sees/does:* splits the TM10/TM01 resonances with a W/L ratio or corner cut. Watch two Lorentzians with ±45° phase; the polarisation ellipse at broadside vs frequency; axial ratio bandwidth. A dual-feed alternative uses a branch-line hybrid.
- *Physics:* nearly square patch fed on the diagonal: f_x = f0(1 ∓ 1/(2Q)), f_y = f0(1 ± 1/(2Q)) (top sign LHCP). Each mode is a resonator with Z ∝ 1/(1 + j2Q(f − f_i)/f_i); the radiated E_x, E_y follow the mode amplitudes. AR from |E_x|, |E_y| and the phase difference.
- *Algorithm:* closed form; trivial.
- *Effort:* S.
- *Check values:* at f0, |E_x| = |E_y| and the phase difference is 90° exactly under the model (Jackson). AR bandwidth grows with h; about 14 % at h ≈ 0.2λ0 with U-slot (Yang et al.).
- *Sources:* https://courses.egr.uh.edu/ECE/ECE5318/microstrip%20antennas%20overview.pdf ; https://doi.org/10.2528/pier07110604 ; https://www.microwavejournal.com/articles/935-a-design-procedure-for-a-circular-polarized-nearly-square-patch-antenna

#### 19. Patch arrays and feed networks
- *User sees/does:* N×M patches with corporate or series feed. The element pattern (two-slot model) is multiplied by the array factor (existing code); spacing and grating lobes; sequential-rotation CP (0/−90/−180/−270°).
- *Physics:* pattern multiplication. Element: two magnetic slots separated by L_e: AF_slot = cos(k L_e sinθ cosφ/2), times the single-slot sinc in W.
- *Algorithm:* reuse; trivial.
- *Effort:* S (given the array code).
- *Check values:* sequential rotation cancels higher-order-mode cross-pol by symmetry (Jackson).
- *Sources:* https://courses.egr.uh.edu/ECE/ECE5318/microstrip%20antennas%20overview.pdf

#### 20. Radome / dielectric-slab transmission calculator
- *User sees/does:* stacks layers (monolithic, A-sandwich, C-sandwich). |T|², insertion phase delay vs angle and frequency for both polarisations; the half-wave wall dip.
- *Physics:* half-wave wall t = Nλ0/(2√(εr − sin²θ)). Layer ABCD [cosδ, jZ sinδ; j sinδ/Z, cosδ], δ = 2πd√(εr − sin²θ)/λ. T = 2/(A + B + C + D) (normalised). Z_⊥ = cosθ/√(εr − sin²θ), Z_∥ = √(εr − sin²θ)/(εr cosθ). Lossy layer εr(1 − j tanδ).
- *Algorithm:* this is the existing "waves in media" boundary code generalised; trivial.
- *Effort:* S. A strong reuse of tab 2.
- *Check values:* lossless half-wave wall: |T| = 1 exactly at design θ (by construction). Relative error vs measurement 1.15 % (Qamar et al.) — not a unit-test value.
- *Sources:* https://doi.org/10.1109/access.2020.2970544 ; https://doi.org/10.2528/pier06111202 ; https://digital-library.theiet.org/doi/pdf/10.1049/cmu2.12181?download=true

#### 21. Frequency-selective surface (equivalent circuit)
- *User sees/does:* picks a strip grid, square loop or dipole array; the transmission vs frequency follows from the LC circuit on a transmission line; the grating-lobe onset is marked.
- *Physics:* X/Z0 = F(p,w,λ) = (p/λ)[ln csc(πw/2p) + G]. B/Y0 = 4F(p,g,λ). Square loop: X = (d/p)F(p,2w,λ), B = 4(d/p)εr F(p,g,λ). T = 2jz/(1 + 2jz) as given in the source, with z built from X and B. Grating onset f_g = c/(p(1 + sinθ)).
- *Algorithm:* closed form; trivial.
- *Effort:* S.
- *Check values:* resonance agreement with measurement in Langley/Parker Table I (values not copied; unverified).
- *Sources:* https://kar.kent.ac.uk/59863/1/THE%20GENTLEMAN%3D0027S%20GUIDE%20.pdf ; https://doi.org/10.1049/el:19820201 ; https://journals.riverpublishers.com/index.php/ACES/article/view/10793

#### 22. Lens antennas: dielectric (hyperbolic), Luneburg, Maxwell fisheye, metalens
- *User sees/does:* ray-traces a Luneburg sphere (continuous n(r) or N stepped shells) and a fisheye; a plane wave focuses to the surface point. A metalens view shows a quantised phase profile; a sampling slider shows focus degradation.
- *Physics:* Luneburg n = √(2 − r²). Rays are ellipses (Lock): r(φ) = a sinα / √(1 − cosα cos(2φ+α)), closest approach r0 = a√(1 − cosα). Maxwell fisheye n = 2/(1 + r²): rays are circles. Metalens φ(r) = −(2π/λ)(√(r² + f²) − f), cell pitch U < λ/(2NA). Pancharatnam–Berry rotation α = φ/2.
- *Algorithm:* ODE ray tracing (RK4) or analytic ellipses; stepped shells by vector Snell. Real time for 100 rays.
- *Effort:* M.
- *Check values:* every ray launched from the Luneburg surface exits parallel (analytic). 10 shells sufficed for 18-inch X-band lenses (Peeler & Coleman 1958).
- *Sources:* https://engagedscholarship.csuohio.edu/cgi/viewcontent.cgi?article=1029&context=sciphysics_facpub ; https://arxiv.org/abs/1806.05661 ; https://doi.org/10.1109/tap.2024.3360727 ; https://doi.org/10.1109/tap.1958.1144575 ; https://pmc.ncbi.nlm.nih.gov/articles/PMC9756243/ ; https://doi.org/10.1049/mia2.70090

#### 23. Handset antennas: PIFA and the ground plane as radiator
- *User sees/does:* sizes a PIFA (L1, L2, shorting-plate width W, h). Resonance comes from the λ/4 rules with the W interpolation; a feed-to-short distance slider moves the impedance. Phone chassis length vs bandwidth (qualitative).
- *Physics:* va3iul's notes give three rules: L1 + L2 = λ/4 when W/L1 = 1; L1 + H = λ/4 when the short spans the full width; L1 + L2 + H = λ/4 when W → 0. antenna-theory.com gives the full-short case as L1 = λ/4 and W → 0 as L1 + L2 = λ/4 (no H). Narrower shorts lower f. Chattha's empirical f(W, L, h, Ws, Lb) is more accurate. Label all of these as rough rules.
- *Algorithm:* formula; label it as an approximation.
- *Effort:* S.
- *Check values:* only rough rules; ground length + width ≥ λ/2 for best bandwidth (Chattha 2012).
- *Sources:* https://www.antenna-theory.com/antennas/patches/pifa.php ; https://doi.org/10.4236/wet.2012.31001 ; https://www.qsl.net/va3iul/Antenna/PIFA/PIFA_Planar_Inverted_F_Antenna.pdf

#### 24. Dielectric resonator antenna calculator
- *User sees/does:* a cylinder radius a, height h, εr → f and Q for TE01δ, HEM11δ, TM01δ, HEM12δ; bandwidth estimate; field sketch of the magnetic-dipole mode.
- *Physics:* curve fits (Kishk/Glisson/Junker; Luk & Leung, e.g. HEM11δ: k0a = 2.735 εr^{−0.436}[0.543 + 0.589(A/2H) − 0.050(A/2H)²] in Luk's notation). BW = (s − 1)/(Q√s).
- *Algorithm:* formula; trivial.
- *Effort:* S.
- *Check values:* Petosa: cube a = h = d = 10 mm (b = 20 mm), εr = 20 → f0 = 4.38 GHz, Q = 16.2, 4.4 % bandwidth at VSWR 2.
- *Sources:* https://www.microwavejournal.com/articles/1021-design-curves-for-estimating-the-resonant-frequency-and-q-factor-for-rectangular-dielectric-resonator-antennas ; https://www.jpier.org/ac_api/download.php?id=0012283 ; http://akirameru.free.fr/D/015/Dielectric%20Resonator%20Antennas/Dielectric%20Resonator%20Antennas.pdf

### AMBITIOUS

#### 25. UTD wedge diffraction around a building corner or half-plane
- *User sees/does:* a 2-D scene with a wedge (exterior angle nπ) and a source. The total field is GO (direct + reflected) plus the UTD diffracted field; shadow boundaries are marked; continuity across them is shown.
- *Physics:* D_{s,h} = −e^{−jπ/4}/(2n√(2πk)) Σ cot((π ± β∓)/(2n))·F(kLa±(β∓)) ... (Kouyoumjian–Pathak; McNamara eq. 6.21–6.28). Transition function F(x) = 2j√x e^{jx}·[√(π/2)(1−j)/2 − C(√x) + jS(√x)] with u² Fresnel definitions.
- *Algorithm:* closed form per point → 512² field map in a few ms. The complexity is in the bookkeeping (lit/shadow regions, N± integers).
- *Effort:* M–L.
- *Check values:* n = 2 (half-plane) matches the exact Fresnel-integral knife-edge (item 3) (DiffeRT issue #429 suggests exactly this test). Field continuous across the ISB/RSB. Note DiffeRT's `_N` bug in its issue (+/− branches identical): an easy trap.
- *Sources:* https://eertmans.be/posts/utd-transition-function/ ; https://differt.eertmans.be/stable/reference/_autosummary/differt.em.diffraction_coefficients.html ; https://github.com/jeertmans/DiffeRT/issues/429 ; https://github.com/jake-w-liu/UTDKernels.jl ; https://ch.mathworks.com/matlabcentral/fileexchange/2236-gtd-utd-diffraction

#### 26. Shooting-and-bouncing rays RCS of a dihedral/trihedral/small mesh
- *User sees/does:* a small triangle mesh (plate, dihedral, trihedral, simple "aircraft"). Ray tubes are shot, bounce paths drawn, the RCS-vs-aspect is accumulated progressively.
- *Physics:* GO ray tracing to the last hit, then PO aperture integration per ray tube (Ling/Chou/Lee 1988; Bhalla & Ling 1995).
- *Algorithm:* rays per λ² ≈ 9–16; a 1.5 m plate at 3 GHz → (15λ)² × 16 ≈ 3600 rays per aspect; BVH for meshes. CPU-only wasm: a few thousand rays × 180 aspects in a web worker, seconds. No GPU needed for toy targets.
- *Effort:* L.
- *Check values:* item 15's PO-SBR-Python numbers (38.0 / 41.0 / 33.3 dBsm).
- *Sources:* https://github.com/pingpongballz/PO-SBR-Python ; https://github.com/RedBlight/RaytrAMP ; https://github.com/marco-pas/SagittaSBR ; https://github.com/comp-ime-eb-br/open-rcs

#### 27. Geometrical optics with caustics: the "coffee-cup" cardioid and spherical mirror aberration
- *User sees/does:* rays reflect off a circular mirror (the cardioid/nephroid caustic) vs a parabola (perfect focus); a toggle overlays the wave solution (item 10 or PO) to show where GO blows up (amplitude ∝ 1/√(ρ1ρ2) → ∞).
- *Physics:* GO amplitude transport A(s) = A0√(ρ1ρ2/((ρ1+s)(ρ2+s))). The caustic is where s = −ρ_i.
- *Algorithm:* 2-D ray tracing, trivial; PO comparison as in item 13.
- *Effort:* M.
- *Check values:* paraxial focus of a spherical mirror at R/2 (standard).
- *Sources:* https://doi.org/10.1109/tap.2024.3360727 ; https://www.ece.mcmaster.ca/faculty/talia/antenna_dload/current_lectures/L19_Reflector.pdf

#### 28. Kirchhoff vs Rayleigh–Sommerfeld vs Smythe comparator for small apertures
- *User sees/does:* an aperture shrinking from 10λ to 0.5λ; the three scalar obliquity factors (1+cosθ)/2, cosθ, 1 diverge at wide angles; vector Smythe shows the polarisation dependence.
- *Physics:* ψ(P0) = (j/λ)∬ψ(P1) e^{−jkr}/r · cosθ dA (RS-I). Kirchhoff is the average of RS-I and RS-II (ohmwork).
- *Algorithm:* direct 2-D quadrature for near field (small grids), or FFT.
- *Effort:* M.
- *Check values:* all three agree in the forward direction for large apertures.
- *Sources:* https://ohmwork.dev/learn/em1/aperture-radiation

## 3. Niche and unusual ideas

1. **Ruze "inverse" exercise: measure a dish's RMS from efficiency vs λ.** *Sees:* a fake telescope's η measured at 5 frequencies with noise; the student fits ln(η/η0) vs 1/λ² and reads off ε from the slope. *Math:* slope = −(4πε)². *Effort:* S. *Check:* this is the standard radio-astronomy procedure (Baars, NRAO EDIR 57). *Source:* https://www.gb.nrao.edu/electronics/edir/edir57.pdf
2. **Correlation-length scatter pattern.** Extend Ruze: the lost power goes into a wide "error beam" of width ≈ (D/c)·θ_A, with level depending on correlation length c. Show the main beam dropping and the pedestal rising. *Effort:* S–M (random phase screen + FFT from item 1). *Check:* Baars eq. 13 and Fig. 5. *Source:* https://www.gb.nrao.edu/electronics/edir/edir57.pdf
3. **Radio holography of a dish.** Measure a (simulated) far-field complex pattern; inverse FFT to the aperture; the phase map reveals panel misalignment (ε = λφ/4π). The same as NF2FF back-projection. *Effort:* M. *Source:* https://arxiv.org/html/0710.4244v2 ; https://nf2ff.sourceforge.net/
4. **GBT-style surface-efficiency improvement for deep dishes.** η(ε) ≈ (K+1)/(K + exp((4πε/λ)²)), K = x/ln(1+x) − 1, x = (D/4f)²; Ruze recovered as f/D → ∞. A rare refinement few tools show. *Effort:* S. *Source:* https://library.nrao.edu/public/memos/gbt/GBT_142.pdf
5. **Matter-wave Talbot.** Sodium atoms, λ_dB = 0.017 nm, 200 nm grating → z_T = 4.7 mm; the same carpet code with a "de Broglie" preset. Shows that diffraction is wave physics, not EM-specific. *Effort:* S. *Source:* https://elysiatools.com/en/visualizations/talbot-carpet-self-imaging
6. **Talbot effect turns phase errors into amplitude errors (coronagraphs).** POPPY notes Z_T = 2(D/f)²/λ for a wavefront ripple with f cycles per aperture: a phase screen becomes intensity ripple after propagation. A great "why near-field propagation matters" demo using item 10. *Effort:* S. *Source:* https://arxiv.org/html/1806.06467
7. **Zone-plate chromatic focus sweep.** Animate frequency: the focus slides along the axis (f ∝ 1/λ), with secondary foci at f/3, f/5. *Effort:* S. *Source:* https://www.thefreelibrary.com/The+Fresnel+zone+plate+antenna.-a09858917
8. **Reflectarray / Pancharatnam–Berry "rotate the element" lens.** Each cell's rotation angle α = φ(r)/2 sets the phase for CP; quantise to 8 angles and watch efficiency (links to the FZP sinc² law). TICRA's student edition optimises exactly this kind of reflectarray. *Effort:* M. *Sources:* https://doi.org/10.1049/mia2.70090 ; https://www.ticra.com/software/ticra-tools-student-edition/
9. **Feed cross-polarisation in a dish from a dipole feed.** Aperture field from a short dipole feed: E ∝ x̂(cos θ_f cos²φ + sin²φ) + ŷ(cos θ_f − 1) sinφ cosφ. Shows the "bow-tie" cross-pol lobes at φ = 45° that shrink as f/D grows. *Effort:* S (closed-form vector field plot). *Source:* https://www.ece.mcmaster.ca/faculty/talia/antenna_dload/current_lectures/L19_Reflector.pdf
10. **Corrugated horn as Gaussian-mode source.** Laguerre–Gauss expansion of the J0 aperture field: 98 % fundamental; phase-centre location from the expansion. Links item 7 to item 12. *Effort:* M. *Source:* https://doi.org/10.1049/ip-h-1.1984.0053
11. **Vivaldi "active region" slider.** Exponential taper y = c1 e^{Rx} + c2; highlight the part of the slot where its width ≈ λ/2 for the current frequency (the radiating region moves with f). Panzer's thesis contests the λ/2 rule (λ/4 mouth works too), a nice "textbook rules are rules of thumb" lesson. Label it qualitative. *Effort:* S. *Sources:* https://hdl.handle.net/1808/1973 ; https://doi.org/10.1109/access.2020.2977167
12. **Two-wavelength "dish usable band" chart.** GMRT rules: λ_min ≈ 20σ (the source's eq. 19.2.1 is printed as "σ/20", evidently a typo; report as unverified) and λ_max < 2× strut spacing. A single plot of usable band vs surface RMS and strut spacing. *Effort:* S. *Source:* https://www.gmrt.ncra.tifr.res.in/doc/WEBLF/LFRA/pdf/ch19.pdf

## 4. Existing tools worth studying

| Name | URL | Licence | Does well | Weak / lacks | What to borrow |
|---|---|---|---|---|---|
| po_kernel (Rust, wasm) | https://github.com/laniakea-technology/po_kernel | MIT | Prime-focus PO with cos^q feeds; validated vs GRASP golden data; wasm build plus Web Worker pool without SharedArrayBuffer; branch-free Cody–Waite sin_cos because wasm has no transcendental instructions | Front-fed only; no edges, struts or offset | Directly portable kernel and test data into rf-core; its fastmath trick; its "4 directions per pass" blocking |
| PyPO | https://github.com/PyPO-dev/PyPO | MIT (C++/CUDA/Python) | GO + PO through off-axis quadrics; GUI; efficiency/HPBW metrics | Real power wants a CUDA GPU | Off-axis quadric geometry and reflector dictionaries |
| compare-grasp-pypo | https://github.com/Smithsonian/compare-grasp-pypo | MIT | GRASP vs PyPO on SMA Cassegrain, −12 dB edge taper | Notebooks only | Cassegrain test case and reference cuts |
| TICRA Tools Student Edition (GRASP/QUPES) | https://www.ticra.com/software/ticra-tools-student-edition/ | Free, education only, no commercial use, closed | Industry-standard PO/GO-UGTD, single/dual reflectors, reflectarrays, FSS | Closed; Windows/Mac/Linux desktop | Use as the reference for check values; mirror its feature list for scope |
| GRASP8W-SE (old) | https://pe2bz.philpem.me.uk/Comm01/-%20-%20Ion-Photon-RF/-%20MagnetoTuluric/-%20EMLIB/GRASP8/g8se_readme.htm | Freeware, no reverse-engineering | Two-scatterer limit | Ancient | Historical; nothing to port |
| diffractio | https://github.com/optbrea/diffractio/ | GPLv3 (Python) | FFT, RS, BPM, WPM, CZT, vector RS; masks, Talbot, lenses | GPL: read, don't copy into a non-GPL app | Algorithm menu and CZT for zooming the output window |
| LightPipes | https://github.com/opticspy/lightpipes | BSD-3 (Python) | Simple command set: Forvard, Fresnel, Lens, ABCD GForvard, ZonePlate, Poisson spot examples | Square grids only | API shape for a Wavelab "optics bench"; example list |
| POPPY | https://github.com/spacetelescope/poppy/ | BSD-3 (Python) | Fraunhofer via Matrix Fourier Transform (arbitrary output sampling), Fresnel/ASM, validated vs PROPER | Telescope-centric | MFT (Soummer 2007) for patterns on a chosen angle grid, cheaper than zero-padded FFT for small windows |
| miepython | https://github.com/scottprahl/miepython/ | MIT (Python) | Validated Mie incl. PEC (m.real = 0), Wiscombe tests | — | Recurrences and test table for sphere RCS |
| NF2FF | https://nf2ff.sourceforge.net/ | Licence file in zip (not checked) MATLAB/Octave | Planar PWS transform, TE10 probe correction, holography, 13 self-tests | Planar only | Self-test values and the valid-angle formula |
| DiffeRT | https://differt.eertmans.be/stable/reference/_autosummary/differt.em.diffraction_coefficients.html | (open source; licence not checked) Python/JAX | UTD coefficients, transition function, ray tracing | Recent bug reports in UTD helper | F(x) via Fresnel integrals; test ideas |
| UTDKernels.jl | https://github.com/jake-w-liu/UTDKernels.jl | MIT (Julia) | Branch-safe Kouyoumjian–Pathak with stable boundary limits | Julia | Its handling of the shadow-boundary singularities |
| MATLAB FEX GTD-UTD | https://ch.mathworks.com/matlabcentral/fileexchange/2236-gtd-utd-diffraction | No licence stated | Wedge/screen coefficients | No licence: don't copy | Only as a cross-check |
| PO-SBR-Python | https://github.com/pingpongballz/PO-SBR-Python | MIT | Small, readable SBR; plate/dihedral/trihedral checks | Needs OptiX/RTX | Ray-tube logic and test numbers |
| RaytrAMP / SagittaSBR | https://github.com/RedBlight/RaytrAMP ; https://github.com/marco-pas/SagittaSBR | GPLv3 (C++) | BVH-accelerated SBR | GPU, GPL | Linear BVH, Möller–Trumbore |
| Open RCS | https://github.com/comp-ime-eb-br/open-rcs | (check repo) Python | POFACETS-style facet PO | No multiple bounces | Facet PO formulas |
| Falstad Fresnel Diffraction | https://www.falstad.com/diffraction/ | Falstad's own (free to use; source GPL per site, unverified) | Instant 2-D Fresnel shadows of many apertures | No quantitative readouts | Interaction (drag the aperture edge) |
| quantsim.ai Cornu sims | https://quantsim.ai/optics/m06/c6-3/sims/cornu/index.html | Not stated | Chord-on-spiral plus intensity, documented numerics | — | The UX and its numerics write-up |
| Sandbox Physics Talbot lab | https://sandboxphysics.com/labs/talbot-carpet/ | Not stated | Honest "audit the physics" panel separating finite vs periodic models | — | The audit-panel idea: state the model and its limits beside the plot (matches Wavelab's "label approximations" rule) |
| ECE 444 (livethisdream) course | https://livethisdream.github.io/ece444/module02/L14-high-gain-antennas/index.html | Not stated | Lecture plus widgets: dish knobs, feed cosⁿ spillover/taper | — | Exact check numbers (10.7 dB, 0.82) and widget design |
| Ohmwork EM1 | https://ohmwork.dev/learn/em1/aperture-radiation | Not stated | Clean derivations and sims | — | Check values (Airy features) |
| Wolfram Demonstration (Cornu) | https://demonstrations.wolfram.com/SingleSlitOpticalDiffractionPatternAndProfileBasedOnCornuSpi | CC BY-NC-SA | Single-slit via clothoid | Needs CDF player | — |
| NovaSolver Fresnel tool | https://github.com/novasolver/physics-simulators/blob/main/tools/fresnel-diffraction/index.html | Not checked | Slit/hole/edge with presets | Uses a crude midpoint integration for C, S | A cautionary example (see Pitfalls) |
| antenna-theory.com | https://www.antenna-theory.com/antennas/aperture/slot.php | Copyright | Intuitive explanations (slot, PIFA, corner reflector) | Few numbers | Narrative text ideas |

## 5. Pitfalls

- **Fresnel-integral conventions.** Optics uses ∫cos(πt²/2); UTD uses ∫cos(t²). scipy's `fresnel` returns (S, C) in that order. Mixing them gives a √(π/2) scaling error (Eertmans warns about exactly this). Write one rf-core function with explicit tests: C(∞) = S(∞) = 0.5; knife-edge J(0) = 6.0206 dB.
- **Naive quadrature for C(w), S(w).** A midpoint sum at fixed points per unit w loses accuracy for large w (the integrand oscillates as w²). Use series + continued fraction or auxiliary functions f, g (as quantsim does), not the NovaSolver-style loop.
- **Angular spectrum aliasing.** The plain ASM transfer function is undersampled for long z; output shows "ghost" high-frequency noise. Use the band-limited ASM and ×2 zero padding (Matsushima 2009; Liu 2012). The single-FFT Fresnel method changes the output pixel pitch with z (λz/(NΔ)); label the axes properly.
- **Visible region.** FFT patterns include |k_t| > k (evanescent, invisible) samples; mask them and map sinθ correctly. Don't plot u-space as if it were degrees.
- **Uniform-circle numbers.** 1.02 vs 1.029 λ/D: 1.029 is the exact small-angle value; 1.02 is rounded; Nikolova uses 58.4°·λ/D (u ≈ 1.6). Test against the exact u = 1.61634. The SLL is −17.57 dB (Nikolova rounds to −17.5).
- **Gain formulas.** G = η(πD/λ)² assumes η includes taper, spillover, blockage, surface and cross-pol; don't double count Ruze. η_ap is not radiation efficiency.
- **Spherical spreading in dishes.** The aperture field ∝ F(θ′)/r: forgetting the (1+cosθ′)/2 factor overestimates taper efficiency for deep dishes (≈1.9 dB at f/D = 0.5).
- **"10 dB edge taper" is feed taper plus spreading**; say which one is meant.
- **Patch formulas.** Some texts put εr, others εeff, in f = c/(2L_e√·) (Jackson's warning); be consistent with the ΔL formula used. The 90εr²/(εr−1)(L/W)² edge-resistance rule is rough (307 Ω vs 321 Ω for the FR-4 example); label it. cos² inset law ignores the notch capacitance (≈1 % frequency shift).
- **Booker slot impedance value.** 363 − j211 Ω follows from 73 + j42.5; the "485 Ω" in Booker's paper corresponds to a resonant (real ≈ 73 Ω) dipole. Show both and explain.
- **Ruze validity.** Gaussian, random, correlation length ≪ D (and ≫ λ per Baars); not for systematic errors (gravity sag, defocus), which need PO.
- **PO limits.** PO is good for the main beam and first sidelobes only; far sidelobes and back lobes need GTD/PTD. Never claim PO gives correct deep nulls (po_kernel refuses to assert below −80 dB).
- **UTD bookkeeping.** N± integer selection and cot singularities at shadow boundaries cause NaNs; take the limit. DiffeRT's reported `_N` bug shows how easy this is.
- **RCS conventions.** Backscatter cross-section in Mie codes may be per steradian (4π factor); miepython's Q_back already matches RCS/πa². Trihedral formula depends on which edge length is used (4πa⁴/3λ² vs πℓ⁴/3λ²).
- **Near-field scan.** λ/2 sampling is sufficient only for z0 several λ away (evanescent content); results valid only inside θ_max; scan until −35 dB.
- **Performance cliffs.** PO cost scales as N_surface × N_directions; a 2-D gain map of 181² directions × 40 000 points = 1.3·10⁹ exp evaluations: workers + progressive refinement. wasm has no transcendental instructions; f64 sin/cos are software (po_kernel). Prefer phase recurrences (e^{jkΔ} multiplication) along a grid row.
- **FFT sizes in egui wasm.** 512² complex f64 = 4 MB per buffer; several planes in an x–z carpet multiply that; prefer 1-D carpets or f32.
- **UX traps.** dB plots need a floor (−60 dB) or log of zero; normalise each pattern to its own peak and say so; show which obliquity factor is used; don't animate a Fraunhofer pattern at a distance where it isn't valid without a warning badge (Wavelab's "label approximations" rule).

## 6. Sources

- https://livethisdream.github.io/ece444/module03/L15-aperture-distributions/index.html — taper table, η_ap derivation, horn 0.49 efficiency budget.
- https://livethisdream.github.io/ece444/module02/L14-high-gain-antennas/index.html — dish gain, f/D table, 10.7 dB optimum taper, Ruze 685.8 constant, worked 12 GHz example (read in full).
- https://ohmwork.dev/learn/em1/aperture-radiation — Airy features, (1−ρ²)ⁿ efficiency, Kirchhoff vs RS vs Smythe, Fraunhofer condition (read).
- https://www.ece.mcmaster.ca/faculty/nikolova/antenna_dload/current_lectures/L17_Aperture.pdf — rectangular aperture HPBW and −13.26 dB.
- https://www.ece.mcmaster.ca/faculty/talia/antenna_dload/current_lectures/L18_Horns.pdf — horn phase efficiencies and optimum design quartic.
- https://www.ece.mcmaster.ca/faculty/talia/antenna_dload/current_lectures/L19_Reflector.pdf — uniform/tapered circular aperture, parabola geometry, GO aperture field, PO, cross-pol (read).
- https://www.ece.mcmaster.ca/faculty/talia/antenna_dload/current_lectures/L08_Measure.pdf — 2D²/λ derivation, compact range quiet-zone specs.
- https://library.snls.org.sz/OCW/MIT%20OCW/ocw.mit.edu/courses/electrical-engineering-and-computer-science/6-661-receivers-antennas-and-signals-spring-2003/lecture-notes/lecture12.pdf — circular aperture taper table.
- https://rfessentials.com/rf-knowledge-base/how-do-i-calculate-the-half-power-beamwidth-of-a-uniformly-illuminated-circular-/ — 1.02 λ/D, −17.6 dB.
- https://www.gmrt.ncra.tifr.res.in/doc/WEBLF/LFRA/pdf/ch19.pdf — pedestal taper patterns, Table 19.1, η_t and η_s integrals, −11 dB optimum, Ruze, usable-band rules (read).
- https://www.gmrt.ncra.tifr.res.in/doc/WEBLF/LFRA/node171.html , https://www.gmrt.ncra.tifr.res.in/doc/WEBLF/LFRA/node172.html — same material, web version.
- http://elearn.psgcas.ac.in/nptel/courses/video/108105114/lec28.pdf — cosⁿ feed spillover closed form, −10.44 dB optimum aperture taper.
- https://doi.org/10.1109/proc.1966.4784 — Ruze review (abstract).
- https://www.gb.nrao.edu/electronics/edir/edir57.pdf — Baars: Ruze, scatter pattern, ln η vs 1/λ² method.
- https://library.nrao.edu/public/memos/gbt/GBT_142.pdf — GBT surface efficiency refinement, f_ε = c/4πε.
- https://arxiv.org/html/0710.4244v2 — Baars et al.: λ/16 halves gain, λ/40 → 10 %.
- https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.526-16-202511-I!!PDF-E.pdf , https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.526-14-201801-I%21%21PDF-E.pdf — knife-edge ν, J(ν), Fresnel ellipsoids, rounded obstacle.
- https://rfdesign.wiki/fresnel-zones , https://waveshed.io/tools/knife-edge-diffraction , https://telecomcalculators.com/calculators/rf-wireless-propagation/knife-edge-diffraction/ — −6 dB at grazing, 60 % rule.
- https://ecexplain.in/electromagnetic-theory/microstrip-patch-antenna-dimensions-feeding , https://rfengineer.net/antennas/patch-antenna-design/ , https://nrtechstudio.com/tools/patch-antenna-calculator/ , https://www.rayrf.com/rf-calculators/patch-antenna-calculator — patch design equations and FR-4 worked example.
- https://prezaei.profile.semnan.ac.ir/downloads/file/2051 — Balanis ch. 14 (εeff, ΔL, inset feed, eq. 14-20).
- https://courses.egr.uh.edu/ECE/ECE5318/Introduction%20to%20Microstrip%20Antennas.pdf — Hammerstad, ΔL ≈ 0.5h, inset-feed formula by Hu et al.
- https://courses.egr.uh.edu/ECE/ECE5318/microstrip%20antennas%20overview.pdf — Jackson: cavity model, CAD formulas, CP design equations, circular patch (read).
- https://www.microwavejournal.com/articles/935-a-design-procedure-for-a-circular-polarized-nearly-square-patch-antenna — CP nearly square patch, offset feed.
- https://doi.org/10.2528/pier07110604 , https://doi.org/10.1109/aps.2008.4619230 — AR bandwidth vs substrate thickness.
- https://digital-library.theiet.org/doi/pdf/10.1049/iet-map.2015.0616?download=true — dual-feed CP axial-ratio correction.
- https://doi.org/10.1109/jrproc.1950.233778 — Begovich, 363 Ω slot.
- https://www.antenna-theory.com/antennas/aperture/slot.php — Babinet/Booker example (read).
- https://digital-library.theiet.org/doi/10.1049/ji-3a-1.1946.0150 — Booker 1946, ~485 Ω.
- https://www.radartutorial.eu/06.antennas/en/an38.en.html — slot antennas, Booker relation.
- https://doi.org/10.1109/map.2017.2658345 — history of Babinet in EM.
- https://doi.org/10.1049/tje2.70071 , https://digital-library.theiet.org/doi/pdf/10.1049/tje2.70071?download=true — horn efficiency fits, optimum s, t.
- https://www.scielo.br/j/jmoea/a/W55dcs49szn4vWTWVpjn4xt/?format=pdf&lang=en — alternative optimum (0.49, t = 0.4, s = 0.26).
- https://www.ece.uprm.edu/~pol/pdf/Horn_Antennas.pdf — horn lecture slides.
- https://differt.eertmans.be/stable/reference/_autosummary/differt.em.diffraction_coefficients.html , https://differt.eertmans.be/latest/reference/differt.em.html — UTD API.
- https://eertmans.be/posts/utd-transition-function/ — F(x) via Fresnel integrals (read).
- https://github.com/jeertmans/DiffeRT/issues/429 — UTD implementation plan and `_N` bug.
- https://github.com/jake-w-liu/UTDKernels.jl — Julia UTD, MIT.
- https://ch.mathworks.com/matlabcentral/fileexchange/2236-gtd-utd-diffraction — MATLAB UTD, no licence.
- https://gabri110.github.io/portfolio/Simulations%20of%20the%20Talbot%20effect/ — Talbot carpet videos.
- https://sandboxphysics.com/labs/talbot-carpet/ — Talbot model, finite vs periodic, fractional planes (read).
- https://charlesbethin.com/explorations/diffraction-lab/ — Talbot sum, Gauss sums.
- https://openworldlab.org/fun/laser-lab/talbot — z_T = 126.4 mm worked case.
- https://elysiatools.com/en/visualizations/talbot-carpet-self-imaging — Rayleigh exact distance, matter waves.
- https://opg.optica.org/oe/fulltext.cfm?uri=oe-17-22-19662 — band-limited ASM (read).
- https://doi.org/10.1364/josaa.29.001956 , https://doi.org/10.1364/ao.48.006132 , https://opg.optica.org/josaa/abstract.cfm?uri=josaa-37-11-1748 , http://www.laser.ee.kansai-u.ac.jp/pdf/Matsushima2008b.pdf — sampling/aliasing of diffraction computations.
- https://ece.wpi.edu/radarcourse/Radar%202010%20PDFs/Radar%202009%20A_7%20Radar%20Cross%20Section%201.pdf — RCS course slides.
- https://www.rftoolbox.ca/RCS.html — canonical RCS formulas.
- https://helitavia.com/skolnik/Skolnik_chapter_11.pdf — Knott: RCS definition, Mie regions, Table 11.1, corner reflectors, disc/cylinder formulas (read).
- https://dsp-book.narod.ru/RSAD/C1828_PDF_C02.pdf — Mahafza cylinder RCS.
- https://ohmwork.dev/learn/em4/rcs-simple-shapes — PO plate derivation, dihedral/trihedral.
- https://miepython.readthedocs.io/en/stable/02_efficiencies.html , https://miepython.readthedocs.io/en/latest/ , https://github.com/scottprahl/miepython/ , https://miepython.readthedocs.io/en/stable/miepython.html , https://miepython.readthedocs.io/en/stable/09_backscattering.html — Mie code, PEC values, MIT licence.
- https://diffractio.readthedocs.io/en/latest/readme.html , https://pypi.org/project/diffractio/ , https://github.com/optbrea/diffractio/ , https://diffractio.readthedocs.io/en/latest/source/tutorial_scalar/algorithms/tutorial.html , https://diffractio.readthedocs.io/en/latest/source/tutorial_scalar/algorithms/WPM.html — diffractio features, GPLv3.
- https://github.com/opticspy/lightpipes , https://opticspy.github.io/lightpipes/command-reference.html , https://pypi.org/project/LightPipes/ , https://opticspy.github.io/lightpipes/genindex.html — LightPipes, BSD-3.
- https://poppy-optics.readthedocs.io/en/stable/overview.html , https://github.com/spacetelescope/poppy/ , https://pypi.org/project/poppy/ , https://arxiv.org/html/1806.06467 — POPPY, MFT, BSD-3, Talbot length.
- https://github.com/PyPO-dev/PyPO , https://pypo-dev.github.io/PyPO/ , https://pypo-dev.github.io/PyPO/pypodocs.html , https://doi.org/10.21105/joss.05478 — PyPO.
- https://github.com/Smithsonian/compare-grasp-pypo — GRASP vs PyPO.
- https://github.com/laniakea-technology/po_kernel — Rust PO kernel with wasm, GRASP-validated (read).
- https://www.ticra.com/software/ticra-tools-student-edition/ , https://www.ticra.com/free-ticra-tools-student-edition-now-available-for-download/ , https://www.ticra.com/sectors/research-institutions-and-universities/ , https://www.ticra.com/software/all-software/ — TICRA student edition terms.
- https://pe2bz.philpem.me.uk/Comm01/-%20-%20Ion-Photon-RF/-%20MagnetoTuluric/-%20EMLIB/GRASP8/g8se_readme.htm — GRASP8W-SE terms.
- https://nf2ff.sourceforge.net/ — planar NF-FF method, probe correction, check values (read).
- https://eprintspublications.npl.co.uk/335/1/des123.pdf — NPL plane-wave spectrum, sampling.
- https://digital-library.theiet.org/doi/10.1049/SBEW575E_ch5 — planar NF transformation chapter (abstract).
- http://www1.isti.cnr.it/~salerno/Microonde/Intro_Ant_meas.pdf — λ/2 sampling.
- https://mediatum.ub.tum.de/doc/1252148/1252148.pdf — valid angle, −35 dB truncation, transmission equation.
- https://www.wiley-vch.de/en/areas-interest/engineering/electrical-electronics-engineering-10ee/photonics-lasers-10ee5/quasioptical-systems-978-0-7803-3439-7 , https://doi.org/10.1109/9780470546291 , https://doi.org/10.1109/5.175252 — Goldsmith quasi-optics.
- https://doi.org/10.1049/ip-h-1.1984.0053 — Wylde: 98 % fundamental Gaussian mode.
- https://www.uobabylon.edu.iq/eprints/publication_3_31694_167.pdf — Goldsmith ch. 2 Gaussian beam formulas.
- https://arxiv.org/abs/1806.05661 — stepped Luneburg ray trace (code on GitHub).
- https://engagedscholarship.csuohio.edu/cgi/viewcontent.cgi?article=1029&context=sciphysics_facpub , https://engagedscholarship.csuohio.edu/cgi/viewcontent.cgi?article=1031&context=sciphysics_facpub — Lock: Luneburg ray ellipses, stratified model.
- https://doi.org/10.1109/tap.1958.1144575 — 10-shell stepped Luneburg.
- https://doi.org/10.1109/tap.2024.3360727 — GO for GRIN lenses, fisheye circles, Luneburg ellipses.
- https://doi.org/10.1109/aps.1990.115507 , https://www.thefreelibrary.com/The+Fresnel+zone+plate+antenna.-a09858917 , https://doi.org/10.1109/22.475635 , https://doi.org/10.1109/aps.1991.174803 , https://link.springer.com/article/10.1007/BF01010296 — Fresnel zone plate antennas, 40.5/81/95 %.
- https://doi.org/10.1109/aps.2006.1711616 — parabolic reflector efficiency models.
- https://onlinelibrary.wiley.com/doi/10.1002/mmce.4570040304 , https://doi.org/10.1109/8.623123 , https://www.jpier.org/ac_api/download.php?id=0012283 , https://www.microwavejournal.com/articles/1021-design-curves-for-estimating-the-resonant-frequency-and-q-factor-for-rectangular-dielectric-resonator-antennas , http://akirameru.free.fr/D/015/Dielectric%20Resonator%20Antennas/Dielectric%20Resonator%20Antennas.pdf — DRA formulas and Petosa example.
- https://www.antenna-theory.com/antennas/patches/pifa.php , https://doi.org/10.1109/wmcs49442.2020.9172273 , https://doi.org/10.4236/wet.2012.31001 , https://www.qsl.net/va3iul/Antenna/PIFA/PIFA_Planar_Inverted_F_Antenna.pdf , https://digitalcommons.wpi.edu/cgi/viewcontent.cgi?article=4576&context=mqp-all — PIFA rules and parametric study.
- https://github.com/RedBlight/RaytrAMP , https://github.com/marco-pas/SagittaSBR , https://github.com/pingpongballz/PO-SBR-Python , https://github.com/comp-ime-eb-br/open-rcs , https://github.com/firepond/optixrcs — SBR/PO RCS codes.
- https://demonstrations.wolfram.com/SingleSlitOpticalDiffractionPatternAndProfileBasedOnCornuSpi , https://www.falstad.com/diffraction/ , https://www.falstad.com/mathphysics.html , https://quantsim.ai/em/m13/c13-4/sims/cornu/index.html , https://quantsim.ai/optics/m06/c6-3/sims/cornu/index.html (read) , https://github.com/novasolver/physics-simulators/blob/main/tools/fresnel-diffraction/index.html — diffraction demos.
- https://doi.org/10.1049/el:19820201 , https://kar.kent.ac.uk/59863/1/THE%20GENTLEMAN%3D0027S%20GUIDE%20.pdf , https://www.scielo.br/j/jmoea/a/y7nNZBFgMSBC86YTRJFrrVP/?lang=en , https://digital-library.theiet.org/doi/10.1049/ip-h-2.1985.0070 , https://journals.riverpublishers.com/index.php/ACES/article/view/10793 — FSS equivalent circuits.
- https://archive.org/stream/KrausAntennas19882ed/Kraus_Antennas_1988_2ed_djvu.txt , https://courses.cit.cornell.edu/ece303/Lectures/lecture36.pdf , https://antenna-theory.com/antennas/reflectors/cornerReflector.php , https://www.cdeep.iitb.ac.in/slides/A16/EE609/EE609-L21.pdf , https://idoc.pub/documents/corner-reflector-antenna-jlk97pj9k845 — corner reflector images and gain.
- https://doi.org/10.1109/access.2020.2970544 , https://digital-library.theiet.org/doi/pdf/10.1049/cmu2.12181?download=true , https://doi.org/10.2528/pier06111202 , https://onlinelibrary.wiley.com/doi/10.1002/mop.1311 , https://doi.org/10.1109/access.2020.3032881 — radome design equations.
- https://www.nsi-mi.com/library/technical-papers/1979/conceptual-analysis-of-measurement-on-compact-ranges , https://www.nsi-mi.com/-/media/project/oneweb/oneweb/nsi/files/technical-papers/1991/the-application-of-a-small-compact-range-to-the-testing-of-millimeter-antennas.pdf , https://www.microwavejournal.com/articles/25907-basic-rules-for-anechoic-chamber-design-part-two-compact-ranges-and-near-field-measurements , https://doi.org/10.5772/9023 — far-field criterion, compact ranges.
- https://open.metu.edu.tr/bitstream/handle/11511/18522/index.pdf , https://doi.org/10.1109/access.2020.2977167 , https://hdl.handle.net/1808/1973 , https://rfessentials.com/rf-knowledge-base/how-do-i-design-a-vivaldi-antenna-for-wideband-operation/ — Vivaldi taper and size rules.
- https://pmc.ncbi.nlm.nih.gov/articles/PMC8538864/ , https://doi.org/10.1049/mia2.70090 , https://pmc.ncbi.nlm.nih.gov/articles/PMC9756243/ , https://pubs.aip.org/aip/apl/article-abstract/118/22/221105/1022903/Ultrathin-and-high-efficiency-Pancharatnam-Berry — metalens phase, PB phase, sampling U < λ/2NA.
