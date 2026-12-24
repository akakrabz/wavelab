//! Pulse-echo imaging of point scatterers.
//!
//! Single scattering, uniform medium, linear.
//! IQ signals: carrier removed, envelope kept.
//! Absorption and directivity taken at f₀.

use std::f64::consts::{PI, TAU};
use std::sync::{Arc, OnceLock};

use num_complex::Complex;

use crate::{norm, piston, sub, ArraySpec, Layout, Medium, V3};

pub type C32 = Complex<f32>;

/// Full width at half height ÷ σ.
const FWHM: f64 = 2.354_820_045;
/// Record samples per pulse σ.
const PER_SIGMA: f64 = 5.0;
/// Pulse cut off beyond this, σ.
const TAIL: f64 = 4.2;
/// Noise samples; a power of two.
const POOL: usize = 1 << 14;

/// One small reflector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scatterer {
    pub at: V3,
    /// Relative echo amplitude.
    pub strength: f64,
}

/// The hardware that sends and listens.
#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub elements: Vec<V3>,
    /// Dead elements neither send nor listen.
    pub on: Vec<bool>,
    pub layout: Layout,
    pub pitch: f64,
    pub freq: f64,
    pub c: f64,
    /// Absorption, Np/m.
    pub alpha: f64,
    /// Piston directivity over sin θ, tabulated.
    lobe: Vec<f64>,
    /// Delay steps per cycle; 0: exact.
    pub phase_steps: usize,
}

impl Probe {
    pub fn new(spec: &ArraySpec, medium: &Medium, dead: &[usize], phase_steps: usize) -> Self {
        let elements = spec.positions();
        let on = (0..elements.len()).map(|i| !dead.contains(&i)).collect();
        let ka = TAU * spec.freq_hz / medium.c() * spec.radius;
        let n = (40.0 * ka).clamp(64.0, 2048.0) as usize;
        Self {
            elements,
            on,
            layout: spec.layout,
            pitch: spec.pitch,
            freq: spec.freq_hz,
            c: medium.c(),
            alpha: medium.alpha_np(spec.freq_hz),
            // one spare entry past the end
            lobe: (0..=n + 1)
                .map(|i| piston(ka * i as f64 / n as f64))
                .collect(),
            phase_steps,
        }
    }

    pub fn wavelength(&self) -> f64 {
        self.c / self.freq
    }

    /// Working elements.
    pub fn live(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.elements.len()).filter(|&i| self.on[i])
    }

    /// Aperture along x (0) or y (1).
    pub fn width(&self, axis: usize) -> f64 {
        let far =
            |f: fn(f64, f64) -> f64, s: f64| self.live().map(|i| self.elements[i][axis]).fold(s, f);
        let (lo, hi) = (far(f64::min, f64::MAX), far(f64::max, f64::MIN));
        (hi - lo).max(0.0) + self.pitch
    }

    /// Half the largest distance across.
    fn half(&self) -> f64 {
        let far = |p: &V3| p[0].hypot(p[1]);
        self.elements.iter().map(far).fold(0.0, f64::max) + self.pitch
    }

    fn directivity(&self, sine: f64) -> f64 {
        let u = sine * (self.lobe.len() - 2) as f64;
        let i = (u as usize).min(self.lobe.len() - 2);
        self.lobe[i] + (u - i as f64) * (self.lobe[i + 1] - self.lobe[i])
    }

    /// One-way delay and amplitude, carrier included.
    fn path(&self, n: usize, p: V3) -> Path {
        let d = sub(p, self.elements[n]);
        let r = norm(d).max(1e-6);
        let amp = if self.on[n] && d[2] >= 0.0 {
            self.directivity(d[0].hypot(d[1]) / r) * (-self.alpha * r).exp() / r
        } else {
            0.0
        };
        let t = r / self.c;
        Path {
            t,
            amp: polar(amp, -self.freq * t),
        }
    }
}

/// Complex from amplitude and turns.
fn polar(amp: f64, turns: f64) -> C32 {
    let z = Complex::from_polar(amp, TAU * turns.fract());
    C32::new(z.re as f32, z.im as f32)
}

#[derive(Clone, Copy, Debug)]
struct Path {
    t: f64,
    amp: C32,
}

/// What limits the pulse length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    /// Drive burst, −6 dB length in cycles.
    pub cycles: f64,
    /// Transducer −6 dB bandwidth ÷ f₀.
    pub band: f64,
}

impl Burst {
    /// Echo envelope σ, seconds.
    ///
    /// Drive burst, then transducer twice.
    pub fn sigma(&self, freq: f64) -> f64 {
        let drive = self.cycles / freq / FWHM;
        let part = FWHM / TAU / (self.band * freq);
        (drive * drive + 2.0 * part * part).sqrt()
    }

    /// Echo −6 dB bandwidth, Hz.
    pub fn bandwidth(&self, freq: f64) -> f64 {
        FWHM / TAU / self.sigma(freq)
    }

    /// Echo −6 dB duration, seconds.
    pub fn duration(&self, freq: f64) -> f64 {
        FWHM * self.sigma(freq)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// One focused shot per line.
    Sector,
    /// Tilted plane waves, summed.
    Planes,
    /// Each element fires alone.
    Total,
    /// Middle element fires once, all listen.
    One,
    /// Focus rastered over x–y.
    Slice,
}

/// Weights across the receive aperture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    None,
    Hann,
}

/// How the image is taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub method: Method,
    /// Deepest range shown, metres.
    pub reach: f64,
    /// Half the sector or view angle.
    pub half_angle: f64,
    /// Lines, plane waves, or points per side.
    pub lines: usize,
    /// Transmit focus range; infinite = plane.
    pub focus: f64,
    /// Depth of the x–y slice.
    pub depth: f64,
    pub burst: Burst,
    /// Strongest echo to noise, one receiver.
    pub snr_db: f64,
    pub window: Window,
    /// Delay the envelope, not only phase.
    pub true_delay: bool,
}

impl Plan {
    /// Waiting time per shot, seconds.
    pub fn listen(&self, c: f64) -> f64 {
        let far = match self.method {
            Method::Slice => self.depth / self.half_angle.cos(),
            _ => self.reach,
        };
        2.0 * far / c
    }

    /// Shots for one image.
    pub fn shots(&self, probe: &Probe) -> usize {
        match self.method {
            Method::Sector | Method::Planes => self.lines.max(1),
            Method::Total => probe.live().count().max(1),
            Method::One => 1,
            Method::Slice => self.lines.max(2).pow(2),
        }
    }

    /// Angle of sector line `i`.
    pub fn line_angle(&self, i: usize) -> f64 {
        spread(i, self.lines.max(2), self.half_angle)
    }

    /// Tilt of plane wave `i`.
    pub fn plane_angle(&self, i: usize, probe: &Probe) -> f64 {
        // λ/D apart: false copies a width away
        let step = probe.wavelength() / probe.width(0);
        let most = (0.5 * step * (self.lines as f64 - 1.0)).min(self.half_angle.sin());
        spread(i, self.lines, most).asin()
    }

    /// Half the width of a Cartesian image.
    pub fn half_width(&self) -> f64 {
        match self.method {
            Method::Slice => self.depth * self.half_angle.tan(),
            _ => self.reach * self.half_angle.sin(),
        }
    }

