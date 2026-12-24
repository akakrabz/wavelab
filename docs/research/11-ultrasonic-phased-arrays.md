# 11 — Ultrasonic phased arrays

For the student choosing hardware, and for developers who need test values.

- Pressures are **peak amplitudes** unless "rms" is written. SPL = 20·log10(p_peak/√2 / 20 µPa).
- "Computed" = worked out for this file with an independent NumPy script from the quoted formula. Everything else carries a source tag.
- "(unverified)" = not confirmed on a page that was opened.

**Short version**
1. Default source strength 2.7 Pa·m is sound: it is 0.17 Pa·m per Vpp at 16 Vpp, and it reproduces a published trap-stiffness measurement to within 20 % (section F). The datasheet implies about 2.3 times more at that drive, so show the value as "drive voltage × constant".
2. 10 mm parts at 40 kHz always give grating lobes on a square grid. At 10 mm pitch the lobe is only 6 dB down at 10° of steering and equals the main beam at 25°. Hexagonal packing costs nothing and moves those limits to 16° and 30°.
3. For *scanning/imaging*, transmit wide or from a sparse spiral and beamform on receive. For *force* (levitation, haptics), a dense 10 mm grid is fine.
4. Resonant parts need about 17–24 cycles to reach 90 % output and ring for about 2 ms, so a shared transmit/receive array is blind below roughly 0.3–0.5 m.
5. Sixteen phase steps are enough. Spend effort on calibration, polarity and drivers instead.

## Check values for the simulator

### A. Air

ISO 9613-1 (f Hz, T K, p_a kPa, α dB/m), T0 = 293.15, T01 = 273.16, p_r = 101.325 [S1, S2]:

    psat/pr = 10^(−6.8346·(T01/T)^1.261 + 4.6151)
    h   = RH% · (psat/pr)/(pa/pr)              molar %, RH in percent (not 0–1)
    frO = (pa/pr)·(24 + 4.04e4·h·(0.02+h)/(0.391+h))
    frN = (pa/pr)·(T/T0)^(−1/2)·(9 + 280·h·exp(−4.170·((T/T0)^(−1/3) − 1)))
    α   = 8.686·f²·[ 1.84e−11·(pr/pa)·(T/T0)^(1/2)
          + (T/T0)^(−5/2)·( 0.01275·e^(−2239.1/T)/(frO + f²/frO) + 0.1068·e^(−3352/T)/(frN + f²/frN) ) ]

Computed; 1, 4 and 8 kHz agree with a published calculator (4.66, 29.67, 105.29 dB/km [S1]).

| f | T °C | RH % | α dB/m |
|---|---|---|---|
| 1 / 4 / 8 kHz | 20 | 50 | 0.004665 / 0.029666 / 0.10529 |
| 25 kHz | 20 | 50 | 0.7316 |
| **40 kHz** | **20** | **50** | **1.3182** (0.15177 Np/m) |
| 40 kHz | 20 | 10 / 20 / 30 / 80 / 100 | 0.456 / 0.783 / 1.068 / 1.232 / 1.114 |
| 40 kHz | 0 / 10 / 15 | 50 | 0.450 / 0.848 / 1.113 |
| 40 kHz | 25 / 30 / 40 | 50 | 1.392 / 1.340 / 1.094 |
| 50 / 60 / 80 / 100 kHz | 20 | 50 | 1.661 / 1.980 / 2.606 / 3.280 |
| 200 / 300 / 400 kHz | 20 | 50 | 8.23 / 16.25 / 27.45 |

- Intermediates at 20 °C, 50 %: h = 1.1530 %, frO = 35 414 Hz, frN = 331.9 Hz.
- An independent JASA table for 40 kHz lists 1.318 (20 °C, 50 %), 0.456 (20 °C, 10 %), 0.848 (10 °C, 50 %), 1.341 (30 °C, 50 %) and 1.093 (40 °C, 50 %) [S3]. It gives 0.500 at 0 °C, 50 %, where the formula gives 0.450.
- α is not monotonic in humidity or temperature, and not ∝ f²: 40→80 kHz is ×1.98.

Dry-air speed c = 331.3·√(1 + T/273.15): 0 °C 331.30, 10 °C 337.31, **20 °C 343.21**, 25 °C 346.13, 30 °C 349.02 m/s. λ at 40 kHz: 8.580 mm at 20 °C, 8.653 mm at 25 °C. A humid-gas model gives about 343.9 m/s at 20 °C, 50 %; every array table below uses 343.21, so set c explicitly in tests (focus pressures change by under 0.1 %).

### B. Water, tissue, metals

| Medium | Speed | Absorption |
|---|---|---|
| Pure water | Marczak 1997, 0–95 °C [S4]: 1402.385 + 5.038813T − 5.799136e−2T² + 3.287156e−4T³ − 1.398845e−6T⁴ + 2.787860e−9T⁵ | 22.0e−17 s²/cm at 25 °C [S5] = 0.191 dB/m at 1 MHz; ∝ f² |
| Sea water | not needed for v1 | Ainslie–McColm, below |
| Soft tissue | 1540 m/s is the usual design value [S6] | order 0.5–1 dB/cm at 1 MHz (fat 0.5, kidney 1.0) [S7]; roughly ∝ f |
| Steel | 5900 L, 3250 S; ISO 2400 block 5920 ± 30 [S8] | most structural steels 5–30 dB/m at 1 MHz; A36 62 dB/m at 5 MHz [S9] |
| Aluminium | 6320 L, 3130 S [S8] | hardened alloys mostly < 10 dB/m at 1 MHz [S9] |

