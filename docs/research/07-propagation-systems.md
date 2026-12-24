# 07 — Propagation, polarisation and system-level tools (antennas to links and radar)

Research tool: Exa (web_search_exa / web_fetch_exa) worked throughout; no fallback needed. About 36 searches, about 18 sources read in depth. Check values marked "(computed)" were evaluated from the stated formula in a recorded Python run during this research (numpy/scipy), not copied from a page; where a page gives the same number it is cited too.

## 1. Summary

This area turns the Antennas tab into an engineering lab: once a student has a gain pattern, the next questions are "how much power arrives, how much noise, will the link close, what does the ground/rain/ionosphere/target do to it?". Almost everything here is closed-form or a small ODE/FFT, so it runs in real time in wasm on 2 cores: link-budget waterfalls, polarisation on a draggable Poincaré sphere, oblique-incidence Fresnel curves and transfer-matrix stacks (a natural extension of the existing normal-incidence plane-wave tab), two-ray lobing, Fresnel zones and knife-edge diffraction over a drawn terrain profile, ionospheric ray tracing through a Chapman layer, animated phasor-sum fading, the radar equation, chirp ambiguity functions and FMCW range–Doppler maps. Heavy items (ITM/Longley–Rice, magneto-ionic 3-D ray tracing, SAR imaging) are feasible as toy versions; one MIT-licensed Rust/WASM ionospheric ray tracer already exists to learn from.

## 2. Feature ideas, ranked

Ranking: teaching value per unit effort for an ECE 329 → 350/450 student. Shared infrastructure assumed: `rf-core` gets a `prop` module (dB helpers, constants, complex Fresnel, Fresnel integrals via scipy-equivalent series, ITU tables as `const` arrays).

### DO NEXT (top 8)