    /// Pixels: across, deep.
    fn size(&self, probe: &Probe) -> (usize, usize) {
        let axial = 0.5 * probe.c * self.burst.duration(probe.freq);
        let deep = (5.0 * self.reach / axial).ceil() as usize;
        match self.method {
            Method::Sector => (self.lines.max(2), deep.clamp(128, 640)),
            Method::Slice => (self.lines.max(2), self.lines.max(2)),
            Method::Planes | Method::Total | Method::One => {
                let lateral = probe.wavelength() * 0.3 * self.reach / probe.width(0);
                let px = (0.4 * lateral).max(probe.wavelength() / 3.0);
                let across = (2.0 * self.half_width() / px).ceil() as usize;
                let (w, h) = (across.clamp(96, 288), deep.clamp(128, 400));
                // delay table stays near 24 MB
                let cells = (w * h * probe.elements.len()) as f64;
                let k = (2.0e6 / cells).sqrt().min(1.0);
                ((w as f64 * k) as usize, (h as f64 * k) as usize)
            }
        }
    }
}

/// `i` of `n` across ±`half`.
fn spread(i: usize, n: usize, half: f64) -> f64 {
    if n < 2 {
        0.0
    } else {
        half * (2.0 * i as f64 / (n - 1) as f64 - 1.0)
    }
}

/// Where one shot is sent.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Aim {
    Point(V3),
    /// Sine of the tilt in x.
    Plane(f64),
    One(usize),
}

/// Per-element firing times.
#[derive(Clone, Debug, Default)]
struct Shot {
    /// Envelope delay and carrier; `None`: silent.
    fire: Vec<Option<(f64, C32)>>,
}

impl Shot {
    fn new(probe: &Probe, plan: &Plan, aim: Aim) -> Self {
        let fire = (0..probe.elements.len())
            .map(|i| {
                let e = probe.elements[i];
                let t = match aim {
                    Aim::Point(f) => (norm(f) - norm(sub(f, e))) / probe.c,
                    Aim::Plane(u) => e[0] * u / probe.c,
                    Aim::One(n) if n == i => 0.0,
                    Aim::One(_) => return None,
                };
                let q = probe.phase_steps as f64 * probe.freq;
                let t = if q > 0.0 { (t * q).round() / q } else { t };
                let gate = if plan.true_delay { t } else { 0.0 };
                probe.on[i].then(|| (gate, polar(1.0, -probe.freq * t)))
            })
            .collect();
        Self { fire }
    }
}

/// Pressure at one scatterer over time.
#[derive(Clone, Debug, Default)]
struct Hit {
    t0: f64,
    wave: Vec<C32>,
}

/// Sum every element's pulse there.
fn hit(shot: &Shot, paths: &[Path], sigma: f64, out: &mut Hit) -> usize {
    let dt = sigma / PER_SIGMA;
    out.wave.clear();
    let arrive = || {
        let both = shot.fire.iter().zip(paths);
        both.filter_map(|(f, p)| f.map(|(gate, turn)| (gate + p.t, turn, p.amp)))
    };
    let (lo, hi) = arrive().fold((f64::MAX, f64::MIN), |(a, b), (t, ..)| (a.min(t), b.max(t)));
    if lo > hi {
        return 0;
    }
    out.t0 = lo - TAIL * sigma;
    let span = (2.0 * TAIL * PER_SIGMA) as usize + 1;
    let n = ((hi - lo) / dt) as usize + span + 2;
    out.wave.resize(n, C32::new(0.0, 0.0));
    let h = 1.0 / PER_SIGMA;
    let shrink = (-h * h).exp() as f32;
    let floor = (-0.5 * TAIL * TAIL).exp();
    let climb = (TAIL * h - 0.5 * h * h).exp();
    let mut work = 0;
    for (t, turn, amp) in arrive() {
        let a = amp * turn;
        let u = (t - lo) / dt;
        let first = u as usize;
        // e^(−x²/2) by recurrence, two products each
        let f = (first as f64 - u) * h;
        let mut g = (floor * exp_small(f * (TAIL - 0.5 * f))) as f32;
        let mut r = (climb * exp_small(-f * h)) as f32;
        for w in &mut out.wave[first..first + span] {
            w.re += a.re * g;
            w.im += a.im * g;
            g *= r;
            r *= shrink;
        }
        work += span + 20;
    }
    work
}

/// eˣ for |x| below 1.
fn exp_small(x: f64) -> f64 {
    1.0 + x
        * (1.0 + x / 2.0 * (1.0 + x / 3.0 * (1.0 + x / 4.0 * (1.0 + x / 5.0 * (1.0 + x / 6.0)))))
}

/// Add a delayed wave to a record.
fn add_echo(rec: &mut [C32], start: f64, wave: &[C32], scale: C32) {
    // start: fractional record index of wave[0]
    let mut base = start as i64;
    if start < 0.0 {
        base -= 1;
    }
    let f = (start - base as f64) as f32;
    let (a, b) = (scale * f, scale * (1.0 - f));
    let last = wave.len() as i64;
    let from = (-base).clamp(1, last);
    let to = (rec.len() as i64 - base).clamp(from, last);
    // the pulse ends are near zero
    if from >= to {
        return;
    }
    let out = &mut rec[(base + from) as usize..(base + to) as usize];
    let src = &wave[(from - 1) as usize..to as usize];
    let mut p = src[0];
    for (o, &q) in out.iter_mut().zip(&src[1..]) {
        o.re += a.re * p.re - a.im * p.im + b.re * q.re - b.im * q.im;
        o.im += a.re * p.im + a.im * p.re + b.re * q.im + b.im * q.re;
        p = q;
    }
}

/// cos and sin of `turns`·2π.
#[inline]
fn cis(turns: f32) -> (f32, f32) {
    let mut y = turns - (turns as i32) as f32;
    if y < 0.0 {
        y += 1.0;
    }
    let h = std::f32::consts::PI * (y - 0.5);
    let q = h * h;
    let s = h * (1.0 - q * (1.0 / 6.0 - q * (1.0 / 120.0 - q * (1.0 / 5040.0 - q / 362_880.0))));
    let c = 1.0
        - q * (0.5 - q * (1.0 / 24.0 - q * (1.0 / 720.0 - q * (1.0 / 40_320.0 - q / 3_628_800.0))));
    (2.0 * s * s - 1.0, -2.0 * s * c)
}

/// A listening element.
#[derive(Clone, Copy, Debug)]
struct Ear {
    n: usize,
    x: f32,
    y: f32,
    w: f32,
}

fn ears(probe: &Probe, window: Window) -> Vec<Ear> {
    let (dx, dy) = (probe.width(0), probe.width(1));
    let hann = |u: f64| (PI * u).cos().powi(2);
    probe
        .live()
        .map(|n| {
            let e = probe.elements[n];
            let w = match window {
                Window::None => 1.0,
                Window::Hann => hann(e[0] / dx) * hann(e[1] / dy),
            };
            Ear {
                n,
                x: e[0] as f32,
                y: e[1] as f32,
                w: w as f32,
            }
        })
        .collect()
}

/// Channel records of one shot.
#[derive(Clone, Debug, Default)]
struct Record {
    t0: f64,
    /// Samples per channel.
    n: usize,
    /// Channels by listening order.
    data: Vec<C32>,
}