Marczak computed: 0 °C 1402.385; 10 °C 1447.289; 20 °C 1482.380; 25 °C 1496.728; 30 °C 1509.167; 37 °C 1523.653; maximum ≈ 1555.14 near 74 °C.
Trap: k-wave-python 0.3.7 has 5.779136e−2 for the T² term [S10]; NPL's third digit is 9, not 7 (5.799136e−2).

Sea water (f kHz, D km, dB/km) [S11]:

    f1 = 0.78·√(S/35)·e^(T/26);  f2 = 42·e^(T/17)
    α = 0.106·f1f²/(f1²+f²)·e^((pH−8)/0.56) + 0.52(1+T/43)(S/35)·f2f²/(f2²+f²)·e^(−D/6) + 0.00049f²·e^(−(T/27+D/17))

Computed for S = 35, D = 0, pH 8 (Francois–Garrison in brackets): 10 °C: 40 kHz 11.26 (11.03), 100 kHz 34.34 (33.63), 1 MHz 386.7 (358.6); 20 °C: 40 kHz 8.79 (8.75), 100 kHz 38.86 (38.06), 1 MHz 335.7 (316.4). Stated agreement between the two is within 10 % [S12].

### C. Transducer: Murata MA40S4S (transmit) / MA40S4R (receive)

| Quantity | Value |
|---|---|
| SPL at 30 cm, 10 Vrms sine, 40 kHz | 120 ± 3 dB = 20 Pa rms [S13] |
| Continuous limit | 20 Vpp square [S13]; note the SPL test drive (28 Vpp sine) is above this |
| Capacitance | 2550 pF ± 20 % at 1 kHz [S13] |
| Case | 9.9 ± 0.3 mm diameter [S13], so a pitch below 10.2 mm can fail to assemble |
| Receive sensitivity | −63 ± 3 dB re 10 V/Pa = 7.1 mV/Pa [S13] |
| Directivity | 80° typical, full angle [S14]; ±40° at −6 dB [S15] |
| Bandwidth, Q | 1.2 kHz as used by TU Darmstadt [S16]; measured Q 22.6 ± 2.2, resonance 40 205 ± 77 Hz [S17] |
| Spread, 10 parts at 22 Vrms | phase SD 14.1°, amplitude SD 5.0 % [S17] |

**Source strength** (on-axis |p|·r):

| Origin | Pa·m | per Vpp | Convention |
|---|---|---|---|
| Ultraino paper [S18]; also Marzo's 2020 chapter, a = 4.5 mm [S19] | 2.9 at 17 Vpp | **0.17**, square | peak or rms not stated |
| Stone 2026 / Nagakura 2026 [S20, S21] | 3.6 at 20 V | 0.179 per supply volt | **peak**, stated in [S21] |
| Diff-PAT, a = 5 mm [S22] | 1.98 at 12 Vpp | 0.165 | "amplitude" |
| Fushimi–Koroyasu [S23] | 4.4 at 20 V | 0.221 | not stated |
| Implied by TU Darmstadt spiral: 152 dB at 10 cm, 119 dB at 5 m, 64 parts, 20 Vpp [S16] | 3.3 and 4.2 | 0.16–0.21 | computed, peak |
| levitate (Python) [S24] | 6 | 0.3 at 20 V | "not an rms value" |
| Datasheet, scaled to 20 Vpp square (fundamental 12.7 V) [S13] | 7.6 | 0.38 | computed, peak |
| GS-PAT [S25] | ≈ 8.1 at 20 Vpp | 0.41 | not stated |
| Jackson 2018, one part at 70 mm: 90 Pa rms at 6 Vrms, 255 Pa rms at 22 Vrms [S17] | 8.9; 25 | 0.53; 0.41 (sine) | peak, computed |

The literature therefore spans a factor of 2–3 at equal voltage. Whole-array values cluster at 0.16–0.22, single parts on a bench read higher, and the 6400-part array beat its own 0.179 prediction by 1.5× at 6 V [S21]. Output is also sub-linear: 3.7× the voltage gave 2.8× the pressure [S17]. Suggested model: P0 = 0.17·Vpp (square), slider 0.15–0.40, default 16 Vpp → 2.7.

### D. Piston directivity and near field

D(θ) = 2J1(x)/x, x = ka·sin θ. D(1) = 0.880101, D(2) = 0.576725, D(3) = 0.226039. Half power x = 1.6163; half amplitude x = 2.2151; null x = 3.83171; first sidelobe 0.13228 (−17.57 dB) at 5.1356.

