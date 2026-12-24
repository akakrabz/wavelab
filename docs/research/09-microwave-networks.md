# 09 — Microwave circuits and network tools growing out of the Smith chart and line tabs

Research method: Exa web search (36 searches) and Exa fetch; no fallback to WebSearch was needed. About 30 sources were
read in depth (full page or long extract): Pozar 4th ed. ch. 5 and 8 text, Stiles/KU handouts, Steer's LibreTexts chapters,
Orfanidis ch. 11, Rytting VNA notes, NPL MAT 58, TI's Bergeron note, the Touchstone 2.0 spec, scikit-rf docs, Qucs source,
QuickSmith and SmithChart.Online READMEs, and others listed at the end. Numbers marked "(unverified)" were not confirmed
in a source.

## 1. Summary

The Smith chart and transmission-line tabs already contain the core maths (Γ, Z transform along a line, bounce diagrams).
Almost all of microwave-circuit teaching is that same maths reused: ABCD cascades, bilinear maps of the Γ-plane, and
small-reflection sums. So the cheapest, highest-value additions are (a) a ladder/cascade engine (lumped parts, lines, stubs,
2-ports) with frequency-sweep loci drawn on the existing chart, (b) synthesis panels that output Pozar-checkable designs
(L-sections with forbidden regions, binomial/Chebyshev transformers, tapers, stub filters via Richards/Kuroda), (c) an
S-parameter/2-port lab (conversions, Mason's rule, stability/gain/noise circles, Touchstone viewer), and (d) transient
extensions of the bounce-diagram engine (multi-junction lattices, reactive/nonlinear loads, Bergeron, TDR layer peeling,
coupled-line crosstalk). Everything here is closed-form or a few hundred complex 2×2 multiplies per frequency point,
so it runs in real time in wasm on one core.

## 2. Feature ideas, ranked

Ranking = teaching value per unit effort. All "real time" claims assume ≤ 2,000 frequency points × ≤ 50 cascaded
elements, i.e. ≤ 10^5 complex 2×2 products per frame, trivial in wasm.

### DO NEXT (top 8)

#### 1. Ladder/cascade engine with element arcs and frequency-sweep locus
- *User sees/does*: a horizontal ladder strip under the Smith chart; drag in series/shunt R, L, C, line, open/short stub,
  transformer, ideal 2-port. Each element draws its own coloured arc on the chart from the previous node to the next;
  a "sweep" toggle draws the locus Γin(f) over a band, with markers at f_lo, f0, f_hi and a VSWR-circle readout of usable
  bandwidth. Dragging a node along its arc solves backwards for the component value (as QuickSmith does).
- *Physics/math*: cascade ABCD matrices: series Z → [[1,Z],[0,1]]; shunt Y → [[1,0],[Y,1]]; line (Z0,βl) →
  [[cos βl, jZ0 sin βl],[j sin βl / Z0, cos βl]]; Zin = (A ZL + B)/(C ZL + D). Series element moves along constant-r
  circle (series L clockwise, series C counter-clockwise); shunt along constant-g circle (shunt C clockwise, shunt L
  counter-clockwise). Arc for an element: sample its value from 0 to final (or line length 0 to l) and plot Γ.
- *Algorithm*: O(N_elements × N_freq) complex ops. Drag-to-value: for series X, intersect pointer with the constant-r circle
  and solve X = x_ptr − x_prev; for shunt, same in admittance. Real time.
- *Effort*: M.
- *Check values*: series-L/shunt-C L-section from Pozar Ex. 5.1 style (any load); QuickSmith's engine "cascades as ABCD
  matrices, so a lumped part, a stub and a transmission line share one code path"; λ/4 line of Z0=70.7 Ω on 100 Ω gives
  Zin = 50 Ω.
- *Sources*: QuickSmith-Web README; SimSmith Pacificon talks (ae6ty.com); Poole Lecture 9.

#### 2. Immittance overlay, constant-Q arcs, and L/Pi/T synthesis with forbidden regions
- *User sees/does*: toggle Z grid, Y grid (rotated 180°), both; add constant-Q contours (arcs through ±1 where
  |x|/r = Q). Pick a load: the chart shades the forbidden region for each of the 8 L-network topologies; "Auto-match"
  lists all valid 2-element solutions with component values at f0, loaded Q, and VSWR<2 bandwidth; asking for a Q gives
  Pi and T.
- *Physics/math*: Pozar 5.1. For zL inside the 1+jx circle (RL > Z0, shunt element at load):
  B = [XL ± sqrt(RL/Z0) sqrt(RL² + XL² − Z0 RL)] / (RL² + XL²); X = 1/B + XL Z0/RL − Z0/(B RL).
  For RL < Z0 (series element at load): X = ± sqrt(RL(Z0 − RL)) − XL; B = ± sqrt((Z0 − RL)/RL)/Z0.
  Constant-Q circle in Γ-plane: centre (0, ∓1/Q), radius sqrt(1 + 1/Q²). Node Q of an L-section = sqrt(R_high/R_low − 1).
  Pi/T: virtual resistance R_v = R_high/(Q²+1) (Pi) or R_low(Q²+1) (T), then two back-to-back L-sections.
  Forbidden regions (Poole): e.g. type 1a (series C at source, shunt L at load) can only match capacitive loads outside the
  unit-g circle or inductive loads inside the unit-r circle; LL and CC types only match loads outside both unit circles.
- *Algorithm*: closed form; shading by testing each pixel/grid cell with the realisability conditions (sign of square-root
  arguments and sign of resulting reactances). Precompute an alpha mask per topology when load changes. Real time.
- *Effort*: S–M.
- *Check values*: K6JCA: for ZL = 20 + j40 Ω → 50 Ω, exactly four of the eight L-networks work; LpLs, CpLs, LsLp and CsLp
  cannot. Parallel-series form requires RL ≤ Z0; series-parallel requires GL ≤ 1/Z0.
- *Sources*: Poole Lecture 9; K6JCA blog; Pozar 2nd ed. 5.1; Utah ECE5320 L14 (eight overlays).

#### 3. Multi-section quarter-wave transformers (binomial and Chebyshev) with |Γ(f)| plot
- *User sees/does*: choose Z0, ZL, N (1–6), response (binomial / Chebyshev with Γm). Panel shows section impedances
  (approximate and exact), physical layout strip with widths scaled to Z, |Γ| vs f/f0 for N = 1..N overlaid, and the
  Smith-chart locus that curls tighter around the centre as N grows.
- *Physics/math*: small-reflection sum Γ(θ) = Γ0 + Γ1 e^{−2jθ} + … + ΓN e^{−2jNθ}, θ = βl.
  Binomial: A = 2^{−N}(ZL−Z0)/(ZL+Z0); Γn = A C(N,n); ln(Z_{n+1}/Z_n) ≈ 2^{−N} C(N,n) ln(ZL/Z0);
  Δf/f0 = 2 − (4/π) arccos[½ (Γm/|A|)^{1/N}].
  Chebyshev: Γ(θ) = A e^{−jNθ} T_N(sec θm cos θ), A = Γm; sec θm = cosh[(1/N) arccosh(ln(ZL/Z0)/(2Γm))];
  Δf/f0 = 2 − 4θm/π; T_N via recurrence T_n = 2x T_{n−1} − T_{n−2}.
  Exact design: cascade ABCD of the sections and solve Zn numerically (Newton or Nelder–Mead on the passband
  error) — this reproduces Pozar Tables 5.1/5.2.
- *Algorithm*: closed form plus exact cascade for the plot (N × 500 points). Exact table reproduction: small nonlinear
  solve (≤ 6 unknowns), < 1 ms.
- *Effort*: S (approx) / M (exact solver).
- *Check values*: Pozar Ex. 5.6 (N=3 binomial, ZL=50, Z0=100, Γm=0.05): A = −0.0433, Z1 = 91.7, Z2 = 70.7, Z3 = 54.5 Ω,
  BW 70 %. Pozar Table 5.1 binomial, ZL/Z0 = 2, N = 3: 1.0907, 1.4142, 1.8337. Pozar Ex. 5.7 (N=3 Chebyshev,
  100 Ω load, 50 Ω line, Γm=0.05): sec θm = 1.408, θm = 44.7°, Γ0 = 0.0698, Γ1 = 0.1037, Z = 57.5, 70.7, 87.0 Ω
  (exact 57.37, 70.71, 87.15), BW 101 %. Table 5.2, N=2, Γm=0.05, ZL/Z0=2: 1.2193, 1.6402.
- *Sources*: Pozar 4th ed. §5.5–5.7 (cchgeu.ru PDF); NTU note4; peeterjoot ECE1236 lecture 7; OTX calculator.

#### 4. S-parameter / 2-port lab: conversions, cascading, de-embedding, Mason's rule animated
- *User sees/does*: a 2-port card holding S, Z, Y, ABCD, T and h views of the same network (edit any one, others update);
  cascade two cards; "de-embed" a known fixture. A signal-flow-graph panel draws nodes a1,b1,a2,b2,bS with branches; the
  user clicks "Mason": paths light up one by one, first-order loops pulse, non-touching pairs highlight, and the
  numerator/denominator assemble term by term into Γin or GT.
- *Physics/math*: Γin = S11 + S12 S21 ΓL/(1 − S22 ΓL); Γout = S22 + S12 S21 ΓS/(1 − S11 ΓS).
  Mason: T = Σ_k P_k Δ_k / Δ, Δ = 1 − ΣL(1) + ΣL(2) − …; for a sourced and loaded 2-port,
  b2/bS = S21 / [(1 − ΓS S11)(1 − S22 ΓL) − S21 S12 ΓS ΓL]. Cascade via T-parameters (T_total = T1 T2) or ABCD;
  de-embed = T1^{-1} T_meas. Standard S↔Z: Z = Z0 (I + S)(I − S)^{-1}.
- *Algorithm*: graph enumeration of simple paths/loops (Johnson's algorithm) for graphs ≤ 12 nodes; brute force fine.
  Real time.
- *Effort*: M.
- *Check values*: Poole Lecture 6 eq. (53)/(54) above; reciprocal → S symmetric; lossless → S†S = I; ideal thru cascaded
  with its inverse gives identity (scikit-rf `line.inv ** delayshort == short`).
- *Sources*: Poole Lecture 6; Berkeley EE242 lecture 5; UIUC ECE 457 HW6 solutions; scikit-rf Networks tutorial.

#### 5. Multi-junction lattice diagrams with reactive and nonlinear loads (bounce-diagram v2)
- *User sees/does*: build a chain of line segments (Z_i, τ_i) with resistive, capacitive, inductive, diode or CMOS-input
  terminations and mid-line taps; watch the lattice diagram with every junction, and V(t) at any probe. A "Bergeron" view
  plots the driver and receiver I–V curves with ±Z0 load lines zig-zagging between them.
- *Physics/math*: at each junction, Γ_ij = (Zj − Zi)/(Zj + Zi), T_ij = 1 + Γ_ij. For reactive/nonlinear loads use the
  method of characteristics: at the load, V + Z0 I = 2V⁺(t − τ) (incident wave), solved with the load's ODE or I–V curve
  each step. Bergeron: forward-wave invariant v − Z0 i = const along x − vt, reflected v + Z0 i = const; intersections
  with driver/receiver characteristics give the voltages at t = 0, τ, 2τ, …
- *Algorithm*: Branin/characteristic delay-line model (each line = two delay buffers), exactly what Falstad's TransLineElm
  does (circular buffers voltageL/voltageR, length capped). Time step = gcd of delays or interpolate. Nonlinear load:
  1-D Newton per step. Real time for ≤ 20 segments × 10^4 steps.
- *Effort*: M.
- *Check values*: TI SDYA014: AS-TTL line, 3 m, Z0 = 50 Ω: driver high output ≈ 3.5 V open circuit with ≈30 Ω source;
  low-to-high step at line start ≈ 2.5 V, far end nearly doubles; high-to-low undershoot clamped by Schottky diode.
  Linear check: RC load, step V0, matched source: V_L(t) = V0(1 − e^{−t/(Z0 C)}) after arrival.
- *Sources*: TI SDYA014 (Bergeron); Wikipedia Bergeron diagram; Renesas HD74HC app note; Falstad circuitjs1 (DeepWiki).

#### 6. Stability, gain and noise circles (amplifier design flow)
- *User sees/does*: load a transistor's S-parameters (built-in examples or .s2p); chart shows input/output stability circles
  with the unstable side hatched, K, Δ, μ, μ′ readouts, MAG/MSG; drag ΓS and ΓL and watch GT, Gs, G0, GL bars, plus
  constant-gain and constant-NF circles. Option: unilateral figure of merit U.
- *Physics/math*: Δ = S11 S22 − S12 S21; output stability circle C_L = (S22 − Δ S11*)*/(|S22|² − |Δ|²),
  r_L = |S12 S21/(|S22|² − |Δ|²)|; input circle likewise with 1↔2. K = (1 − |S11|² − |S22|² + |Δ|²)/(2|S12 S21|);
  μ = (1 − |S11|²)/(|S22 − Δ S11*| + |S12 S21|) > 1 is necessary and sufficient. Unilateral gain circles:
  C = g S11*/(1 − |S11|²(1 − g)), r = sqrt(1 − g)(1 − |S11|²)/(1 − |S11|²(1 − g)). Noise:
  F = Fmin + (4 rN |ΓS − Γopt|²)/((1 − |ΓS|²)|1 + Γopt|²); N = (F − Fmin)|1 + Γopt|²/(4 rN);
  C_F = Γopt/(N + 1), R_F = sqrt(N(N + 1 − |Γopt|²))/(N + 1).
  GT = |S21|²(1 − |ΓS|²)(1 − |ΓL|²)/|(1 − S11 ΓS)(1 − S22 ΓL) − S12 S21 ΓS ΓL|².
- *Algorithm*: closed form; circles are 64-segment polylines. Real time.
- *Effort*: M.
- *Check values*: μ is the distance from chart centre to the nearest unstable point (Steer); if S12 = 0, unconditional
  stability ⇔ |S11| < 1 and |S22| < 1. Use Pozar Ex. 12.x device data for numbers (unverified here; take from the book).
- *Sources*: Steer LibreTexts 2.6; Poole Lecture 13; UC EE711 notes; Berkeley EE242 lecture 6.

#### 7. Double- and triple-stub tuners with the rotated-circle construction and forbidden zone
- *User sees/does*: set stub spacing d (λ/8, 3λ/8, λ/4, …); chart shows the g = 1 circle, its copy rotated by d toward
  the load, the forbidden disc g > 1/sin²βd shaded, and the two solutions animated. Load inside the zone → slider to add a
  line length l_x before stub 1 and watch the point slide out; triple-stub mode shows which pair (1+2 or 2+3) to use.
- *Physics/math*: with t = tan βd: b1 = −bL + [1 ± sqrt((1 + t²) gL − gL² t²)]/t;
  b2 = [± sqrt(gL(1 + t²) − gL² t²) + gL]/(gL t); stub lengths from b = −cot βl (short) or tan βl (open).
  Matchable iff 0 ≤ gL ≤ (1 + t²)/t² = 1/sin² βd.
- *Algorithm*: closed form. Real time.
- *Effort*: S.
- *Check values*: d = λ/8 → forbidden g > 2; d = 3λ/8 → also g > 2 (Zahn: "Only loads with normalized admittances whose
  real part is less than 2 can be matched" at 3λ/8). OSTI report: same limit for 3/8-λ spacing.
- *Sources*: Poole Lecture 10; Zahn LibreTexts 8.5; OSTI 4742475; IMPI high-power matching slides (triple stub).

#### 8. Bode–Fano limit panel next to any matching design
- *User sees/does*: for the current load (fit as parallel RC, series RC, parallel RL or series RL at f0), the panel shows
  the bound ∫ ln(1/|Γ|) dω and draws the "best possible" brick-wall |Γ| for the chosen bandwidth beside the achieved
  |Γ(f)| of the user's network; shaded area under ln(1/|Γ|) fills a "budget bar".
- *Physics/math*: parallel RC: ∫₀^∞ ln(1/|Γ(ω)|) dω ≤ π/(RC). Brick wall: Δω ln(1/Γm) ≤ π/(RC).
  Series RC: ∫ ω^{−2} ln(1/|Γ|) dω ≤ πRC. Parallel RL: ∫ ω^{−2} ln(1/|Γ|) dω ≤ πL/R. Series RL: ∫ ln(1/|Γ|) dω ≤ πR/L.
  Q form: (BW/ω0) ln(1/Γavg) ≤ π/Q.
- *Algorithm*: numerical integral of the user's |Γ| (trapezoid over the sweep; extend with |Γ| → 1 outside). S.
- *Effort*: S.
- *Check values*: R = 50 Ω, C = 1 pF: π/RC = 6.28×10¹⁰ rad/s; for Γm = 0.1, Δf ≤ 4.34 GHz (computed from the formula).
  A purely resistive load (Q = 0) can be matched at all frequencies (Steer).
- *Sources*: Steer LibreTexts 7.2; Neininger et al. TMTT 2021; Obermüller TU Wien thesis (derivation).

---------------------------------------------------------------------------------------------------------------------

### LATER

#### 9. Tapered lines: exponential, triangular, Klopfenstein
- *User sees/does*: Z(z) profile plot, |Γ| vs βL for the three tapers side by side, slider for length; the Klopfenstein
  panel takes Γm and shows its equal-ripple passband starting at βL = A.
- *Physics/math*: Γ = ½ ∫ e^{−2jβz} d(ln Z/Z0)/dz dz. Exponential: Γ = ½ ln(ZL/Z0) e^{−jβL} sin(βL)/(βL), first null βL = π.
  Triangular: Γ = ½ ln(ZL/Z0) e^{−jβL} [sin(βL/2)/(βL/2)]², first null βL = 2π. Klopfenstein:
  ln Z = ½ ln(Z0 ZL) + (Γ0/cosh A) A² φ(2z/L − 1, A), φ(x, A) = ∫₀^x I1(A sqrt(1 − y²))/(A sqrt(1 − y²)) dy,
  Γ = Γ0 e^{−jβL} cos(sqrt((βL)² − A²))/cosh A for βL > A, Γm = Γ0/cosh A, Γ0 ≈ ½ ln(ZL/Z0).
  φ series (Steer): a0 = 1, a_k = A²/(4k(k+1)) a_{k−1}; b0 = w/2, b_k = [½ w (1 − w²)^k + 2k b_{k−1}]/(2k + 1); 20 terms.
- *Algorithm*: series sum; "exact" |Γ| by cascading 200 short sections (also teaches small-reflection error). Real time.
- *Effort*: S.
- *Check values*: Eleftheriades/Joot Ex. 1.1 (50 Ω load, 100 Ω line, Γm = 0.02): ln(ZL/Z0)/2 = 0.346, A = 3.543, passband
  βL > 1.13π. Klopfenstein mid-point Z = sqrt(Z_S Z_L). Klopfenstein has steps at both ends (U-terms).
- *Sources*: peeterjoot ECE1236 lecture 8; Steer LibreTexts 7.5; PIER C 27; Klopfenstein 1956 (DOI).

#### 10. Filter designer: insertion-loss method → lumped → Richards/Kuroda → stepped-impedance
- *User sees/does*: pick Butterworth / Chebyshev (ripple) / (later) elliptic, order, cutoff, Z0; see g-values, LC ladder,
  |S21| and group delay; one click converts to stubs (Richards, λ/8 at fc) and applies Kuroda step by step with each
  identity animated; another click gives a stepped-impedance (Zhigh/Zlow) version; overlay all three responses to show
  periodicity at 4fc for Richards and the poorer skirt of stepped-impedance.
- *Physics/math*: Butterworth g_k = 2 sin((2k − 1)π/2N), g_{N+1} = 1. Chebyshev: β = ln(coth(L_r/17.37)), γ = sinh(β/2N),
  a_k = sin((2k − 1)π/2N), b_k = γ² + sin²(kπ/N), g1 = 2a1/γ, g_k = 4a_{k−1}a_k/(b_{k−1}g_{k−1}),
  g_{N+1} = 1 (N odd) or coth²(β/4) (N even). Scaling: L = Z0 g/ωc, C = g/(Z0 ωc). Richards: Ω = tan βl; L → short stub
  Z = gZ0, C → open stub Z = Z0/g. Kuroda: n² = 1 + Z2/Z1 (four identities). Stepped impedance: βl = g Z0/Zh (L),
  βl = g Zl/Z0 (C).
- *Algorithm*: closed form + ABCD sweep. Elliptic needs Jacobi elliptic functions (Darlington/Orchard) — M.
- *Effort*: M (Butterworth/Chebyshev + Kuroda), +M for elliptic.
- *Check values*: Butterworth N=3: 1, 2, 1; N=5: 0.618, 1.618, 2.000. Chebyshev 0.5 dB N=3: 1.5963, 1.0967, 1.5963;
  N=2: 1.4029, 0.7071, g3 = 1.9841. 3 dB N=3: 3.3487, 0.7117, 3.3487. (A table copy in one lecture lists 0.5 dB N=2,
  g2 = 1.7071 — a typo; the correct value is 0.7071.) Kuroda example (rfengineer.net): 0.5 dB N=3 at 4 GHz →
  81.3 Ω end stubs, 129.8 Ω unit elements, 45.6 Ω centre stub; notch at 8 GHz, passband returns at 16 GHz. Pozar's 3 dB
  N=3 example: n² = 1 + 1/3.3487 = 1.299.
- *Sources*: Stanford EE133 cookbook; RF Cafe tables; AAVICO calculator (Matthaei–Young–Jones formulas); Rayas-Sánchez
  slides; Pisa (Rome) L08; Iasi lecture 11; rfengineer.net.

#### 11. Power dividers and hybrids as live 3/4-port models with even/odd decomposition
- *User sees/does*: Wilkinson (equal/unequal), resistive splitter, branch-line, rat-race; animated phasors at each port; a
  button splits the excitation into even and odd modes and shows the two half-circuits (open vs short at the symmetry
  plane), then superposes. Sweep frequency to see isolation/return-loss bandwidth.
- *Physics/math*: Wilkinson (equal): λ/4 arms Z = √2 Z0, resistor 2Z0; S = (−j/√2)[[0,1,1],[1,0,0],[1,0,0]]. Unequal
  K² = P3/P2: Z03 = Z0 sqrt((1 + K²)/K³), Z02 = K² Z03, R = Z0(K + 1/K) (from Pozar 7.3 as recalled; the empossible slide 17 extract was garbled, so verify before testing). Branch-line:
  series arms Z0/√2, shunt arms Z0; S = (−1/√2)[[0,j,1,0],[j,0,0,1],[1,0,0,j],[0,1,j,0]]. Rat-race: ring √2 Z0,
  circumference 1.5λ; S = (−j/√2)[[0,1,1,0],[1,0,0,−1],[1,0,0,1],[0,−1,1,0]] (Pozar numbering; Wikipedia uses a different
  port order). Exact response: nodal analysis of the line network at each frequency (each line = 2×2 Y block).
- *Algorithm*: assemble N-node Y matrix (≤ 8 nodes), solve per frequency. Real time.
- *Effort*: M.
- *Check values*: Wilkinson 50 Ω: 70.7 Ω, 100 Ω, S21 = S31 = −j/√2, S23 = 0. Branch-line 50 Ω: 35.4 Ω series arms.
  6 dB branch-line: Z_series = Z0/sqrt(1 + C²) = 44.7 Ω, Z_shunt = Z0/C = 100 Ω (C = 0.5; RF Essentials page, unverified
  against Pozar). Lossless 4-port: S unitary.
- *Sources*: Stiles 7.3 and 7.8; empossible lecture 7f; JBNU ch. 7; Utah L23; UH notes 21; Steer 5.9; Wikipedia rat-race.

#### 12. Coupled lines: even/odd modes, couplers, crosstalk
- *User sees/does*: two parallel lines; drag spacing (or Lm/L, Cm/C sliders); see Z0e, Z0o, coupling C = (Z0e − Z0o)/
  (Z0e + Z0o); time view drives line 1 with a step and shows NEXT (a flat pulse lasting 2T) and FEXT (a derivative spike)
  on line 2; a "homogeneous medium" toggle makes FEXT vanish (stripline) and an "air above" toggle makes it negative
  (microstrip).
- *Physics/math*: modes: Z± = sqrt((L0 ± Lm)/(C0 ∓ Cm)), v± = 1/sqrt((L0 ± Lm)(C0 ∓ Cm)). Weak coupling:
  V2(0,t) = Kb[V(t) − V(t − 2T)], Kb = ¼(Cm/C + Lm/L); V2(l,t) = Kf dV(t − T)/dt, Kf = −(T/2)(Lm/L − Cm/C) (sign conventions
  differ). Exact: superpose even/odd bounce series (Orfanidis 11.2.5). Zdiff = 2Zo, Zcomm = Ze/2.
- *Algorithm*: two decoupled lines in modal domain (reuse bounce engine twice), transform back. Real time.
- *Effort*: M.
- *Check values*: homogeneous dielectric ⇒ Lm/L0 = Cm/C0 ⇒ Kf = 0 (Orfanidis eq. 11.1.35). Near-end pulse saturates when
  coupled length ≥ v tr/2 (Ohmwork).
- *Sources*: Orfanidis ch. 11; Simberian crosstalk app note; Polar AP8164; Signal Integrity Journal; Ohmwork C10.

#### 13. Planar line calculator with dispersion (microstrip, stripline, CPW, coupled/differential)
- *User sees/does*: cross-section drawing with field sketch; W, h, t, εr, tanδ, σ sliders; outputs Z0, εeff(f), α_c, α_d;
  synthesis (W for target Z0); dispersion plot εeff(f); "use this line" pushes Z0, εeff into the ladder engine.
- *Physics/math*: microstrip: Hammerstad–Jensen quasi-static Z0 and εeff (better than 0.2 % for εeff), thickness via
  equivalent width, Kirschning–Jansen εeff(f) (better than 0.6 %, lowest deviation in Atwater's comparison) and
  Jansen–Kirschning Z0(f). CPW: k0 = S/(S + 2W), k1 = sinh(πS/4h)/sinh(π(S + 2W)/4h),
  εeff = 1 + (εr − 1)/2 · K(k1)/K(k1′) · K(k0′)/K(k0), Z0 = 30π/sqrt(εeff) · K(k0′)/K(k0); conductor-backed variant with
  tanh. K(k) via AGM (Qucs `ellipk`) or Hilberg's K/K′ approximation (≈2 ppm). Stripline: Cohn's elliptic form.
- *Algorithm*: closed form; port formulas from Qucs/KiCad source (GPL — re-derive from the papers, do not copy code).
  Real time.
- *Effort*: M.
- *Check values*: CPW in air: εeff = 1 exactly. Microstrip FR-4 (εr = 4.4, h = 1.6 mm) 50 Ω needs W ≈ 3.0 mm (unverified;
  compare against Qucs/KiCad calculators in a test). Wheeler formula has an impedance step at W/h = 1 (Qucs doc).
- *Sources*: Qucs technical docs node75 and node86; Qucs cpwline.cpp; KiCad coplanar.cpp; Hammerstad & Jensen 1980;
  Kirschning & Jansen 1982; Atwater 1988; docs.rs `ems` CPW port.

#### 14. Lossy and dispersive lines: RLGC, skin effect, distortionless (Heaviside) line
- *User sees/does*: RLGC sliders (or "from geometry"), plot α(f), β(f), vp, vg, Z0(f) complex; send a pulse down
  and watch it spread; a "Heaviside" button sets R/L = G/C and the pulse only shrinks without distorting; a "Kelvin" button
  drops L to show diffusion.
- *Physics/math*: γ = sqrt((R + jωL)(G + jωC)), Z0 = sqrt((R + jωL)/(G + jωC)); distortionless R/L = G/C ⇒ α = sqrt(RG),
  β = ω sqrt(LC). Skin effect R(f) = R_dc for low f, ≈ (1/(perimeter)) sqrt(π f μ/σ) above; L_int falls with f (use a
  causal model, e.g. R + jωL with R ∝ sqrt(jω)). Dielectric: G = ωC tanδ (use a causal wideband Debye /
  Djordjevic–Sarkar model if time-domain).
- *Algorithm*: frequency domain × input spectrum, inverse FFT (4096 points). Real time.
- *Effort*: S–M.
- *Check values*: Pupin 1900: if ωL ≫ R, α → (R/2) sqrt(C/L), independent of frequency. Rosen 1921: G/C for gutta-percha
  ≈ 120 s⁻¹ while R/L ≈ 5,000 s⁻¹ or more — the gap loading closes.
- *Sources*: Donaghy-Spargo, Phil. Trans. R. Soc. A 2018; Pupin AIEE 1900; Rosen JIEE 1921.

#### 15. Touchstone viewer and importer
- *User sees/does*: drop a .s1p/.s2p/.s4p; plots dB/phase/group delay, Smith/polar for Sii, stability K/μ vs f, and
  "send to chart" as a load or 2-port in the ladder; export the user's design as .s2p.
- *Physics/math*: Touchstone 1.0/2.0: option line `# [Hz|kHz|MHz|GHz] [S|Y|Z|H|G] [DB|MA|RI] [R n]`, defaults GHz S MA
  R 50; 2-port v1 order N11 N21 N12 N22 (21 before 12!); v2 keywords [Version], [Number of Ports], [Two-Port Data Order]
  12_21/21_12, [Number of Frequencies], [Reference], [Matrix Format] Full/Lower/Upper, [Noise Data], [End]; noise lines
  f, NFmin dB, |Γopt|, ∠Γopt, Rn (normalised in v1, not in v2); v1 noise block starts when frequency decreases.
- *Algorithm*: line parser; wasm file drop via egui `dropped_files`. Real time.
- *Effort*: S–M.
- *Check values*: parser test with the TSCHK2 example (12_21 order); v1 2-port with noise where first noise frequency ≤ last
  network frequency.
- *Sources*: IBIS Touchstone 2.0 spec; Bob Ross IBIS summit slides; MACOM AN3009.

#### 16. Resonators and Q from S11/S21 circle fits
- *User sees/does*: a resonator (series/parallel RLC, λ/4 stub, gap-coupled λ/2 line, cavity mode model) coupled to a
  port; the Smith chart shows the Q-circle; sliders for coupling β (under/critical/over) show the circle passing through,
  touching, or enclosing the centre; add noise and fit: 3 dB method vs circle fit vs NPL-style nonlinear fit, with Q0
  derived.
- *Physics/math*: S(f) = S_D + d e^{−2jδ}/(1 + j QL F), F = f/fL − fL/f. 1/QL = 1/Q0 + 1/Qe, β = Q0/Qe,
  Q0 = QL(1 + β). Reflection: β = 1/(D/d − 1) (D = touching-circle diameter, 2 for a lossless coupling);
  transmission, equal weak couplings: Q0 = QL/(1 − d21); two unequal: β1 = d1/(2 − d1 − d2), Q0 = 2QL/(2 − d1 − d2).
  Circle fit: algebraic least squares (Kasa) then phase-vs-frequency fit for fL, QL.
- *Algorithm*: linear LSQ on ~200 points then 3-parameter Gauss–Newton. < 1 ms.
- *Effort*: M.
- *Check values*: scikit-rf: L = 1 nH, C = 1 µF, R = 30 Ω, Z0 = 50: f_res = 5.0329 MHz, QL = 592.93, Q0 = 948.68.
- *Sources*: NPL MAT 58; NPL robust fitting paper; Petersan & Anlage (arXiv cond-mat/9805365); scikit-rf Q-factor tutorial.

#### 17. Periodic structures and the "lumped ladder becomes a line" animation
- *User sees/does*: N LC sections approximating a line of delay T; step response vs ideal line, phase/group delay error vs
  sections per wavelength; then switch to a line periodically loaded with shunt b and see a k–β (Brillouin) diagram with
  passbands/stopbands, slow-wave vp/c, and Bloch impedance; animate a Bloch wave cell by cell.
- *Physics/math*: one LC section: cos θ = 1 − ω² Ls Cs/2, θ = 2 arcsin(ω/ωc), ωc = 2/sqrt(Ls Cs) (fc = 1/(π sqrt(LC))).
  Phase error factor arcsin(x)/x, group delay 1/sqrt(1 − x²), x = π/N_λ. Loaded line: cos βd = cos kd − (b/2) sin kd;
  Z_B = ±B Z0/sqrt(A² − 1) with A = cos θ − (b/2) sin θ, B = j(sin θ + (b/2)cos θ − b/2).
- *Algorithm*: ABCD power for frequency; time domain by FFT or the delay engine. Real time.
- *Effort*: S.
- *Check values*: Ohmwork: 10 nH/4 pF section → fc = 1.59 GHz; 5 sections delay ≈ 1.05 ns to half value, overshoot to
  ≈ 0.58 V on a 0.5 V plateau. Circuit Response: 13.0 sections/λ for 1 % phase delay, 22.4 for 1 % group delay; 10 per λ
  is 1.72 % (phase) and 5.33 % (group) slow. Pozar Ex. 8.1: Z0 = 50 Ω, d = 1 cm, C0 = 2.666 pF, f = 3 GHz: βd = 1.5,
  vp = 0.42c, Z_B = 17.4 Ω; first passband 0 ≤ k0d ≤ 0.96.
- *Sources*: Circuit Response essays (2); Ohmwork D8; Itoh APMC note; Chalmers MCC121 lecture 11; Pozar 8.1; Mota & Rocha
  (IntechOpen).

#### 18. Mixed-mode S-parameters and differential pairs
- *User sees/does*: load a 4-port (or build two coupled lines); choose port pairing (1-3/2-4 or 1-2/3-4); view Sdd, Scc,
  Sdc, Scd blocks; a "wrong pairing" demo shows a perfect channel turning into Sdd21 = 0, Sdd11 = −1.
- *Physics/math*: Smm = M S M^T, M = (1/√2)[[1,0,−1,0],[0,1,0,−1],[1,0,1,0],[0,1,0,1]] for 1-3/2-4 ordering (d1,d2,c1,c2).
  Sdd21 = (S21 − S23 − S41 + S43)/2; differential reference 2Z0, common Z0/2.
- *Algorithm*: 4×4 matrix products per frequency. Real time.
- *Effort*: S.
- *Check values*: rfview.com example above; Bockelman–Eisenstadt 1995 definitions.
- *Sources*: rfview.com; Bockelman & Eisenstadt TMTT 1995; Eisenstadt et al. book (ch. 3); scikit-rf `se2gmm`.

#### 19. VNA calibration and time-domain gating sandbox
- *User sees/does*: a "dirty" VNA with error boxes (directivity, source match, tracking) between a perfect reflectometer and
  the DUT; measure open/short/load standards and watch the bilinear correction pull the warped Smith trace back; TRL mode
  with thru/reflect/line; time-domain view (windowed IFFT) with a draggable gate to remove a connector reflection.
- *Physics/math*: one-port: ΓM = e00 + e10e01 Γ/(1 − e11 Γ); linear form e00 + Γ ΓM e11 − Γ Δe = ΓM,
  Δe = e00e11 − e10e01; three standards → 3×3 solve; Γ = (ΓM − e00)/(ΓM e11 − Δe). Two-port 8-term (7 independent)
  with T-matrices M = X A Y; TRL solves X, Y from thru, reflect, line. Gating: window (Kaiser), IFFT, multiply by gate,
  FFT back; show edge artefacts from band-limiting.
- *Algorithm*: small linear solves; FFT ≤ 4096. Real time.
- *Effort*: M.
- *Check values*: exact recovery of Γ with noiseless standards; scikit-rf lists SOL, SOLT, TRL, multiline TRL, 8/16-term,
  unknown thru.
- *Sources*: Rytting VNA error models (Chungbuk and UIUC copies); Keysight AN 5965-7709; Chungbuk L04; scikit-rf time-domain
  tutorial.

#### 20. TDR viewer with impedance-profile reconstruction (layer peeling)
- *User sees/does*: build a line with steps (connector, via, trace); see raw TDR ρ(t) with ghost reflections; toggle
  "naive Z = Z0(1+ρ)/(1−ρ)" vs "layer-peeled true profile" and see the ghosts disappear; finite rise time blurs features.
- *Physics/math*: discretise into equal-delay segments; Γ_{0,1} = Vr(1), Z1 = Z0(1 + Γ)/(1 − Γ);
  Γ_{i−1,i} = [Vr(i) − V_ref,nonwavefront(i)] / Π_{j<i}(1 − Γ_{j−1,j}²); Z_i = Z_{i−1}(1 + Γ)/(1 − Γ); the non-wavefront
  term is computed by the forward lattice recursion (Liu et al. pseudocode). Equivalent to Schur / Bruckstein–Kailath
  inverse scattering.
- *Algorithm*: O(n²) recursion, n ≤ 2,000 samples, fine in wasm. Lossless only (note: loss biases the profile).
- *Effort*: M.
- *Check values*: forward model then inverse must return the original Zi to machine precision for lossless data.
- *Sources*: Liu et al., PIER (jpier.org id 11042406); Bruckstein & Kailath SIAM Rev. 1987; Tektronix PCB TDR app note.

#### 21. Eye diagram from a channel's pulse response
- *User sees/does*: pick a lossy line (from #14) + terminations; PRBS-7 or user bit rate; eye builds up trace by trace;
  overlay the worst-case (peak-distortion) eye boundary; add a 2-tap FFE and see the eye open.
- *Physics/math*: single-bit response y(t) = x(t) * h(t); worst-case 1: s1(t) = y(t) + Σ_{k≠0} y(t − kT)|_{<0};
  worst-case 0: s0(t) = Σ_{k≠0} y(t − kT)|_{>0}; statistical eye by convolving per-cursor two-point pdfs.
- *Algorithm*: h(t) by IFFT of S21; PDA is O(N_cursors × samples per UI). Real time.
- *Effort*: M.
- *Check values*: lossless matched channel → eye fully open; Casper et al. VLSI 2002 definitions.
- *Sources*: Casper et al. 2002 (TAMU copy); UIUC thesis (emlab bobishi.pdf); Guo et al. TADVP 2009.

#### 22. Oscillators: negative-resistance and reflection-amplifier view, compressed chart
- *User sees/does*: a transistor terminated to be unstable; the chart extends to a compressed (|Γ| up to e.g. 3.16) mode or
  a 1/Γ* fold; mark where Γin ΓL = 1; sweep frequency to find the oscillation frequency; Kurokawa stability arrow.
- *Physics/math*: oscillation when Zin + ZL = 0 (Rin + RL = 0, Xin + XL = 0) ⇔ Γin ΓL = 1; for |Γ| > 1 plot 1/Γ* on a normal
  chart and read r with sign flipped, x unchanged (Radmanesh). Start-up: |Rin| > RL (often 3×, unverified rule of thumb).
- *Algorithm*: closed form. Real time.
- *Effort*: S.
- *Check values*: the 1/Γ* identity (Radmanesh proof); Bhatt thesis: ΓT = 0.92∠−135° → Γin ≈ 1.1∠89°, Zin ≈ −4.6 + j50 Ω
  (normalisation as in the thesis).
- *Sources*: PSU EE431 Smith notes; Keysight Genesys negative-resistance page; Alidio thesis 1988; Bhatt thesis 2018.

#### 23. Mixer and intermodulation in brief
- *User sees/does*: two tones into a polynomial nonlinearity y = a1x + a2x² + a3x³; spectrum shows 2f1−f2, 2f2−f1; Pout vs
  Pin plot with fundamental slope 1, IM3 slope 3, and the extrapolated IIP3/OIP3 intercept; a mixer view shows f_RF ± f_LO
  and image frequency.
- *Physics/math*: for y = a1x + a3x³, A_IIP3 = sqrt(4|a1|/(3|a3|)); P1dB ≈ IIP3 − 9.6 dB (standard textbook relation,
  unverified here).
- *Algorithm*: FFT of sampled output. Real time.
- *Effort*: S.
- *Check values*: slopes 1:3 on the dB plot.
- *Sources*: (standard; no source opened in this research — mark as unverified when implementing).

### AMBITIOUS

#### 24. Load-pull playground with Cripps contours
- *User sees/does*: an ideal transistor (Imax, Vdc, Vknee) on a Smith chart; P_out contours drawn as the pointed
  intersection of a constant-R and constant-G circle; compare with a "measured-like" smooth contour from a nonlinear model.
- *Physics/math*: Ropt = (Vdc − Vk)/(Imax/2); for P = Popt/p the contour is the intersection of the R = Ropt/p circle and the
  G = 1/(p Ropt) circle, meeting where |Ropt/p + jXm| = Ropt.
- *Algorithm*: closed form contour; optional harmonic-balance-lite (time stepping a clipped current source into the load).
- *Effort*: M (contours) / L (nonlinear model).
- *Check values*: p = 2 gives the 3 dB contour (Cripps fig. 2.10).
- *Sources*: Cripps, RF Power Amplifiers 2nd ed. ch. 2 preview; Cripps 1983 MTT-S; UCSB ECE218C notes.

#### 25. Nonlinear transmission line: pulse sharpening, shock and solitons
- *User sees/does*: an LC ladder with varactor C(V); launch a step or sine; watch the edge steepen into a shock, then break
  into solitons (taller = faster) on a dispersive lattice; collide two solitons and see them pass through.
- *Physics/math*: node equation L d/dt[C(Vn) dVn/dt] = V_{n+1} − 2Vn + V_{n−1}; C(V) ∝ 1/(V − V0) gives the Toda lattice;
  long-wave limit KdV. Soliton delay per section lies between sqrt(L C(0)) and sqrt(L C0) (Martín & Oriols).
- *Algorithm*: N = 200–500 nodes, RK4 or symplectic; 10^5 steps/s fine in wasm.
- *Effort*: M.
- *Check values*: small-amplitude limit reproduces the linear ladder dispersion (#17); C_D(V) = 1.2×10^-13 sech(0.5V) F,
  C0 = 43.5 fF, L = 108.7 pH example values (Martín & Oriols).
- *Sources*: Martín & Oriols APL 2001; Samizadeh Nikoo & Hashemi TMTT 2017; Watanabe et al. JPSJ 1978; Chaos 2025 NLTL shock
  paper.

#### 26. Left-handed / CRLH artificial line
- *User sees/does*: unit cell with LR, CR (right-handed) and LL, CL (left-handed); dispersion diagram with backward-wave band
  (phase and group velocities opposite: animate phase moving left while the envelope moves right), gap that closes when
  balanced, zeroth-order resonance.
- *Physics/math*: cos(βp) = 1 + Z′Y′/2 with Z′ = jωLR + 1/(jωCL), Y′ = jωCR + 1/(jωLL) (per cell); balanced LR CL = LL CR ⇒
  β = ω sqrt(LR CR) − 1/(ω sqrt(LL CL)), Zc = sqrt(LR/CR) = sqrt(LL/CL), transition ω0 = (LR CR LL CL)^{−1/4}.
- *Algorithm*: closed form; time domain via the delay/ladder engine. Real time.
- *Effort*: S–M.
- *Check values*: Caloz–Sanada–Itoh balanced case LR = LL = 1 nH, CR = CL = 1 pF → f0 = 5.03 GHz (computed from ω0 formula);
  unbalanced LL = 5.5 nH, CL = 2 pF opens a gap.
- *Sources*: Caloz/Sanada/Itoh 2003 (Bologna); Sanada 2004 LMWC; Caloz & Itoh URSI 2005; Sanada 2016 review.

#### 27. Ferrite circulator/isolator model
- *User sees/does*: a 3-port junction with a bias field slider; S-matrix morphs from reciprocal (power splits) to ideal
  circulation [[0,0,1],[1,0,0],[0,1,0]]; terminate port 3 to make an isolator; protect an amplifier from a mismatched
  antenna.
- *Physics/math*: ideal circulator S as above (lossless, matched, non-reciprocal); a Bosma-style model needs the Polder
  tensor μ, κ (unverified here — no source opened; label approximate).
- *Algorithm*: interpolate S between reciprocal Y-junction and circulator via a phenomenological splitting parameter. S.
- *Effort*: S (phenomenological) / L (field model).
- *Check values*: unitary S at every slider value.
- *Sources*: none opened in this pass (unverified).

## 3. Niche and unusual ideas

1. **3-D Smith chart on the Riemann sphere.** *Sees*: a painter-drawn sphere (reuse the Antennas tab's 3-D painter) with
   passive loads on the northern hemisphere, negative-resistance loads on the southern, ∞ at the south pole; drag an
   oscillator's Γin across the equator. *Math*: ρ3D = (2ρr, 2ρi, 1 − |ρ|²)/(1 + |ρ|²); in z: ((|z|² − 1), 2x, 2r)/(|z|² + 1).
   Circles map to circles. *Effort*: S–M. *Check*: matched → north pole; open (1,0) → "null island"; short → antipode.
   *Sources*: Müller et al. LMWC 2011; Microwave Journal 2012; IEEE Microwave Mag. 2020.
2. **Heaviside vs Kelvin telegraph demo.** *Sees*: an 1858 Atlantic cable as pure RC (diffusion, pulse smears as x²), then
   add L and loading coils; a Morse "dot" sent at increasing speed until characters blur. *Math*: Kelvin v_xx = RC v_t,
   impulse v = Q sqrt(R)/sqrt(πCt) e^{−RCx²/4t}, peak at t = RCx²/6 (law of squares). *Effort*: S. *Check*: peak time scales as
   x²; Jenkin 1862 confirmed "rate of transmission varies as the square of the length". First 1858 message took about 16 h
   (Herman talk). *Sources*: Herman UNCW talk; Hunt, Imperial Science ch. 2; Thomson 1855/1857; Jenkin 1862.
3. **Pupin/Campbell loading coils as a periodic structure.** *Sees*: coil spacing slider; the loaded cable behaves as a
   uniform line only below the ladder cutoff; too-sparse coils give a low-pass cliff in the voice band. *Math*: same as #17
   with L_coil per section; Rosen: need ≥ π coils per wavelength at the top frequency (≈2,000 Hz). Anglo-French 1910 cable:
   100 mH per nautical mile, later 80 mH. *Effort*: S. *Sources*: Rosen JIEE 1921; Brittain, Technology & Culture 1970;
   Milovanovic HISTELCON 2008.
4. **Cripps "pointed" load-pull contours** (idea 24) — few tools show that a textbook-ideal device gives contours made of
   r- and g-circle arcs.
5. **"Reverse" or inverse matching map (SimSmith trick).** *Sees*: sweep an L-network's L and C over allowed ranges with
   negative-value trick to paint the whole region of loads it can match; shows component-range limits, not only topology
   limits. *Math*: invert the ladder (load = network⁻¹ applied to Z0) on a 2-D parameter grid. *Effort*: S.
   *Sources*: Harriman, Practical Smith Charts (Pacificon '14) and RF Circuit Analysis ('18).
6. **Kuroda identity proof by ABCD, step by step.** Show both sides' ABCD matrices in Richards' variable S = j tan βl and let
   the student verify equality symbolically for n² = 1 + Z2/Z1. *Effort*: S. *Sources*: Pisa L08; Rayas-Sánchez slides.
7. **Small-reflection theory error meter.** For any multisection transformer or taper, show the approximate (first-order)
   |Γ| and the exact cascade |Γ| together, with the difference shaded — teaches when "theory of small reflections" fails
   (large ZL/Z0, Klopfenstein's short taper). *Effort*: S. *Sources*: Steer 7.5 (note on increasing taper length); Pozar 5.5.
8. **Bloch-wave animation in a periodic line** (cell-by-cell phase step βd, wave stalls at band edge where βd = π, standing
   Bragg pattern in the stopband). *Effort*: S. *Sources*: Pozar 8.1; Itoh APMC.
9. **Bergeron diagram for water hammer.** The method came from dam water-hammer analysis (Macnica); offer an
   "acoustic/hydraulic" skin of the same diagram to show the analogy. *Effort*: S. *Sources*: Macnica IBIS article part 2.
10. **Ladder convergence lab.** Plot rise-time error and overshoot vs N and show the step-response error decays slowly
    (fitted exponent −0.73 rather than −1) because a step's spectrum falls as 1/f. *Effort*: S. *Sources*: Circuit Response
    "A ladder is not a line".
11. **CRLH backward coupler with arbitrary coupling** (0° electrical length, coupling up to 0 dB, from imaginary even/odd
    impedances in the gap). *Effort*: M. *Sources*: Caloz/Sanada/Itoh 2003.

## 4. Existing tools worth studying

| Tool | URL | Licence | Does well | Weak / lacks | What to borrow |
|---|---|---|---|---|---|
| scikit-rf (Python) | https://scikit-rf.org | BSD | Network algebra (S/Z/Y/ABCD/T), cascade `**`, de-embed via `.inv`, Touchstone I/O, mixed mode `se2gmm`, calibration (SOL, SOLT, TRL, multiline TRL, 8/16-term, unknown thru), time gating, Q-factor fitting, vector fitting | Not interactive; Python only | Port algorithms freely (BSD); use as test oracle for rf-core (generate reference JSON in CI) |
| Qucs / Qucs-S | https://github.com/qucs/qucs, https://qucs-s-help.readthedocs.io | GPL (v2+/v3+) | Qucsator RF models (microstrip, CPW, coupled lines, RLCG), S-param + harmonic balance; excellent technical docs with formulas | GUI old; not web | Read the technical docs for formulas; do not copy GPL code into a non-GPL crate (re-implement from papers) |
| QucsStudio | https://qucsstudio.de | Freeware, closed | Filter/attenuator synthesis, transmission-line calculator, tuning sliders, PCB EM | Closed source, Windows only | UX ideas (sliders, synthesis wizards) |
| SimSmith / SimNEC (Java) | https://www.ae6ty.com/smith_charts/ | Free download (no OSS licence stated) | Path vs sweep display, multi-variable sweeps, arbitrary topology, "reverse/inverse" analysis, power per element, scripts | Java desktop, dense UI | Path/Sweep/Both modes, power-in-each-element view, matchable-range sweep |
| Smith V4.1 (Dellsperger) | http://www.fritz.dellsperger.net/smith.html | Commercial (US$120; $80 students); demo limited to 5 points/elements | Stability/NF/gain/VSWR/Q circles, tuning cockpit, S-Plot with MAG/MSG/K/μ | Paid, Windows | Feature checklist; example projects as test fixtures (SmithChart.Online did this with attribution) |
| SmithChart.Online | https://github.com/qumeajr/smithonline | MIT | Clean-room Smith V4.1 rebuild, L/Pi/T closed form, multisection transformers, Richards/Kuroda stub filters, Monte Carlo, Touchstone 1–4 ports; tests checked against scikit-rf and ngspice oracle | Very new (2026), TypeScript | Architecture (pure core lib + UI), oracle testing idea; MIT code portable |
| QuickSmith-Web | https://github.com/niyeradori/QuickSmith-Web | MIT (per microwaves101 note; repo says "Other") | One ABCD code path, drag-node-to-solve, auto-match with Q, guided examples whose numbers are re-solved by tests | Small | Drag-to-solve interaction; "narration re-solved by test" idea |
| onlinesmithchart.com | https://github.com/28raining/smith-chart | CC BY 4.0, no resale | NF and gain circles, tolerance/frequency-span curves, state in URL | CC licence awkward for code | State-in-URL sharing |
| Falstad CircuitJS | https://github.com/pfalstad/circuitjs1 | GPL-2.0+ | Transmission line as delay-buffer element inside a full MNA transient sim | Lossless line only | Delay-buffer line model concept |
| openEMS | (FDTD, scripted) | GPLv3 (stated as open source) | Full-wave 3-D | Script-only, heavy | Out of scope for wasm; reference for "what full-wave adds" |
| KiCad transline calculator | https://docs.kicad.org (coplanar.cpp) | GPL | Well-referenced CPW/microstrip formulas with citations in comments | GPL | Citation trail |
| microwaves101 | https://www.microwaves101.com | Website | Encyclopedia pages, links to tools | Not a tool | Topic coverage checklist |
| Ohmwork / Circuit Response / quantsim | ohmwork.dev, circuit-response.com, quantsim.ai | Websites | Small focused interactive explainers (ladder, crosstalk) with exact numbers | Narrow | Check values; explanatory style |
| Mota & Rocha TLM.m (MATLAB) | IntechOpen ch. 60373 | Book chapter | Ladder-vs-line comparison with Smith chart of discretised line | MATLAB | Exact layout of a ladder-vs-line teaching screen |

## 5. Pitfalls

- **Γ sign/normalisation conventions.** Pozar, Wikipedia and RF Essentials number rat-race and branch-line ports
  differently and use ±j conventions for quadrature hybrids; unit-test against one stated reference and say which.
- **Touchstone 2-port order** is N11 N21 N12 N22 in v1 (21 before 12). Getting it wrong silently swaps forward/reverse
  gain. In v2, Y/Z/H/G data are not normalised; noise Rn is normalised in v1 but not in v2.
- **Mixed-mode port pairing** (1-3/2-4 vs 1-2/3-4) changes every formula; a wrong pairing yields plausible-looking garbage.
- **Small-reflection approximations** (binomial ln formula, tapers) degrade for large ZL/Z0; Pozar's tables are exact
  numerical solutions — test the approximate design within ~1 % and the exact solver to 4 digits.
- **Chebyshev even order** prototypes have g_{N+1} ≠ 1 (1.9841 for 0.5 dB); equal terminations are not realisable. Some
  lecture tables contain typos (Pisa L08: 0.5 dB N=2 g2 printed 1.7071 instead of 0.7071, N=6 g6 0.5696 instead of
  0.8696; 3 dB N=4 g1 is 3.4389 in Pisa/KFUPM but 3.4289 in the Stanford cookbook) — compute from formulas and
  cross-check two tables.
- **Richards filters are periodic** (passband returns at 4fc for λ/8 stubs); show the full span, not just to 2fc.
- **Kuroda unit elements** can demand unbuildable impedances (≈130 Ω microstrip); flag impedance limits.
- **Bode–Fano is an inequality** for a lossless network and assumes the load's form; never label the brick-wall bound as
  "achievable" with finite elements.
- **Stability**: K > 1 alone is not sufficient; need |Δ| < 1 too, or use μ > 1. Stability circles change with frequency —
  sweep them, not just f0.
- **Noise circle formula** uses |1 + Γopt|² — sign errors here are common.
- **Lossy line time domain**: G = ωC tanδ with constant tanδ and R ∝ sqrt(f) are non-causal; IFFT shows precursors.
  Use causal models (Djordjevic–Sarkar, sqrt(jω) skin term) or label as approximate.
- **FFT/time-domain**: band-limited S-parameters (no DC) make step responses wrong; windowing smears; gating has edge
  effects (scikit-rf warns windowing is only for appearance).
- **Delay-line transient engine**: non-commensurate delays force interpolation (numerical dispersion); keep the time step
  ≤ smallest delay/10 or use exact delay rounding and say so.
- **Ladder models**: < 10 sections per wavelength mislead group delay by > 5 % and ring (Gibbs-like); state N_λ on screen.
- **TDR layer peeling** assumes lossless, equal-delay segments; loss produces a sloped false profile.
- **Compressed Smith chart**: |Γ| > 1 points must not be clipped silently; switch mode or use 1/Γ* with sign-flipped r.
- **Circle fits for Q**: phase noise and uncalibrated line delay rotate/distort the circle; fit the off-resonance phase
  slope (δ term) or results are biased; loop-coupling series inductance shrinks the touching circle (NPL Method 2).
- **Microstrip formulas**: Wheeler's has an impedance step at W/h = 1; Kirschning–Jansen valid only over a stated range
  (Qucs restricts some exponents ≤ 20 to avoid overflow).
- **Performance cliffs**: re-solving exact multisection designs or Klopfenstein φ at every frame; cache on parameter change.
  Drawing thousands of circles per frame (Monte Carlo) in painter: cap count or decimate.
- **UX traps**: too many overlays on one chart; use per-overlay toggles and a legend; colour each element's arc (QuickSmith).

## 6. Sources

- https://cchgeu.ru/upload/iblock/030/5jx80vlz570v5r41oay519alhspk4mtt/Pozar_Microwave_Engineering.pdf — Pozar 4th ed. §5.5–5.6 text, Table 5.1, Ex. 5.6.
- https://studylib.net/doc/28351603/d-pozar-microwave-engineering — Pozar §5.7 Chebyshev text, Table 5.2, Ex. 5.7.
- https://pdfcoffee.com/microwave-engineering-david-m-pozar-4ed-wiley-pdf-free.html — Pozar §8.1 periodic structures, Ex. 8.1 values.
- https://uodiyala.edu.iq/uploads/PDF%20ELIBRARY%20UODIYALA/EL37/Microwave%20Engineering%202nd%20Ed%20David%20Pozar%20(OCRed).pdf — Pozar 2nd ed. §5.1 L-section.
- https://peeterjoot.com/archives/math2016/uwavesDeck7MultisectionTransformers.pdf — binomial example numbers and BW.
- https://peeterjoot.com/archives/math2016/continuumAndOtherTransformers.pdf — exponential/triangular/Klopfenstein formulas, A = 3.543 example (fetched).
- http://www.phys.nthu.edu.tw/~thschang/notes/MWPA5.pdf — Chebyshev example confirmation.
- https://cc.ee.ntu.edu.tw/~thc/course_mckt/note/note4.pdf — Chebyshev Ex. 5.7 values.
- http://www.pongsak.ee.engr.tu.ac.th/le333/ImpedanceMatching.pdf — Chebyshev design steps.
- https://otx-systems.com/tools/quarter-wave-transformer/ — calculator restating Pozar Ex. 5.6.
- https://desi.iteso.mx/erayas/documents/rf_electronics_course/Lectures/Imp_Matching_4.pdf — binomial table coverage.
- https://ittc.ku.edu/~jstiles/723/handouts/7_3%20The%20Wilkinson%20Power%20Divider.pdf — Wilkinson even/odd.
- https://empossible.net/wp-content/uploads/2020/10/Lecture-7f-The-Wilkinson-Power-Divider.pdf — Wilkinson S-matrix, unequal split, 70.7/100 Ω.
- https://top.jbnu.ac.kr/CrossEditor/binary/files/000009/Ch7_Power_dividers_and_Directional_couplers.pdf — Pozar ch. 7 notes, Ex. 7.2.
- https://my.ece.utah.edu/~cfurse/ece5320/lecture/L23/L23.pdf — Wilkinson derivation.
- http://www.ittc.ku.edu/~jstiles/622/handouts/Dividers_and_Couplers_package.pdf — Wilkinson S-matrix meaning.
- https://eng.libretexts.org/.../7.2%3A_Fano-Bode_Limits — Bode–Fano for four RC/RL loads, Q form (Steer).
- https://ieeexplore.ieee.org/ielx7/22/9424508/09382837.pdf — Bode–Fano RC form in GaN PA design.
- https://repositum.tuwien.at/bitstream/20.500.12708/231972/1/Obermueller%20Klaus%20-%202026%20-%20Broadband%20Impedance%20Matching%20Constraints%20on...pdf — Bode–Fano derivation.
- https://web.stanford.edu/class/ee133/handouts/labs/EE133filterCookbook.pdf — Butterworth/Chebyshev g tables.
- https://www.aavico.com/academy/toolkits/passive-filter-design — closed-form g formulas (Matthaei–Young–Jones).
- https://www.rfcafe.com/references/electrical/cheby-proto-values.htm — Chebyshev 0.5 dB table with R_load.
- http://mwl.diet.uniroma1.it/people/pisa/RFELSYS/L08_FILTERS.pdf — tables, Kuroda identity, 4 GHz example.
- https://faculty.kfupm.edu.sa/ee/sheikhsi/EE_407_Microwave_Engineering/EE407_lec_15_16_1.pdf — g tables cross-check.
- https://rfengineer.net/rf-filters/microstrip-filter-design/ — Kuroda stub example values, stepped-impedance table.
- https://desi.iteso.mx/erayas/documents/rf_electronics_course/Lectures/Filters_3.pdf — Richards, four Kuroda identities, n² = 1.299.
- https://rf-opto.etti.tuiasi.ro/docs/files/MDCR%20Lecture%2011_2025.pdf — Kuroda worked 4th-order example.
- https://home.sandiego.edu/~ekim/e194rfs01/filterek.pdf — Kuroda example.
- https://eng.libretexts.org/.../7.5%3A_Tapered_Matching_Transformers — Klopfenstein formulas and φ series.
- https://www.jpier.org/pierc/pierc27/19.11112310.pdf — Klopfenstein equations.
- https://www.ittc.ku.edu/~jstiles/723/handouts/Tapered%20Lines.pdf — exponential taper.
- https://doi.org/10.1109/jrproc.1956.274847 — Klopfenstein 1956 original.
- https://scikit-rf.org/ — feature list and BSD licence.
- https://scikit-rf.readthedocs.io/en/latest/tutorials/Networks.html — cascade, de-embed, mixed mode.
- https://scikit-rf.readthedocs.io/en/latest/examples/networktheory/Time%20Domain.html — gating and windowing.
- https://scikit-rf.readthedocs.io/en/latest/tutorials/Q-Factor.html — Q definitions, Q-circle model, RLC check values (fetched).
- https://eng.libretexts.org/.../2.06%3A_Amplifier_Stability — stability circles, K, μ (Steer).
- https://homepages.uc.edu/~ferendam/Courses/EE_711/Ampl_Design.pdf — power-gain and noise circles.
- http://ael.chungbuk.ac.kr/.../Lecture-13-Microwave-Amplifier-Design.pdf — unilateral gain circles (Poole).
- https://rfic.eecs.berkeley.edu/courses/ee242/pdf/ee242_lect6_twoports.pdf — K-Δ test derivation.
- https://qucs.github.io/tech/node75.html — microstrip model survey with accuracy claims.
- https://doi.org/10.1109/mwsym.1980.1124303 — Hammerstad & Jensen 1980.
- https://doi.org/10.1049/el:19820186 — Kirschning & Jansen 1982.
- https://doi.org/10.1109/22.3561 — Atwater dispersion formula comparison.
- https://www.ae6ty.com/smith_charts/ and https://www.ae6ty.com/wp-content/uploads/2024/06/*.pdf — SimSmith features, sweeps, reverse analysis.
- http://www.fritz.dellsperger.net/smith.html — Smith V4.1 features and pricing.
- https://deepwiki.com/pfalstad/circuitjs1/4.7-specialized-components — Falstad TransLineElm delay buffers.
- https://github.com/pfalstad/circuitjs1 — licence GPL-2.0.
- https://www.jpier.org/ac_api/download.php?id=11042406 — TDR recursive layer peeling with pseudocode.
- https://freddy.cs.technion.ac.il/wp-content/uploads/2018/01/INVERSE-SCATTERING-FOR-DISCRETE-TRANSMISSION-LINE-MODELS.pdf — Bruckstein & Kailath.
- https://download.tek.com/document/PCBD-0699-04_0.pdf — Tektronix TDR impedance peeling.
- https://doi.org/10.1063/1.1369619 — NLTL soliton model (Martín & Oriols).
- https://doi.org/10.1109/tmtt.2017.2700306 — varactor NLTL soliton PDE.
- https://doi.org/10.1143/jpsj.45.2030 — collisionless shock in nonlinear LC circuit.
- https://pubs.aip.org/aip/cha/article-pdf/doi/10.1063/5.0298258/20820170/123111_1_5.0298258.pdf — NLTL shocks.
- https://doi.org/10.6092/unibo/amsacta/590 — CRLH dispersion, balanced example, backward coupler.
- https://ursi.org/proceedings/procGA05/pdf/D02.5(0219).pdf — CRLH balanced β and Zc.
- https://doi.org/10.2184/lsj.44.1_32 — CRLH review (balance condition, Dirac cone).
- https://doi.org/10.1109/lmwc.2003.822563 — CRLH characteristics.
- https://royalsocietypublishing.org/rsta/article/376/2134/20170457/115691/ — Heaviside condition and history.
- https://doi.org/10.1109/t-aiee.1900.4764144 — Pupin 1900 on distortionless loading.
- https://doi.org/10.1049/jiee-1.1921.0079 — Rosen 1921 loaded submarine cables, coils per wavelength, G/C vs R/L.
- https://doi.org/10.1353/tech.1970.a894189 — Brittain on Campbell vs Pupin.
- https://doi.org/10.1109/histelcon.2008.4668732 — Pupin coils history.
- https://eprintspublications.npl.co.uk/9304/3/MAT58.pdf — Q from VNA, coupling factors, circle diameters.
- https://eprintspublications.npl.co.uk/10133/1/eid10133.pdf — robust Q fitting.
- https://arxiv.org/html/cond-mat/9805365 — comparison of Q methods (3 dB, circle fit).
- https://clivepoole.com/wp-content/uploads/2016/07/Lecture-6-S-Parameters.pdf — Γin, signal flow graphs, Mason's rule.
- https://rfic.eecs.berkeley.edu/courses/ee242/pdf/eecs242_lect5_sparam.pdf — Mason's rule examples.
- https://courses.grainger.illinois.edu/ece457/fa2026/documents/ECE%20457HW6-solutions.pdf — Mason's rule voltage gain.
- https://ittc.ku.edu/~jstiles/723/handouts/Example%20Decomposition%20of%20Signal%20Flow%20Graph.pdf — SFG decomposition.
- https://rfessentials.com/rf-knowledge-base/how-do-i-design-a-branchline-hybrid-coupler-for-a-specific-frequency/ — branch-line S-matrix, unequal formulas.
- https://courses.egr.uh.edu/ECE/ECE5317/Class%20Notes/Notes%2021%20%205317-6351%20Quadrature%20Coupler%20and%20Rat-Race%20Coupler.pdf — quadrature and rat-race S.
- https://eng.libretexts.org/.../5.9%3A_Hybrids — hybrid S-matrices (Steer).
- https://en.wikipedia.org/wiki/Hybrid_ring_coupler — rat-race geometry and S (alternate numbering).
- https://ittc.ku.edu/%7Ejstiles/723/handouts/section_7_8_The_180_Degree_Hybrid_package.pdf — 180° hybrid.
- http://snf-829109.vm.okeanos.grnet.gr/files/Ebooks/Electromagnetic%20Waves%20and%20Antennas%20S%20Orfanidis/ch11.pdf — coupled lines, Kb/Kf derivation.
- https://www.simberian.com/AppNotes/HIW-Crosstalk-Quantification-2024-02-14.pdf — Bracken/Jarvis crosstalk formulas.
- https://www.signalintegrityjournal.com/articles/2722-coupled-transmission-lines-and-crosstalk — even/odd impedances.
- https://www.polarinstruments.com/support/si/AP8164.html — NEXT/FEXT assumptions.
- https://ohmwork.dev/learn/c10/coupled-lines-and-crosstalk — Kb, FEXT sign in microstrip.
- http://ael.cbnu.ac.kr/lectures/graduate/microwave-cad-and-measurements/VNAerrorModels_CalMethods_Rytting.pdf — VNA error models.
- http://emlab.uiuc.edu/ece451/appnotes/Rytting_NAModels.pdf — same, UIUC copy.
- http://ael.chungbuk.ac.kr/.../L04-two-port-cal.pdf — OSM/TRL flow graphs.
- https://www.keysight.com/content/dam/keysight/en/doc/gate/application-notes/5965-7709.pdf — SOLT/TRL/TRL* counts.
- https://www.ibis.org/touchstone_ver2.0/touchstone_ver2_0.pdf — Touchstone 2.0 spec.
- https://ibis.org/summits/jul09/ross1.pdf — Touchstone 1→2 notes.
- https://ibis.org/summits/aug21a/labonte.pdf — TSCHK2 example file.
- https://cdn-qa.macom.com/applicationnotes/AN3009.pdf — noise block in s2p.
- https://www.clivepoole.com/wp-content/uploads/2016/07/Lecture-9-Lumped-Element-Matching-Networks.pdf — L-section formulas, forbidden regions.
- https://k6jca.blogspot.com/2022/06/l-network-design-equations.html — eight L-networks, 20+j40 example.
- https://my.eng.utah.edu/~cfurse/ece5320/lecture/L14/Impedance%20Transformation.pdf — eight forbidden-region overlays.
- https://abracon.com/uploads/resources/Abracon-White-Paper-Antenna-Impedance-Matching.pdf — forbidden-region wording.
- https://www.clivepoole.com/wp-content/uploads/2016/07/Lecture-10-Distributed-Element-Matching-Networks.pdf — double stub formulas and forbidden region.
- https://eng.libretexts.org/.../8.05%3A_Stub_Tuning — 3λ/8 double stub g < 2 (Zahn).
- https://www.osti.gov/servlets/purl/4742475 — double-stub limits.
- https://impi.org/wp-content/uploads/2019/11/Bilik-ImpedanceMatching_Rev01.pdf — triple-stub usage.
- https://www.apmc-mwe.org/mwe2005/src/TL/TL06-02.pdf — periodic structure eigen equation (Itoh).
- https://svardsby.com/VBL/.../MCC121_2014_lecture_11.pdf — periodic line ABCD summary.
- https://qucsstudio.de/faq-en/ and https://qucsstudio.de/features/ — QucsStudio licence and features.
- https://qucs-s-help.readthedocs.io/en/latest/welcome/what-is-qucs-s.html and .../rf.html — Qucs-S backends, RF models.
- https://github.com/qucs/qucs — Qucs GPL statement.
- https://rfengineer.net/free-rf-design-software/ — free tool overview (openEMS, Sonnet Lite).
- https://www.ti.com/lit/an/sdya014/sdya014.pdf — Bergeron method with TTL example.
- https://en.wikipedia.org/wiki/Bergeron_diagram — Bergeron summary.
- https://www.renesas.com/en/document/oth/high-speed-cmos-logic-ic-hd74hc-series-application-note — Bergeron for HC logic.
- https://www.macnica.co.jp/en/business/semiconductor/articles/basic/112009/ — Bergeron with IBIS, water-hammer origin.
- http://emlab.illinois.edu/ece546/appnotes/ibis_howto.pdf — IBIS and Bergeron.
- https://qucs.github.io/tech/node86.html — CPW analysis.
- https://svnlliurexnet.gva.es/bionic/qucs/trunk/fuentes/qucs-core/src/components/microstrip/cpwline.cpp — CPW code, AGM K(k), Hilberg approximation.
- https://docs.kicad.org/doxygen/common_2transline__calculations_2coplanar_8cpp_source.html — CPW formulas with citations.
- https://docs.rs/ems/latest/ems/port/cpw/index.html — CPW formulas (Rust crate doc).
- https://github.com/28raining/smith-chart and https://onlinesmithchart.com/ — online Smith chart, CC BY 4.0.
- https://github.com/niyeradori/QuickSmith-Web and https://quicksmith.online/ — QuickSmith features, ABCD engine.
- https://github.com/qumeajr/smithonline and https://smithchart.online/ — MIT clean-room Smith V4.1 rebuild.
- https://quicksmith.online/blog/rebuilding-a-1993-program.html — QuickSmith history and test suite.
- https://www.microwaves101.com/encyclopedias/quicksmith — QuickSmith MIT note.
- http://web.cecs.pdx.edu/~brano/ee431/smith.pdf — compressed chart and 1/Γ* idea.
- https://docs.keysight.com/spaces/genesys2010/pages/7529649/Negative+Resistance+Oscillators — plotting 1/S11.
- https://hdl.handle.net/10211.3/199732 — Ka-band oscillator thesis example.
- https://hdl.handle.net/10211.3/131932 — reflection-amplifier oscillator approach, Kurokawa condition.
- https://pdfcoffee.com/rfc-notespdf-pdf-free.html — Radmanesh 1/Γ* proof.
- https://rfview.com/learn/converting-single-ended-4-port-data-to-mixed-mode — mixed-mode M matrix, pairing pitfall.
- https://www.mikrocontroller.net/attachment/224196/1287039752_f2c70451.pdf — Bockelman & Eisenstadt 1995.
- https://pdfcoffee.com/microwave-differential-circuit-design-using-mixed-mode-s-parameters-william-r-eisenstadt-bob-stengel-bruce-m-thompson-pdf-free.html — mixed-mode formulas.
- https://github.com/scikit-rf/scikit-rf/discussions/950 — port-ordering discussion.
- https://people.uncw.edu/hermanr/Documents/Talks/HeavisideThomsonTelegraphy.pdf — Kelvin diffusion, t = RCx²/6, 1858 message.
- https://www.cambridge.org/core/books/imperial-science/... — Thomson vs Whitehouse, law of squares.
- https://doi.org/10.1016/s0016-0032(57)90630-0 — Thomson on submarine cables.
- https://doi.org/10.1098/rspl.1862.0043 — Jenkin's confirmation of the law of squares.
- https://www.circuit-response.com/essays/a-ladder-is-not-a-line/ and .../the-sections-a-wavelength-needs/ — ladder dispersion numbers.
- https://ohmwork.dev/learn/d8/lc-ladder — ladder step response numbers.
- https://quantsim.ai/em/m07/c7-4/sims/lines/index.html — lumped-vs-distributed sim.
- https://www.intechopen.com/chapters/60373 — TLM.m teaching tool.
- https://people.engr.tamu.edu/spalermo/ecen689/link_modeling_pda_casper_vlsi_2002.pdf — peak distortion analysis.
- http://emlab.illinois.edu/jose/theses/bobishi.pdf — PDA and statistical eye.
- https://doi.org/10.1109/tadvp.2008.2006276 — fast lossy-line eye method, causality note.
- https://doi.org/10.1109/lmwc.2011.2132697, https://www.microwavejournal.com/articles/17867-the-3d-smith-chart-and-its-practical-applications, https://doi.org/10.1109/mmm.2020.3014984 — 3-D Smith chart.
- https://api.pageplace.de/preview/DT0400.9781596930193_A25416396/preview-9781596930193_A25416396.pdf — Cripps load-line contours.
- https://doi.org/10.1109/mwsym.1983.1130864 — Cripps 1983.
- https://web.ece.ucsb.edu/Faculty/rodwell/Classes/ece218c/notes/class_A_power_amplifiers.pdf — load pull notes.
- https://signalpro.biz/loadpull.pdf — Ropt expression.