impl Record {
    /// Delay and sum at one point.
    fn focus(&self, ears: &[Ear], probe: &Probe, dt: f64, p: V3, t_tx: f64) -> C32 {
        let (px, py) = (p[0] as f32, p[1] as f32);
        let pz2 = (p[2] * p[2]) as f32;
        let per_m = (1.0 / (probe.c * dt)) as f32;
        let turns = (probe.freq / probe.c) as f32;
        let first = ((t_tx - self.t0) / dt) as f32;
        let (mut re, mut im) = (0.0f32, 0.0f32);
        for (e, row) in ears.iter().zip(self.data.chunks_exact(self.n)) {
            let (dx, dy) = (px - e.x, py - e.y);
            let d = (dx * dx + dy * dy + pz2).sqrt();
            let u = first + d * per_m;
            // negative wraps and misses
            let i = u as i32 as usize;
            if let Some(&[a, b]) = row.get(i..i.wrapping_add(2)) {
                let f = u - i as i32 as f32;
                let (c, s) = cis(d * turns);
                let (x, y) = (a.re + f * (b.re - a.re), a.im + f * (b.im - a.im));
                re += e.w * (x * c - y * s);
                im += e.w * (x * s + y * c);
            }
        }
        C32::new(re, im) * polar(1.0, probe.freq * t_tx)
    }
}

/// Unit-RMS noise with the pulse's band.
///
/// The same for every pulse length.
fn noise_pool() -> &'static [C32] {
    static ONCE: OnceLock<Vec<C32>> = OnceLock::new();
    ONCE.get_or_init(make_noise)
}