| a mm (40 kHz, 20 °C) | ka | −3 dB | −6 dB | D(90°) |
|---|---|---|---|---|
| 3.0 | 2.197 | ±47.4° | none | −5.9 dB |
| 4.5 | 3.295 | ±29.4° | ±42.2° | −17.4 dB |
| 5.0 | 3.661 | ±26.2° | ±37.2° | −28.4 dB |
| 8.0 | 5.858 | ±16.0° | ±22.2° | −19.7 dB |

Murata's ±40° inverts to a = 4.71 mm, so a = 4.5 mm is right within about 2°. TU Darmstadt fits a = 3.5 mm [S16] and Chalmers uses 3 mm with a ring pattern [S26], so wide-angle levels are uncertain by several dB.

Exact on-axis baffled piston: |p| = 2ρcU·|sin(k/2·(√(z²+a²) − z))| [S27]; last maximum at z = a²/λ − λ/4 [S28]. Conversion for our source term: P0 = ρcU·ka²/2, so 2.7 Pa·m at a = 4.5 mm needs U = 0.88 m/s (computed).

### E. Arrays

- Grating lobes: sin θg = sin θ0 + mλ/d. None for any steer up to θmax if d < λ/(1 + sin θmax). At d = 10 mm: broadside lobes ±59.10°; steer 10° → −43.19°, 20° → −31.07°, 30° → −20.98°. d = 5 mm is clean to 45.7°; 4.29 mm everywhere. Hexagonal lattice: replace λ/d by 1.1547λ/d; broadside lobes at 82.2°.
- Focus width at range R, uniform square aperture W: −3 dB 0.886λR/W, −6 dB 1.207λR/W. Circular aperture D: 1.029 and 1.410 λR/D.
- Two-way, same aperture: square 0.638λR/W (−3 dB), 0.886λR/W (−6 dB); circular 0.739 and 1.029. Textbook rule for −6 dB two-way: 1.21λz/(√2·D) [S6]. Range cell: c/(2B) [S6].
- Focused bowl: gain p_focus/p_surface = πa²/(λF) [S27]. The strongest point lies nearer than the geometric focus [S28].
- Phase rounded to M steps: average focal loss sinc(1/M): 4 → −0.91 dB, 8 → −0.22, 10 → −0.14, 16 → −0.056, 32 → −0.014.
- Random phase error σ: loss e^(−σ²/2); 14° → −0.26 dB.

Reference sums (computed; P0 = 2.7, a = 4.5 mm, pitch 10 mm, c = 343.21, α = 1.3182 dB/m, on-axis focus):

| Array | z mm | \|p\| no loss | \|p\| with loss | SPL | −3 dB | −6 dB | axial max at | unfocused |
|---|---|---|---|---|---|---|---|---|
| 8×8 | 100 | 1454.6 | 1431.7 Pa | 154.1 | 10.51 mm | 14.33 mm | 87 mm | 121.2 Pa |
| 8×8 | 200 | 824.2 | 799.3 | 149.0 | 19.57 | 26.68 | 136 | 385.8 |
| 8×8 | 300 | 563.8 | 538.6 | 145.6 | 28.92 | 39.43 | 163 | 392.1 |
| 16×16 | 100 | 4072.5 | 4001.7 | 163.0 | 6.43 | 8.78 | 99 | 313.6 |
| 16×16 | 200 | 2904.9 | 2813.9 | 160.0 | 10.51 | 14.32 | 192 | 151.5 |

**Published field to reproduce.** Bosch/PTB scanned a commercial 256-element, 40 kHz array focused at 200 mm: focal width (half maximum) about 14 mm, and extra grating maxima about 200 mm to the side of the centre in the focal plane [S29]. Computed for 16×16: 14.4 mm and 206 mm at 10 mm pitch; 13.8 mm and 194 mm at 10.5 mm. This checks width *and* near-field grating lobes.

**Second check.** Nine AUTD3 modules (2241 parts, 10.16 mm) focused at 500 mm at duty 10/255 gave 839 Pa rms; one part gave 26.6 Pa at 200 mm at full duty [S30]. A linear sum predicts about 1030 Pa if that 26.6 Pa is rms (not stated): 2 dB high.

### F. Gor'kov potential and trap force

For **peak** complex amplitude, F = −∇U, with

    U  = K1·|p|² − K2·(|p_x|² + |p_y|² + |p_z|²)
    K1 = (V/4)·(1/(ρ0c0²) − 1/(ρpcp²))
    K2 = (3V/4)·(ρp − ρ0)/(ω²ρ0(ρ0 + 2ρp))

Two printing traps: both Marzo 2015 [S31] and Ultraino [S18] show (ρ0 − ρp) in K2, which reverses its sign; the form above is the one that agrees with the standing-wave result below. Ultraino also shows 2K1 and 2K2, which fits rms pressures only.

