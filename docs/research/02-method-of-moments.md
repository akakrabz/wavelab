# 02 — Method of moments and other frequency-domain solvers for wire antennas (Wavelab idea file)

Research method: Exa search (25 distinct searches) and in-depth reading of about 15 sources (textbook chapters, NEC manuals, source code of Rust/Python/Go MoM solvers, ham-radio modelling notes). One quick native benchmark of a naive complex LU was run in the research sandbox (numbers below; they are measurements on an unknown 2-core x86-64 cloud machine, not wasm). Anything not confirmed from a source is marked "(unverified)" or "(my estimate)".

---

## 1. Summary

The method of moments (MoM) turns "a wire antenna in a field" into "Z I = V": a dense complex matrix whose size is the number of wire segments. For the antennas an undergraduate meets (dipoles, monopoles, Yagis, loops, small arrays) N stays between 20 and 500, so fill + LU runs in milliseconds to a few tenths of a second in wasm. That makes a *live* antenna lab possible: drag a Yagi element and see current, pattern, gain, F/B, impedance and SWR update. The same Z matrix gives mutual coupling, active impedance, characteristic modes and optimisation for free. Analytic shortcuts (induced-EMF with Si/Ci, King's three-term current) give closed-form check values and an "approximate vs full-wave" comparison. A complete MIT-licensed Rust port of NEC-2 (`nec2` crate, with a wasm build) appeared in November 2026, so Wavelab can either write a small transparent teaching solver or adopt a validated engine, or both.

---

## 2. Feature ideas, ranked

Ranking = teaching value per unit effort. "Engine" means the general thin-wire MoM solver of idea 4; several later ideas depend on it.

### DO NEXT (top 8)

#### 1. Induced-EMF impedance explorer (closed form, no matrix)
- *User sees/does*: sliders for dipole length L/λ (0.1–3) and radius a/λ (1e-5–1e-2). Plots R(L), X(L) with a marker; a "find resonance" button bisects X = 0 and shows the shortening percentage and R at resonance. Toggle to show impedance at the current maximum vs at the feed.
- *Physics*: Balanis 8-57 (with C = 0.5772, kl = 2π L/λ):
  R_m = η/(2π) { C + ln kl − Ci(kl) + ½ sin kl [Si(2kl) − 2 Si(kl)] + ½ cos kl [C + ln(kl/2) + Ci(2kl) − 2 Ci(kl)] }
  X_m = η/(4π) { 2 Si(kl) + cos kl [2 Si(kl) − Si(2kl)] − sin kl [2 Ci(kl) − Ci(2kl) − Ci(2ka²/l)] }
  Z_in = Z_m / sin²(kl/2). At kl = π: Z = η/(4π)[Cin(2π) + j Si(2π)]. Cin(x) = C + ln x − Ci(x).
  Orfanidis gives a more exact finite-radius form (eqs. 22.3.17–19) using l± = √(a²+h²) ± h, L± = √(a²+4h²) ± 2h.
- *Algorithm*: needs Si/Ci (series for x < 4, auxiliary f/g rational approximations above; Abramowitz & Stegun 5.2). Microseconds per point; a 1000-point curve is instant. Put Si/Ci in `rf-core::special`.
- *Effort*: S.
- *Check values*: Z(λ/2) = 73.08 + j42.52 Ω (η = 376.73; 73.13 with η = 120π), from Cin(2π) = 2.4377, Si(2π) = 1.4182 [ohmwork self-impedance]. Orfanidis `imped`: a = 0 → 73.0790 + j42.5151; a = 0.001λ → 73.0784 + j42.2107; a = 0.005λ → 73.0642 + j40.6319; zero-radius resonance at L = 0.48574823λ, Z = 67.1843 Ω [Orfanidis ch22]. Resonant length (induced EMF): a/λ = 0.01 → 0.457 (57 Ω), 0.005 → 0.467 (60 Ω), 0.001 → 0.4775 (64 Ω), 1e-4 → 0.485 (67 Ω), 1e-5 → 0.488 (68 Ω); a = 0.001λ: 61.19 − j13.95 at 0.47λ, 64.94 + j4.66 at 0.48λ [ohmwork]. Reactance at multiples of λ/2 is radius-independent: 42.5, 125.4, 45.5, 133.1 Ω at λ/2, λ, 3λ/2, 2λ [ohmwork, citing Balanis Ex. 8.5].
- *Sources*: http://ohmwork.dev/learn/em3/induced-emf-self-impedance ; Orfanidis ch22 (URL in §6); Balanis PDF.

#### 2. Mutual impedance and the coupled-array matrix (induced EMF), wired into the existing ULA tab
- *User sees/does*: two dipoles; drag the second sideways / along axis / in echelon; live R12, X12 curve vs spacing, plus driving-point impedance Z1d = Z11 + Z12 (I2/I1). Switch the second dipole to "parasitic" (shorted) and watch it become reflector or director. For the ULA tab: "include coupling" checkbox solves [I] = [Z]⁻¹[V] for equal voltages and redraws the array factor with the actual currents.
- *Physics*: side-by-side half-wave (Balanis 8-68): R21 = η/(4π)[2 Ci(u0) − Ci(u1) − Ci(u2)], X21 = −η/(4π)[2 Si(u0) − Si(u1) − Si(u2)], u0 = kd, u1,2 = k(√(d²+l²) ± l). Collinear (8-69) with v0 = kh, v1,2 = 2k(h ± l), v3 = (h² − l²)/h² (formula in ohmwork lesson). General lengths/offsets: Orfanidis 22.3.7–8 numerical integral of E-field of a sinusoidal current along the second dipole, or his exponential-integral closed form 22.3.14–16. Parasitic: Zin = Z11 − Z12²/Z22.
- *Algorithm*: K×K complex solve, K ≤ 30. Instant.
- *Effort*: S (side-by-side + collinear closed forms), M (general echelon/unequal lengths via 16-point Gauss quadrature).
- *Check values*: Z12 side-by-side: 0.1λ 67.3 + j7.5; 0.25λ 40.8 − j28.3; 0.35λ 17.5 − j37.4 (Balanis Ex. 8.6, so Z1d = 90.6 + j5.1 for equal currents); 0.5λ −12.5 − j29.9; 1λ 4.0 + j17.7. Collinear: h = 0.5λ (ends touching) 26.4 + j20.0; 0.75λ 2.0 − j8.0; λ −4.1 − j0.7. Echelon d = 0.5λ: h = 0.25λ −12.9 − j22.1; h = 0.5λ −11.9 − j7.8. Three λ/2 dipoles λ/2 apart, equal voltages: edge currents 0.711 of centre, 9.4° behind [ohmwork]. Orfanidis |Z21/Z11|² = 0.58, 0.35, 0.15, 0.08, 0.05 at d = 0.125, 0.25, 0.5, 0.75, 1.0 λ [Orfanidis ch22].
- *Sources*: http://ohmwork.dev/learn/s5/mutual-coupling ; http://ohmwork.dev/learn/em3/mutual-impedance-arrays ; Orfanidis ch22.

#### 3. Hallén single-wire MoM lab (the "first numerical solver" a student can read)
- *User sees/does*: a straight centre-fed dipole; choose N (odd, 11–201), kernel (exact vs reduced), basis (delta / pulse / triangle), testing (point match vs Galerkin); see |I(z)| and phase, Zin vs N, and the matrix as a heatmap.
- *Physics*: Hallén (Orfanidis 21.3.12): (jη/2π)∫_{−h}^{h} G(z−z′) I(z′) dz′ = C1 cos kz + V0 sin k|z|, with I(±h) = 0 fixing C1. Reduced kernel G_app = e^{−jkR}/R, R = √((z−z′)² + a²). Exact kernel G = (1/2π)∫_0^{2π} e^{−jkR}/R dφ, R = √((z−z′)² + 4a² sin²(φ/2)), log-singular at z = z′; evaluated with elliptic integrals K(κ), E(κ) or the asymptotic (1/πa) ln(8a/|z|) + C near zero (Orfanidis 21.7).
- *Algorithm*: Z is symmetric Toeplitz for uniform segmentation, so only N entries need computing (first column) — O(N·q) fill, then dense LU O(N³) or Levinson O(N²). Even N = 201 is < 10 ms in wasm (my estimate). Use the half-size "wrap" trick from Orfanidis (I(−z) = I(z)).
- *Effort*: M.
- *Check values*: Orfanidis's qualitative results make good assertions: reduced-kernel solution oscillates near centre and ends and does not converge as N grows (worse at a = 0.008λ than 0.005λ); exact-kernel resistance converges; the exact-kernel current has a log singularity at the feed confined to a narrow region [Orfanidis ch21, 21.8–21.10]. Unit test: exact-kernel Zin(0.5λ, a = 0.005λ) should approach the NEC value for the same geometry within a few ohms (compute and pin once).
- *Sources*: Orfanidis ch21; Fikioris et al. on unsolvability/oscillations (https://doi.org/10.1109/tap.2013.2279423 , https://doi.org/10.1109/tap.2003.815412).

#### 4. The engine: general thin-wire MoM (triangle basis, Galerkin, mixed potential, delta gap)
- *User sees/does*: nothing directly; it powers ideas 5–20. A wire table (x1,y1,z1,x2,y2,z2, radius, segments), sources on segments/nodes, loads.
- *Physics*: thin-wire EFIE in mixed-potential form, e^{+jωt}, G(R) = e^{−jkR}/(4πR):
  Z_mn = jkη ∬ f_m f_n (t̂·t̂′) G dl dl′ − (jη/k) ∬ f_m′ f_n′ G dl dl′,
  with triangle (tent) bases on interior nodes, charge q = −I′/(jω) integrated by parts onto the bases, so no derivative of G is needed. Reduced kernel R̃ = √(|r−r′|² + ā²), ā² = (a_m² + a_n²)/2 keeps Z exactly symmetric with mixed radii. Singularity handling: e^{−jkR}/R = [e^{−jkR} − 1 + jkR]/R + 1/R − jk; the 1/R part integrates in closed form (asinh + hypotenuse terms) for linear weights on a straight segment [vcad-kernel-antenna mom.rs]. Junctions: a basis function spans the two halves at a node; at a 3-wire node add basis halves (KCL is automatic). PEC ground: image segment with sign −1 on the mirrored parametrisation.
- *Algorithm*: fill N² entries × q_outer × q_inner kernel evaluations (6×6 Gauss default in vcad), reuse each unordered segment pair for both (m,n) and (n,m) → exactly symmetric Z. LU with partial pivoting, then O(N²) solves for extra excitations. Run in a web worker; cache the LU when only the source changes.
- *Effort*: M for straight wires and junctions in free space (≈ 600–1000 lines of Rust judging by vcad's 520-line mom.rs), L to reach NEC feature parity.
- *Check values*: NEC-2 manual Example 1 (L = 0.5 m, a = 0.001 m, λ = 1 m, 7 segments, NEC sinusoidal basis): Z = 82.6979 + j46.3060 Ω; vcad's triangle Galerkin at N = 64 gives 86.18 + j46.27 [vcad nec2_benchmarks.rs]. nec2-wasm README: same dipole with 21 segments → 84.8 + j48.0 Ω. fnec-rust: 51-segment λ/2 dipole at 14.2 MHz nec2c 79.35 + j46.22 Ω, 9× refined 79.656 + j46.647 Ω (radius not given in the README; unverified which). Structural tests: Z symmetric to 1e-12 relative; reciprocity; radiated power (far-field integral) = ½Re(V I*) for lossless wires; short dipole R ≈ 20π²(l/λ)² (vcad test, 25 % tolerance at l = 0.04λ).
- *Sources*: https://docs.rs/crate/vcad-kernel-antenna/latest/source/src/mom.rs ; https://docs.rs/vcad-kernel-antenna/latest/vcad_kernel_antenna/ ; https://www.nec2.org/other/nec2prt3.pdf.

#### 5. Live Yagi-Uda designer (MoM-backed)
- *User sees/does*: 2–6 elements; drag element ends and spacings in a top view. Live: gain (dBi), 180° F/B, worst rear F/R, beamwidth, Zin, SWR on 50 Ω (or 25 Ω, as Cebik uses for beta match), animated current phase on each element (amber/blue like the "Antenna Build Lab"), and a pattern polar cut. Presets from published designs.
- *Physics*: engine (idea 4) or, as a fast first version, induced-EMF Z matrix with sinusoidal currents (Orfanidis `yagi`): Z I = [0,1,0,…]ᵀ, gain from the array of sinusoidal dipoles: g(θ,φ) ∝ |Σ_p I_p F_p(θ) e^{jk x_p sinθ cosφ}|², F_p = [cos(kh_p cosθ) − cos kh_p]/(sin kh_p sinθ).
- *Algorithm*: 3 elements × 21 segments = 63 unknowns (Cebik's models use 21 segments per element): fill + LU well under 10 ms in wasm (my estimate). 60 fps dragging is feasible; throttle to on-release for 6 elements × 41 segments if needed.
- *Effort*: M (after engine), S for the induced-EMF version.
- *Check values*: Orfanidis Ex. 22.6.2 (L = [0.50, 0.48, 0.46]λ, a = 0.003λ, x = [−0.125, 0, 0.125]λ, sinusoidal-current induced EMF): D = 8.18 dB, F/B = 18.69 dB, Z_in = 9.15 + j1.57 Ω, Z11 = 73.07 + j41.37, Z12 = 60.47 − j0.97, Z13 = 36.25 − j25.53, Z22 = 64.93 + j11.75, Z23 = 53.72 − j2.71, Z33 = 57.65 − j17.01 Ω. Six-element (a = 0.003369λ): unoptimised L = [0.510, 0.490, 0.430×4], x = [−0.25, 0, 0.31, 0.62, 0.93, 1.24] → D = 11 dB, F/B 9.84 dB; optimised L = [0.476, 0.452, 0.436, 0.430, 0.434, 0.430], x = [−0.25, 0, 0.289, 0.695, 1.018, 1.440] → D = 12.54 dB, F/B 17.6 dB [Orfanidis ch22]. NEC-4 (Cebik), 20 m, 1" aluminium elements, free space, refl 34.56 ft at 0, driver 33.00 ft at 10.455 ft, director 31.05 ft at 22.544 ft: 14.2 MHz → 8.14 dBi, F/B 25.68 dB, 25.38 + j0.93 Ω [Cebik 3l.html]. Short-boom design in wavelengths (reflector 0.512λ, driver 0.482λ, director length in the source table; spacings 0.087λ and 0.133λ, 1" elements at 14.175 MHz): 7.18 dBi, F/B 43.68 dB, 28.8 + j0.01 Ω, beamwidth 68° (NEC-4) [Cebik qyc.html]. Expect a few tenths of a dB and a few ohms difference from NEC-4 with NEC-2-class engines.
- *Sources*: Orfanidis ch22; https://antenna2.github.io/cebik/content/yagi/3l.html ; https://antenna2.github.io/cebik/content/yagi/3lyg1.html ; https://antenna2.github.io/cebik/content/quad/qyc.html ; https://electronics.mikeshelby.com/antenna-lab.html.

#### 6. Impedance/SWR sweep and Smith-chart hand-off
- *User sees/does*: frequency range + Z0; plots R, X, SWR, |S11| dB; 2:1 bandwidth; "send to Smith chart" puts the locus into the existing Smith tab for stub matching.
- *Physics*: Γ = (Z − Z0)/(Z + Z0), SWR = (1+|Γ|)/(1−|Γ|). Lossy feedline transform outside MoM (as innerpulse's modeller does).
- *Algorithm*: refill + LU per frequency (Z depends on k). 50 points × 63 unknowns ≈ well under 0.5 s (my estimate). Spread frequencies across 2 workers (xnec2c does the same by forking per frequency step). Optional: interpolate Z_mn across frequency on a coarse grid (unverified speed-up; standard trick, not in sources read).
- *Effort*: S after engine.
- *Check values*: Cebik 20 m Yagi sweep: 14.0 → 27.04 − j13.25 Ω (SWR 1.665 on 25 Ω); 14.35 → 22.90 + j12.96 Ω (1.723) [Cebik 3l.html]. Resonance search: bisection on Im Z (vcad `find_resonance`).
- *Sources*: Cebik 3l.html; https://www.xnec2c.org/ ; https://www.innerpulse.net/portfolio/antenna.

#### 7. Far field from currents + Average Gain Test badge
- *User sees/does*: pattern cuts and 3-D surface from computed currents; a "model health" badge showing AGT (radiated/input power) and |Z − Zᵀ|.
- *Physics*: far field of segment n with tent current: E_θ ∝ −jωμ/(4πr) e^{−jkr} Σ_n (t̂_n·θ̂) ∫ I_n(s) e^{jk r̂·r(s)} ds; G(θ,φ) = 4π U/P_in. AGT: G_ave = (1/4π)∮ G dΩ, should be 1 in free space (2 over perfect ground) for lossless models; 0.95–1.05 pass, 0.90–1.10 usable, < 0.8 or > 1.2 suspect [Cebik amod55].
- *Algorithm*: N segments × M directions; 5° grid = 2,664 directions × 100 segments, trivial.
- *Effort*: S.
- *Check values*: λ/2 dipole directivity 1.641 (2.15 dBi) = 4/Cin(2π); HPBW 78° [ohmwork]. NEC example 1 input power = radiated power = 4.6029 mW at 1 V (efficiency 100 %) [NEC-2 manual].
- *Sources*: https://www.antenna2.net/cebik/content/amod/amod55.html ; http://wireless.ictp.it/school_2005/download/nec2/nec_part4.pdf.

#### 8. Convergence lab ("how many segments?")
- *User sees/does*: plot Zin vs N (log axis) for the same dipole with: pulse + point matching (MININEC-like), triangle Galerkin (engine), NEC sinusoidal (if nec2 crate is linked), Hallén exact/reduced; shade the region where Δ/a < 8 or Δ > 0.1λ.
- *Physics/rules*: NEC-2: Δ < 0.1λ (0.05λ in critical regions), Δ > 1e-3 λ, Δ/a > 8 for < 1 % error with the thin-wire kernel (≈ 2 with the extended kernel), 2πa/λ ≪ 1; odd segment counts so a source sits on the centre segment [nec2.org Section II; Cebik amod3]. Galerkin MPIE conditional convergence when Δ approaches a is caused by the singularity approximation [Davidson 2021].
- *Algorithm*: 10–15 solves with N up to 300; < 1 s in a worker (my estimate).
- *Effort*: S–M.
- *Check values*: MININEC, λ/2 dipole a = 0.001λ at 0.5λ over PEC: 10 seg 74.073 + j20.292, 20 seg 75.870 + j21.877, 30 seg 76.573 + j23.218, 40 seg 76.972 + j24.053, 50 seg 77.222 + j24.517 Ω (slow convergence); bent 45° dipole: 10 seg 11.509 − j76.933 → 50 seg 11.861 − j41.988 Ω [Lewallen, QST Feb 1991]. Cebik's practical test: +50 % segments twice; results should stop changing.
- *Sources*: https://www.nec2.org/part_3/secii.html ; http://www3.arrl.org/files/file/Technology/tis/info/pdf/9102018.pdf ; https://doi.org/10.1109/tap.2021.3076520.

---

### LATER

#### 9. Perfect ground and image theory: monopoles and height-above-ground
- *User sees/does*: toggle PEC ground; slide height h of a horizontal dipole and watch Zin swing around 73 Ω with period λ/2; elevation pattern with lobes; monopole on ground shows half the dipole impedance.
- *Physics*: image of (Jx, Jy, Jz) at (x, y, z) is (−Jx, −Jy, +Jz) at (x, y, −z); add image contributions into the same N×N matrix (MININEC's K = 1..2 loop; vcad mirror_segment). Far field: direct + image with array factor 2j sin(kh cosθ) (horizontal) or 2 cos(kh cosθ) (vertical).
- *Algorithm*: fill time × 2.
- *Effort*: S.
- *Check values*: monopole over PEC (fnec): 39.58 + j23.21 Ω nec2c 26 segments, 39.678 + j23.448 at 9× mesh ≈ half of the dipole value. Cebik NEC-4 resonant dipole over *average ground* (14 MHz, d = 1e-4 λ): free space 0.4848λ/72.79 Ω; h = λ/4 0.4802λ/80.42 Ω; λ/2 0.48795λ/69.94 Ω; 3λ/4 0.4826λ/74.23 Ω; λ 0.48655λ/71.90 Ω [Cebik cut.html]. Horizontal wire over PEC: NEC requires √(h²+a²) > 1e-6 λ and h several radii [nec2.org].
- *Sources*: https://antenna2.github.io/cebik/content/wire/cut.html ; https://github.com/dc0sk/fnec-rust.

#### 10. Real ground by reflection-coefficient approximation (RCA)
- *User sees/does*: ground presets (sea water, average εr = 13 σ = 5 mS/m, poor, dry); elevation pattern with Brewster-angle null for vertical polarisation; impedance computed with RCA images, with a red warning below 0.2λ.
- *Physics*: image multiplied by Fresnel coefficients with complex εc = εr − jσ/(ωε0): R_v = [εc cosθ − √(εc − sin²θ)]/[εc cosθ + √(εc − sin²θ)], R_h = [cosθ − √(εc − sin²θ)]/[cosθ + √(εc − sin²θ)], θ from the normal, evaluated per source/observation pair from the image point.
- *Algorithm*: same cost as PEC images plus a complex sqrt per pair.
- *Effort*: M.
- *Check values*: NEC manual: RCA "fast but of limited accuracy… should not be used for structures close to the ground"; reasonable for near fields at "several tenths of a wavelength"; Sommerfeld/Norton costs about 4× free space [nec2.org]. Cebik: safest RCA limit for horizontal wires ≈ 0.2λ (RCA and S-N track to 0.1λ then diverge) [Cebik amod99]. Sea water, 0.2/0.35λ two-dipole array: RCA 97.69 + j84.09 Ω vs corrected Sommerfeld 97.84 + j83.40 Ω [nec2-rs deviations].
- *Sources*: https://antenna2.github.io/cebik/content/amod/amod99.html ; https://doi.org/10.2172/1107294 ; https://github.com/CyberDev-space/nec2-rs/blob/main/docs/nec2c-deviations.md.

#### 11. Lumped loads: resistors, loading coils, traps, capacitance hats
- *User sees/does*: click a segment, add series R/L/C or parallel trap; e.g., a short centre-loaded whip, a trap dipole for two bands.
- *Physics*: add Z_L(ω) to the diagonal entry of the loaded basis (delta-gap port): Z_mm += Z_L. Series RLC: R + jωL + 1/(jωC).
- *Algorithm*: O(1) per load; LU must be redone.
- *Effort*: S.
- *Check values*: NEC-2 Example 1 with LD 0 (series 10 Ω, 3 nH, 53 pF) on the feed segment at 299.8 MHz: Z goes from 82.6979 + j46.3060 to 92.6979 + j41.9407 Ω, i.e. exactly +10 Ω and +jωL + 1/(jωC) = −j4.365 Ω [NEC-2 manual] — a clean unit test that loads at the feed add in series.
- *Sources*: https://www.nec2.org/other/nec2prt3.pdf ; https://www.nec2.org/part_3/examples/ex1.html.

#### 12. Conductor loss and efficiency
- *User sees/does*: copper/aluminium/steel/custom σ; efficiency, loss resistance, gain vs directivity; thin steel wire on 80 m shows how bad it gets.
- *Physics*: per-unit-length internal impedance of a round wire Z_i = (k_w/(2πaσ)) J0(k_w a)/J1(k_w a), k_w = √(−jωμσ); asymptotes R_dc = 1/(πa²σ) and R_hf = 1/(2πaσ δ), δ = √(2/(ωμσ)). Add Z_i × segment-weighting to the diagonal (Galerkin: ∫ f_m f_n Z_i dl).
- *Effort*: S.
- *Check values*: nec2-rs found a bug in nec2c 1.3.1's `zint` (missing returns; constant exponent e4 for e-4): 80 m dipole of 0.2 mm steel → nec2c 198 + j72 Ω, 36.4 % vs corrected 688 − j129 Ω, 9.6 %; ordinary HF copper changes only 69.900 → 69.907 Ω [nec2-rs deviations]. Use this as a regression test and as a teaching story.
- *Sources*: nec2-rs deviations doc.

#### 13. Feed models: delta gap vs magnetic frill
- *User sees/does*: switch feed model; see feed-region current and Zin; shows why "input susceptance" depends on gap model on thick wires.
- *Physics*: delta gap E_in = V0 δ(z); frill (coax with inner radius a, outer b): E_in(z) = V0/(2 ln(b/a)) [e^{−jkR_a}/R_a − e^{−jkR_b}/R_b], R_a = √(z²+a²), R_b = √(z²+b²) [Orfanidis 21.2.3]. Point-matched Pocklington cannot sample a very narrow gap densely enough (Butler & Pearson 1975).
- *Algorithm*: frill needs RHS integration over several segments (Galerkin) — trivial cost.
- *Effort*: S.
- *Check values*: as b → a the frill RHS → delta gap; Zin difference should shrink with ka.
- *Sources*: Orfanidis ch21; https://doi.org/10.1109/tap.1975.1141054 ; https://doi.org/10.1109/8.384200.

#### 14. King's three-term current vs sinusoidal vs MoM
- *User sees/does*: overlay the three current shapes and the resulting Zin for L = 0.5–2λ; see the sinusoidal approximation predict infinite impedance at L = λ while the others do not.
- *Physics*: I(z) = A1 sin k(h−|z|) + A2 [cos kz − cos kh] + A3 [cos(kz/2) − cos(kh/2)] (unprimed form; Orfanidis 21.6.3), coefficients from King's design equations (21.6.12–13); good for l ≤ 1.25λ, and a 3-term fit to the exact Hallén current is accurate to ~2λ (4-term to 3λ). Least-squares fit `kingfit`.
- *Algorithm*: 32-point Gauss–Legendre integrals; 3×3 solve.
- *Effort*: S.
- *Check values*: Orfanidis Ex. 21.6.1 (L = λ and 1.5λ, a = 0.005λ) prints coefficient vectors (e.g., 0.2737 + j0.2779 appears in the l = λ case; full vector to transcribe from ch21 p. 868).
- *Sources*: Orfanidis ch21 (king.m, kingeval.m, kingfit.m in the BSD-licensed toolbox).

#### 15. Optimisation loop: maximise Yagi gain/F-B subject to SWR
- *User sees/does*: pick variables (lengths, spacings), bounds, weighted goals (gain, F/B, SWR over a band); watch the design evolve live.
- *Physics*: objective F = Σ w_i reduce_f(goal_i(f)); constraints by penalty.
- *Algorithm*: Nelder–Mead (xnec2c and AntennaSim use it) or PSO (xnec2c). Each evaluation = a small sweep (3–5 frequencies × 63–120 unknowns) ≈ 10–50 ms in wasm (my estimate) → hundreds of evaluations in seconds. Run in a worker, post best-so-far every 100 ms.
- *Effort*: M.
- *Check values*: should rediscover Orfanidis' optimised 6-element (D ≈ 12.5 dB) starting from the unoptimised one; CyberDev's modeller reports a 3-element 20 m Yagi 10 m above average ground at 41 + j0 Ω, 11.7 dBi, 22 dB F/B after its search (engine-specific).
- *Sources*: https://www.xnec2c.org/ ; https://github.com/EA1FUO/AntennaSim ; https://github.com/CyberDev-space/antenna-modeler.

#### 16. Characteristic mode analysis (CMA) from the Galerkin Z
- *User sees/does*: pick a wire structure; table and plot of eigenvalues λ_n vs frequency, modal significance MS_n, characteristic angle; click a mode to see its current and pattern. "Where should I feed this?" becomes visible before any port exists.
- *Physics*: Z = R + jX, X J_n = λ_n R J_n; MS_n = 1/√(1+λ_n²); α_n = 180° − atan(λ_n); resonance at λ_n = 0. Requires a symmetric Z (Galerkin), which idea 4 provides.
- *Algorithm*: symmetrise R and X, form R^{−1/2} via symmetric eigen of R with eigenvalue floor (R can be near-singular, especially with image ground), then symmetric eigen of R^{−1/2} X R^{−1/2} (VE3KSM approach). O(N³), ~3–5× an LU (my estimate). Mode tracking across frequency by correlating eigenvectors.
- *Effort*: M.
- *Check values*: a straight wire's first mode resonates near the half-wave length (≈ 0.48λ; check against idea 1). FahdilOuro's Python RWG CMA matched AToM: R to 0.02 %, rectangular-loop resonances 247.0/266.7 MHz vs 247.5/266.1 MHz.
- *Sources*: https://github.com/Sergio-Slobodrian/VE3KSM-Antenna-Studio/blob/main/backend/internal/mom/cma.go ; https://github.com/FahdilOuro/Antenna_Solver_MoM ; https://www.hft.uni-hannover.de/en/forschung/projektbeispiele/characteristic-modes/characteristic-mode-computation-with-method-of-moments.

#### 17. Receiving antennas and wire scattering (plane-wave excitation)
- *User sees/does*: incident plane wave at angle θ with polarisation; current on a short-circuited wire (scatterer), open-circuit voltage, Thevenin model; bistatic RCS of a wire vs length (resonance peak near λ/2).
- *Physics*: RHS V_m = ∫ f_m t̂·E_inc dl, E_inc = E0 p̂ e^{−jk·r}; for a wire on z: E_in(z) = E0 sinθ e^{jkz cosθ} [Orfanidis 21.2.4]. Open-circuit voltage via reciprocity V_oc = −(1/I_in)∫ E_inc I_tx dl.
- *Algorithm*: reuse LU; each incidence angle is an O(N²) back-substitution, so a full RCS sweep over 360 angles is cheap.
- *Effort*: S–M.
- *Check values*: Thevenin impedance equals transmit Zin (reciprocity), and receive pattern equals transmit pattern [Orfanidis 21.5].
- *Sources*: Orfanidis ch21; http://www.antennasim.com (rotemTsafrir/antenna_sim).

#### 18. Phased dipole array with coupling: active impedance vs scan angle
- *User sees/does*: N-element dipole array, scan slider; per-element active Z and |Γ| plotted vs scan; pattern with and without coupling; compare with infinite-array Toeplitz sum.
- *Physics*: Z_a,m = Σ_n Z_mn I_n / I_m; infinite array Z_D = Σ_p Σ_q Z_mn,pq e^{j(p−m)βx} e^{j(q−n)βy}; active element gain G_e = G_i (1 − |Γ|²); a λ/2 × λ/2 cell's element gain ≤ π (4.97 dBi) at broadside, ∝ cosθ0 [ohmwork, citing Balanis 8.7]. Orfanidis ex.: 15-element Dolph 20 dB array steered to 120° with/without coupling.
- *Algorithm*: induced-EMF K×K (K ≤ 64) → instant; or engine with K × 11 segments (≤ 700 unknowns, ~0.5 s).
- *Effort*: M.
- *Check values*: Balanis Ex. 16.3 (via ohmwork): designed null at 30° becomes a −35 dB dip at 32.5° once coupling is included.
- *Sources*: http://ohmwork.dev/learn/em3/mutual-impedance-arrays ; Orfanidis ch22.

#### 19. NEC deck import/export and regression suite
- *User sees/does*: paste a `.nec` deck (GW, GE, GN, EX, LD, FR, RP, EN subset) and solve; export the current model for 4nec2/xnec2c/EZNEC users.
- *Algorithm*: parser + mapping; the `nec2-deck` crate already parses full decks (MIT).
- *Effort*: M (subset), S if the nec2 crate is adopted.
- *Check values*: NEC-2 manual examples 1–4 decks transcribed by Cebik (amod86); nec2-rs runs 143 decks compared number-by-number with nec2c.
- *Sources*: https://antenna2.github.io/cebik/content/amod/amod86.html ; https://github.com/CyberDev-space/nec2-rs.

#### 20. Loops and folded dipoles (with the close-wire warning)
- *User sees/does*: square/circular loop of circumference C/λ 0.1–2; folded dipole spacing slider; see small-loop R ∝ (C/λ)⁴ and the folded dipole's ≈ 4× impedance step-up.
- *Physics*: engine; segment alignment between close parallel wires.
- *Effort*: S after engine.
- *Check values*: small-loop R_r = 20π²(C/λ)⁴ Ω (standard; vcad tests the scaling); folded dipole ≈ 4 × 73 ≈ 292 Ω (standard textbook value, unverified here). NEC-2 cannot model loops smaller than about 0.1λ circumference [Cebik amod3]; close parallel wires need aligned segment junctions and spacing of several radii [nec2.org].
- *Sources*: https://antenna2.github.io/cebik/content/amod/amod3.html ; vcad docs.

---

### AMBITIOUS

#### 21. Sommerfeld–Norton real ground
- *User sees/does*: low dipoles and ground-mounted verticals over real earth with correct impedance and ground wave.
- *Physics*: Sommerfeld integrals for the half-space Green's function, tabulated on a (ρ, z+z′) grid and interpolated (NEC's SOMNEC; nec2c folds SOMNEC in). NEC-2 uses it for wire–wire only; ≈ 4× fill cost.
- *Algorithm*: port the Sommerfeld routines from nec2-rs (MIT) rather than from nec2c (it has three Sommerfeld bugs: `evlua` path, `gshank` convergence test, `intrp` stale coefficients in sweeps). Table build per frequency in a worker.
- *Effort*: L.
- *Check values*: nec2c-wasm warns GN 2 is untrustworthy within ~0.05λ of the surface (feed R ~92 % out at 0.02λ; mesh refinement does not help); nec2++ holds to ~0.01λ. nec2-rs `cr051`: 2-segment wire 0.0005λ above ground: 127.96 − j1332.4 Ω (fixed) vs 134.95 − j1258.6 Ω (nec2c).
- *Sources*: https://www.npmjs.com/package/nec2c-wasm ; nec2-rs deviations; https://qsl.net/5b4az/pages/nec2.html.

#### 22. RWG surface MoM for strips, plates and bowties
- *User sees/does*: flat metal shapes (strip dipole, bowtie, plate scatterer), current density arrows on triangles, RCS of a plate.
- *Physics*: RWG basis f_n = (l_n/2A±) ρ± on the triangle pair sharing edge n; EFIE mixed potential; Galerkin → symmetric Z (needed for CMA). Strip of width s ≈ wire of radius 0.25 s (Makarov).
- *Algorithm*: unknowns = interior edges. A 0.5λ × 0.5λ plate at λ/10 mesh ≈ a few hundred edges (my estimate); Makarov's MATLAB core (`impmet.m`) is < 70 lines. Dense LU limit in wasm ≈ 1000–1500 unknowns for "seconds" (my estimate).
- *Effort*: L.
- *Check values*: strip dipole impedance vs equivalent-radius wire (idea 4); Makarov book examples; DiffMoM.jl verifies energy balance within 2 %.
- *Sources*: https://ece.wpi.edu/books/mat/papers/mom_solver_description.pdf ; https://doi.org/10.1109/74.979384 ; https://www.sciencedirect.com/science/article/abs/pii/S001046552600295X.

#### 23. Time-domain view by inverse FFT of a sweep
- *User sees/does*: Gaussian pulse fed into a dipole; the feed current rings and the far-field pulse shows end reflections — connects antenna Z(f) to the transmission-line transient tab.
- *Physics*: I(t) = IFFT{V(f)/Z(f)} with V(f) Gaussian; radiated field ∝ jω Σ I_n(f) …; need Hermitian extension and many frequencies (≥ 256).
- *Algorithm*: 256 solves × small N — seconds; cache; or MoM-interpolate in frequency.
- *Effort*: M.
- *Check values*: ring-down period ≈ 2L/c (round-trip along each arm, standard; unverified here).
- *Sources*: none specific (derived idea).

#### 24. Adjoint gradients for optimisation
- *Physics*: symmetric Z makes the adjoint "one extra solve against the same factorization" (vcad design note); dZ/dθ from analytic fill derivatives or complex-step.
- *Effort*: M–L. *Sources*: vcad mom.rs; DiffMoM.jl (MIT, Julia, adjoint pipeline, dense LU, N ≲ 1000).

#### 25. Near-field heatmap from MoM currents
- *User sees/does*: |E| or instantaneous E around a Yagi in the plane of the elements, animated — reuses the Antennas tab's interference map but with real currents instead of point sources.
- *Physics*: field of each tent/pulse segment in closed form (NEC computes fields of sinusoidal currents in closed form) or numeric quadrature; avoid evaluating within a radius of a wire.
- *Algorithm*: 200×200 grid × 100 segments × 4 quadrature points = 16 M evaluations ≈ 0.3–0.5 s in wasm (my estimate from 14 ns/eval native); compute once per solve, animate phase by multiplying by e^{jωt} (cheap).
- *Effort*: M.
- *Sources*: https://github.com/rotemTsafrir/antenna_sim (2-D field slices with MoM wires); NEC-2 manual Example 1 near-field check (Ez small at match points).

---

## 3. Niche and unusual ideas

1. **"An equation with no solution" demo.** Reduced-kernel Hallén with a delta gap has, strictly, no solution; numerical currents oscillate wildly near the feed and ends and get worse as N grows, while the exact kernel converges (Orfanidis 21.8; Fikioris & Tastsoglou). Show both side by side with an N slider. Effort S (falls out of idea 3). Few tools show a method failing on purpose.
2. **Toeplitz structure viewer.** Show |Z_mn| as a heatmap; for a straight uniform wire every diagonal is constant (one column defines Z); a Yagi of equal-segment parallel elements is block-Toeplitz. Show condition number vs N and vs Δ/a. Teaches why fill can be O(N). Effort S.
3. **Induced EMF vs full MoM at resonance.** Induced EMF puts a 0.001λ dipole's resonance at 0.4775λ with 64 Ω; NEC-4 puts a 1e-3λ-diameter dipole at 0.4777λ with 72.06 Ω (Cebik). The resonant *length* agrees but R differs by ~8 Ω, because the sinusoidal current is wrong near the feed. A one-screen lesson in what "approximation" means. Effort S.
4. **NEC-2's radius-step error, live.** NEC-2 uses the Wu–King charge condition at junctions of unequal radius (log rule); NEC-4 solves a small charge problem per junction. momwire reports NEC-4.2's rule lands within hundredths of an ohm of NEC-4.2, "where the NEC-2 rule is off by 10 to 200 ohms" on radius steps/T junctions; Cebik: stepped-diameter Yagi elements are a classic NEC-2 failure (Leeson correction). Let the user build a tapered element and toggle a "NEC-2 junction rule". Effort M.
5. **MININEC pulse-overlap at bends.** The bent dipole needs > 30 segments where the straight one needs 10, and length tapering near the bend recovers accuracy with 14 segments (Lewallen). Animate pulses straddling a corner. Effort S–M.
6. **Ground-height impedance oscillation.** Horizontal λ/2 dipole: 80.42 Ω at λ/4, 69.94 Ω at λ/2, 74.23 at 3λ/4 (NEC-4, average ground, Cebik). Explain with mutual impedance to the image (−Z12 at spacing 2h). Effort S with idea 2 alone (image = second dipole with opposite current).
7. **Element-gain ceiling of a big array.** A λ/2 × λ/2 cell can never exceed π (4.97 dBi) at broadside; scan blindness as |Γ| → 1. Effort S as a calculator, M with real coupling.
8. **Strip ↔ wire equivalence.** a_eq = 0.25 × strip width (Makarov). Let the user compare a PCB-trace dipole with a round wire; ties into vcad's note that FR-4 shifts resonance by ≈ 1/√ε_eff (which the thin-wire model ignores). Effort S.
9. **Model-health badges as a habit.** Always show reciprocity error |Z12 − Z21|, AGT, and Δ/a / Δ/λ warnings next to every answer, the way nec2-rs prints `WARNING:` lines and vcad turns validity limits (Δ ≥ 4a, Δ ≤ λ/8, ka ≤ 0.1) into hard errors. Teaches "is this number trustworthy?" Effort S.
10. **The "73 Ω is 30·Cin(2π)" derivation trail.** Interactive integrand of the radiated power (far field) vs the induced-EMF integrand (near field on the wire): same R, only the near-field one gives X. Effort S.
11. **Receiving-mode Thevenin lab.** Plane wave on a dipole; compare short-circuit current × Zin with open-circuit voltage (Orfanidis 21.5); vary load and show maximum power at conjugate match. Effort S.
12. **NEC-5 "razor-blade" slow convergence.** momwire's `RazorSolver` reproduces NEC-5's O(1/N) impedance walk with tent basis + razor-blade testing. A convergence-rate comparison (point matching, Galerkin, razor) is a rare teaching item. Effort M.

---

## 4. Existing tools worth studying

| Name | URL | Licence | Does well | Lacks / bad at | Borrow |
|---|---|---|---|---|---|
| **nec2 / nec2-deck / nec2-wasm (nec2-rs)** | https://github.com/CyberDev-space/nec2-rs | MIT | Full NEC-2 in Rust (wires, patches, loads, TL/NT, RCA and Sommerfeld ground, symmetry), deps only `num-complex`, no threads/files, wasm build on npm, 143-deck regression vs nec2c, fixes nec2c bugs | Very new (v0.2.0, Nov 2026, 0 stars); NEC-style API "will change before 1.0"; point-matched (Z not symmetric, so no CMA) | Adopt as "pro engine" or reference oracle in tests; its deviations doc is a bug catalogue |
| vcad-kernel-antenna | https://docs.rs/vcad-kernel-antenna/latest/vcad_kernel_antenna/ | not seen (unverified) | Clean Rust triangle-Galerkin MPIE, analytic 1/R singularity, symmetric Z, image ground, validity gates as errors, NEC example tests | Free space + PEC only (M0/M1), mm units | Kernel split and pair-integral code structure for idea 4 |
| fnec-rust | https://github.com/dc0sk/fnec-rust | "Other" | Rust Hallén solver for junctioned wires, MPIE alternative, GPU (WGSL) staging, numbers vs nec2c | Experimental; Pocklington paths "known to diverge" | Validation numbers; solver comparison ideas |
| nec2c | https://github.com/KJ7LNW/nec2c/ | Public domain (GitHub repo carries GPL-3 file; FreeBSD port lists PD) | C translation with SOMNEC built in | Old code, bugs listed by nec2-rs | Reference for algorithms; PD text |
| xnec2c | https://www.xnec2c.org/ | GPL-3.0 | GUI, per-frequency forking, built-in Nelder–Mead/PSO optimiser over symbolic variables, live plots | GPL (cannot copy into MIT/Apache code) | UX: fitness-goal grid, live sweep during optimisation |
| NEC2++ (necpp), PyNEC, python-necpp | https://github.com/tmolteno/necpp , http://github.com/tmolteno/python-necpp | GPL-2.0 (PyPI lists GPL-3.0-only) | C++ library, error detection, Python | GPL | Ground near 0.01λ handled better than nec2c (per nec2c-wasm) |
| nec2c-wasm | https://www.npmjs.com/package/nec2c-wasm | not stated in excerpt (nec2c is PD) | Prebuilt 259 KB wasm, no threads; ~3–4× native runtime | Fresh instance per call (global state) | Evidence for wasm slowdown; GN 2 caveat |
| @necpp-engine/wasm | https://npm.io/package/@necpp-engine/wasm | GPL-2.0-or-later | Worker mode, keep factorisation alive, memory notes | GPL; 1.3 MB | API design: prepare → factor → many excitations |
| pymininec / MiniNec | https://github.com/schlatterbeck/pymininec , https://github.com/schlatterbeck/MiniNec | "Other" | Faithful MININEC-3 in Python, tests against BASIC, corrected elliptic constants | CLI only | Pulse/charge-pulse bookkeeping, tapering |
| jMiniNEC article | https://durnan.org/jmininec-article | unverified | Readable derivation of MININEC kernel split with elliptic integral | Perfect ground only | Exposition style for an in-app "how it works" page |
| mininecjs | https://github.com/renaatd/mininecjs | unverified | MININEC in the browser (C++→wasm, Vue) | Small project | Proof of concept |
| Orfanidis EWA toolbox | https://www.mathworks.com/matlabcentral/fileexchange/4456-electromagnetic-waves-antennas-toolbox | BSD-style (license.txt) | `hallen`, `hallen2-4`, `pockling`, `king`, `kingfit`, `imped`, `impedmat`, `yagi`, `kernel` (exact kernel via elliptic functions), `resonant` | MATLAB | Port function-by-function into `rf-core`; book gives numbers |
| momwire | https://github.com/stevenmburns/momwire | MIT | Python MoM with B-spline Galerkin, NEC-2 sinusoidal twin, NEC-4.2 junction rule, NEC-5 razor twin, H-matrix | Python | Junction-rule and convergence comparisons |
| Antenna_Solver_MoM / harmolab | https://github.com/FahdilOuro/Antenna_Solver_MoM , https://github.com/FahdilOuro/harmolab | MIT (Antenna_Solver_MoM); harmolab not seen | RWG (Makarov port) + CMA validated vs AToM | Python | RWG + CMA pipeline |
| VE3KSM Antenna Studio | https://github.com/Sergio-Slobodrian/VE3KSM-Antenna-Studio | unverified | Go MoM with CMA (`cma.go`) handling near-singular R | — | CMA numerics with eigenvalue floor |
| DiffMoM.jl | https://github.com/jake-w-liu/DiffMoM.jl | MIT | Differentiable RWG EFIE, adjoint, dense LU N ≲ 10³ | Julia, surfaces only | Adjoint formulation |
| Makarov "Antenna and EM Modeling with MATLAB" | https://ece.wpi.edu/books/mat/papers/mom_solver_description.pdf | book code | Short RWG scripts (rwg1–5, impmet) | MATLAB | Minimal RWG reference |
| openEMS (contrast) | https://github.com/thliebig/openEMS | GPL-3 (CSXCAD LGPL-3) | FDTD (EC-FDTD), dielectrics, NF2FF, SAR | Time-stepping 3-D grids, far too heavy for live wasm | Shows when MoM is the wrong tool (dielectrics, patches) |
| CyberDev antenna-modeler | https://github.com/CyberDev-space/antenna-modeler | MIT | MMANA-style wire table, templates tuned to resonance, worker, three.js, own SVG Smith | Web stack (TS/React) | Template list, element-editor UX |
| AntennaSim | https://github.com/EA1FUO/AntennaSim | unverified | 17 templates, Nelder–Mead, NanoVNA .s1p overlay, wasm mode | nec2c-based | `.s1p` overlay idea (compare with measurement) |
| Antenna Build Lab | https://electronics.mikeshelby.com/antenna-lab.html | n/a (web) | Triangle-basis MoM in browser, animated current phase, Sommerfeld correction, accessibility | Closed | Current-phase animation colours, keyboard nudges 0.001λ |
| aNOWysis wire antenna | https://anowysis.com/analysis-tools/electrical/rf/wire-antenna/ | n/a (web) | Galerkin MPIE, 30 wires / 240 segments, efficiency, sweep | Closed | Segment table with Δ/a column |
| circuitpark moments | https://circuitpark.io/moments/ | n/a (web) | Pocklington MoM, up to 5000 segments | Closed | Scale warning text |
| antennasim.com | https://github.com/rotemTsafrir/antenna_sim | unverified | 2-D animated fields with self-consistent MoM wires, PEC plane | 2-D slice, normalised units | Field animation with passive wires |
| Ohmwork lessons | http://ohmwork.dev/learn/em3/mutual-impedance-arrays | n/a (web) | Textbook-grade numbers with sims | — | Check values (used heavily above) |
| NEC-4.2 / NEC-5 (LLNL) | https://softwarelicensing.llnl.gov/product/nec-v50 | Commercial (individual from $110) | NEC-4 junction/kernel fixes; NEC-5 = mixed potential with RWG/rooftop bases | Licensed, NEC-5 unmaintained | Formulation choices (NEC moved to mixed potential) |

**Rust linear algebra for wasm32 (dense complex LU):**
- `nalgebra`: all pure-Rust decompositions (LU partial/full pivot, complex) work out of the box on `wasm32-unknown-unknown`; `nalgebra-lapack` does not compile for wasm [nalgebra docs]. Simplest choice.
- `faer` (MIT, v0.24): fastest for medium/large dense matrices; `partial_piv_lu`, `self_adjoint_eigen`, `eigen` (useful for CMA). Must use `default-features = false, features = ["std","linalg"]` on wasm, because the default `rayon` feature pulls `spindle → atomic-wait`, which has no wasm port; `getrandom` may need the `wasm_js` backend if `rand` is enabled. Its `gemm` backend has no wasm-SIMD microkernel, so `+simd128` gave no speed-up in one measured sparse case [geode-fem spike].
- `ndarray-linalg`: LAPACK bindings only; does not build for wasm [issue #121, README].
- `numeris`: pure Rust, no-std, complex LU/QR/SVD via `complex` feature; competitive at small sizes [docs.rs].
- A hand-written ~40-line complex LU is fine for N ≤ 500 (see timing below) and avoids dependencies in `rf-core`.

**Timing (measured natively here, scaled to wasm by my estimate).** Naive right-looking complex LU, partial pivoting, row-major, compiled `-O3` on the research sandbox (unknown x86-64, 1 thread):

| N | native LU | est. wasm laptop (×2–3.4) | est. wasm phone (×2 more) | complex LU flops (8/3 N³) |
|---|---|---|---|---|
| 50 | 0.04 ms | ~0.1 ms | ~0.2 ms | 3.3e5 |
| 100 | 0.28 ms | ~0.6–1 ms | ~2 ms | 2.7e6 |
| 200 | 1.9 ms | ~4–7 ms | ~10–15 ms | 2.1e7 |
| 300 | 6.3 ms | ~13–21 ms | ~30–45 ms | 7.2e7 |
| 500 | 49 ms | ~100–170 ms | ~0.2–0.35 s | 3.3e8 |
| 800 | 225 ms | ~0.45–0.8 s | ~1–1.5 s | 1.4e9 |

Wasm factors: 2–3.4× slower than native for matrix multiply without SIMD (Jangda et al.), 2.6× in the geode-fem wasm spike, 3–4× for nec2c-wasm. Fill usually dominates at these N: one e^{−jkR}/R evaluation cost ~14 ns natively here; with 6×6 quadrature per segment pair, N = 300 costs 90,000 × 36 × 14 ns ≈ 45 ms native, ~100–150 ms wasm (my estimate), more than the LU. Remedies: exploit symmetry (compute half), Toeplitz reuse for equal-length collinear/parallel segments, 2-point quadrature for far pairs (NEC-2 switches to approximate integration beyond 1λ, as its output header says), closed-form fields of sinusoidal currents (NEC), and two web workers splitting rows. Memory: N = 500 complex f64 = 4 MB.

---

## 5. Pitfalls

**Numerical**
- Reduced (approximate) kernel + delta gap: Hallén/Pocklington have no exact solution; refinement gives growing oscillations, not convergence. Use the exact kernel or a Galerkin MPIE with careful singularity handling, or the effective-current remedy (Fikioris) [Orfanidis ch21; Tastsoglou & Fikioris 2013].
- Point-matched Pocklington with pulse bases converges poorly: match points cannot resolve a narrow gap, and slope discontinuities in the current spoil the scattered field (Butler & Pearson 1975). Prefer Hallén or Galerkin MPIE for teaching code.
- Δ/a too small: thin-wire kernel needs Δ/a > 8 for < 1 % field error (≈ 2 with extended kernel); at bends never let one segment's centre fall inside another's radius [nec2.org]. Δ < 1e-3 λ causes loss of precision in NEC's constant/cosine terms. Mixed-potential Galerkin diverges "exponentially" when Δ → a unless the singularity is integrated accurately (Davidson 2021).
- Large radius steps and unequal-radius angular junctions: NEC-2 is inaccurate; some models never converge (folded X beam example) [Cebik; nec_part4]. Close parallel wires need aligned segment junctions; wires should be several radii apart; overlapping segments can make Z singular.
- Ground: RCA wrong below ~0.1–0.2λ for horizontal wires; nec2c Sommerfeld untrustworthy below ~0.05λ; wires touching lossy ground are a special case (fnec refuses them). MININEC-type ground gives absurd gains very close to ground ("45 dB gain at 0.110 feet" anecdote) [Lewallen].
- Exact kernel near z = 0: elliptic-integral evaluation loses precision when κ′ < √ε (about 1.5e-8); switch to the log asymptote (1/πa) ln(8a/|z|) + C below z_min [Orfanidis 21.7].
- Si/Ci for large arguments: series cancellation; use asymptotic auxiliary functions beyond x ≈ 4. Ci(u2) and ln v3 both blow up for touching collinear dipoles; combine analytically [ohmwork].
- Sinusoidal-current induced EMF fails at L = nλ (sin kh = 0 → infinite impedance) — a limitation of the assumed current, not physics [Orfanidis 22.3].
- Pivot ratio: report smallest/largest pivot (nec2-rs prints it) and refuse ill-conditioned systems instead of printing garbage.
- Frequency sweeps with tabulated ground: invalidate cached interpolation coefficients per frequency (nec2c bug 4).

**Physics/teaching mistakes**
- Quoting 73 + j42.5 Ω as "the dipole impedance" without the radius dependence of X near λ/2 and of the resonant length (0.457–0.488λ for a/λ from 1e-2 to 1e-5).
- Confusing impedance at the current maximum with input impedance (Z_in = Z_m/sin²(kl/2)); identical only for λ/2.
- Treating equal voltages as equal currents in an array; ignoring coupling moves nulls and fills them (Balanis Ex. 16.3).
- 180° F/B vs worst rear F/R: a "61 dB F/B" short-boom Yagi can have much worse rear lobes off-axis (Cebik warns).
- Comparing free-space gain (dBi) with gain over ground (adds up to ~6 dB from ground reflection; Cebik's wire Yagi: 7.14 dBi free space, 11.65 dBi at λ/2 height).
- Calling AGT ≈ 1 proof of correctness: it is necessary, not sufficient [Cebik amod101].
- Insulated wire shortens elements 2–5 % (Cebik cutting formulas; wire Yagi bare vs insulated dimensions); the bare-wire model is not "wrong", it just models something else.

**Performance cliffs**
- O(N³) LU and O(N²) fill: doubling segments on a 6-element Yagi (6 × 41 → 6 × 81) costs ~8× LU time; cap N in the UI (nec2-wasm offers `maxEquations`).
- Main-thread solves freeze egui; run MoM in a web worker (both nec2-wasm and @necpp-engine/wasm stress this). eframe on wasm: use `wasm-bindgen` worker with message passing; no SharedArrayBuffer needed for one solve per worker.
- Do not refactor per excitation: keep the LU for plane-wave angle sweeps, CMA reuse, and source phase changes.
- faer with default features will not compile on wasm (rayon/atomic-wait).

**UX traps**
- Even segment counts with a centre feed put the source on a node (fine for tent bases, wrong for NEC segment sources). Pick one convention and display it (MININEC "pulses" between segments vs NEC "segments").
- Over-fine meshes look "more accurate" but can break thin-wire validity; show Δ/a live.
- Let users see when a number comes from an approximation (induced EMF, King, RCA) vs a full solve; label every readout with its method.

---

## 6. Sources

- https://github.com/CyberDev-space/nec2-rs — Rust MIT port of nec2c, features, wasm package, test approach.
- https://github.com/CyberDev-space/nec2-rs/blob/main/docs/nec2c-deviations.md — catalogue of nec2c bugs (zint, Sommerfeld evlua/gshank/intrp, rom2, patches) with numbers.
- https://crates.io/crates/nec2 , https://docs.rs/nec2/latest/nec2/ — crate metadata (MIT, num-complex only) and engine API example.
- https://www.npmjs.com/package/nec2-wasm — wasm API, 21-segment dipole 84.8 + j48.0 Ω.
- https://github.com/CyberDev-space/antenna-modeler — browser modeller on nec2-wasm; templates; 3-el Yagi result over ground.
- https://docs.rs/vcad-kernel-antenna/latest/vcad_kernel_antenna/ and https://docs.rs/crate/vcad-kernel-antenna/latest/source/src/mom.rs — Rust triangle-Galerkin MPIE formulation, kernel split, symmetric fill, image ground, validity gates.
- https://docs.rs/crate/vcad-kernel-antenna/latest/source/tests/nec2_benchmarks.rs — NEC Example 1 vs Galerkin N = 64 (86.18 + j46.27).
- https://github.com/dc0sk/fnec-rust — Rust Hallén/MPIE solver; validation numbers vs nec2c (dipole, monopole, TL).
- https://github.com/KJ7LNW/nec2c/ , https://www.freshports.org/comms/nec2c/ , https://qsl.net/5b4az/pages/nec2.html — nec2c description and public-domain status.
- https://www.xnec2c.org/ , https://github.com/kj7lnw/xnec2c-optimize/ — xnec2c features, forking per frequency, Nelder–Mead/PSO optimiser, GPL-3.
- https://github.com/tmolteno/necpp , http://github.com/tmolteno/python-necpp , https://pypi.org/project/PyNEC/ — NEC2++ and Python wrappers, GPL.
- https://www.npmjs.com/package/nec2c-wasm — nec2c in wasm, 3–4× native, GN 2 limit near ground.
- https://npm.io/package/@necpp-engine/wasm — NEC2++ wasm, worker mode, GPL-2.0+, performance notes.
- https://github.com/schlatterbeck/pymininec , https://github.com/schlatterbeck/MiniNec — MININEC in Python/BASIC, pulses, tapering.
- https://durnan.org/jmininec-article — MININEC mathematics (kernel split, elliptic integral approximation, image ground in-matrix).
- https://apps.dtic.mil/sti/pdfs/ADA181682.pdf — MININEC-3 report abstract (Galerkin, potentials).
- http://www3.arrl.org/files/file/Technology/tis/info/pdf/9102018.pdf — Lewallen, MININEC limitations; convergence tables for straight and bent dipoles.
- https://github.com/renaatd/mininecjs — MININEC in the browser.
- https://www.mathworks.com/matlabcentral/fileexchange/4456-electromagnetic-waves-antennas-toolbox and its license.txt / king.m viewer pages — Orfanidis toolbox, BSD-style licence, King's function.
- https://docest.com/doc/501823/matlab-toolbox — full list of Orfanidis toolbox functions.
- http://snf-829109.vm.okeanos.grnet.gr/files/Ebooks/Electromagnetic%20Waves%20and%20Antennas%20S%20Orfanidis/ch21.pdf — Hallén/Pocklington, exact/reduced kernels, delta gap/frill, King three-term, MoM bases, convergence remarks.
- http://snf-829109.vm.okeanos.grnet.gr/files/Ebooks/Electromagnetic%20Waves%20and%20Antennas%20S%20Orfanidis/ch22.pdf — self/mutual impedance, imped values, coupled arrays, Yagi examples with D and F/B.
- http://ohmwork.dev/learn/em3/induced-emf-self-impedance — induced-EMF formulas, resonant length vs radius table, worked problems.
- http://ohmwork.dev/learn/s5/mutual-coupling — side-by-side Z12 values.
- http://ohmwork.dev/learn/em3/mutual-impedance-arrays — collinear/echelon formulas and values, array matrix, active impedance, element-gain limit.
- https://files.bithole.dev/books/Balanis_Antenna-Theory-4th-Edition.pdf — 73 + j42.5 Ω, resonant length 0.47–0.48λ.
- https://www.ece.mcmaster.ca/faculty/nikolova/antenna_dload/current_lectures/L09_Dipole.pdf — dipole lecture: shortening 0.47/0.48λ, measured R vs l/d.
- https://antenna2.github.io/cebik/content/wire/cut.html — NEC-4 resonant dipole length and R vs diameter and height.
- https://www.nec2.org/part_3/secii.html — NEC-2 modelling guidelines (segment, radius, junction, ground rules).
- https://www.nec2.org/other/nec2prt3.pdf , https://www.nec2.org/part_3/examples/ex1.html — NEC-2 User's Guide; Example 1 deck and output impedances.
- https://antenna2.github.io/cebik/content/amod/amod86.html — NEC-2 manual example decks transcribed.
- https://archive.org/stream/DTIC_ADA075289/DTIC_ADA075289_djvu.txt — NEC theory: three-term current expansion, Wu–King junction charge condition, end-cap condition.
- http://kirkmcd.princeton.edu/examples/NEC_Manuals/NEC4TheoryMan.pdf — NEC-4 current expansion A + B sin + C(cos − 1), junction charge treatment.
- https://osti.gov/servlets/purl/5988899 — Burke, improved junction charge condition (small MoM per junction).
- https://www.antenna2.net/cebik/content/amod/amod55.html — Average Gain Test grading; NEC close-wire and angular-junction limits.
- https://antenna2.github.io/cebik/content/amod/amod3.html — NEC-2 segmentation and stepped-diameter limitations.
- https://antenna2.github.io/cebik/content/amod/amod101.html , https://antenna2.github.io/cebik/content/amod/amod58.html , https://antenna2.github.io/cebik/content/amod/amod128.html — AGT necessary-not-sufficient, Ls/R > 8.
- http://wireless.ictp.it/school_2005/download/nec2/nec_part4.pdf — convergence test (+50 % segments) and AGT practice; unconvergeable models.
- https://antenna2.github.io/cebik/content/amod/amod99.html — RCA vs Sommerfeld–Norton height limits.
- https://antenna2.github.io/cebik/content/yagi/3l.html , https://antenna2.github.io/cebik/content/yagi/3lyg1.html , https://antenna2.github.io/cebik/content/yagi/3lyg2.html , https://antenna2.github.io/cebik/content/quad/qyc.html , https://antenna2.github.io/cebik/content/yagi/30m-3l.pdf , https://antenna2.github.io/cebik/content/yagi/eq-yag-1.html — 3-element Yagi reference designs with NEC-4 gain, F/B, impedance.
- https://doi.org/10.2172/1107294 — NEC reflection-coefficient formula and its poor accuracy for long wires near ground.
- https://doi.org/10.1109/temc.2015.2506608 — modified-image method error vs Sommerfeld.
- https://archiwum.pe.org.pl/articles/2012/7b/21.pdf — image method accuracy degrades below h/λ ≈ 0.025.
- https://doi.org/10.1109/tap.1975.1141054 , https://doi.org/10.1109/tap.1975.1141108 — collocation inadequacies; convergence of seven thin-wire schemes.
- https://doi.org/10.1109/tap.2021.3076520 — convergence of Galerkin MPIE thin-wire formulation.
- https://doi.org/10.1109/tap.2003.815412 , https://doi.org/10.1109/tap.2013.2279423 , https://doi.org/10.1109/8.384200 — frill generator, finite-gap generator and oscillations, improved delta-gap model.
- https://github.com/FahdilOuro/Antenna_Solver_MoM , https://github.com/FahdilOuro/harmolab — Python RWG MoM + CMA, validation vs AToM.
- https://github.com/Sergio-Slobodrian/VE3KSM-Antenna-Studio/blob/main/backend/internal/mom/cma.go — CMA algorithm with R eigenvalue floor.
- https://www.hft.uni-hannover.de/en/forschung/projektbeispiele/characteristic-modes/characteristic-mode-computation-with-method-of-moments — CMA from RWG Galerkin Z, XI = λRI.
- https://ece.wpi.edu/books/mat/papers/mom_solver_description.pdf , https://doi.org/10.1109/74.979384 , http://certprep.synthasite.com/resources/Antenna%20and%20EM%20Modeling%20with%20MATLAB%20-%20Sergey%20N.%20Makarov.pdf — RWG basis, Makarov MATLAB codes, strip equivalent radius, matrix size limits.
- https://www.mathworks.com/help/antenna/ug/method-of-moments.html — MATLAB Antenna Toolbox uses RWG.
- https://www.sciencedirect.com/science/article/abs/pii/S001046552600295X — DiffMoM.jl (MIT) adjoint RWG MoM.
- https://github.com/stevenmburns/momwire — Python MoM with NEC-2/NEC-4.2/NEC-5 comparator solvers and junction-rule results.
- https://github.com/mfbsouza/AntennasPy , https://pypi.org/project/pylobe/ — small Python MoM/antenna packages (surveyed, not used for numbers).
- https://softwarelicensing.llnl.gov/product/nec-v50 , https://softwarelicensing.llnl.gov/product/nec-v42 , https://sam.gov/workspace/contract/opp/b63640f5c41a4e868d5fcedb9392a458/view , https://www.eznec.com/xLLNL_info.htm — NEC-4.2/NEC-5 licensing; NEC-5 mixed-potential RWG/rooftop formulation.
- https://github.com/thliebig/openEMS , https://docs.openems.de/en/stable/intro.html — openEMS FDTD, GPL-3 (contrast).
- https://github.com/EA1FUO/AntennaSim , https://www.innerpulse.net/portfolio/antenna , https://electronics.mikeshelby.com/antenna-lab.html , https://anowysis.com/analysis-tools/electrical/rf/wire-antenna/ , https://circuitpark.io/moments/ , https://github.com/rotemTsafrir/antenna_sim — browser antenna tools and their UX.
- https://doi.org/10.1109/aps.2000.873702 — AntenNet, early web MoM for antenna education.
- https://crates.io/crates/faer , https://docs.rs/faer/latest/faer/ , https://docs.rs/crate/faer/latest/source/Cargo.toml — faer features and decompositions.
- https://github.com/2AMLogic/klayout-tools/blob/main/docs/design/geode-fem-wasm-webgpu-spike.md — faer on wasm32: rayon/atomic-wait blocker, getrandom, 2.6× slowdown, simd128 no gain.
- https://github.com/DataZooDE/anofox-statistics/commit/3036d1862c1dc6ef0fe212c284978326459b11a9 , https://github.com/cgaray/feasible/pull/63 — faer without rayon for wasm builds.
- https://nalgebra.org/docs/user_guide/wasm_and_embedded_targets/ , https://nalgebra.org/docs/user_guide/decompositions_and_lapack/ — nalgebra decompositions work on wasm; LAPACK variant does not.
- https://github.com/rust-ndarray/ndarray-linalg/issues/121 , https://github.com/rust-ndarray/ndarray-linalg — ndarray-linalg depends on LAPACK, no wasm.
- https://docs.rs/crate/numeris/latest — pure-Rust no-std linalg with complex support; small-matrix benchmarks.
- https://arxiv.org/abs/1901.09056 — wasm 2–3.4× slower than native for matrix multiply.
- https://static.sched.com/hosted_files/colocatedeventsna2023/19/WasmDay2023-Wasm%2BOpenMP.pdf , https://equana.dev/blog/wasm-matmul-beats-openblas , https://github.com/jeromewu/wasm-perf — wasm SIMD128 matmul performance data.
- https://github.com/cool-japan/oxiblas — blocked vs unblocked LU GFLOPS (native) for scale.