fn make_noise() -> Vec<C32> {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut unit = || {
        seed = mix(seed);
        ((seed >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    };
    let half = (3.0 * PER_SIGMA) as usize;
    let taps: Vec<f32> = (0..=2 * half)
        .map(|k| (k as f32 - half as f32) / PER_SIGMA as f32)
        .map(|x| (-0.5 * x * x).exp())
        .collect();
    let mut white: Vec<C32> = (0..POOL)
        .map(|_| polar((-2.0 * unit().ln()).sqrt(), unit()))
        .collect();
    // wraps around without a seam
    white.extend_from_within(..taps.len());
    let mut out: Vec<C32> = white
        .windows(taps.len())
        .take(POOL)
        .map(|w| {
            let (mut re, mut im) = (0.0, 0.0);
            for (t, z) in taps.iter().zip(w) {
                re += t * z.re;
                im += t * z.im;
            }
            C32::new(re, im)
        })
        .collect();
    let power: f32 = out.iter().map(|z| z.norm_sqr()).sum::<f32>() / POOL as f32;
    let k = power.sqrt().recip();
    out.iter_mut().for_each(|z| *z *= k);
    out
}

/// SplitMix64 step.
fn mix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Idle,
    /// Delay table, by pixel row.
    Table(usize),
    /// Send, by scatterer.
    Send(usize),
    /// Listen, by channel.
    Listen(usize),
    /// Reconstruct, by pixel row.
    Build(usize),
}

/// Samples of delay; weighted cos and sin.
type Delay = [f32; 3];

/// Takes an image shot by shot.
///
/// `begin` a shot, `run` it on budgets.
#[derive(Clone, Debug)]
pub struct Imager {
    pub probe: Probe,
    pub plan: Plan,
    pub scene: Vec<Scatterer>,
    /// Pixels across: lines, or x.
    pub w: usize,
    /// Pixels deep: range, z, or y.
    pub h: usize,
    /// Row-major; compounded methods accumulate here.
    pub iq: Vec<C32>,
    /// Shots taken since the last restart.
    pub taken: usize,
    ears: Vec<Ear>,
    /// By scatterer, then element.
    paths: Vec<Path>,
    sigma: f64,
    dt: f64,
    noise: f32,
    pool: &'static [C32],
    table: Arc<Vec<Delay>>,
    table_ready: bool,
    shot: usize,
    fire: Shot,
    hits: Vec<Hit>,
    rec: Record,
    sums: Vec<C32>,
    stage: Stage,
    seed: u64,
}

impl Imager {
    pub fn new(probe: Probe, plan: Plan, scene: &[Scatterer]) -> Self {
        let (w, h) = plan.size(&probe);
        let sigma = plan.burst.sigma(probe.freq);
        let mut me = Self {
            ears: ears(&probe, plan.window),
            w,
            h,
            iq: vec![C32::new(0.0, 0.0); w * h],
            taken: 0,
            scene: Vec::new(),
            paths: Vec::new(),
            sigma,
            dt: sigma / PER_SIGMA,
            noise: 0.0,
            pool: noise_pool(),
            table: Arc::new(Vec::new()),
            table_ready: false,
            shot: 0,
            fire: Shot::default(),
            hits: Vec::new(),
            rec: Record::default(),
            sums: Vec::new(),
            stage: Stage::Idle,
            seed: 1,
            probe,
            plan,
        };
        me.set_scene(scene);
        me
    }

    /// Same hardware and plan, blank image.
    ///
    /// Keeps the delay table.
    pub fn restarted(&self, scene: &[Scatterer]) -> Self {
        let mut me = Self {
            iq: vec![C32::new(0.0, 0.0); self.w * self.h],
            taken: 0,
            stage: Stage::Idle,
            ..self.clone()
        };
        me.set_scene(scene);
        me
    }

    /// Move the scatterers; the image stays.
    pub fn set_scene(&mut self, scene: &[Scatterer]) {
        self.scene = scene.to_vec();
        let n = self.probe.elements.len();
        self.paths.clear();
        let mut loudest = 0f64;
        for s in scene {
            let from = self.paths.len();
            self.paths.extend((0..n).map(|i| self.probe.path(i, s.at)));
            let one = self.paths[from..].iter().map(|p| p.amp.norm() as f64);
            let peak = one.clone().fold(0.0, f64::max);
            // a lone emitter has no focus gain
            let sent = match self.plan.method {
                Method::One => peak,
                _ => one.sum::<f64>(),
            };
            loudest = loudest.max(s.strength.abs() * peak * sent);
        }
        self.noise = (loudest * 10f64.powf(-self.plan.snr_db / 20.0)) as f32;
        self.hits.resize(scene.len(), Hit::default());
        if self.busy() {
            self.begin(self.shot);
        }
    }

    /// One image needs this many shots.
    pub fn shots(&self) -> usize {
        self.plan.shots(&self.probe)
    }

    /// Shots add up instead of replacing.
    pub fn compounds(&self) -> bool {
        matches!(
            self.plan.method,
            Method::Planes | Method::Total | Method::One
        )
    }

    /// A shot is unfinished.
    pub fn busy(&self) -> bool {
        self.stage != Stage::Idle
    }

    /// Shot in progress, or the last one.
    pub fn shot(&self) -> usize {
        self.shot
    }

    /// Echo amplitude of a perfectly focused scatterer.
    ///
    /// Same scale as `iq`.
    pub fn ideal(&self, s: &Scatterer) -> f64 {
        let one = |i: usize| self.probe.path(i, s.at).amp.norm() as f64;
        let send: f64 = self.probe.live().map(one).sum();
        let hear: f64 = self.ears.iter().map(|e| e.w as f64 * one(e.n)).sum();
        let shots = match self.plan.method {
            Method::Planes => self.shots() as f64,
            _ => 1.0,
        };
        s.strength.abs() * send * hear * shots
    }

    /// Undoes two-way spreading and absorption, dB.
    ///
    /// Zero at the deepest range.
    pub fn gain_db(&self, r: f64) -> f64 {
        let far = self.plan.reach;
        let loss = 2.0 * self.probe.alpha * 20.0 * std::f64::consts::LOG10_E;
        40.0 * (r / far).max(1e-6).log10() + loss * (r - far)
    }

    /// Centre of a pixel.
    pub fn place(&self, col: usize, row: usize) -> V3 {
        let mid = |i: usize, n: usize| (i as f64 + 0.5) / n as f64;
        let p = &self.plan;
        let across = p.half_width() * (2.0 * mid(col, self.w) - 1.0);
        match p.method {
            Method::Sector => {
                let (s, c) = p.line_angle(col).sin_cos();
                let r = p.reach * mid(row, self.h);
                [r * s, 0.0, r * c]
            }
            Method::Slice => {
                let y = p.half_width() * (2.0 * mid(row, self.h) - 1.0);
                [across, y, p.depth]
            }
            _ => [across, 0.0, p.reach * mid(row, self.h)],
        }
    }

    fn aim(&self, shot: usize) -> Aim {
        let p = &self.plan;
        match p.method {
            Method::Sector => sector_aim(p, p.line_angle(shot)),
            Method::Planes => Aim::Plane(p.plane_angle(shot, &self.probe).sin()),
            Method::Total => Aim::One(self.ears.get(shot).map_or(0, |e| e.n)),
            Method::One => Aim::One(middle(&self.ears)),
            Method::Slice => Aim::Point(self.place(shot % self.w, shot / self.w)),
        }
    }

    /// Start a shot; unfinished ones are dropped.
    pub fn begin(&mut self, shot: usize) {
        self.shot = shot;
        self.fire = Shot::new(&self.probe, &self.plan, self.aim(shot));
        self.seed = mix(self.seed ^ shot as u64);
        self.stage = if self.compounds() && !self.table_ready {
            Stage::Table(0)
        } else {
            Stage::Send(0)
        };
    }

    /// Spend `budget` operations; true when finished.
    ///
    /// One operation is about 2 ns.
    pub fn run(&mut self, budget: &mut i64) -> bool {
        while *budget > 0 {
            match self.stage {
                Stage::Idle => return true,
                Stage::Table(row) => {
                    self.make_table(row);
                    *budget -= 7 * (self.w * self.ears.len()) as i64;
                    self.table_ready = row + 1 >= self.h;
                    self.stage = if self.table_ready {
                        Stage::Send(0)
                    } else {
                        Stage::Table(row + 1)
                    };
                }
                Stage::Send(s) => {
                    let n = self.probe.elements.len();
                    if s >= self.scene.len() {
                        self.stage = if self.plan.method == Method::Slice {
                            Stage::Build(0)
                        } else {
                            self.size_record();
                            Stage::Listen(0)
                        };
                        continue;
                    }
                    let paths = &self.paths[s * n..(s + 1) * n];
                    let work = hit(&self.fire, paths, self.sigma, &mut self.hits[s]);
                    *budget -= 20 + work as i64;
                    self.stage = Stage::Send(s + 1);
                }
                Stage::Listen(j) => {
                    if j >= self.ears.len() {
                        self.stage = Stage::Build(0);
                        continue;
                    }
                    *budget -= self.listen(j);
                    self.stage = Stage::Listen(j + 1);
                }
                Stage::Build(row) => {
                    let rows = match self.plan.method {
                        Method::Slice => 1,
                        _ => self.h,
                    };
                    *budget -= self.build(row);
                    if row + 1 < rows {
                        self.stage = Stage::Build(row + 1);
                    } else {
                        self.stage = Stage::Idle;
                        self.taken += 1;
                        return true;
                    }
                }
            }
        }
        self.stage == Stage::Idle
    }

    /// Take the whole image now.
    pub fn finish(&mut self) {
        if self.compounds() {
            self.iq.fill(C32::new(0.0, 0.0));
        }
        for i in 0..self.shots() {
            self.begin(i);
            let mut budget = i64::MAX;
            while !self.run(&mut budget) {}
        }
    }

    fn size_record(&mut self) {
        let p = &self.plan;
        let far = match p.method {
            Method::Sector => p.reach,
            _ => p.reach.hypot(p.half_width()),
        };
        let slack = 5.0 * self.sigma + self.probe.half() / self.probe.c;
        self.rec.t0 = -slack;
        self.rec.n = ((2.0 * far / self.probe.c + 2.0 * slack) / self.dt) as usize + 2;
        let size = self.rec.n * self.ears.len();
        self.rec.data.resize(size, C32::new(0.0, 0.0));
    }

    /// Fill one channel: noise plus echoes.
    fn listen(&mut self, j: usize) -> i64 {
        let e = self.ears[j];
        let n = self.rec.n;
        let row = &mut self.rec.data[j * n..(j + 1) * n];
        let mut work = n / 4;
        if self.noise > 0.0 {
            let at = mix(self.seed ^ (j as u64) << 32) as usize % POOL;
            let k = self.noise;
            let round = self.pool.len() - at;
            let (head, tail) = row.split_at_mut(round.min(n));
            let fill = |to: &mut [C32], from: &[C32]| {
                for (z, w) in to.iter_mut().zip(from) {
                    *z = C32::new(w.re * k, w.im * k);
                }
            };
            fill(head, &self.pool[at..]);
            tail.chunks_mut(POOL).for_each(|t| fill(t, self.pool));
            work = n;
        } else {
            row.fill(C32::new(0.0, 0.0));
        }
        let count = self.probe.elements.len();
        for (s, dot) in self.scene.iter().enumerate() {
            let path = self.paths[s * count + e.n];
            let hit = &self.hits[s];
            let start = (hit.t0 + path.t - self.rec.t0) / self.dt;
            add_echo(row, start, &hit.wave, path.amp * dot.strength as f32);
            work += 2 * hit.wave.len() + 20;
        }
        work as i64
    }

    /// Order: row, channel, column.
    fn make_table(&mut self, row: usize) {
        let places: Vec<V3> = (0..self.w).map(|c| self.place(c, row)).collect();
        let table = Arc::make_mut(&mut self.table);
        table.reserve_exact(self.w * self.h * self.ears.len() - table.len());
        let per_m = (1.0 / (self.probe.c * self.dt)) as f32;
        let turns = (self.probe.freq / self.probe.c) as f32;
        for e in &self.ears {
            table.extend(places.iter().map(|p| {
                let (dx, dy) = (p[0] as f32 - e.x, p[1] as f32 - e.y);
                let d = (dx * dx + dy * dy + (p[2] * p[2]) as f32).sqrt();
                let (c, s) = cis(d * turns);
                [d * per_m, e.w * c, e.w * s]
            }));
        }
    }

    /// Reconstruct one row; returns the work.
    fn build(&mut self, row: usize) -> i64 {
        let count = self.ears.len();
        match self.plan.method {
            Method::Sector => {
                let p = self.place(self.shot, row);
                let t = norm(p) / self.probe.c;
                let v = self.rec.focus(&self.ears, &self.probe, self.dt, p, t);
                self.iq[row * self.w + self.shot] = v;
                2 * count as i64
            }
            Method::Slice => {
                let v = self.listen_at(self.place(self.shot % self.w, self.shot / self.w));
                self.iq[self.shot] = v;
                3 * (count * self.scene.len()) as i64
            }
            Method::Planes | Method::Total | Method::One => {
                self.build_wide(row);
                // table and records miss the cache
                2 * (self.w * count) as i64
            }
        }
    }

    /// Add this shot to a Cartesian row.
    fn build_wide(&mut self, row: usize) {
        let (w, count) = (self.w, self.ears.len());
        if count == 0 {
            return;
        }
        let per_m = 1.0 / (self.probe.c * self.dt);
        let first = -self.rec.t0 / self.dt;
        let aim = self.aim(self.shot);
        // way out: record index and carrier
        let out: Vec<(f32, C32)> = (0..w)
            .map(|col| {
                let p = self.place(col, row);
                let d = match aim {
                    Aim::Plane(u) => p[0] * u + p[2] * (1.0 - u * u).sqrt(),
                    Aim::One(n) => norm(sub(p, self.probe.elements[n])),
                    Aim::Point(f) => norm(f),
                };
                let turn = polar(1.0, self.probe.freq / self.probe.c * d);
                ((first + d * per_m) as f32, turn)
            })
            .collect();
        self.sums.clear();
        self.sums.resize(w, C32::new(0.0, 0.0));
        let delays = self.table[row * count * w..].chunks_exact(w);
        for (chan, delays) in self.rec.data.chunks_exact(self.rec.n).zip(delays) {
            let cols = self.sums.iter_mut().zip(&out).zip(delays);
            for ((sum, (start, _)), d) in cols {
                let u = start + d[0];
                let i = u as i32 as usize;
                if let Some(&[a, b]) = chan.get(i..i.wrapping_add(2)) {
                    let f = u - i as i32 as f32;
                    let (x, y) = (a.re + f * (b.re - a.re), a.im + f * (b.im - a.im));
                    sum.re += x * d[1] - y * d[2];
                    sum.im += x * d[2] + y * d[1];
                }
            }
        }
        let pixels = &mut self.iq[row * w..(row + 1) * w];
        for ((z, sum), (_, turn)) in pixels.iter_mut().zip(&self.sums).zip(&out) {
            *z += sum * turn;
        }
    }

    /// Beam sum at one instant, one point.
    fn listen_at(&self, p: V3) -> C32 {
        let count = self.probe.elements.len();
        let t_tx = norm(p) / self.probe.c;
        let mut sum = C32::new(0.0, 0.0);
        let mut power = 0.0;
        for e in &self.ears {
            let t = t_tx + norm(sub(p, self.probe.elements[e.n])) / self.probe.c;
            let mut z = C32::new(0.0, 0.0);
            for (s, dot) in self.scene.iter().enumerate() {
                let path = self.paths[s * count + e.n];
                let hit = &self.hits[s];
                let u = (t - path.t - hit.t0) / self.dt;
                if u >= 0.0 {
                    let i = u as usize;
                    if let Some(&[a, b]) = hit.wave.get(i..i + 2) {
                        let f = (u - i as f64) as f32;
                        z += path.amp * (a + (b - a) * f) * dot.strength as f32;
                    }
                }
            }
            sum += z * polar(1.0, self.probe.freq * t) * e.w;
            power += e.w * e.w;
        }
        // independent channels: variances add
        let n = self.pool[self.seed as usize % POOL];
        sum + n * (self.noise * power.sqrt())
    }
}

/// Element that fires in a one-shot image.
fn middle(ears: &[Ear]) -> usize {
    ears.get(ears.len() / 2).map_or(0, |e| e.n)
}

fn sector_aim(plan: &Plan, theta: f64) -> Aim {
    let (s, c) = theta.sin_cos();
    if plan.focus.is_finite() {
        Aim::Point([plan.focus * s, 0.0, plan.focus * c])
    } else {
        Aim::Plane(s)
    }
}

/// Image of one lone scatterer, no noise.
///
/// Evaluated point by point, any position.
pub struct Lone {
    probe: Probe,
    plan: Plan,
    at: V3,
    ears: Vec<Ear>,
    paths: Vec<Path>,
    sigma: f64,
    dt: f64,
    /// Records of the shots in use.
    shots: Vec<(Aim, Record)>,
}

impl Lone {
    pub fn new(probe: &Probe, plan: &Plan, at: V3) -> Self {
        let sigma = plan.burst.sigma(probe.freq);
        let mut me = Self {
            ears: ears(probe, plan.window),
            paths: (0..probe.elements.len())
                .map(|i| probe.path(i, at))
                .collect(),
            probe: probe.clone(),
            plan: *plan,
            at,
            sigma,
            dt: sigma / PER_SIGMA,
            shots: Vec::new(),
        };
        let aims: Vec<Aim> = match plan.method {
            Method::Planes => (0..plan.lines.max(1))
                .map(|i| Aim::Plane(plan.plane_angle(i, probe).sin()))
                .collect(),
            Method::Total => me.ears.iter().map(|e| Aim::One(e.n)).collect(),
            Method::One => vec![Aim::One(middle(&me.ears))],
            _ => Vec::new(),
        };
        me.shots = aims.into_iter().map(|a| (a, me.record(a))).collect();
        me
    }

    fn record(&self, aim: Aim) -> Record {
        let shot = Shot::new(&self.probe, &self.plan, aim);
        let mut wave = Hit::default();
        hit(&shot, &self.paths, self.sigma, &mut wave);
        let times = || self.ears.iter().map(|e| self.paths[e.n].t);
        let lo = times().fold(f64::MAX, f64::min);
        let hi = times().fold(0.0, f64::max);
        let t0 = wave.t0 + lo - self.dt;
        let n = wave.wave.len() + ((hi - lo).max(0.0) / self.dt) as usize + 4;
        let mut data = vec![C32::new(0.0, 0.0); n * self.ears.len()];
        for (e, row) in self.ears.iter().zip(data.chunks_exact_mut(n)) {
            let path = self.paths[e.n];
            let start = (wave.t0 + path.t - t0) / self.dt;
            add_echo(row, start, &wave.wave, path.amp);
        }
        Record { t0, n, data }
    }

    /// Image amplitude at `p`.
    pub fn value(&mut self, p: V3) -> f64 {
        let r = norm(p);
        let aim = match self.plan.method {
            Method::Sector => Some(sector_aim(&self.plan, p[0].atan2(p[2]))),
            Method::Slice => Some(Aim::Point(p)),
            _ => None,
        };
        if let Some(aim) = aim {
            if self.shots.first().map(|s| s.0) != Some(aim) {
                self.shots = vec![(aim, self.record(aim))];
            }
        }
        let c = self.probe.c;
        let sum: C32 = self
            .shots
            .iter()
            .map(|(aim, rec)| {
                let t = match *aim {
                    _ if self.plan.method == Method::Sector => r / c,
                    Aim::Plane(u) => (p[0] * u + p[2] * (1.0 - u * u).sqrt()) / c,
                    Aim::One(n) => norm(sub(p, self.probe.elements[n])) / c,
                    Aim::Point(_) => r / c,
                };
                rec.focus(&self.ears, &self.probe, self.dt, p, t)
            })
            .sum();
        sum.norm() as f64
    }

    /// −6 dB widths: across, along, metres.
    ///
    /// Infinite if the level never halves.
    pub fn widths(&mut self) -> (f64, f64) {
        (self.lateral(), self.axial())
    }

    /// −6 dB width across the beam, metres.
    pub fn lateral(&mut self) -> f64 {
        let at = self.at;
        let half = 0.5 * self.value(at);
        let r = norm(at);
        let slice = self.plan.method == Method::Slice;
        let theta = at[0].atan2(at[2]);
        let path = |s: f64| {
            if slice {
                [at[0] + s, at[1], at[2]]
            } else {
                let a = theta + s / r;
                [r * a.sin(), at[1], r * a.cos()]
            }
        };
        let guess = 0.4 * self.probe.wavelength() * r / self.probe.width(0);
        let step = guess.min(0.4 * r);
        self.crossing(path, step, 1.5 * r, half) + self.crossing(path, -step, 1.5 * r, half)
    }

    /// −6 dB width along the beam, metres.
    pub fn axial(&mut self) -> f64 {
        let at = self.at;
        let half = 0.5 * self.value(at);
        let r = norm(at);
        let path = |s: f64| {
            let k = 1.0 + s / r;
            [at[0] * k, at[1] * k, at[2] * k]
        };
        let step = (0.2 * FWHM * self.sigma * self.probe.c).min(0.3 * r);
        self.crossing(path, step, 3.0 * r, half) + self.crossing(path, -step, 0.98 * r, half)
    }

    /// Distance to where the level falls below.
    fn crossing(&mut self, path: impl Fn(f64) -> V3, step: f64, most: f64, level: f64) -> f64 {
        if level <= 0.0 {
            return f64::INFINITY;
        }
        let (mut a, mut b) = (0.0, step);
        while self.value(path(b)) > level {
            a = b;
            b += step;
            if b.abs() > most {
                return f64::INFINITY;
            }
        }
        for _ in 0..8 {
            let m = 0.5 * (a + b);
            if self.value(path(m)) > level {
                a = m;
            } else {
                b = m;
            }
        }
        (0.5 * (a + b)).abs()
    }
}

/// Where grating lobes repeat a scatterer.
///
/// Far-field lattice rule, same echo time.
pub fn ghosts(probe: &Probe, plan: &Plan, at: V3) -> Vec<V3> {
    let r = norm(at).max(1e-9);
    let (u, v) = (at[0] / r, at[1] / r);
    let q = probe.wavelength() / probe.pitch;
    // reciprocal lattice, in units of λ/d
    let (a, b): ([f64; 2], [f64; 2]) = match probe.layout {
        Layout::Line { .. } => ([1.0, 0.0], [0.0, 0.0]),
        Layout::Grid { .. } => ([1.0, 0.0], [0.0, 1.0]),
        Layout::Hex { .. } => {
            let t = 1.0 / 3f64.sqrt();
            ([1.0, -t], [0.0, 2.0 * t])
        }
        Layout::Spiral { .. } => return Vec::new(),
    };
    let most = ((2.0 / q) as i32 + 1).min(12);
    let ks = if b == [0.0, 0.0] { 0..=0 } else { -most..=most };
    // wide images show steeper angles too
    let edge = match plan.method {
        Method::Sector => plan.half_angle.sin(),
        _ => (plan.half_width() / r).min(1.0),
    } + 1e-9;
    let mut out = Vec::new();
    for h in -most..=most {
        for k in ks.clone() {
            if h == 0 && k == 0 {
                continue;
            }
            let (h, k) = (h as f64, k as f64);
            let gu = u - q * (h * a[0] + k * b[0]);
            let gv = v - q * (h * a[1] + k * b[1]);
            let w = 1.0 - gu * gu - gv * gv;
            if w <= 0.0 {
                continue;
            }
            let w = w.sqrt();
            if plan.method == Method::Slice {
                // the slice hears one range only
                let axial = 0.5 * probe.c * plan.burst.duration(probe.freq);
                let s = plan.depth / w;
                let g = [gu * s, gv * s, plan.depth];
                let side = plan.half_width();
                if (s - r).abs() < 0.5 * axial && g[0].abs() <= side && g[1].abs() <= side {
                    out.push(g);
                }
            } else if (gv - v).abs() < 1e-9 && gu.abs() <= edge {
                // plane waves reach steep angles sooner
                let s = match plan.method {
                    Method::Planes => r * (1.0 + at[2] / r) / (1.0 + w),
                    _ => r,
                };
                out.push([gu * s, at[1], w * s]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEG: f64 = PI / 180.0;

    /// 64 in line, λ/2, 3 MHz.
    fn medical() -> Probe {
        let spec = ArraySpec {
            layout: Layout::Line { n: 64 },
            pitch: 0.2567e-3,
            radius: 0.12e-3,
            freq_hz: 3.0e6,
            source_pa_m: 50.0,
        };
        Probe::new(&spec, &Medium::Tissue, &[], 0)
    }

    fn airborne(pitch: f64, side: usize) -> Probe {
        let spec = ArraySpec {
            layout: Layout::Grid { nx: side, ny: side },
            pitch,
            radius: 0.45 * pitch,
            ..Default::default()
        };
        Probe::new(&spec, &Medium::default(), &[], 0)
    }

    fn plan(method: Method, reach: f64) -> Plan {
        Plan {
            method,
            reach,
            half_angle: 40.0 * DEG,
            lines: 81,
            focus: 0.5 * reach,
            depth: 0.5 * reach,
            burst: Burst {
                cycles: 2.0,
                band: 0.6,
            },
            snr_db: f64::INFINITY,
            window: Window::None,
            true_delay: true,
        }
    }

    fn air_plan(method: Method, reach: f64) -> Plan {
        Plan {
            burst: Burst {
                cycles: 8.0,
                band: 0.05,
            },
            ..plan(method, reach)
        }
    }

    fn polar_at(r: f64, deg: f64) -> V3 {
        let (s, c) = (deg * DEG).sin_cos();
        [r * s, 0.0, r * c]
    }

    fn dot(at: V3) -> Scatterer {
        Scatterer { at, strength: 1.0 }
    }

    fn brightest(m: &Imager) -> (usize, usize) {
        let best = (0..m.iq.len())
            .max_by(|&a, &b| m.iq[a].norm().total_cmp(&m.iq[b].norm()))
            .unwrap();
        (best % m.w, best / m.w)
    }

    #[test]
    fn fast_cosine_is_accurate() {
        for i in -4000..4000 {
            let t = i as f32 * 0.0137;
            let (c, s) = cis(t);
            let a = (t as f64 * TAU).sin_cos();
            assert!((c as f64 - a.1).abs() < 3e-5, "{t}");
            assert!((s as f64 - a.0).abs() < 3e-5, "{t}");
        }
    }

    #[test]
    fn burst_limits() {
        let f = 40e3;
        // long drive wins, then the transducer
        let long = Burst {
            cycles: 100.0,
            band: 1.0,
        };
        assert!((long.duration(f) - 100.0 / f).abs() < 1e-3 * 100.0 / f);
        let narrow = Burst {
            cycles: 0.1,
            band: 0.05,
        };
        // two passes narrow it by √2
        assert!((narrow.bandwidth(f) - 2000.0 / 2f64.sqrt()).abs() < 5.0);
        // Gaussian time–bandwidth product
        let tb = narrow.bandwidth(f) * narrow.duration(f);
        assert!((tb - 4.0 * 2f64.ln() / PI).abs() < 1e-6, "{tb}");
    }

    #[test]
    fn single_point_images_where_it_is() {
        let probe = medical();
        for method in [Method::Sector, Method::Planes, Method::Total, Method::One] {
            let mut p = plan(method, 60e-3);
            if method == Method::Planes {
                p.lines = 11;
            }
            let at = polar_at(33e-3, 13.0);
            let mut m = Imager::new(probe.clone(), p, &[dot(at)]);
            m.finish();
            let (c, r) = brightest(&m);
            let found = m.place(c, r);
            let (lat, ax) = Lone::new(&probe, &p, at).widths();
            let dr = norm(found) - norm(at);
            let da = (found[0].atan2(found[2]) - 13.0 * DEG) * norm(at);
            assert!(dr.abs() < 0.3 * ax, "{method:?} range {dr} of {ax}");
            assert!(da.abs() < 0.5 * lat, "{method:?} angle {da} of {lat}");
        }
    }

    #[test]
    fn slice_finds_the_point() {
        let probe = airborne(4e-3, 12);
        let p = Plan {
            lines: 31,
            half_angle: 30.0 * DEG,
            ..air_plan(Method::Slice, 0.4)
        };
        let at = [0.03, -0.05, 0.2];
        let mut m = Imager::new(probe, p, &[dot(at)]);
        m.finish();
        let (c, r) = brightest(&m);
        let d = sub(m.place(c, r), at);
        assert!(d[0].hypot(d[1]) < 0.012, "{d:?}");
    }

    /// Engine and point evaluator must agree.
    #[test]
    fn evaluator_matches_the_engine() {
        for (probe, p) in [
            (medical(), plan(Method::Sector, 60e-3)),
            (medical(), plan(Method::Total, 60e-3)),
            (airborne(10e-3, 8), air_plan(Method::Slice, 0.6)),
        ] {
            let p = Plan {
                lines: if p.method == Method::Slice { 9 } else { 21 },
                ..p
            };
            let at = if p.method == Method::Slice {
                [0.02, 0.03, p.depth]
            } else {
                polar_at(0.5 * p.reach, 5.0)
            };
            let mut m = Imager::new(probe.clone(), p, &[dot(at)]);
            m.finish();
            let mut lone = Lone::new(&probe, &p, at);
            let peak = lone.value(at);
            for i in (0..m.iq.len()).step_by(97) {
                let v = lone.value(m.place(i % m.w, i / m.w));
                let e = (m.iq[i].norm() as f64 - v).abs() / peak;
                assert!(e < 5e-3, "{:?} pixel {i}: {e}", p.method);
            }
        }
    }

    #[test]
    fn lateral_width_follows_aperture() {
        let long = medical();
        let short = Probe::new(
            &ArraySpec {
                layout: Layout::Line { n: 32 },
                pitch: 0.2567e-3,
                radius: 0.12e-3,
                freq_hz: 3.0e6,
                source_pa_m: 1.0,
            },
            &Medium::Tissue,
            &[],
            0,
        );
        let at = [0.0, 0.0, 40e-3];
        let mut p = plan(Method::Sector, 80e-3);
        p.focus = 40e-3;
        p.burst.cycles = 6.0;
        let wide = |probe: &Probe, p: &Plan| Lone::new(probe, p, at).widths().0;
        let (a, b) = (wide(&long, &p), wide(&short, &p));
        assert!((b / a - 2.0).abs() < 0.06, "{b} / {a}");
        // sinc² falls to half at ±0.443 λ/D
        let want = 0.886 * long.wavelength() * at[2] / long.width(0);
        assert!((a / want - 1.0).abs() < 0.05, "{a} vs {want}");
        p.window = Window::Hann;
        assert!(wide(&long, &p) > 1.1 * a);
    }

    #[test]
    fn axial_width_follows_bandwidth() {
        let probe = medical();
        let at = [0.0, 0.0, 30e-3];
        let mut last = f64::INFINITY;
        for band in [0.1, 0.2, 0.4] {
            let mut p = plan(Method::Sector, 60e-3);
            p.burst.band = band;
            p.burst.cycles = 1.0;
            let (_, ax) = Lone::new(&probe, &p, at).widths();
            // Gaussian: 0.88 c/2B
            let b = p.burst.bandwidth(probe.freq);
            let want = 4.0 * 2f64.ln() / PI * probe.c / (2.0 * b);
            assert!((ax / want - 1.0).abs() < 0.04, "{ax} vs {want}");
            assert!(ax < last);
            last = ax;
        }
    }

    /// Lowest level between two peaks, dB.
    fn dip(gap: f64, axial: bool) -> f64 {
        let probe = medical();
        let mut p = plan(Method::Sector, 60e-3);
        p.focus = 30e-3;
        p.half_angle = 10.0 * DEG;
        p.lines = 161;
        let r = 30e-3;
        let pts = if axial {
            [[0.0, 0.0, r - gap / 2.0], [0.0, 0.0, r + gap / 2.0]]
        } else {
            let a = gap / 2.0 / r / DEG;
            [polar_at(r, -a), polar_at(r, a)]
        };
        let mut m = Imager::new(probe, p, &pts.map(dot));
        m.finish();
        let along: Vec<f64> = if axial {
            (0..m.h).map(|k| m.iq[k * m.w + 80].norm() as f64).collect()
        } else {
            let row = (0..m.h)
                .min_by_key(|&k| ((norm(m.place(0, k)) - r).abs() * 1e9) as i64)
                .unwrap();
            m.iq[row * m.w..(row + 1) * m.w]
                .iter()
                .map(|z| z.norm() as f64)
                .collect()
        };
        let peak = along.iter().copied().fold(0.0, f64::max);
        let near = |p: V3| {
            (0..along.len())
                .min_by(|&a, &b| {
                    let f = |i: usize| {
                        let q = if axial { m.place(80, i) } else { m.place(i, 0) };
                        if axial {
                            (norm(q) - norm(p)).abs()
                        } else {
                            (q[0].atan2(q[2]) - p[0].atan2(p[2])).abs()
                        }
                    };
                    f(a).total_cmp(&f(b))
                })
                .unwrap()
        };
        let (a, b) = (near(pts[0]), near(pts[1]));
        let low = along[a..=b].iter().copied().fold(f64::MAX, f64::min);
        20.0 * (low / peak).log10()
    }

    #[test]
    fn close_points_merge() {
        let probe = medical();
        let lat = probe.wavelength() * 30e-3 / probe.width(0);
        assert!(dip(2.0 * lat, false) < -12.0);
        assert!(dip(0.5 * lat, false) > -3.0);
        let p = plan(Method::Sector, 60e-3);
        let ax = 0.5 * probe.c * p.burst.duration(probe.freq);
        // carrier phase sets the exact merge
        assert!(dip(2.5 * ax, true) < -12.0);
        assert!(dip(0.4 * ax, true) > -6.0);
    }

    #[test]
    fn grating_ghosts_where_predicted() {
        // default array: pitch 1.17 λ
        let probe = airborne(10e-3, 8);
        let mut p = air_plan(Method::Sector, 1.2);
        p.half_angle = 60.0 * DEG;
        p.focus = 1.0;
        p.lines = 121;
        let at = polar_at(1.0, 25.0);
        let list = ghosts(&probe, &p, at);
        assert_eq!(list.len(), 1);
        let want = list[0][0].atan2(list[0][2]);
        let sine = (25.0 * DEG).sin() - probe.wavelength() / 10e-3;
        assert!((want.sin() - sine).abs() < 1e-9);
        let mut m = Imager::new(probe, p, &[dot(at)]);
        m.finish();
        let row = (1.0 / 1.2 * m.h as f64) as usize;
        let level = |m: &Imager, i: usize| {
            20.0 * (m.iq[row * m.w + i].norm() as f64 / m.ideal(&dot(at))).log10()
        };
        // brightest line on the wrong side
        let ghost = (0..60)
            .max_by(|&a, &b| level(&m, a).total_cmp(&level(&m, b)))
            .unwrap();
        let off = (p.line_angle(ghost) - want) / DEG;
        assert!(off.abs() < 2.0, "ghost off by {off}°");
        assert!(level(&m, ghost) > -4.0, "{}", level(&m, ghost));
        // half-wave pitch: clean
        let fine = airborne(m.probe.wavelength() / 2.0, 16);
        assert!(ghosts(&fine, &p, at).is_empty());
        let mut m = Imager::new(fine, p, &[dot(at)]);
        m.finish();
        let worst = (0..60).map(|i| level(&m, i)).fold(f64::MIN, f64::max);
        assert!(worst < -20.0, "{worst}");
    }

    #[test]
    fn plane_wave_ghost_sits_deeper() {
        let probe = airborne(10e-3, 8);
        let mut p = air_plan(Method::Planes, 1.5);
        p.half_angle = 70.0 * DEG;
        p.lines = 1;
        let at = [0.0, 0.0, 0.6];
        let list = ghosts(&probe, &p, at);
        assert_eq!(list.len(), 2);
        let g = list[0];
        assert!(norm(g) > 1.2 * at[2]);
        let mut lone = Lone::new(&probe, &p, at);
        let (peak, there) = (lone.value(at), lone.value(g));
        let flat = lone.value([g[0] * 0.6 / norm(g), 0.0, g[2] * 0.6 / norm(g)]);
        assert!(there > 0.7 * peak, "{there} of {peak}");
        assert!(there > 1.5 * flat, "{there} vs {flat}");
    }

    #[test]
    fn echo_follows_the_two_way_law() {
        let probe = airborne(10e-3, 8);
        let p = Plan {
            focus: f64::INFINITY,
            ..air_plan(Method::Sector, 4.0)
        };
        let level = |r: f64| Lone::new(&probe, &p, [0.0, 0.0, r]).value([0.0, 0.0, r]);
        let (a, b) = (level(1.5), level(3.0));
        let want = 0.25 * (-2.0 * probe.alpha * 1.5).exp();
        assert!((b / a / want - 1.0).abs() < 0.02, "{} vs {want}", b / a);
    }

    #[test]
    fn total_focusing_beats_one_focus() {
        let probe = medical();
        let at = polar_at(50e-3, 4.0);
        let wide = |method, focus| {
            let p = Plan {
                focus,
                ..plan(method, 80e-3)
            };
            Lone::new(&probe, &p, at).widths().0
        };
        let (far, near) = (wide(Method::Sector, 50e-3), wide(Method::Sector, 12e-3));
        let total = wide(Method::Total, 12e-3);
        assert!(total < 0.85 * near, "{total} vs {near}");
        assert!((total / far - 1.0).abs() < 0.12, "{total} vs {far}");
    }

    #[test]
    fn one_shot_beams_are_one_way() {
        // far field of 16 ports, λ/2 apart
        let probe = airborne(4.29e-3, 16);
        let at = [0.0, 0.0, 1.5];
        let width = |m| Lone::new(&probe, &air_plan(m, 2.0), at).lateral();
        let (one, two) = (width(Method::One), width(Method::Total));
        // −6 dB: 1.207 λ/(N·d), one way
        let want = 1.5 * (1.207 * probe.wavelength() / (16.0 * 4.29e-3)).tan();
        assert!((one / want - 1.0).abs() < 0.04, "{one} vs {want}");
        assert!((one / two - 1.37).abs() < 0.1, "{}", one / two);
        let p = air_plan(Method::One, 2.0);
        assert_eq!(p.shots(&probe), 1);
    }

    #[test]
    fn noise_has_the_chosen_level() {
        let probe = medical();
        let mut p = plan(Method::Sector, 60e-3);
        p.snr_db = 20.0;
        p.lines = 41;
        let s = dot([0.0, 0.0, 30e-3]);
        let mut m = Imager::new(probe.clone(), p, &[s]);
        m.finish();
        // lines far from the scatterer
        let quiet: Vec<f64> = (0..m.h)
            .flat_map(|r| [r * m.w, r * m.w + 1, r * m.w + 40])
            .map(|i| m.iq[i].norm_sqr() as f64)
            .collect();
        let rms = (quiet.iter().sum::<f64>() / quiet.len() as f64).sqrt();
        // noise adds as √N, echoes as N
        let want = m.ideal(&s) * 0.1 / 64f64.sqrt();
        assert!((rms / want - 1.0).abs() < 0.15, "{rms} vs {want}");
        let mut again = Imager::new(probe, p, &[s]);
        again.finish();
        assert_eq!(m.iq, again.iq, "seeded");
    }

    #[test]
    fn budgets_do_not_change_the_image() {
        let p = Plan {
            lines: 5,
            ..plan(Method::Planes, 40e-3)
        };
        let dots = [dot(polar_at(20e-3, 5.0)), dot(polar_at(30e-3, -9.0))];
        let mut a = Imager::new(medical(), p, &dots);
        let mut b = a.restarted(&dots);
        a.finish();
        for i in 0..b.shots() {
            b.begin(i);
            while !b.run(&mut 5000) {}
        }
        assert_eq!(a.iq, b.iq);
        assert_eq!(b.taken, 5);
    }

    #[test]
    fn dead_and_empty_are_harmless() {
        let spec = ArraySpec::default();
        let dead: Vec<usize> = (0..64).collect();
        let none = Probe::new(&spec, &Medium::default(), &dead, 8);
        let at = [0.0, 0.0, 0.3];
        for method in [
            Method::Sector,
            Method::Planes,
            Method::Total,
            Method::One,
            Method::Slice,
        ] {
            let p = Plan {
                lines: 3,
                ..air_plan(method, 0.6)
            };
            let mut m = Imager::new(none.clone(), p, &[dot(at)]);
            m.finish();
            assert!(m.iq.iter().all(|z| z.norm() == 0.0));
            let mut m = Imager::new(airborne(10e-3, 8), p, &[]);
            m.finish();
            assert!(m.iq.iter().all(|z| z.norm() == 0.0));
        }
    }

    /// CPU milliseconds of this thread; Linux.
    fn cpu_ms() -> f64 {
        let text = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap();
        let ns: f64 = text.split_whitespace().next().unwrap().parse().unwrap();
        ns / 1e6
    }

    /// Run: `echo_speed -- --ignored --nocapture`
    #[test]
    #[ignore = "timing report, run by hand"]
    fn echo_speed() {
        let dots: Vec<_> = (0..20)
            .map(|i| dot(polar_at(10e-3 + 2e-3 * i as f64, i as f64 - 10.0)))
            .collect();
        let air: Vec<_> = (0..130)
            .map(|i| dot(polar_at(0.4 + 1e-3 * i as f64, i as f64 * 0.2 - 10.0)))
            .collect();
        for (name, probe, p, dots) in [
            ("sector 64", medical(), plan(Method::Sector, 60e-3), &dots),
            ("planes 64", medical(), plan(Method::Planes, 60e-3), &dots),
            ("total 64", medical(), plan(Method::Total, 60e-3), &dots),
            (
                "sector 400",
                airborne(10e-3, 20),
                air_plan(Method::Sector, 1.0),
                &air,
            ),
            (
                "slice 64",
                airborne(10e-3, 8),
                air_plan(Method::Slice, 1.0),
                &air,
            ),
        ] {
            let mut m = Imager::new(probe.clone(), p, dots);
            let (mut best, mut ops) = (f64::MAX, 0);
            let mut total = 0.0;
            for i in 0..m.shots().min(80) {
                m.begin(i);
                let mut b = i64::MAX;
                let t = cpu_ms();
                m.run(&mut b);
                let s = cpu_ms() - t;
                total += s;
                if s < best {
                    best = s;
                    ops = i64::MAX - b;
                }
            }
            let t = cpu_ms();
            let w = Lone::new(&probe, &p, dots[5].at).widths();
            let psf = cpu_ms() - t;
            println!(
                "{name:<11} {}×{} shot {best:.3} ms, {:.2} ns/op, first 80: {total:.0} ms, widths {psf:.1} ms {w:.4?}",
                m.w,
                m.h,
                best * 1e6 / ops as f64
            );
        }
        let t = cpu_ms();
        make_noise();
        println!("noise pool {:.1} ms", cpu_ms() - t);
    }
}