- *Analytic test.* Standing wave p_a·cos kz: F_max = 4πR³kEΦ, E = p_a²/(4ρ0c0²), Φ = ⅓[(5ρ̃−2)/(2ρ̃+1) − κ̃]. EPS, 1 mm diameter, ρp = 29, cp = 900, ρ0 = 1.2041, c0 = 343.21, p_a = 2000 Pa: K1 = 9.1733e−16, K2 = 2.4241e−21, Φ = 0.8008, **F_max = 6.495 µN** = 43.6 × weight. Wrong K2 sign: −1.12 µN. Water, 1 mm: 6.75 µN against 5.13 µN of weight; minimum p_a 1743 Pa.
- *Measured stiffness.* Marzo 2015: flat 8×8 MA40S4S, 16 Vpp, twin trap 15 mm up, EPS 1.84 mm, 29.36 kg/m³: x 4.68, y 1.60, z 0.28 mN/m [S15]. Computed with P0 = 2.72, a = 4.5 mm, pitch 10 mm (assumed): **5.60, 1.58, 0.245**. With 6.1 Pa·m: 28, 8.0, 1.2. With the misprinted K2 sign, y and z do not trap at all.
- *TinyLev.* Two caps of 36 parts; read from the paper's chart, the lowest holding drive was about 10, 11, 12.5 and 16 Vpp for 0.79, 1.0, 1.5 and 2.2 g/cm³ [S32]. An approximate geometry (rings 6/12/18, 117 mm apart, 0.17 Pa·m/Vpp) gives 8.3, 9.3, 11.4, 13.8 Vpp (computed): 9–17 % optimistic.
- *Ultraino.* Simulated force on 1 mm EPS in a 2 × 36 levitator: about ±10.5 µN axial, ±1.7 µN lateral, read from a chart; drive not stated [S18]. Order-of-magnitude check only.

### G. Nonlinearity limit

Saturation of the fundamental at a focus: p1,sat (rms) = ρ0c0³/(√2πβfF) · G/ln G, G = √(source area / −6 dB focal area), β = 1.2 [S21]. Their case: G = 182, F = 285 mm → 27.4 kPa (reproduced). Computed: 8×8 at 100 mm 7.6 kPa; 16×16 at 100 mm 15.2 kPa, at 200 mm 5.5 kPa. With 2.7 Pa·m these three cases reach 13, 19 and 36 % of the limit.

## Designs to learn from

| Design | Elements, pitch, f | Drive, phase | Reported | Licence | What bites |
|---|---|---|---|---|---|
| **Ultraino** [S18, S33] | 64 per Arduino Mega, MA40S4S | TC4427, 17 Vpp, 10 steps/cycle; 25 updates/s | scanned fields match a piston sum | MIT | hand wiring; polarity of every part must be found; boards need a shared sync or they beat |
| **SonicSurface** [S34, S35] | 16×16 on one PCB, 10 mm | EP4CE6 FPGA → 74HC595 → MIC4127, 20 Vpp, 32 steps, 10.24 MHz shift clock | parts about $200 [S36]; diminishing returns beyond 8 phase and 4 amplitude steps | MIT | UART limits updates to about 100–190 Hz [S37, S38] |
| **OpenMPD board** [S37] | 256, 10.5 mm [S21] | 128 phase, 64 amplitude levels | 10 000 fields/s, boards latch together | MIT | more complex build |
| **AUTD3** [S30, S39, S40] | 249 per module, 10.16 mm, T4010A1 | FPGA, 24 Vpp, 8-bit phase and duty, EtherCAT | 20 modules within 0.1 µs; authors find 4-bit phase sufficient | SDK MIT, one link crate GPL-3 | fan-cooled; pressure saturates at high duty |
| **TinyLev** [S32] | 2 × 36 on caps, two channels | Nano + H-bridge, push–pull | > 2.2 g/cm³ using about 10 W | files with paper; licence (unverified) | flat plates gave only 2 % of the force of the curved, aimed layout |
| **Holographic elements** [S15, S31] | 8×8 flat, V, 52-part cap | XMOS + MOSFET, 16 Vpp, 50 steps | twin/vortex/bottle traps; axial force of twin and vortex ≈ 30× weaker than a standing wave | paper only | vortex ejects beads above 0.9 mm |
| **TU Darmstadt waveguide** [S41–S43] | 8×8 MA40S4S → 4.3 mm outlets | 20 Vpp unipolar, T/R switches, 200 kS/s | 136 dB at 1 m, 14° beam, 110° sector; echoes 0.5–6 m, 12° resolution | none stated | duct loss 7–10 dB; wide beam because the aperture shrinks to 35 mm |
| **TU Darmstadt spiral** [S16] | 64 MA40S4S, sunflower, 200 mm | 20 Vpp, 1 ms bursts, 195 kS/s | 152 dB at 10 cm; 2.3° resolution; 10 cm sphere seen to 5 m | none stated | side lobes about −15 dB; near field reaches 1.2 m, so focus per depth |
| **eRTIS** [S44, S45] | 1 emitter + 32 MEMS mics in 7 × 5 cm | 3 ms sweep 80→20 kHz, 4.5 MHz PDM | hemisphere from one ping, ≈ 10 Hz | none stated | emitter needs a 150 V bias; high side lobes |
| **UltraHaptics** [S46, S47] | 16×20 MA40S4S, no gaps | XMOS, 15 Vpp | several foci; felt best at 15–50 cm | commercial descendant | total force shared between foci |
| **Toussaint 3-D scanner** [S48, S49] | 10×10 of 10 mm + HC-SR04 receiver | Teensy, shift registers, half-bridges, 40 steps | room scan in about a minute, 45° field | GPL-3 | NPN-only driver cannot discharge the capacitive load; ghost echoes; grating lobes |
| **Hackaday open array** [S50] | up to 19×19 | Zynq + shift registers; a second version with HV583 (128 outputs per chip) | steerable speaker | not checked | the HV583 version overheated: heatsink at 110 °C with a quarter of the load |