#### 1. Link-budget waterfall (Friis → SNR → Shannon → margin)
- *User sees/does*: a horizontal waterfall of bars: Pt (dBm) → −feeder → +Gt = EIRP → −FSPL → −atmos/rain → −polarisation mismatch → +Gr → −feeder = Pr; below it a noise stack kT0 + 10log B + NF (or Tsys) = N; result tiles SNR, Shannon capacity, required SNR, margin (green/red). Each bar is draggable; distance/frequency sliders animate FSPL. Presets: 2.4 GHz Wi-Fi hop, ADS-B (PySDR's example), GEO Ku downlink, EME 144 MHz, GPS L1. Toggle "Gt from Antennas tab" pulls the current pattern's peak gain.
- *Physics*: Pr = Pt Gt Gr (λ/4πd)²·p·(1−|Γt|²)(1−|Γr|²); FSPL_dB = 20log10(4πd/λ) = 20log d + 20log f − 147.55 (d m, f Hz). N = k T_sys B, k = −228.6 dBW/K/Hz, kT0 = −174 dBm/Hz. Friis noise cascade F = F1 + (F2−1)/G1 + …; T = (F−1)·290 K. Lossy line before LNA: T_A' = T_A/L + (1−1/L)T_p. C/N0 = EIRP − L + G/T + 228.6. Shannon C = B log2(1+SNR). Fade margin = Pr − sensitivity.
- *Algorithm*: closed form; trivially real-time.
- *Effort*: S–M.
- *Check values*: FSPL 1 km, 1 GHz = 92.45 dB (computed; lib_jsl book gives 92.4 dB); 1 km, 2.4 GHz = 100.05 dB (computed; lib_jsl prints 100.1); GEO 35 786 km at 12 GHz = 205.1 dB (computed). kT0 = −173.98 dBm/Hz (computed). PySDR ADS-B example: Pr −105.7 dBW, N −140.8 dBW, SNR 35.1 dB. Shannon 20 MHz at 20 dB = 133.2 Mb/s (computed). GPS L1 C/A minimum −158.5 dBW, ~19 dB below noise in 2 MHz, 45 dB-Hz example → +15 dB after 1 ms (purple-gnss docs).
- *Sources*: https://pysdr.org/content/link_budgets ; https://jwkunz.github.io/lib_jsl/book/em-waves/propagation.html ; Pozar ch. 14 notes http://ael.cbnu.ac.kr/lectures/undergraduate/mw-2/%EA%B0%95%EC%9D%98%EC%9E%90%EB%A3%8C/microwave_system/pozar-ch14.pdf ; https://www.getzenquery.com/tools/link-budget-calculator/ (waterfall UX) ; https://anowysis.com/analysis-tools/electrical/rf/link-budget/

#### 2. Oblique incidence: Fresnel TE/TM, Brewster, TIR, evanescent field (extends "Waves in media")
- *User sees/does*: drag the incidence angle on a 2-D interface picture; incident/reflected/transmitted rays with animated phase fronts (reuse the existing wave painter); side plots |r_s|, |r_p|, R, T and phases vs θ with markers at θ_B and θ_c. Past θ_c the transmitted side shows an evanescent field decaying with a labelled 1/e depth; a "finite beam" toggle shows the Goos–Hänchen shift. Lossy media (complex ε from σ) supported, which also gives ground reflection for item 4.
- *Physics*: Snell n1 sinθ1 = n2 sinθ2 with complex cosθ2 = sqrt(1 − (n1/n2)² sin²θ1) (choose branch Im ≥ 0 for decay). r_s = (n1cosθ1 − n2cosθ2)/(n1cosθ1 + n2cosθ2); r_p = (n2cosθ1 − n1cosθ2)/(n2cosθ1 + n1cosθ2); t_s = 2n1cosθ1/(…); T = |t|² Re(n2cosθ2)/Re(n1cosθ1). tanθ_B = n2/n1; sinθ_c = n2/n1. Penetration depth δ = 1/(k1 sqrt(sin²θ1 − sin²θ_c)). Goos–Hänchen (Artmann): Δz = 2δ_TE/TM tanθ1, δ_TE = δ, δ_TM = δ/[(1+(n1/n2)²) sin²θ1 − 1].
- *Algorithm*: closed form; 500-point sweeps per frame are free.
- *Effort*: M (S if painter reused).
- *Check values*: θ_B air→glass n=1.5: 56.31°; air→water n=1.333: 53.12°; glass→air 33.7°; θ_c glass→air 41.81° (computed; matches notes.mattogrady.com table and hsmuniversity output). R at normal glass = 0.0400; at 45°: Rs 0.0920, Rp 0.0085; at 56.31°: Rs 0.1479, Rp 0 (hsmuniversity printed table). Microwave water εr≈81 → θ_B = 83.66° (computed) — good contrast with optical 53°. GH: n=1.5, 45°, 633 nm: δ = 0.285 µm, TE shift 0.570 µm (computed).
- *Sources*: https://hsmuniversity.org/us/course/phys-382-electromagnetic-theory-ii/lesson-7-electromagnetic-waves-in-matter-reflection-refraction-and-the-fresnel ; https://notes.mattogrady.com/courses/phys2055/brewster-angle.html ; https://arxiv.org/abs/1603.02720 (Byrnes, conventions) ; MIT 6.974 notes https://ocw.mit.edu/courses/6-974-fundamentals-of-photonics-quantum-electronics-spring-2006/fafcb9e36b7749f4eeb099d666bdf70a_electr_wav_inter.pdf

#### 3. Polarisation lab: ellipse, Jones, Stokes, draggable Poincaré sphere, mismatch between two antennas
- *User sees/does*: left: animated E-field tip tracing the ellipse (with Ex(t), Ey(t) traces); centre: painter-drawn 3-D Poincaré sphere (drag point = set state; drag elsewhere = rotate view; reuse the Antennas tab's 3-D painter projection); right: "Tx antenna / Rx antenna" pair, each with AR, tilt, sense; output polarisation efficiency p and loss in dB, plus XPD. Optional element chain (QWP, HWP, rotator, polariser, Faraday rotator) that moves the point along arcs.
- *Physics*: Jones (Ex, Ey) = (cosψ, sinψ e^{jδ}); S0=|Ex|²+|Ey|², S1=|Ex|²−|Ey|², S2=2Re(Ex*Ey), S3=2Im(Ex*Ey); sphere point (cos2χ cos2ψ, cos2χ sin2ψ, sin2χ); AR = cot|χ|; tilt τ = ψ_orientation. Polarisation efficiency (Ippolito eq. 4.2-7): m_p = 1/2 + [4 r_w r_a + (r_w²−1)(r_a²−1) cos 2(τ_a−τ_w)] / [2(r_w²+1)(r_a²+1)], axial ratios signed by sense. Equivalent: m_p = cos²(γ/2) where γ = angle between the antenna and (time-reversed-receive convention) wave points on the sphere. XPD from Faraday rotation θ: XPD = −20log tanθ (ITU-R P.531).
- *Algorithm*: closed form; sphere = ~400 projected line segments.
- *Effort*: M.
- *Check values*: RHCP vs LHCP → 0; LP vs CP → 0.5; LP vs elliptical r=2: max 0.8, min 0.2; r=1.5: 0.692/0.308; r = sqrt(m_max/m_min) (Ippolito figs 4.2-3, eq 4.2-10). Linear antennas at 90° → 0.
- *Sources*: https://descanso.jpl.nasa.gov/propagation/1082/1082ch4.pdf ; https://trepo.tuni.fi/handle/10024/205104 ; https://www.polytopo.eu/index.php/scientific-resources/interactive-simulations/polarisation-topology/poincare-sphere ; https://adamdjellouli.com/tools/polarization/ ; https://github.com/viveksabarad0221/poincare-bench

#### 4. Two-ray ground reflection and height-gain lobing
- *User sees/does*: side view with Tx/Rx masts (draggable heights), direct and image rays; plot of Pr vs distance (log axes) showing deep nulls, the last maximum, and the transition from 20 to 40 dB/decade; second plot: height-gain (Pr vs receiver height at fixed d) with lobes. Ground choice: PEC, sea, wet/dry ground (εr, σ), H vs V polarisation (V shows a Brewster-angle "pseudo-Brewster" dip). Asymptote lines for free space and d⁻⁴.
- *Physics*: E_tot ∝ e^{−jkr1}/r1 + Γ(ψ) e^{−jkr2}/r2; r1,2 = sqrt(d² + (ht ∓ hr)²); Γ_h = (sinψ − X_h)/(sinψ + X_h), X_h = sqrt(εc − cos²ψ), X_v = X_h/εc, εc = εr − j60σλ. Δφ ≈ 4πht hr/(λd). Far: Pr ≈ Pt Gt Gr ht² hr²/d⁴. Crossover where FSPL equals d⁴/(ht hr)²: d_c = 4π ht hr/λ. Last maximum (Δφ = π) at d = 4 ht hr/λ (the "breakpoint" used by many textbooks).
- *Algorithm*: closed form, 2000 points/frame fine.
- *Effort*: S.
- *Check values*: ht=30 m, hr=1.5 m, 900 MHz: 4π ht hr/λ = 1698 m (computed; lib_jsl book prints 1698 m); 4 ht hr/λ = 540 m (computed). Far-field slope 40 dB/decade (Wikipedia, EE359).
- *Sources*: https://en.wikipedia.org/wiki/Two-ray_ground-reflection_model ; https://web.stanford.edu/class/ee359/pdfs/lecture2_handout.pdf ; https://www.isi.edu/websites/nsnam/archive/ns-users/webarch/2000/msg04473.html (ns-2 bug discussion) ; lib_jsl book.

#### 5. Path profile: Fresnel zones, earth bulge, k-factor, knife-edge (single and multiple)
- *User sees/does*: a terrain profile editor (click to add/drag peaks, or pick presets: hill, two ridges, rooftop row); Tx/Rx heights; the first Fresnel ellipsoid drawn on the profile in the "effective earth" frame; k-factor slider (2/3, 1, 4/3, ∞, negative = ducting) re-bends the earth so obstacles rise/fall; readouts: clearance in % of F1, ν for each edge, diffraction loss by Bullington / Epstein–Peterson / Deygout side by side, total path loss.
- *Physics*: r_n = sqrt(nλ d1 d2/d). Earth bulge h_b = d1 d2/(2 k a). k = 1/(1 + a dN/dh), a = 6371 km; dN/dh = −40 N/km → k ≈ 4/3; −157 N/km → k → ∞ (P.834). Radio horizon d = sqrt(2 k a h) ≈ 4.12 sqrt(h_m) km. Knife edge ν = h sqrt(2(d1+d2)/(λ d1 d2)); exact J(ν) = −20log(sqrt((1−C−S)² + (C−S)²)/2) with Fresnel integrals C,S; approx J(ν) = 6.9 + 20log(sqrt((ν−0.1)²+1) + ν − 0.1) for ν > −0.78 (ITU-R P.526). Epstein–Peterson: sum each edge's loss with neighbours as endpoints; Deygout: main edge by largest ν then recurse on sub-paths (NTIA TR-26-580 appendices B, C).
- *Algorithm*: profile of ≤ 1000 samples; edge detection by largest-ν search O(N²) worst-case trivial; real time.
- *Effort*: M.
- *Check values*: J(0) = 6.02 dB exact, 6.03 dB approx; J(1) = 13.86 exact / 13.93 approx; J(−0.78) ≈ 0 (computed). F1 radius at mid-path 1 km, 2.4 GHz = 5.59 m (computed; lib_jsl 5.59 m); 10 km, 10 GHz = 8.66 m (computed). Horizon for 10 m mast, k=4/3: 13.03 km (computed). Bullington known to be least accurate, Deygout overestimates for close edges (NTIA TR-26-580).
- *Sources*: https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.526-16-202511-I!!PDF-E.pdf ; https://its.ntia.gov/publications/download/TR-26-580.pdf ; https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.834-9-201712-I!!PDF-E.pdf ; https://www.itu.int/dms_pub/itu-r/opb/hdb/R-HDB-54-2009-OAS-PDF-E.pdf ; https://rfdesign.wiki/fresnel-zones

#### 6. Multilayer stacks by transfer matrix: AR coatings, quarter-wave mirrors, radome walls
- *User sees/does*: layer list (εr, tanδ, thickness in mm or in λ/4 units); plots R, T, A vs frequency and vs angle (TE/TM); field magnitude |E(z)| through the stack (standing waves, nice tie to the existing standing-wave visuals). Presets: λ/4 MgF2 on glass, ideal √n coating, (HL)^N Bragg mirror, half-wave radome wall at 10 GHz, A-sandwich radome, Salisbury screen (λ/4 spacer + 377 Ω sheet).
- *Physics*: Byrnes form: M̃ = (1/t01)[[1,r01],[r01,1]] Π M_n, M_n = diag(e^{−jδn}, e^{jδn})[[1,r],[r,1]]/t, δ_n = k_z,n d_n, k_z = (2π/λ) n cosθ_n; t = 1/M̃00, r = M̃10/M̃00. Or impedance (ABCD) form: Z_T,TE = η/cosθ, Z_T,TM = η cosθ. Quarter-wave AR R = ((n_s − n1²)/(n_s + n1²))². QW stack R = ((1−Y)/(1+Y))², Y = (nH/nL)^{2N} nH²/n_s; stop-band Δλ/λ0 = (4/π) asin((nH−nL)/(nH+nL)). Half-wave radome t = Nλ0/(2 sqrt(εr − sin²θ)).
- *Algorithm*: 2×2 complex products, O(layers × freq points); real time.
- *Effort*: M.
- *Check values*: bare glass R = 0.04; MgF2 (1.38) λ/4 on glass R = 0.0141 (computed); (HL)^4 with H=2.3, L=1.38 on glass R = 0.981, (HL)^8 0.99968, stop-band 32.2 % (computed). Radome εr=3.6 at 15 GHz, normal: 5.1 mm half-wave thickness (IET paper uses that). Lossless check R+T=1 at every angle.
- *Sources*: https://arxiv.org/abs/1603.02720 ; https://github.com/sbyrnes321/tmm ; https://doi.org/10.1109/access.2020.2970544 ; https://jtec.utem.edu.my/jtec/article/view/3361 ; https://digital-library.theiet.org/doi/pdf/10.1049/iet-map.2016.0041?download=true ; https://www.microwavejournal.com/articles/24227-efficient-design-and-analysis-of-airborne-radomes

#### 7. Animated multipath phasor sum → Rayleigh/Rician fading, Doppler, delay spread
- *User sees/does*: top-down scene: a car moving through N scatterers (or a ring, Clarke model); a phasor diagram where each path's arrow rotates at its own Doppler (f_D cos α_n) and they add tip-to-tail; below, envelope in dB vs distance in λ (deep fades every ~λ/2), histogram vs Rayleigh/Rician pdf, Doppler spectrum (U-shaped Jakes), autocorrelation vs J0. Slider K (LOS strength). Second mode: frequency axis — H(f) = Σ a_i e^{−j2πfτ_i} showing frequency-selective notches and coherence bandwidth.
- *Physics*: h(t) = Σ a_n e^{j(2π f_D cos α_n t + φ_n)}; Clarke spectrum S(f) = 1/(π f_D sqrt(1−(f/f_D)²)); R(τ) = J0(2π f_D τ) (first zero at 0.38λ travel); LCR N_R = sqrt(2π) f_D ρ e^{−ρ²}; AFD = (e^{ρ²}−1)/(ρ f_D sqrt(2π)); coherence time ≈ 0.423/f_D (unverified constant, textbook variants differ); rms delay spread σ_τ; coherence bandwidth ≈ 1/(5σ_τ). Rayleigh outage p = 1 − e^{−1/M}. Rician K = A²/2σ².
- *Algorithm*: sum-of-sinusoids with random α, φ (Zheng–Xiao), N = 8–32; FFT 1024 for spectrum; real time.
- *Effort*: M.
- *Check values*: Rayleigh margin for 10/1/0.1 % outage: 9.77/19.98/30.0 dB (computed; Wayphase and EE Times give 20 dB at 1 %). Rician 1 % margin K = 0, 3, 6, 10, 15 dB: 18.7, 16.2, 11.5, 6.2, 3.0 dB (computed via noncentral χ²; matches Wayphase table). f_D at 900 MHz, 100 km/h = 83.4 Hz (computed).
- *Sources*: https://www.lehigh.edu/~xiaoc/Pub/Zheng_Xiao_TCOM.pdf ; https://www.bastibl.net/validating-fading/ ; https://wayphase.com/insights/fade-margin-rayleigh-rician/ ; https://www.gnuradio.org/doc/doxygen/page_channels.html ; lib_jsl book (coherence bandwidth 1/(5σ_τ)).

#### 8. Radar range equation + RCS explorer
- *User sees/does*: SNR vs range curve with detection threshold; sliders Pt, G, f, σ, NF, losses, pulses integrated (coherent/non-coherent); target picker (sphere, plate, corner reflector, aircraft 1–100 m², drone 0.01 m², Moon). RCS sub-panel: sphere σ/πa² vs ka showing Rayleigh / Mie / optical regions (exact Mie series), flat plate 4πA²/λ² with its angular sinc pattern. Shows the R⁴ law: 16× power for 2× range.
- *Physics*: SNR = Pt G² λ² σ n / ((4π)³ R⁴ k T0 B F L); R_max = (…/SNR_min)^{1/4}; sphere Rayleigh σ ≈ 9πa²(ka)⁴, optical πa²; plate 4πA²/λ²; bistatic variant; range resolution c/2B; unambiguous range c/(2 PRF); Doppler 2v/λ; radar horizon.
- *Algorithm*: closed form; Mie series for PEC sphere (Bessel/Hankel recursion to n ≈ ka+10) — fast.
- *Effort*: S (equation) / M (with Mie).
- *Check values*: S-band 1 MW, 35 dB, 1 MHz, NF 2 dB, L 5 dB, 1 m², 13 dB → ≈100 km (lib_jsl table; computed 105.9 km with T0 = 290 K — difference is the assumed noise temperature/loss convention, document it). Region boundaries ka < 0.4 Rayleigh, > 20 optical (Purdue notes).
- *Sources*: https://engineering.purdue.edu/~mrb/resources/AltLectureF/Session_4.pdf ; https://www.ll.mit.edu/sites/default/files/outreach/doc/2018-07/lecture%204.pdf ; https://ece.wpi.edu/radarcourse/Radar%202010%20PDFs/Radar%202009%20A_7%20Radar%20Cross%20Section%201.pdf ; lib_jsl book.

---------------------------------------------------------------- 
### LATER

#### 9. Ionosphere I: plasma frequency, critical frequency, ionogram from a Chapman layer
- *User sees/does*: profile N(h) (Chapman or parabolic, sliders Nm, hm, H, solar zenith χ); vertical sounding: pick f, see true reflection height and virtual height; full ionogram h′(f) with cusp at foF2. Overlay "wave picture" (Airy-like standing wave near the turning point) like quantsim's.
- *Physics*: f_p = (1/2π) sqrt(N e²/ε0 m) = 8.979 sqrt(N) Hz ≈ 9 sqrt(N); εr = 1 − f_p²/f² (+ collisions: ω_p²/(ω(ω−jν))). Chapman: N = Nm0 exp[½(1 − z′ − sec χ e^{−z′})], z′ = (h−hm)/H. Virtual height h′ = ∫ dz / sqrt(1 − X) (group index), remove the endpoint singularity by z = h_r − s². Parabolic closed form h′ = h0 + (ym/2)(f/fc) ln((fc+f)/(fc−f)). Vertical TEC of α-Chapman = 4.133 Nm H.
- *Algorithm*: 1-D quadrature per frequency, 200 frequencies × 200 points; real time.
- *Effort*: M.
- *Check values*: f_p coefficient 8.9787 Hz·m^{3/2} (computed from CODATA); E/F1/F2 critical 3/5/9 MHz ↔ N = 1.11e11, 3.09e11, 1.0e12 m⁻³ (Basrah lecture). Chapman Nm=1e12, hm=300 km, H=50 km: foF2 = 8.98 MHz; at 8 MHz true height 259 km, virtual 328 km (Ohmwork lab). Slab factor e^{1/2}sqrt(2π) = 4.133 (computed).
- *Sources*: https://www.waves.utoronto.ca/prof/svhum/ece422/notes/20c-ionosphere.pdf ; https://faculty.nps.edu/jenn/EC3630/Ionosphere%28v1.6.5%29.pdf ; https://ohmwork.dev/learn/em6/ionosphere-lab ; https://quantsim.ai/waves/m11/c11-1/sims/ionosphere/index.html ; https://github.com/victoriyaforsythe/PyRayHF

#### 10. Ionosphere II: oblique HF ray tracing, MUF, skip distance, secant law
- *User sees/does*: curved-earth cross-section, fan of rays at chosen elevations through the Chapman layer; rays that penetrate vs return; skip zone shaded; MUF vs distance curve; slider f shows the skip distance growing.
- *Physics*: secant law f_MUF = f_c sec φ_i; flat-earth skip d = 2h sqrt((f/f_c)² − 1); curved-earth version (Basrah eqs 20–24); in a spherically stratified medium Bouguer's law n r sin φ = const (unmagnetised). Ray equations (Haselgrove/Hamiltonian) dr/dt = ∂H/∂k etc. with H = ½(c²k²/ω² − n²).
- *Algorithm*: 2-D RK4 ray integration, ~50 rays × 2000 steps per frame: ~1e5 evaluations, fine in wasm; recompute only on slider change.
- *Effort*: M.
- *Check values*: Basrah Ex. 4–5.1: MUF 10 MHz, h=300 km, n=0.9 → f_c 4.36 MHz, skip ≈ 3916 km (flat earth). Ray-trace must reproduce secant law for a thin layer in flat geometry.
- *Sources*: https://un.uobasrah.edu.iq/lectures/11843.pdf ; https://github.com/andrewwetzel/raytracing ; https://www.dst.defence.gov.au/our-technologies/pharlap-provision-high-frequency-raytracing-laboratory-propagation-studies

#### 11. Magneto-ionic O/X modes and Faraday rotation
- *User sees/does*: Appleton–Hartree n² vs X for chosen Y and θ (O and X branches, cutoffs X=1, X=1±Y, upper-hybrid resonance); ionogram splits into o and x traces; a linear wave going up through the ionosphere at VHF/UHF with its polarisation ellipse rotating (link to item 3's Poincaré sphere — rotation about S3).
- *Physics*: n² = 1 − X/(U − Y_T²/(2(U−X)) ± sqrt(Y_T⁴/(4(U−X)²) + Y_L²)), X = f_p²/f², Y = f_B/f, U = 1 − jZ. f_B = eB/(2π m) ≈ 1.4 MHz at 50 µT. Faraday Ω = 2.36×10⁴ B∥ ∫N ds / f² (SI, f Hz); ITU form 2.36×10⁻¹⁴ B N_T/f² with f in GHz.
- *Algorithm*: closed form; real time.
- *Effort*: S–M.
- *Check values*: B=50 µT, TEC=1e17: Ω = 5.69 rad at 144 MHz, 0.632 rad at 432 MHz, 0.052 rad (3.0°) at 1.5 GHz (computed from P.531 formula). θ=0 limit n² = 1 − X/(U ± Y) (Ohmwork).
- *Sources*: https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.531-15-202308-S!!PDF-E.pdf ; https://www.ferzkopp.net/Personal/Thesis/node7.html ; https://hdl.handle.net/2117/390394

#### 12. Pulse compression and ambiguity function explorer
- *User sees/does*: choose waveform (rect, LFM chirp, Barker-13, Frank/P4, stepped freq, random phase); see the pulse, its matched-filter output (range sidelobes, windowing), and |χ(τ, f_d)|² as a heat map with the LFM's tilted ridge; cuts at f_d = 0 and τ = 0; a "moving target" dot shows range–Doppler coupling.
- *Physics*: χ(τ, ν) = ∫ s(t) s*(t−τ) e^{j2πνt} dt; LFM: |χ|² = (1 − |τ|/T)² sinc²((f_d + Kτ)(T − |τ|)), K = B/T; ridge f_d = −Kτ; ΔR = c/2B; compression ratio = BT; first sinc sidelobe −13.2 dB. Volume property ∫∫|χ|² = E².
- *Algorithm*: per Doppler row, FFT-based correlation: N_d × N log N with N = 512, N_d = 128 → ~0.6 M complex ops; real time; closed form for LFM as a test.
- *Effort*: M.
- *Check values*: closed-form LFM vs numeric; T=10 µs, B=5 MHz: TB=50, ΔR=30 m, Doppler resolution 100 kHz (disassemble-channel example). Barker-13 peak sidelobe −22.3 dB (20log(1/13), standard).
- *Sources*: https://www.mathworks.com/help/phased/ug/waveform-analysis-using-the-ambiguity-function.html ; https://disassemble-channel.com/ambiguity-function/ ; https://github.com/tooringanalytics/pyambiguity ; https://github.com/yuanhao-cui/Awesome-Integrated-Sensing-and-Communications/blob/main/code/baselines/ofdm_ambiguity_function/README.md

#### 13. FMCW radar: beat frequency → range–Doppler map
- *User sees/does*: chirp sawtooth (f vs t) with delayed echo; beat tone spectrum; place up to 5 targets (range, velocity) by dragging on the range–velocity plane; watch the 2-D FFT map form; toggles: window, zero-pad, too-fast target aliasing, two targets inside c/2B merge.
- *Physics*: f_b = 2SR/c, S = B/T_c; ΔR = c/2B; R_max = f_s c/(2S) (complex) or half for real; v_max = λ/(4T_c); Δv = λ/(2 N T_c); phase step per chirp 4π v T_c/λ.
- *Algorithm*: synthesize cube N_chirp × N_sample (128 × 256), two FFTs: ~33 k-point FFT work per frame; real time in wasm.
- *Effort*: M.
- *Check values*: 77 GHz, B=4 GHz, 40 µs ramp, 50 µs period, 128 chirps, 10 MS/s: ΔR 3.75 cm, R_max 7.49 m, v_max ±18.97 m/s, Δv 0.296 m/s (Wayphase table).
- *Sources*: https://wayphase.com/insights/fmcw-radar-simulation-python-point-targets/ ; https://github.com/Kymopsis/radar-basics-sim ; https://wangzhaoze.github.io/pyradar/tutorials/fmcw.html

#### 14. Rain and gas attenuation (ITU-R P.838, P.676)
- *User sees/does*: specific attenuation γ (dB/km) vs frequency 1–1000 GHz, log scale, oxygen and water lines (22.2, 60, 118.75, 183.3 GHz) and rain curves for 1–100 mm/h; slant-path calculator feeds item 1's waterfall; H/V/circular polarisation for rain.
- *Physics*: γ_R = k R^α; log10 k = Σ_{j=1..4} a_j exp(−((log10 f − b_j)/c_j)²) + m_k log10 f + c_k; α similarly with 5 terms; polarisation/elevation mixing k = [kH + kV + (kH−kV) cos²θ cos2τ]/2 (P.838-3). P.676 Annex 1 line-by-line (44 O2 + 35 H2O lines, data tables) or Annex 2 approximation.
- *Algorithm*: tables as consts; line-by-line sum ≈ 80 lines × 1000 f — trivial.
- *Effort*: M (licence check on ITU line tables; see pitfalls).
- *Check values*: P.838-3 Table 5: 10 GHz kH 0.01217, αH 1.2571 → 25 mm/h gives 0.696 dB/km (computed); 20 GHz kH 0.09164, αH 1.0568; 30 GHz kH 0.2403, αH 0.9485. ITU-Rpy validated against ITU validation examples rev 5.1 — reuse its test vectors.
- *Sources*: https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.838-3-200503-I!!PDF-E.pdf ; https://github.com/inigodelportillo/ITU-Rpy ; https://itu-rpy.readthedocs.io/en/latest/apidoc/itu676.html?highlight=gaseous_attenuation_slant_path ; https://bwinkel.github.io/pycraf/latest/pathprof/index.html

#### 15. Empirical models and coverage map (log-distance, Okumura–Hata, COST-231)
- *User sees/does*: path loss vs distance for each model with validity ranges shaded (greyed outside); a 2-D coverage heat map around one or several base stations with log-normal shadowing (spatially correlated noise field), best-server / SINR map.
- *Physics*: Hata urban L = 69.55 + 26.16 log f − 13.82 log h_b − a(h_m) + (44.9 − 6.55 log h_b) log d; small/medium city a(h_m) = (1.1 log f − 0.7)h_m − (1.56 log f − 0.8); valid 150–1500 MHz, h_b 30–200 m, h_m 1–10 m, d 1–20 km. COST-231: 46.3 + 33.9 log f − 13.82 log h_b − a(h_m) + (44.9 − 6.55 log h_b) log d + C_m, C_m = 0/3 dB, 1500–2000 MHz. Log-distance L = L0 + 10 n log(d/d0) + X_σ.
- *Algorithm*: 256² grid × few sites: 65 k evaluations; shadowing via filtered noise (separable Gaussian blur) precomputed.
- *Effort*: S–M.
- *Check values*: Hata 900 MHz, 30 m, 1.5 m, 1 km = 126.40 dB (computed; lib_jsl "textbook 126.4 dB"). COST-231 1800 MHz, 30 m, 1.5 m, 5 km, C_m=0: 160.8 dB (computed).
- *Sources*: https://www.winlab.rutgers.edu/~andrej/research/docs/cost231/ch4.pdf ; https://www.ee.bilkent.edu.tr/~microwave/programs/wireless/prop/CostHata.htm ; https://pysdr.org/content/link_budgets

#### 16. Antenna noise temperature, sky noise and G/T
- *User sees/does*: sky brightness vs frequency (galactic ∝ f^−2.75 + 2.7 K CMB, atmosphere rising with gas/rain attenuation, Sun), antenna elevation slider shows ground spillover; Tsys build-up (sky + spillover + feed loss + LNA cascade) → G/T; links into item 1.
- *Physics*: T_b(f) = T_b(f0)(f/f0)^−2.75 + 2.7 K; atmospheric T_b = T_mr(1 − 10^{−A/10}) + 2.7·10^{−A/10}, T_mr ≈ 275 K (P.372 eq. 10); lossy antenna T_A = η T_b + (1−η) T_p (Pozar 14.18); G/T = G − 10 log T_sys. HF/VHF galactic F_am = 52 − 23 log f(MHz).
- *Algorithm*: closed form; optional convolution of the item-3 3-D pattern with a sky map (coarse 2° grid: 16 k pixels × pattern) — fine.
- *Effort*: S–M.
- *Check values*: T_b = 200 K at 408 MHz → 19.7 K at 1 GHz (P.372-14 worked example).
- *Sources*: https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.372-14-201908-S!!PDF-E.pdf ; Pozar ch. 14 notes.

#### 17. Satellite geometry: look angles, slant range, Doppler, rain on slant path
- *User sees/does*: globe/map: click your location (default Urbana) and a GEO longitude → azimuth, elevation, slant range, polarisation skew; LEO pass: elevation vs time and Doppler S-curve; feeds FSPL and rain path length to item 1.
- *Physics*: cos γ = cos φe cos φs cos(λs − λe) + sin φe sin φs; El = atan((cos γ − Re/rs)/sin γ); azimuth with hemisphere rules; slant range by law of cosines; Doppler f_d = −(v·r̂) f/c.
- *Algorithm*: closed form; circular-orbit propagation for LEO (no SGP4 needed for teaching).
- *Effort*: S.
- *Check values*: San Francisco to 97° W: γ = 44.45°, El = 38.78° (telecomcalculators worked example). Urbana (40.11° N, 88.24° W) to 97° W: El = 42.7° (computed). GEO visibility limit γ_max = 81.3°.
- *Sources*: https://propagation.ece.gatech.edu/ECE6390/notes/ASD5.pdf ; https://telecomcalculators.com/calculators/satellite-ntn/satellite-look-angles/

#### 18. Near-field vs far-field link: RFID and wireless power transfer
- *User sees/does*: two coils (radius, turns, separation, misalignment) → mutual inductance, k, Q, efficiency vs distance showing the steep near-field fall (∝ r⁻⁶ in power) and frequency splitting when over-coupled; switch to UHF RFID mode: forward (tag power-up) range vs reverse (backscatter) range, ∝ r⁻² vs r⁻⁴, the crossover with tag sensitivity; boundary λ/2π marked.
- *Physics*: η_max = k²Q1Q2/(1 + sqrt(1 + k²Q1Q2))² (resonant secondary); coaxial loops M = μ0 sqrt(ab)[(2/m − m)K(m) − (2/m)E(m)] (Neumann, unverified here — standard result). UHF tag power-up range r = (λ/4π) sqrt(P G_r G_t τ p / P_th); backscatter range r = [P G_r² λ² p σ / ((4π)³ P_Rmin)]^{1/4}; delta-RCS σ_d = λ²G_t²|ρ1−ρ2|²/(4π·4) (Nikitin).
- *Algorithm*: elliptic integrals (AGM); closed form.
- *Effort*: M.
- *Check values*: kQ = 1 → 17.2 %, 10 → 81.9 %, 100 → 98.0 % (computed; Ohira eq. 14/16 η = (ρ−1)/(ρ+1), ρ = sqrt(1+k²Q²)).
- *Sources*: https://www.jstage.jst.go.jp/article/transele/E101.C/10/E101.C_719/_pdf ; https://pmc.ncbi.nlm.nih.gov/articles/PMC9371050/ ; https://people.ece.uw.edu/nikitin_pavel/papers/JRFID_2024.pdf ; https://api.intechopen.com/chapter/pdf-download/57275.pdf

#### 19. RF exposure calculator (MPE, SAR)
- *User sees/does*: enter EIRP and frequency; shows far-field power density S = EIRP/(4πR²) vs R with FCC (general/occupational) and ICNIRP 2020 limits; minimum safe distance; reminders where far-field formula fails (reactive near field → SAR needed).
- *Physics*: FCC general population: 30–300 MHz 0.2 mW/cm², 300–1500 MHz f/1500, 1.5–100 GHz 1.0 mW/cm²; SAR 0.08 W/kg whole body, 1.6 W/kg over 1 g (47 CFR 1.1310). ICNIRP 2020 general public whole-body reference: 2 W/m² (30–400 MHz), f/200 W/m² (400–2000 MHz), 10 W/m² (2–300 GHz); local SAR 2 W/kg (10 g). Ground-reflection factor (OET-65 uses 1.6² ≈ 2.56 field-to-power multiplier; unverified from source here).
- *Algorithm*: closed form.
- *Effort*: S.
- *Check values*: FCC table values as above; ICNIRP tables 2 and 5.
- *Sources*: https://www.ecfr.gov/current/title-47/chapter-I/subchapter-A/part-1/subpart-I/section-1.1310 ; https://www.icnirp.org/cms/upload/publications/ICNIRPrfgdl2020.pdf

#### 20. GPS signal basics: C/A code, correlation, buried-in-noise acquisition
- *User sees/does*: generate Gold code for PRN n (two 10-stage LFSRs), BPSK spectrum (sinc² 2 MHz main lobe), add noise at −20 dB SNR, watch the correlation peak emerge with integration time; 2-D acquisition grid (code phase × Doppler) heat map.
- *Physics*: L1 1575.42 MHz, 1.023 Mchip/s, 1023 chips, 1 ms period, 50 b/s; cross-correlation values −65, −1, +63; processing gain 1023 ≈ 30 dB; C/N0 to SNR: SNR = C/N0 · T_int.
- *Algorithm*: FFT circular correlation (1023 → pad 2048) × 41 Doppler bins: real time.
- *Effort*: M.
- *Check values*: Gold-code three-valued cross-correlation {−65, −1, 63}; 45 dB-Hz → −18 dB in 2 MHz → +15 dB after 1 ms (purple-gnss docs).
- *Sources*: https://github.com/aklofas/purple-gnss/blob/master/docs/fundamentals/02-the-signal.md ; https://www.ieee.li/pdf/viewgraphs/gnss_fundamentals.pdf ; https://rfengineer.net/rf-design-applications/gnss-front-end-design/

#### 21. Radiometry and radio astronomy: radiometer equation, 21 cm line
- *User sees/does*: simulated spectrum of a small dish (Tsys, channel width, integration time sliders); noise falls as 1/sqrt(Bτ) while the HI line at 1420.405751 MHz emerges; Doppler → velocity axis; antenna temperature from flux density.
- *Physics*: ΔT = T_sys/sqrt(n_pol B τ); T_A = A_eff S/(2k); A_eff = η πD²/4.
- *Algorithm*: random spectra averaging; trivial.
- *Effort*: S.
- *Check values*: T_sys 150 K, 7.8125 kHz channel, 5σ on 1 K → τ ≈ 72 s (jansky notebook).
- *Sources*: https://joebarbere.github.io/jansky/notebooks/29_virgo_pictor/ ; https://radio-science-institute.eu/radio_astronomy/continuum_observations/radiometer_equation_detectability.html ; https://www.pictortelescope.com/Observing_the_radio_sky_with_PICTOR.pdf

#### 22. Ground wave (Sommerfeld–Norton) over flat earth
- *User sees/does*: field strength vs distance for a short vertical monopole over sea / wet / dry ground at LF–HF; inverse-distance near, 1/r² far, then exponential (curved earth) — with "flat earth valid to 80/f^{1/3} km" marker; wave-tilt arrow.
- *Physics*: E_z ∝ e^{−jkr}/r (1−u²+u⁴…)·F(w), F(w) = 1 − j sqrt(πw) e^{−w} erfc(j sqrt(w)), w = −jkr u²(1−u²)/2 for ground terminals, u² = 1/(εr − jx), x = 1.8×10⁴ σ/f_MHz (ITU HDB-59 eqs 5–11). Reference 300 mV/m at 1 km for 1 kW (P.368).
- *Algorithm*: complex erfc (Faddeeva, e.g. Weideman) — closed form.
- *Effort*: M.
- *Check values*: |F| → 1 near source; P.368 curves (GRWAVE) for qualitative comparison; flat-earth limit d = 80/f^{1/3} km.
- *Sources*: https://www.itu.int/dms_pub/itu-r/opb/hdb/R-HDB-59-2014-PDF-E.pdf ; https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.368-10-202208-I!!PDF-E.pdf ; https://github.com/space-physics/grwave

---------------------------------------------------------------- 
### AMBITIOUS

#### 23. Toy terrain-path loss: "mini-ITM" on real or synthetic terrain
- *User sees/does*: load an SRTM .hgt tile (1201×1201 int16) or generate fractal terrain; click two points for a profile (item 5) and a coverage raster around a Tx: free space + Deygout knife-edge + two-ray/earth-curvature switch, shown alongside "what ITM would add" (troposcatter, statistics).
- *Physics*: items 4–5 combined; ITM itself mixes LOS two-ray, diffraction (knife-edge + smooth earth) and troposcatter with time/location/situation variability.
- *Algorithm*: radial profiles: 360 radials × 500 samples × Deygout ≈ 2e5–1e6 ops per raster; feasible in a web worker in < 1 s. Porting NTIA ITM (C++, ~2 kLOC, US-government) to Rust is feasible and licence-clean; SPLAT! is GPL-2 (do not copy).
- *Effort*: L.
- *Check values*: NTIA repo ships p2p.csv / pfls.csv / area.csv test vectors.
- *Sources*: https://github.com/NTIA/itm ; https://its.ntia.gov/software/itm ; https://github.com/jmcmellen/splat ; https://www.ve2dbe.com/data.html ; https://pypi.org/project/pycraf/

#### 24. Ducting and tropospheric refraction ray tracer (M-profile)
- *User sees/does*: draw M(h) profile (standard, surface duct, elevated duct, evaporation duct); fan of rays in flat-earth M frame shows trapping, holes, and over-horizon coverage; critical trapping angle readout.
- *Physics*: M = N + 157 h(km); duct when dN/dh < −157 N/km (dM/dh < 0); ray curvature 1/ρ = −dn/dh; trapping angle α = sqrt(2×10⁻⁶ |dM/dh| Δh) (P.834 eq. 29).
- *Algorithm*: 2-D ray ODE, 100 rays; real time. Parabolic-equation (split-step Fourier) version for field coverage: 2048-point FFT × 1000 range steps ≈ 2e7 ops — a worker, ~0.5 s.
- *Effort*: M (rays) / L (PE).
- *Check values*: standard gradient −40 N/km → k = 4/3; −157 → k = ∞ (P.834, ITU handbook).
- *Sources*: https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.834-9-201712-I!!PDF-E.pdf ; https://its.ntia.gov/publications/download/81-69_ocr-1.pdf ; https://cdn.intechopen.com/pdfs/16079/InTech-Atmospheric_refraction_and_propagation_in_lower_troposphere.pdf

#### 25. 3-D magneto-ionic ray tracing (Jones–Stephenson/Haselgrove) in wasm
- *User sees/does*: globe view; Tx location, azimuth, elevation, frequency; O and X rays diverge (and split in azimuth), multi-hop paths; IGRF field.
- *Physics*: Hamiltonian H = ½(c²k²/ω² − n²) with complex Appleton–Hartree n²; 6 coupled ODEs.
- *Algorithm*: RK4/Adams–Moulton; the MIT-licensed `ionotrace` crate (Rust → WASM) already does this and is validated against PHaRLAP (0.53 % mean ground-range difference, 168 scenarios). Could be wrapped rather than written.
- *Effort*: L (M if ionotrace reused).
- *Check values*: OT 75-76 sample case max height 74.08 km (repo README).
- *Sources*: https://github.com/andrewwetzel/raytracing ; https://ccmc.gsfc.nasa.gov/models/PHaRLAP~4.7/

#### 26. SAR image formation by back-projection
- *User sees/does*: platform flies a line, point targets on the ground; per-pulse range profiles accumulate as arcs, coherent sum focuses them into dots; sliders bandwidth, aperture length, antenna beamwidth, window.
- *Physics*: ΔR = c/2B; stripmap azimuth resolution D_a/2; synthetic aperture L_s = λR/D_a; I(x,y) = Σ_n s_n(2R_n/c) e^{+j4πR_n/λ}.
- *Algorithm*: O(N_pulses × N_pixels): 150 × 128² ≈ 2.5 M complex MACs per image — ~10–30 ms in wasm, can be incremental (one pulse per frame = animation, exactly like hforsten's demo).
- *Effort*: M–L.
- *Check values*: X-band, B = 30 MHz → 5 m; D_a = 1 m → 0.5 m; L_s = 30 m at 1 km (RadarSimX example).
- *Sources*: https://hforsten.com/sar-bp-sim.html ; https://radarsimx.com/2026/06/30/pulse-radar-sar-imaging/ ; https://algorithm.tamnd.com/sar-backprojection/

#### 27. Small 2-D ray tracer (image method) for a room or street canyon
- *User sees/does*: draw walls (with εr, σ); Tx/Rx; rays up to 2–3 reflections drawn with colours by power; power-delay profile and H(f); coverage map. Educational cousin of Sionna RT / PyLayers multi-wall.
- *Physics*: image method + Fresnel coefficients (item 2) + free-space spreading; optional UTD wedge diffraction (later).
- *Algorithm*: images grow as W^order (20 walls, order 2 → 400 images); coverage 128² × 400 visibility checks ≈ 6.5 M segment tests → worker, ~1 s; single Rx real time.
- *Effort*: L.
- *Check values*: one wall reduces to two-ray (item 4); corridor reproduces known waveguide-like 1/d^n with n < 2.
- *Sources*: https://nvlabs.github.io/sionna/rt/tutorials/Introduction.html ; http://pylayers.github.io/pylayers/notebook/UserManual.html

## 3. Niche and unusual ideas

1. **Whistler synthesiser.** *Sees*: a lightning click, then a falling tone on a spectrogram and as audio (WebAudio via eframe). *Physics*: Eckersley t = D f^{−1/2}, D = (1/2c)∫ f_p/f_H^{1/2} ds; nose whistler near f_H,min/4 needs the full whistler-mode group delay. Typical D 20–120 s^{1/2} short, 40–250 long (Storey 1953). *Algorithm*: chirp synthesis with instantaneous frequency from t(f); real time. *Effort*: S. *Check*: Adelaide modal D ≈ 66 s^{1/2} (Crouchley 1964). *Sources*: https://royalsocietypublishing.org/rsta/article-pdf/246/908/113/266424/rsta.1953.0011.pdf ; https://doi.org/10.1071/ph640088 ; https://www.jstage.jst.go.jp/article/eps1998/56/10/56_10_979/_pdf/-char/ja
2. **Meteor-scatter "ping" simulator.** *Sees*: random trails at 85–120 km, forward-scatter geometry, received bursts with exponential decay (underdense) or long wavy (overdense); frequency slider shows strength ∝ λ³ and duration ∝ λ². *Physics*: T_un = λ² sec²φ/(16π² D), log D = 0.067h − 5.6; average height h = −17 log f + 124 km; underdense/overdense boundary 2×10¹⁴ e/m (P.843). *Effort*: S–M. *Check*: 144 vs 50 MHz relative strength −13.7 dB, duration ×0.12 (HamSCI). *Sources*: https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.843-1-199708-I!!PDF-E.pdf ; http://hamsci.org/sites/default/files/article/Workshop_2026/Meteor_Scatter_Science_Behind_the_Pings_HamSCI_conference_RevB.pdf ; https://www.imo.net/observations/methods/radio-observation/reflection/
3. **Earth–Moon–Earth link.** *Sees*: the Moon as a radar target in item 8; libration fading as a phasor sum over a rough sphere; Faraday "polarisation lockout" from item 11; Doppler at moonrise/set. *Physics*: L = (4π)³R⁴/(σλ²), σ = 0.065 πa_moon². *Check*: 144 MHz 252.1 dB, 1296 MHz 271.2 dB (computed; NTMS table 252.1 / 271.1 dB); perigee/apogee ≈ 2 dB. *Effort*: S. *Sources*: https://www.ntms.org/files/Feb2022/W5LUA_EME_Presentation_Feb5_2022.pdf ; http://www.g4ztr.co.uk/app/download/13284489/RaCcom_Feb14+EME+part+1.pdf ; https://www.sm2cew.com/Moonbouncers/Orebro2019/EME%20Measurements%20and%20EMECalc_updated.pdf
4. **Full-wave vertical sounding vs WKB.** Solve E″ + k0² ε(z) E = 0 through the layer by RK4 at 120 steps/λ, compare |r|², phase and virtual height to WKB (quantsim's approach); shows where ray optics fails near the turning point (Airy). *Effort*: M. *Source*: https://quantsim.ai/waves/m11/c11-1/sims/ionosphere/index.html
5. **Troposcatter link estimator.** Scatter angle θ = d/(ka) + θ_t + θ_r; P.617 L(p) = F + 22 log f + 35 log(θ) + 17 log d + L_c − Y_p, L_c = 0.07 exp[0.055(Gt+Gr)]; shows why huge dishes "lose" coupling gain. *Effort*: S. *Check*: Mike Willis example 144 MHz, 16 dBi, θ_e for 500 km = 29.4 mrad, L_c = 0.41 dB. *Sources*: https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.617-5-201908-S!!PDF-E.pdf ; https://www.mike-willis.com/Tutorial/troposcatter.htm
6. **Salisbury screen / Jaumann absorber designer** (stealth tie-in to items 6 and 8): resistive sheet λ/4 above a ground plane; RCS reduction vs frequency/angle via the same transfer matrix. *Effort*: S once item 6 exists.
7. **Goos–Hänchen "multiple bounce" demo**: a beam bouncing N times inside a slab accumulates N·Δz (how Goos and Hänchen measured it), with Artmann divergence at θ_c and the finite-beam fix. *Effort*: S. *Source*: https://www.ime.unicamp.br/~deleo/Sissa/s98.pdf
8. **Faraday-rotation polarimetry puzzle**: given received power vs Rx dipole angle, deduce AR and tilt (Ippolito r = sqrt(m_max/m_min)) — a game mode for item 3. *Effort*: S.
9. **Rain-fade time series**: synthetic attenuation time series (P.1853 approach in ITU-Rpy) driving a live link margin and adaptive-modulation step-down. *Effort*: M. *Source*: https://github.com/inigodelportillo/ITU-Rpy
10. **Ionogram "inverse problem" game**: student sees an ionogram and drags Nm/hm/H until the synthetic trace matches (true-height inversion intuition). *Effort*: S after item 9.
11. **Gold-code cross-correlation explorer** (from item 20): show only three values occur, and how Doppler mismatch breaks that. *Effort*: S.

## 4. Existing tools worth studying

| Name | URL | Licence | Does well | Lacks / weak | What to borrow |
|---|---|---|---|---|---|
| PySDR (book + code) | https://pysdr.org | CC BY-NC-SA 4.0 (text/code repo) | Plain link-budget narrative, ADS-B worked example | Static, Python | Worked example as preset/test |
| ITU-Rpy | https://github.com/inigodelportillo/ITU-Rpy | MIT | P.453/530/618/676/835–840/1510/1511/1623/1853, validated vs ITU examples | Python, needs data files | Port P.838/P.676 logic; reuse validation vectors |
| pycraf | https://github.com/bwinkel/pycraf | GPL-3 (ITU data non-commercial) | Full P.452 with SRTM, P.676-13, antenna patterns | GPL; heavy | Read for algorithm structure only |
| NTIA ITM | https://github.com/NTIA/itm | "Other" (US-gov work; check LICENSE) | Reference Longley–Rice C++ with test CSVs | No GUI | Port to Rust for item 23 |
| SPLAT! | https://github.com/jmcmellen/splat | GPL-2 | Terrain path/coverage maps, ITM, Fresnel display | CLI, GPL | UX ideas (profile plots), not code |
| Radio Mobile | https://www.ve2dbe.com | Freeware, proprietary | ITM with SRTM, networks, 3-D views | Windows, closed | Feature list / UX |
| VOACAP / voacapl | https://github.com/jawatson/voacapl | US-gov public domain + CC0 mods (some GPL-3 files) | HF circuit reliability, MUF | Fortran, opaque | Coefficient files for an HF-prediction toy (legal) |
| PHaRLAP | https://www.dst.defence.gov.au/our-technologies/pharlap-provision-high-frequency-raytracing-laboratory-propagation-studies | Free by request, acknowledgement required | 2-D/3-D magneto-ionic NRT, IRI/IGRF | MATLAB, not redistributable | Validation reference |
| ionotrace (andrewwetzel/raytracing) | https://github.com/andrewwetzel/raytracing | MIT | Rust/WASM port of Jones–Stephenson 3-D ray tracer, IGRF-14, validated vs PHaRLAP | Small project, 2 stars | Directly reusable crate / design |
| PyRayHF | https://github.com/victoriyaforsythe/PyRayHF | (unverified) | Vectorised O/X virtual height | Python | Stretched-grid trick near reflection |
| Sionna RT | https://github.com/nvlabs/sionna-rt | Apache-2.0 | Differentiable GPU ray tracing, radio maps | GPU/Mitsuba, not wasm | Radio-map definitions, EM primer |
| PyLayers | https://github.com/pylayers/pylayers | MIT | Indoor UWB ray tracing, multi-wall model | Stale | Multi-wall loss model |
| GNU Radio gr-channels | https://www.gnuradio.org/doc/doxygen/page_channels.html | GPL-3 | Sum-of-sinusoids fading, selective fading | Known flaws found by Bloessl | Parameterisation (N, fD·Ts, K) |
| tmm (Byrnes) | https://github.com/sbyrnes321/tmm | MIT | Coherent/incoherent TMM, absorption profile, tests | Optics units | Port algorithm + test cases |
| lib_jsl | https://github.com/jwkunz/lib_jsl | MIT | Pure-Rust propagation module (Friis, two-ray, Hata, P.676/838/840, radar eq.), book with check values | No terrain/diffraction/fading statistics | Directly comparable Rust API; cross-check tests |
| MATLAB Antenna Toolbox RF Propagation | https://www.mathworks.com/help/antenna/rf-propagation.html | Commercial | Site viewer, Longley–Rice, TIREM, SBR ray tracing, rain/gas/fog | Paid | Feature taxonomy |
| em.geosci / geosci-labs | https://github.com/geoscixyz/geosci-labs | Code MIT, text CC BY 4.0 | Widget-style EM apps, good pedagogy | Geophysics focus, Jupyter | Layout of "equation + sliders" apps |
| PhET Radio Waves | https://phet.colorado.edu/en/simulations/radio-waves | Sim file CC BY 4.0, sim source GPL-3, common code MIT | Accessible intro | Very basic | Style of guided questions |
| Poincaré Bench | https://github.com/viveksabarad0221/poincare-bench | MIT | Mueller-calculus chain on 3-D sphere | Three.js | Element arcs, DOP inside sphere |
| Adam Djellouli polarisation bench / Chris Collins polarisation | https://adamdjellouli.com/tools/polarization/ ; https://geekychris.github.io/tools/polarization/ | (unverified) | Explicit handedness conventions, Fresnel tab | — | Convention notes text |
| Ohmwork EM6 ionosphere lab | https://ohmwork.dev/learn/em6/ionosphere-lab | (unverified) | Closed-form checks (Chapman TEC, parabolic h′) | — | Test values |
| hforsten SAR back-projection | https://hforsten.com/sar-bp-sim.html | (unverified) | Step-by-step animated SAR | — | Exact staged visual pipeline |
| Online link-budget calculators (SatTools, aNOWysis, HawkLogic, satsig) | https://sunelliot.github.io/link-budget-calculator/ ; https://anowysis.com/analysis-tools/electrical/rf/link-budget/ ; https://hawklogicsystems.com/tools/comms-link-budget | various | Level diagrams, rain fade | Black boxes | Waterfall and preset ideas |
| radar-basics-sim | https://github.com/Kymopsis/radar-basics-sim | (unverified) | FMCW chapters with formula table | Python | Chapter structure |

## 5. Pitfalls

- **Two different "breakpoint" distances.** 4πh_t h_r/λ is where FSPL and the d⁻⁴ asymptote cross; 4h_t h_r/λ is the last maximum (Δφ = π). Label both; they differ by π (1698 m vs 540 m for 30 m/1.5 m/900 MHz). ns-2 even had an extra L factor in its crossover (ISI mailing list).
- **Fresnel-integral sign/argument conventions.** scipy's `fresnel` returns (S, C) in that order with πt²/2 argument; the knife-edge J(ν) uses the same normalisation. The P.526 approximation is valid only for ν > −0.78.
- **Branch of sqrt beyond θ_c and in lossy media.** Choose the root giving decay (Im k_z ≤ 0 for e^{−jkz}) or fields blow up; also the time convention (e^{jωt} engineering vs e^{−iωt} physics) flips signs of Im parts and handedness.
- **Handedness conventions** for circular polarisation are opposite between IEEE and Born & Wolf/Hecht; several web tools disagree. Pick IEEE (S3 > 0 = RHCP, viewed with wave receding) and print it on the widget. The receive antenna's polarisation is defined by time reversal (Ippolito).
- **Brewster angle exists only for TM (p)** with non-magnetic media; with μ ≠ 1 a TE Brewster angle appears. Microwave water (εr ≈ 81, lossy) gives a pseudo-Brewster minimum not a zero.
- **T is not |t|²**: needs the Re(n cosθ) ratio; with an absorbing incident medium R + T ≠ 1 is possible (Byrnes §4.4.1).
- **Two-ray Γ → −1 at grazing for both polarisations**, but V-pol has a deep dip near the pseudo-Brewster angle at moderate range; using Γ = −1 everywhere hides this.
- **Empirical models out of range**: Hata is 150–1500 MHz, d 1–20 km, h_b ≥ 30 m; COST-231 1500–2000 MHz. Grey-out or refuse outside (lib_jsl rejects). Never extrapolate to 5G mmWave.
- **dB bookkeeping**: dBi vs dBd (2.15 dB), dBic for CP (3 dB over LP), dBm vs dBW, "dB/K". Polarisation LP↔CP is exactly 3 dB.
- **Noise temperature references**: Noise figure uses T0 = 290 K; sky can be much colder, so −174 + NF is conservative (rfengineer). Radar range example differs by ~6 % depending on T assumption (100 vs 106 km) — show the convention.
- **Rician fade-margin tables on the web disagree** (SageAxe's table gives 13 dB at K = 0 dB vs 18.7 dB computed and Wayphase). Compute from the noncentral χ² instead of hardcoding; state whether the margin is relative to mean or median (Rayleigh median 1.6 dB below mean).
- **Jakes' original simulator is deterministic and non-stationary**; use randomised sum-of-sinusoids (Zheng–Xiao). GNU Radio's model had flaws (Bloessl). Test: exponential power pdf, J0 autocorrelation.
- **Plasma frequency constant**: 8.98 sqrt(N) Hz (N in m⁻³), not 9 in tests; also ω_p² = Ne²/(ε0 m) ≈ 3183 N (rad²/s²). Virtual-height integrand diverges at the reflection point — substitute z = h_r − s² (Ohmwork, quantsim) or results depend on grid.
- **Secant law/skip formulas assume a thin flat mirror**; for a curved earth MUF factor is limited (~3–4 for F2). Label "flat-earth approximation".
- **Faraday formula units**: ITU writes 2.36×10⁻¹⁴ B N_T/f² with f in GHz; SI form is 2.36×10⁴ with f in Hz. Mixing gives 10¹⁸ errors.
- **ITU data licensing**: P.676 line tables and P.452 maps are distributed by ITU; pycraf notes they are not free for commercial use. Recommendation text cannot be bundled; implement from tables but credit and check terms (unverified for an open-source educational app — ask/flag).
- **GPL contamination**: SPLAT!, pycraf, GNU Radio, PhET sim code are GPL; reading for ideas is fine, copying code into a non-GPL Rust crate is not. MIT/Apache/US-gov/CC0 sources (ITU-Rpy, tmm, ITM, voacapl mods, ionotrace, lib_jsl, Sionna) are safe to port with attribution.
- **Performance cliffs**: 2-D ambiguity function or coverage rasters recomputed every frame in immediate mode will stall on 2 cores — cache on parameter change, compute in a worker (wasm threads are not guaranteed; use chunked incremental computation across frames instead). Painter-drawn heat maps: upload as a texture (egui `ColorImage`) rather than drawing 65 k rects.
- **Log-scale plots with nulls**: two-ray and multipath nulls go to −∞ dB; clamp at a floor (e.g. −80 dB below peak) and sample densely near nulls or they alias away.
- **Far-field assumptions**: Friis and power-density exposure formulas need r > 2D²/λ (and > λ/2π for small antennas); RFID HF and WPT are near-field — say so in the UI.
- **UX**: always show the formula with live numbers substituted (students check homework); show units on every slider; provide "reset to textbook example".

## 6. Sources

- https://pysdr.org/content/link_budgets — link-budget structure, FSPL in dB, Hata form, ADS-B example values.
- https://github.com/777arc/PySDR — PySDR licence (CC BY-NC-SA 4.0).
- https://jwkunz.github.io/lib_jsl/book/em-waves/propagation.html — Rust propagation module, check values (92.4 dB, 1698 m, 126.4 dB, 5.59 m, radar table).
- https://github.com/jwkunz/lib_jsl — lib_jsl MIT licence, crate list.
- https://web.stanford.edu/class/ee359/pdfs/lecture2_handout.pdf — free-space, two-ray d⁻⁴, log-distance exponent model.
- https://en.wikipedia.org/wiki/Two-ray_ground-reflection_model — Γ(θ) for H/V, Δφ approximation, critical distance.
- https://www.isi.edu/websites/nsnam/archive/ns-users/webarch/2000/msg04473.html — crossover derivation and ns-2 bug.
- https://physics.it.com/electromagnetism/polarization-phenomena — Brewster 56.3°/53.1°.
- https://notes.mattogrady.com/courses/phys2055/brewster-angle.html — Brewster table incl. glass→air 33.7°.
- https://hsmuniversity.org/us/course/phys-382-electromagnetic-theory-ii/lesson-7-electromagnetic-waves-in-matter-reflection-refraction-and-the-fresnel — Fresnel code and printed Rs/Rp table, θ_c 41.81°.
- https://arxiv.org/abs/1603.02720 — Byrnes TMM derivation, T formula, absorbing-medium caveat.
- https://github.com/sbyrnes321/tmm and https://pypi.org/project/tmm/ — tmm MIT licence and features.
- https://ocw.mit.edu/courses/6-974-fundamentals-of-photonics-quantum-electronics-spring-2006/fafcb9e36b7749f4eeb099d666bdf70a_electr_wav_inter.pdf — evanescent depth, GH shift TE/TM.
- https://www.ime.unicamp.br/~deleo/Sissa/s98.pdf — Artmann formula, divergence at θ_c, multiple-bounce measurement.
- https://www.osti.gov/servlets/purl/1253355 — Artmann formula restated.
- https://www.waves.utoronto.ca/prof/svhum/ece422/notes/20c-ionosphere.pdf — plasma permittivity, 81N/f².
- https://faculty.nps.edu/jenn/EC3630/Ionosphere%28v1.6.5%29.pdf — critical frequency 9 sqrt(N).
- https://un.uobasrah.edu.iq/lectures/11843.pdf — secant law, skip distance flat/curved, worked examples.
- https://ohmwork.dev/learn/em6/ionosphere-lab — Chapman formula, virtual-height integration trick, Appleton–Hartree, check values.
- https://quantsim.ai/waves/m11/c11-1/sims/ionosphere/index.html — full-wave vs WKB ionosphere sim design.
- https://github.com/victoriyaforsythe/PyRayHF — O/X virtual height, stretched grid.
- https://github.com/andrewwetzel/raytracing — MIT Rust/WASM 3-D ionospheric ray tracer, PHaRLAP validation.
- https://github.com/n4hy/AutoNVIS — another Haselgrove/Chapman ray-tracing implementation (noted only).
- https://www.dst.defence.gov.au/our-technologies/pharlap-provision-high-frequency-raytracing-laboratory-propagation-studies and https://ccmc.gsfc.nasa.gov/models/PHaRLAP~4.7/ — PHaRLAP features, access terms.
- https://www.dst.defence.gov.au/sites/default/files/basic_pages/documents/PHaRLAP_acknowledgements.txt — PHaRLAP acknowledgement/IRI/P.372 bundling.
- https://github.com/jawatson/voacapl/blob/master/LICENSE and https://metadata.ftp-master.debian.org/changelogs/main/v/voacapl/voacapl_0.7.6-3_copyright — VOACAP licence status.
- https://hampulse.ca/notices — confirms VOACAP public-domain status in a Swift port.
- https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.526-16-202511-I!!PDF-E.pdf — knife-edge ν forms, J(ν) exact and approx.
- https://its.ntia.gov/publications/download/TR-26-580.pdf — Bullington/Epstein–Peterson/Deygout/Giovaneli algorithms and accuracy.
- https://rfdesign.wiki/fresnel-zones — J(0) = 6 dB statement.
- https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.838-3-200503-I!!PDF-E.pdf — rain k, α coefficients and table.
- https://ohmwork.dev/learn/em6/rain-attenuation and https://decibench.com/reference/itu-r-p838-rain-attenuation-coefficients — P.838 table copies (cross-check).
- https://github.com/inigodelportillo/ITU-Rpy, https://itu-rpy.readthedocs.io/en/latest/license.html, https://itu-rpy.readthedocs.io/en/latest/apidoc/models.html, https://itu-rpy.readthedocs.io/en/latest/apidoc/itu676.html?highlight=gaseous_attenuation_slant_path — ITU-Rpy scope, MIT licence, validation.
- http://github.com/bwinkel/pycraf/, https://bwinkel.github.io/pycraf/latest/pathprof/index.html, https://pypi.org/project/pycraf/ — pycraf features, GPL-3, ITU data terms, SRTM format.
- https://github.com/NTIA/itm and https://its.ntia.gov/software/itm — ITM scope, test CSVs.
- https://github.com/jmcmellen/splat, https://github.com/jmcmellen/splat/blob/master/docs/english/man/splat.man, https://github.com/jmcmellen/splat/blob/master/splat.cpp — SPLAT! GPL-2.
- https://www.ve2dbe.com/data.html, https://ve2dbe.com/, https://ve2dbe.com/rm.html — Radio Mobile specs/terms.
- https://nvlabs.github.io/sionna/rt/tutorials/Introduction.html, https://pypi.org/project/sionna-rt/, https://github.com/nvlabs/sionna-rt/, https://nvlabs.github.io/sionna/rt/api/radio_map_solvers.html — Sionna RT features, Apache-2.0, radio-map definitions.
- https://github.com/pylayers/pylayers, http://pylayers.github.io/pylayers/notebook/UserManual.html, https://pylayers.github.io/pylayers/ — PyLayers MIT, multi-wall model.
- https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.531-15-202308-S!!PDF-E.pdf and P.531-11 — Faraday rotation formula, TEC range, XPD.
- https://hdl.handle.net/2117/390394 — Appleton–Hartree and Faraday formula restated.
- https://www.ferzkopp.net/Personal/Thesis/node7.html — O/X modes, QL/QT approximations.
- https://doi.org/10.1071/ph640088, https://royalsocietypublishing.org/rsta/article-pdf/246/908/113/266424/rsta.1953.0011.pdf, https://www.jstage.jst.go.jp/article/eps1998/56/10/56_10_979/_pdf/-char/ja, https://hdl.handle.net/10413/4825 — whistler dispersion law and values.
- https://www.itu.int/dms_pub/itu-r/opb/hdb/R-HDB-54-2009-OAS-PDF-E.pdf, https://its.ntia.gov/publications/download/81-69_ocr-1.pdf, https://cdn.intechopen.com/pdfs/16079/InTech-Atmospheric_refraction_and_propagation_in_lower_troposphere.pdf, https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.834-9-201712-I!!PDF-E.pdf — k-factor, M units, ducting threshold, trapping angle.
- https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.372-8-200304-S!!PDF-E.pdf, https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.372-14-201908-S!!PDF-E.pdf, https://www.itu.int/rec/R-REC-P.372-17-202408-I — sky noise formulas and worked example.
- http://ael.cbnu.ac.kr/lectures/undergraduate/mw-2/%EA%B0%95%EC%9D%98%EC%9E%90%EB%A3%8C/microwave_system/pozar-ch14.pdf — antenna noise temperature, G/T.
- http://www.g4ztr.co.uk/app/download/13284489/RaCcom_Feb14+EME+part+1.pdf, https://www.ntms.org/files/Feb2022/W5LUA_EME_Presentation_Feb5_2022.pdf, https://www.sm2cew.com/Moonbouncers/Orebro2019/EME%20Measurements%20and%20EMECalc_updated.pdf, https://dxradar.com/blog/eme-moonbounce — EME path loss, libration, Faraday.
- http://hamsci.org/sites/default/files/article/Workshop_2026/Meteor_Scatter_Science_Behind_the_Pings_HamSCI_conference_RevB.pdf, https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.843-1-199708-I!!PDF-E.pdf, https://www.imo.net/observations/methods/radio-observation/reflection/, https://hamradio.engineering/meteor-trails/ — meteor scatter physics.
- https://ietresearch.onlinelibrary.wiley.com/doi/10.1049/iet-map.2018.5421, https://trepo.tuni.fi/handle/10024/205104, https://descanso.jpl.nasa.gov/propagation/1082/1082ch4.pdf, http://d2xunoxnk3vwmv.cloudfront.net/uploads/AD0637134.pdf — polarisation mismatch formula and cases.
- https://adamdjellouli.com/tools/polarization/, https://geekychris.github.io/tools/polarization/, https://github.com/bdsmith147/polariviz, https://github.com/viveksabarad0221/poincare-bench, https://mustafa.sh/tools/poincare-sphere-visualizer, https://www.polytopo.eu/index.php/scientific-resources/interactive-simulations/polarisation-topology/poincare-sphere — existing Poincaré tools, conventions.
- https://www.winlab.rutgers.edu/~andrej/research/docs/cost231/ch4.pdf, https://www.ee.bilkent.edu.tr/~microwave/programs/wireless/prop/CostHata.htm, https://www.winlab.rutgers.edu/~narayan/Course/Wless/Lectures1/lect3.pdf — Hata and COST-231 equations and ranges.
- https://propagation.ece.gatech.edu/ECE6390/notes/ASD5.pdf, https://telecomcalculators.com/calculators/satellite-ntn/satellite-look-angles/, http://www.yorku.ca/bartel/3250/f21/phys3250_2_orbit.pdf — look angles, worked example, Doppler.
- https://github.com/aklofas/purple-gnss/blob/master/docs/fundamentals/02-the-signal.md, https://www.ieee.li/pdf/viewgraphs/gnss_fundamentals.pdf, https://www.analog.com/en/resources/design-notes/designing-a-lowcost-lowcomponentcount-gps-receiver.html, https://rfengineer.net/rf-design-applications/gnss-front-end-design/ — GPS signal parameters, C/N0.
- https://people.ece.uw.edu/nikitin_pavel/papers/JRFID_2024.pdf, https://cdn.intechopen.com/pdfs/14417/intech-operating_range_evaluation_of_rfid_systems.pdf, https://api.intechopen.com/chapter/pdf-download/57275.pdf, http://labs.ece.uw.edu/funlab/Publications/2011/rfid_final.pdf — RFID forward/backscatter range equations.
- https://www.jstage.jst.go.jp/article/transele/E101.C/10/E101.C_719/_pdf, https://doi.org/10.1109/imws.2012.6215770, https://pmc.ncbi.nlm.nih.gov/articles/PMC9371050/ — WPT kQ efficiency formula.
- https://www.ecfr.gov/current/title-47/chapter-I/subchapter-A/part-1/subpart-I/section-1.1310, https://www.law.cornell.edu/cfr/text/47/1.1310, https://www.federalregister.gov/documents/2020/04/01/2020-02745/human-exposure-to-radiofrequency-electromagnetic-fields-and-reassessment-of-fcc-radiofrequency, https://www.icnirp.org/cms/upload/publications/ICNIRPrfgdl2020.pdf — exposure limits.
- https://hforsten.com/sar-bp-sim.html, https://www.mathworks.com/matlabcentral/mlc-downloads/downloads/e054fc4c-5855-4fa9-a548-34e37d16d2a4/1739228744/previews/Ch.06%20Stripmap%20SAR/html/stripmap_BP.html, https://algorithm.tamnd.com/sar-backprojection/, https://radarsimx.com/2026/06/30/pulse-radar-sar-imaging/ — SAR back-projection pipeline and resolution formulas.
- https://joebarbere.github.io/jansky/notebooks/29_virgo_pictor/, https://joebarbere.github.io/jansky/notebooks/06_hydrogen_line/, https://radio-science-institute.eu/radio_astronomy/continuum_observations/radiometer_equation_detectability.html, https://www.pictortelescope.com/Observing_the_radio_sky_with_PICTOR.pdf — radiometer equation, HI line, PICTOR.
- https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.368-7-199203-S!!PDF-E.pdf, https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.368-10-202208-I!!PDF-E.pdf, https://www.itu.int/dms_pub/itu-r/opb/hdb/R-HDB-59-2014-PDF-E.pdf, https://github.com/space-physics/grwave — ground wave theory and GRWAVE.
- https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.617-5-201908-S!!PDF-E.pdf, https://www.itu.int/dms_pubrec/itu-r/rec/p/R-REC-P.617-4-201712-S!!PDF-E.pdf, https://www.mike-willis.com/Tutorial/troposcatter.htm — troposcatter method and example.
- https://www.mathworks.com/help/antenna/rf-propagation.html, https://www.mathworks.com/help/antenna/ref/propagationmodel.html, https://www.mathworks.com/help/antenna/ref/txsite.coverage.html — MATLAB RF propagation feature set.
- https://www.eetimes.com/rf-basics-multipath/, https://wayphase.com/insights/fade-margin-rayleigh-rician/, https://sageaxe.com/blog/multipath-fading-rayleigh-rician — fade margins (SageAxe table found inconsistent).
- https://www.lehigh.edu/~xiaoc/Pub/Zheng_Xiao_TCOM.pdf, https://doi.org/10.1109/vetec.1998.683675, https://doi.org/10.1109/vetecs.2008.113, https://doi.org/10.1109/25.661052 — sum-of-sinusoids fading simulators, LCR/AFD.
- https://www.gnuradio.org/doc/doxygen/page_channels.html, https://www.gnuradio.org/doc/doxygen/classgr_1_1channels_1_1fading__model.html, https://www.bastibl.net/validating-fading/ — GNU Radio fading blocks and validation.
- https://www.mathworks.com/help/phased/ug/waveform-analysis-using-the-ambiguity-function.html, https://github.com/yuanhao-cui/Awesome-Integrated-Sensing-and-Communications/blob/main/code/baselines/ofdm_ambiguity_function/README.md, https://github.com/tooringanalytics/pyambiguity, https://disassemble-channel.com/ambiguity-function/ — ambiguity function definitions, LFM closed form.
- https://github.com/Kymopsis/radar-basics-sim, https://wayphase.com/insights/fmcw-radar-simulation-python-point-targets/, https://wangzhaoze.github.io/pyradar/tutorials/fmcw.html, https://github.com/lkk688/AIsensing/blob/main/AIRadar/AIradar_dataset.py — FMCW formulas and check table.
- https://engineering.purdue.edu/~mrb/resources/AltLectureF/Session_4.pdf, https://www.ll.mit.edu/sites/default/files/outreach/doc/2018-07/lecture%204.pdf, https://ece.wpi.edu/radarcourse/Radar%202010%20PDFs/Radar%202009%20A_7%20Radar%20Cross%20Section%201.pdf — radar equation derivation, RCS regions, plate RCS.
- https://www.microwavejournal.com/articles/24227-efficient-design-and-analysis-of-airborne-radomes, https://jtec.utem.edu.my/jtec/article/view/3361, https://doi.org/10.1109/access.2020.2970544, https://digital-library.theiet.org/doi/pdf/10.1049/iet-map.2016.0041?download=true — radome wall formulas.
- https://github.com/geoscixyz/geosci-labs, https://github.com/geoscixyz/em-apps, https://em.geosci.xyz/apps.html, https://em.geosci.xyz/content/introduction/introduction_about.html — em.geosci apps and licences.
- https://phet.colorado.edu/en/simulations/radio-waves, https://phet-dev.colorado.edu/license.html, https://openbooks.lib.msu.edu/collegephysics2/chapter/production-of-electromagnetic-waves-2/ — PhET radio waves and licensing.
- https://sunelliot.github.io/link-budget-calculator/, https://anowysis.com/analysis-tools/electrical/rf/link-budget/, https://hawklogicsystems.com/tools/comms-link-budget, https://www.satsig.net/linkbugt.htm, https://www.getzenquery.com/tools/link-budget-calculator/ — online link-budget tools and waterfall UX.