**NDT and medical.** A 5 MHz, 64-element, 0.63 mm-pitch probe in aluminium (λ 1.26 mm) is the classic test case: capture all transmit–receive pairs, then sum with delays at every pixel (TFM). Modelled −6 dB spot area/λ² falls from 2.35 (plane scan) to 0.46; in a real block SNR rose from 21.5 to 42.8 dB [S51]. Medical linear probes use about λ pitch (L7-4: 128 × 0.298 mm at 5.2 MHz); sector probes use about λ/2 (P4-2: 64 × 0.3 mm at 2.9 MHz) [S6]. For a student, the lesson is the *algorithm*: with 64 channels in air, TFM needs 64 pings, not one per beam.

**Directional audio.** On axis, demodulated sound follows Berktay: p_d = βp0²a²/(16ρc⁴αz)·∂²E²/∂t² [S52], hence +12 dB/octave and distortion for plain AM. Published example: 10 cm radius source, 38 + 40 kHz at 50 Pa each; the 2 kHz product peaks near 1.5 m and stays roughly 40 dB below the carriers [S52]. The formula weakens as level rises (Gol'dberg number ≈ 0.4 at 110 dB, 4 at 130 dB) [S53].

## Practical limits

**Pitch.** Worst-case grating lobe relative to the main beam (computed, a = 4.5 mm):

| Layout | steer 0° | 10° | 20° | lobe −6 dB at | lobe −3 dB at | lobe = beam at |
|---|---|---|---|---|---|---|
| square 10.0 mm | −11.0 | −5.9 | −1.9 dB | 9.8° | 17.2° | 25.4° |
| square 10.5 mm | −9.6 | −5.1 | −1.4 | 7.8° | 15.5° | 24.1° |
| hexagonal 10.0 mm | −16.8 | −9.3 | −4.1 | 16.1° | 22.5° | 29.7° |
| square 5.0 mm | none | none | none | — | — | — |

Using the array for both directions doubles these dB figures. Ways out:
- *Sparse or spiral layouts* trade lobes for a raised side-lobe zone, starting near sin θ ≈ 0.85·λ√M/D for 64 elements [S54]: about 17° for a 200 mm spiral. A sunflower therefore has no grating lobes but is not clean.
- *Waveguides* give λ/2 outlets at 7–10 dB loss [S43].
- *Small parts.* A PMUT array (6.8 × 4.8 mm parts, 20 kHz bandwidth around 30 kHz, about €5 each) steered to 70° within 4° [S55]. Leaded 40 kHz parts smaller than 10 mm with good output are scarce [S56]; 5 mm SMD parts exist (unverified).
- *Receive with MEMS microphones*, which are small enough for any pitch.

**Tolerance.** With SD 14° the focus loses only 0.3 dB, but side lobes suffer: Monte-Carlo work found the worst lobe up to 75 % higher, and per-channel delay and pulse-width correction brought 64 parts within 14 % of ideal [S57]. Calibrate one element at a time at a fixed point: microphone at the focus, record phase against the sync, subtract the path phase [S21]. Ultraino uses a spare transducer as probe [S18].

**Ring-up.** Amplitude time constant τ = Q/(πf): 0.18 ms (7 cycles) for Q = 22.6, 0.27 ms for 1.2 kHz bandwidth. Decay by 80 dB takes 1.7–2.4 ms, or 28–42 cm of range (computed). TU Darmstadt report masking up to 1 m, with strong echoes usable from 0.5 m [S42]. TI saw no gain past about 20 drive pulses on a 58.5 kHz part, and notes that a separate receiver removes the ringing problem [S58].

**Crosstalk.** From −53 dB (1/444) with foam spacers [S59] to −12 dB in flexural arrays [S60]. Measure yours by driving one element and recording neighbours.

**Temperature.** c changes 0.17 %/K: 10 K gives 51 mm error at 3 m and 0.56° beam shift at 30° for fixed phases (computed). Self-heating detunes the parts; calibrate at thermal equilibrium, and airflow recovered up to 14 % output [S61].

**Phase clock.** f_clk = 40 kHz × steps × multiplex. 16 steps × 8:1 = 5.1 MHz; 32 → 10.2 MHz; 64 → 20.5 MHz; 256 → 81.9 MHz.

**Power.** Budget about 0.15 W per element: 1020 W for 6400 at 18 V [S21], 10 W for 72 [S32]. Capacitive switching alone is CV²f = 41 mW at 20 Vpp (computed).

**Range budget** (computed): echo = SL − 40 log R − 2αR + TS, sphere TS = 20 log(r/2) [S62]. In-phase 8×8 at 2.7 Pa·m: SL 135.7 dB at 1 m. 10 cm sphere:

| R | echo SPL | MA40S4R output |
|---|---|---|
| 1 m | 101 dB | 16 mV rms |
| 2 m | 86 dB | 3.0 mV |
| 3 m | 77 dB | 0.97 mV |
| 5 m | 63 dB | 0.19 mV |

Industrial noise can be 70–80 dB in 3 kHz at 20–60 kHz [S63]; a quiet room is far lower. Frame rate is set by sound: at 3 m, 57 pings/s, so 61 beams take 1.1 s. One wide ping with receive beamforming reached 29 frames/s over 0.5–3 m [S64].

## How others simulate it

| Method | Good for | Limits |
|---|---|---|
| Piston sum (ours, Ultraino, levitate) | arrays in free field, real time | no reflections, housing, coupling or harmonics |
| Rayleigh integral | very near field, odd shapes | flat baffle; slow |
| Fast nearfield + angular spectrum (FOCUS) | planes and volumes by FFT, layers | closed source [S65, S66] |
| Impulse response (Field II) | pulse-echo images | linear, uniform medium, weak scatterers [S66] |
| k-space (k-Wave) | mixed media, nonlinear, absorbing | needs a grid; LGPL [S66, S67] |
| BEM; two-step E = F + GH | levitation near objects | 3000–6000 elements per mesh [S68] |
| KZK | parametric audio, focused beams | near-axis only (unverified) |
| FDTD | teaching, 2-D scattering | needs ≥ 10 points/λ [S67] |

Where the piston sum fails:
- *Close to one element.* Against a full Rayleigh integral (computed): −20 % at 5 mm on axis, −7 % at 10 mm, −2 % at 20 mm. For a focused 8×8 the error is under 0.2 % for any focus ≥ 15 mm, so upgrading to Rayleigh changes almost nothing.
- *High level.* Bosch/PTB found the 80 kHz component about 12 dB under the carrier with peaks above 160 dB [S29]. A 6400-element array flattened out at 24.0 kPa rms (181.6 dB) from 15 V [S21].
- *Objects.* Ignoring scattering cut mean trap stiffness by 75–77 % in one test [S68].
- *Wide angles.* Housings lower output beyond 80° more than a piston predicts [S16].

### Ranked ideas for later versions

1. **Drive panel**: Vpp, waveform and duty → source strength, power, phase clock; presets from table C.
2. **Usable scan angle** readout: steer until the worst lobe reaches a chosen level, worst azimuth.
3. **Layout comparison** at equal element count: square, hexagonal, spiral, two-scale spiral, waveguide; enforce the 9.9 mm case.
4. **Tolerance Monte Carlo**: phase 14°, amplitude 5 %, resonance ±77 Hz with Q; calibration on/off.
5. **Echo budget**: two-way pattern, target strength, noise, ring-down blind zone, millivolts at the receiver.
6. **Resonator ring-up** (Q) in pulse and image views.
7. **Separate receive array**: MEMS positions, chirp, matched filter, single-ping imaging.
8. **FMC/TFM** and frame-rate counter.
9. **Exposure contour**: 100 and 110 dB surfaces.
10. **Nonlinear warning** from p/p_sat, later a second-harmonic estimate.
11. **Export**: positions CSV and phase tables for Ultraino/SonicSurface.
12. **Multi-focus solver** (GS-PAT or gradient) with amplitude control.
13. **Opposed array / mirror plane** by image sources.
14. **Audio**: Berktay with the high-level (Merklinger) switch.
15. **Temperature slider** with phases frozen.

## Safety

The 1984 IRPA interim guideline, not yet replaced by ICNIRP, limits one-third-octave levels from 25 to 100 kHz to 110 dB for workers and 100 dB for the public [S69, S70]; Health Canada also uses 110 dB at 40 kHz, plus 137 dB for the rest of the body [S71], and OSHA's figure is 115 dB [S70]. ICNIRP said in 2024 that the limits rest on thin evidence and could be too high or too low [S69]. An unfocused 8×8 at 2.7 Pa·m exceeds 110 dB on axis out to about 7 m and 100 dB to about 11 m (computed), so work behind the array, wear hearing protection, and use short bursts.

## Decision table for the student

| Goal | Frequency, element | Count and pitch | Drive | First number to check |
|---|---|---|---|---|
| Range finding | 40 kHz, separate S4S + S4R | 1 + 1, or a line of 8 at 10.5 mm | 8–20 cycles, 20 Vpp | echo level at maximum range vs noise; blind distance |
| Imaging / scanning | 40 kHz S4S transmit; MEMS receive | sunflower of 32–64 over 150–200 mm, or one wide emitter + 32 irregularly placed mics over 5–10 cm | 1 ms bursts, 16+ steps, ADC ≥ 195 kS/s | two-way beam width and worst side lobe at the edge of the scan |
| Levitation | 40 kHz, 10 mm | 2 × 36 on facing caps; two channels suffice | 10–16 Vpp, polarity-matched | trap force ÷ weight (want > 2) |
| Haptics | 40 kHz, 10 mm | ≥ 256 at 10–10.5 mm, focus 150–200 mm | 20 Vpp, about 200 Hz modulation | radiation pressure αp_rms²/(ρc²), α ≤ 2 [S72] |
| Directional audio | 40 kHz, 10 or 16 mm | 50–200, close packed, all in phase | AM with square-root or single-sideband processing | carrier SPL at the listener (exposure) |
| Inspecting metal | 2–5 MHz commercial probe | 32–64 at ≈ λ/2 | pulser + multiplexer | grating-lobe angle in the metal; near-field length |

Haptics caution: a 324-part prototype delivered 16 mN at 200 mm, about 11 % of its own simple prediction [S72]. Default 16×16 at 200 mm gives 56 Pa of radiation pressure (computed).

**Suggested first build** (an inference from the numbers above, not a tested design)**:** 61 parts, hexagonal, 10.5 mm pitch, MIC4127 or TC4427 drivers, one FPGA or RP2040-class controller, 16 steps, plus four or more MEMS microphones. It covers scanning to about ±14° with lobes 6 dB down one-way in the worst azimuth, and the same board shows levitation and haptics at small scale.

## Sources

Opened in full or large part: S13, S15–S18, S21, S29, S30, S32–S35, S42, S46, S51, S58. Others: the relevant extract returned by search was read.

- S1 ISO 9613-1 calculator — https://menfin.info/air-absorption
- S2 python-acoustics ISO 9613-1 — https://python-acoustics.github.io/python-acoustics/_modules/acoustics/standards/iso_9613_1_1993.html
- S3 Bradley & Sabatier 2012, micro-Doppler sonar range — https://pubs.aip.org/asa/jasa/article/131/3/EL203/994323/Aerial-ultrasonic-micro-Doppler-sonar-detection
- S4 NPL, speed of sound in pure water — http://resource.npl.co.uk/acoustics/techguides/soundpurewater/underlying-phys.html
- S5 Pinkerton 1949 — https://doi.org/10.1088/0370-1301/62/2/307
- S6 Rindal, Software Beamforming (Oslo) — https://www.uio.no/studier/emner/matnat/ifi/IN3015/h24/curriculum/in3015_in4015_compendium_v02.pdf
- S7 Maxwell 2013, tissue table — https://ncbi.nlm.nih.gov/pmc/articles/PMC3570716/table/T1/
- S8 NDTCalc velocity table — https://ndtcalc.com/ultrasonic-velocity-table.php
- S9 Ono 2020, attenuation of engineering materials — https://www.mdpi.com/2076-3417/10/7/2230
- S10 k-wave-python mapgen — https://k-wave-python.readthedocs.io/en/v0.3.7/_modules/kwave/utils/mapgen.html
- S11 Ainslie & McColm formula — https://gorbatschow.github.io/SonarDocs/sound_absorption_sea_ainslie.en/
- S12 NPL, absorption in seawater — https://web.archive.org/web/20161003014920/resource.npl.co.uk/acoustics/techguides/seaabsorption
- S13 Murata MA40S4S/R datasheet — https://www.murata.com/-/media/webrenewal/products/sensor/ultrasonic/open/datasheet_maopn.ashx
- S14 Murata product sheet (Farnell) — https://www.farnell.com/datasheets/2626633.pdf
- S15 Marzo 2015, supplement — https://media.springernature.com/original/springer-static/esm/art%3A10.1038%2Fncomms9661/MediaObjects/41467_2015_BFncomms9661_MOESM593_ESM.pdf
- S16 Allevato 2022, spiral array — https://doi.org/10.1109/ojuffc.2022.3142710
- S17 Jackson 2018, transducer statistics — https://past.isma-isaac.be/downloads/isma2018/proceedings/Contribution_188_proceeding_3.pdf
- S18 Marzo 2018, Ultraino — https://research-information.bris.ac.uk/ws/files/139976862/08094247.pdf
- S19 Marzo 2020, Standing Waves for Acoustic Levitation — https://doi.org/10.1007/978-981-32-9065-5_2
- S20 Stone 2026, streaming — https://www.nature.com/articles/s44384-025-00040-7
- S21 Nagakura 2026, saturation (preprint) — https://arxiv.org/abs/2612.08649
- S22 Fushimi 2021, Diff-PAT — https://www.nature.com/articles/s41598-021-91880-2
- S23 Fushimi & Koroyasu, Dammann gratings — https://arxiv.org/abs/2307.02696
- S24 levitate documentation — https://levitate.readthedocs.io/en/stable/api%5Fdocs/transducers.html
- S25 Plasencia 2020, GS-PAT — https://discovery.ucl.ac.uk/id/eprint/10106840/13/Hirayama_GS-PAT-%20High-Speed%20Multi-Point%20Sound-Fields%20for%20Phased%20Arrays%20of%20Transducers_AAM.pdf
- S26 Argyri 2024, custom levitators — https://research.chalmers.se/publication/541104/file/541104_Fulltext.pdf
- S27 Fundamentals of ultrasonic fields (HAL) — https://hal.science/hal-03192439v1/preview/Fundamentals.pdf
- S28 Braconnier 2010, near field formulas — https://www.ndt.net/article/jrc-nde2010/papers/38.pdf
- S29 Liebler 2019, focused airborne fields — https://pub.dega-akustik.de/ICA2019/data/articles/000085.pdf
- S30 Suzuki 2021, AUTD3 — https://doi.org/10.1109/toh.2021.3069976
- S31 Marzo 2015, holographic elements — https://pmc.ncbi.nlm.nih.gov/articles/PMC4627579/
- S32 Marzo 2017, TinyLev — https://research-information.bris.ac.uk/ws/portalfiles/portal/245464023/Full_text_PDF_final_published_version_.pdf
- S33 Ultraino code — https://github.com/asiermarzo/Ultraino
- S34 Morales 2021, SonicSurface — https://www.mdpi.com/2076-3417/11/7/2981
- S35 SonicSurface code — https://github.com/upnalab/SonicSurface
- S36 SonicSurface build — https://www.instructables.com/SonicSurface-Phased-array-for-Levitation-Mid-air-T/
- S37 Montano-Murillo 2023, OpenMPD — https://dl.acm.org/doi/fullHtml/10.1145/3572896
- S38 Fushimi 2024, digital twin — https://www.nature.com/articles/s44172-024-00160-0
- S39 AUTD3 SDK — https://github.com/shinolab/autd3-sdk/blob/main/README.md
- S40 AUTD3 geometry constants — https://docs.rs/autd3capi-def/latest/src/autd3capi_def/lib.rs.html
- S41 Jäger 2017, 2-D waveguide array — https://doi.org/10.1109/ultsym.2017.8091892
- S42 Allevato 2019, 3-D imaging — https://pub.dega-akustik.de/ICA2019/data/articles/000220.pdf
- S43 Rutsch 2022, waveguide losses — https://doi.org/10.1109/ius54386.2022.9958656
- S44 Kerstens 2019, eRTIS — https://doi.org/10.1109/icra.2019.8794419
- S45 Steckel, deconvolution with ego-motion — https://arxiv.org/html/2610.09682
- S46 Carter 2013, UltraHaptics — https://research-information.bris.ac.uk/ws/files/12013908/paper.pdf
- S47 Long 2014, volumetric haptics — https://dl.acm.org/doi/10.1145/2661229.2661257
- S48 Toussaint scanner write-up — https://www.alextoussaint.com/2021-04-28_How-I-built-an-ultrasonic-3d-scanner.html
- S49 Toussaint scanner code — https://github.com/alextousss/3d_ultrasonic_scanner
- S50 Open Source Ultrasonic Phased Array — https://hackaday.io/project/159467-open-source-ultrasonic-phased-array
- S51 Holmes 2005, TFM — https://www.mathworks.com/matlabcentral/answers/uploaded_files/66908/Post-processing%20of%20the%20full%20matrix%20of%20ultrasonic%20transmit%E2%80%93receive.pdf
- S52 Gan 2012, parametric array review — https://convexoptimization.com/TOOLS/ReviewParametricAcoustics.pdf
- S53 Shi & Kajikawa 2016 — https://doi.org/10.1016/j.apacoust.2016.05.013
- S54 Allevato 2023, two-scale spiral — https://doi.org/10.1109/ojuffc.2023.3303132
- S55 Buyle 2022, MEMS speaker array — https://doi.org/10.1109/jsen.2022.3185536
- S56 Unger 2019, thesis — https://doi.org/10.26083/tuprints-00008974
- S57 Allevato 2022, calibration — https://doi.org/10.1109/ius54386.2022.9957576
- S58 TI SLAA732A — https://www.ti.com/lit/an/slaa732a/slaa732a.pdf
- S59 Kazys 2017, low-frequency arrays — https://www.mdpi.com/1424-8220/17/1/95
- S60 Eriksson 2026, flexural transducers thesis — https://doi.org/10.82444/warw.33743125
- S61 Zehnter 2025, MA40S4S heating — https://doi.org/10.1109/ius62464.2025.11201419
- S62 Massa, target strength — https://www.fiercesensors.com/components/choosing-ultrasonic-sensor-for-proximity-or-distance-measurement-part-1-optimizing
- S63 Holm 2005, noise and link budget — https://engineering.purdue.edu/oxidemems/conferences/ultrasonics2005/DATA/PP2E_8.PDF
- S64 Allevato 2020, real-time 3-D — https://doi.org/10.1109/tuffc.2020.3005292
- S65 FOCUS quick start — https://www.egr.msu.edu/~fultras-web/files/documentation/quick-start.pdf
- S66 Cigier 2022, simulator comparison — https://biomecardio.com/publis/cmpb22a.pdf
- S67 k-Wave manual — https://www.k-wave.org/manual/k-wave_user_manual_1.0.pdf
- S68 Hirayama 2022, scattering holography — https://pmc.ncbi.nlm.nih.gov/articles/PMC9205589/
- S69 ICNIRP 2024 statement — https://doi.org/10.1097/hp.0000000000001800
- S70 Leighton 2020, public exposure — https://eprints.soton.ac.uk/444416/1/Public_Exposure_to_Airborne_Ultrasound_and_Very_High_Frequency_Sound_Timothy_G._Leighton.pdf
- S71 Health Canada Safety Code 24 — https://www.canada.ca/en/health-canada/services/environmental-workplace-health/reports-publications/radiation/guidelines-safe-use-ultrasound-part-industrial-commercial-applications-safety-code-24.html
- S72 Hoshi 2010, tactile display — https://hoshistar81.jp/pdf/2010ToH.pdf
