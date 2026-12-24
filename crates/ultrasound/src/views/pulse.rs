//! Pulses on a grid, with obstacles.
//!
//! Solver: `sonic_core::fdtd`, x–z slice.
//! Array at the left, z rightwards.

use std::f64::consts::{PI, TAU};

use egui::{
    pos2, vec2, Align2, Color32, ColorImage, FontId, Painter, Pos2, Rect, Sense, Shape as Mark,
    Slider, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui,
};
use lab_ui::plot::{nice_ticks, tick_label};
use lab_ui::theme::mix;
use lab_ui::{fmt, Palette, Plot};
use sonic_core::fdtd::{Fdtd, Fill, GridSpec, Pulse, Shape, Shot, Strip, LAYER};
use sonic_core::{norm, ArraySpec, Drive, Law, Medium, C64, V3};

use super::{num, on, View, ViewCtx};
use crate::setup::Config;

/// Clock seconds for sound to cross.
const CROSSING: f64 = 2.2;
/// Cell updates per frame, at most.
const WORK: f64 = 1.6e6;
/// Cells per wavelength, worst and best.
const COARSE: f64 = 10.0;
const FINE: f64 = 20.0;
/// Range of the dB scale.
const DB_RANGE: f32 = 40.0;
/// Hold setting that means forever.
const FOREVER: f64 = 30.0;

/// What the map shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quantity {
    /// Pressure over its own glow.
    Trail,
    Pressure,
    Peak,
    PeakDb,
}

/// What the elements play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Continuous,
    Burst,
    Chirp,
    /// Burst into a resonant transducer.
    Ringing,
}

/// Ready-made obstacles, placed at the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Obstacle {
    Wall,
    Cylinder,
    Corner,
    Slit,
    Pair,
    /// Two 25 mm rods, fixed size and places.
    Rods,
    Layer,
}

/// Rod radius, metres.
const ROD: f64 = 12.5e-3;
/// Rod faces about the target: z, x.
const RODS: [(f64, f64); 2] = [(0.0, -55e-3), (45e-3, 65e-3)];

impl Obstacle {
    const ALL: [(Obstacle, &'static str, &'static str); 7] = [
        (Obstacle::Wall, "wall", "Flat reflector behind the target"),
        (Obstacle::Cylinder, "cylinder", "Front face at the target"),
        (
            Obstacle::Corner,
            "corner",
            "Sends echoes back whence they came",
        ),
        (Obstacle::Slit, "slit", "Plate with a gap, halfway"),
        (
            Obstacle::Pair,
            "two targets",
            "Can the array tell them apart?",
        ),
        (
            Obstacle::Rods,
            "two rods",
            "25 mm across, 45 mm apart in range",
        ),
        (Obstacle::Layer, "layer", "Another medium bends the beam"),
    ];

    /// Farthest z and |x| beyond the target.
    fn extra(self) -> (f64, f64) {
        match self {
            Obstacle::Rods => (RODS[1].0 + 2.0 * ROD, RODS[1].1 + 1.6 * ROD),
            _ => (0.0, 0.0),
        }
    }

    /// Shapes about target (z0, x0).
    fn shapes(self, z0: f64, x0: f64, lam: f64, array: f64) -> Vec<Shape> {
        let bar = |z, x, hz, hx, turn| Shape::Bar { z, x, hz, hx, turn };
        let long = 1e3 * lam;
        match self {
            Obstacle::Wall => {
                let half = array.max(3.0 * lam);
                vec![bar(1.1 * z0 + 0.6 * lam, x0, 0.6 * lam, half, 0.0)]
            }
            Obstacle::Cylinder => vec![Shape::Disc {
                z: z0 + 1.5 * lam,
                x: x0,
                r: 1.5 * lam,
            }],
            Obstacle::Corner => {
                let half = 2.6 * lam;
                let (apex, reach) = (z0 + 3.0 * lam, half / 2f64.sqrt());
                [1.0, -1.0]
                    .map(|s| bar(apex - reach, x0 + s * reach, 0.35 * lam, half, s * PI / 4.0))
                    .to_vec()
            }
            Obstacle::Slit => {
                let gap = 1.2 * lam;
                [1.0, -1.0]
                    .map(|s| bar(0.5 * z0, 0.5 * x0 + s * (gap + long), 0.35 * lam, long, 0.0))
                    .to_vec()
            }
            Obstacle::Pair => vec![
                Shape::Disc {
                    z: z0,
                    x: x0 - 2.0 * lam,
                    r: 0.5 * lam,
                },
                Shape::Disc {
                    z: z0 + 2.5 * lam,
                    x: x0 + 2.0 * lam,
                    r: 0.5 * lam,
                },
            ],
            Obstacle::Rods => RODS
                .map(|(z, x)| Shape::Disc {
                    z: z0 + z + ROD,
                    x: x0 + x,
                    r: ROD,
                })
                .to_vec(),
            Obstacle::Layer => vec![bar(0.5 * z0, x0, 0.14 * z0, long, 0.0)],
        }
    }
}

/// Paint materials; index 0 is background.
fn materials(m: &Medium, freq_hz: f64) -> Vec<(&'static str, Fill)> {
    let (c, rho) = (m.c(), m.rho());
    let soak = Fill::Matter {
        c,
        rho,
        alpha: 0.8 * freq_hz / c,
    };
    let mut out = vec![
        (
            m.name(),
            Fill::Matter {
                c,
                rho,
                alpha: m.alpha_np(freq_hz),
            },
        ),
        ("rigid", Fill::Rigid),
        ("absorber", soak),
    ];
    let more: &[(&'static str, Fill)] = match m {
        Medium::Air { .. } => &[
            ("CO₂", Fill::lossless(267.0, 1.84)),
            ("helium", Fill::lossless(1007.0, 0.166)),
        ],
        Medium::Water { .. } | Medium::Tissue => &[
            ("acrylic", Fill::lossless(2730.0, 1190.0)),
            ("bone", Fill::lossless(3515.0, 1908.0)),
            ("fat", Fill::lossless(1450.0, 950.0)),
            ("steel", Fill::lossless(5900.0, 7850.0)),
            ("gas", Fill::Soft),
        ],
        _ => &[
            ("copper", Fill::lossless(4700.0, 8930.0)),
            ("aluminium", Fill::lossless(6320.0, 2700.0)),
            ("steel", Fill::lossless(5900.0, 7850.0)),
            ("crack", Fill::Soft),
        ],
    };
    out.extend(more.iter().filter(|(n, _)| *n != m.name()));
    out
}

/// Elements sharing one x, merged.
#[derive(Clone, Debug, PartialEq)]
struct Column {
    x: f64,
    members: Vec<usize>,
}

fn columns(spec: &ArraySpec) -> Vec<Column> {
    let at = spec.positions();
    let mut order: Vec<usize> = (0..at.len()).collect();
    order.sort_by(|a, b| at[*a][0].total_cmp(&at[*b][0]));
    let mut out: Vec<Column> = Vec::new();
    for i in order {
        let x = at[i][0];
        match out.last_mut() {
            Some(c) if (x - c.x).abs() < 1e-3 * spec.pitch => c.members.push(i),
            _ => out.push(Column {
                x,
                members: vec![i],
            }),
        }
    }
    out
}

/// Half the array's extent along x.
fn half_width(spec: &ArraySpec) -> f64 {
    let at = spec.positions();
    at.iter().map(|p| p[0].abs()).fold(0.0, f64::max) + spec.radius
}

/// The law moved into the slice.
fn flat_law(law: Law) -> Law {
    let drop = |p: V3| [p[0], 0.0, p[2]];
    match law {
        Law::TwoFoci { a, b } => Law::TwoFoci {
            a: drop(a),
            b: drop(b),
        },
        Law::Steer { theta, phi } => Law::Steer {
            theta: (theta.sin() * phi.cos()).asin(),
            phi: 0.0,
        },
        _ => law.target().map_or(law, |t| law.aimed_at(drop(t))),
    }
}

/// Path length per column, metres.
fn path(law: &Law, i: usize, x: f64) -> f64 {
    let to = |p: V3| norm([p[0] - x, 0.0, p[2]]);
    match *law {
        Law::Steer { theta, .. } => -x * theta.sin(),
        Law::TwoFoci { a, b } => to(if i.is_multiple_of(2) { a } else { b }),
        _ => law.target().map_or(0.0, to),
    }
}

/// How the columns fire and listen.
#[derive(Clone, Debug, Default, PartialEq)]
struct Aim {
    delay: Vec<f64>,
    weight: Vec<C64>,
    /// Extra listening delay, seconds.
    shift: Vec<f64>,
    /// Firing time of the array centre.
    lead: f64,
    /// Beam direction from the normal.
    angle: f64,
}

fn aim(cfg: &Config, law: Law, drive: &Drive, cols: &[Column], true_delay: bool) -> Aim {
    let c = cfg.medium.c();
    let k = TAU * cfg.spec.freq_hz / c;
    let law = flat_law(law);
    let at: Vec<V3> = cols.iter().map(|c| [c.x, 0.0, 0.0]).collect();
    let q = TAU / cfg.phase_steps.max(1) as f64;
    let snap = |ph: f64| {
        if cfg.phase_steps > 0 {
            (ph / q).round() * q
        } else {
            ph
        }
    };
    let exact = law.drive(&at, k).phase;
    let paths: Vec<f64> = at
        .iter()
        .enumerate()
        .map(|(i, p)| path(&law, i, p[0]))
        .collect();
    // whatever the path does not explain
    let extra = paths.iter().zip(&exact).map(|(r, ph)| ph - k * r);
    let own = |i: usize| {
        let m = &cols[i].members;
        let sum: f64 = m.iter().filter_map(|&e| drive.amp.get(e)).sum();
        sum / m.len() as f64
    };
    let centre = match law {
        Law::TwoFoci { a, .. } => norm(a),
        _ => path(&law, 0, 0.0),
    };
    let shift = paths.iter().map(|r| (r - centre) / c).collect();
    let (mut delay, mut weight) = (Vec::new(), Vec::new());
    let mut lead = 0.0;
    if true_delay {
        let steps: Vec<f64> = paths.iter().map(|r| snap(k * r) / k).collect();
        let far = steps.iter().copied().fold(f64::MIN, f64::max);
        lead = (far - centre) / c;
        delay.extend(steps.iter().map(|r| (far - r) / c));
        weight.extend(
            extra
                .enumerate()
                .map(|(i, ph)| C64::from_polar(own(i), snap(ph))),
        );
    } else {
        delay.resize(cols.len(), 0.0);
        weight.extend(
            exact
                .iter()
                .enumerate()
                .map(|(i, ph)| C64::from_polar(own(i), snap(*ph))),
        );
    }
    let angle = match law {
        Law::Steer { theta, .. } => theta,
        _ => law.target().map_or(0.0, |t| t[0].atan2(t[2])),
    };
    Aim {
        delay,
        weight,
        shift,
        lead,
        angle,
    }
}

/// Region to simulate, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan {
    z: f64,
    /// Half width along x.
    x: f64,
    /// Cells per shortest wavelength.
    per_lambda: f64,
    dx: f64,
    /// Farthest target, z and |x|.
    reach: (f64, f64),
    /// Smaller than it should be.
    limited: bool,
}

/// Farthest depth and offset aimed at.
///
/// `extra`: what obstacles add.
fn reach(cfg: &Config, lam: f64, extra: (f64, f64)) -> (f64, f64) {
    let half = half_width(&cfg.spec);
    let centre = cfg.law.target().unwrap_or([0.0, 0.0, 0.1]);
    let still = cfg.scan == sonic_core::Scan::Off;
    let n = if still { 1 } else { 48 };
    let open = (2.2 * half).max(14.0 * lam);
    let (mut z, mut x) = (0.0f64, 0.0f64);
    for i in 0..n {
        let law = if still {
            cfg.law
        } else {
            let to = cfg.scan.at(centre, i as f64 / n as f64);
            cfg.law.aimed_at(to)
        };
        let mut add = |p: V3| {
            z = z.max(p[2]);
            x = x.max(p[0].abs());
        };
        match flat_law(law) {
            Law::Steer { theta, .. } => add([0.7 * open * theta.tan().clamp(-1.4, 1.4), 0.0, open]),
            Law::TwoFoci { a, b } => {
                add(a);
                add(b);
            }
            other => add(other.target().unwrap_or([0.0, 0.0, open])),
        }
    }
    (z + extra.0, x + extra.1)
}

/// Cells wanted and allowed, per quality.
const CELLS: [(f64, f64); 3] = [(1.0e5, 1.5e5), (2.5e5, 4.5e5), (6.0e5, 1.0e6)];

/// Domain and resolution for this setup.
fn plan(cfg: &Config, finest: f64, quality: usize, aspect: f64, extra: (f64, f64)) -> Plan {
    let (cosy, cap) = CELLS[quality];
    let lam = cfg.medium.wavelength(cfg.spec.freq_hz);
    let half = half_width(&cfg.spec);
    let reach = reach(cfg, lam, extra);
    // echoes return over the slant range
    let slant = reach.0.hypot(reach.1);
    let (mut z, mut x) = (
        (1.35 * reach.0).max(1.1 * slant).max(8.0 * lam),
        1.12 * half.max(reach.1) + 1.5 * lam,
    );
    // fill the view, within reason
    let (z0, x0) = (z, x);
    z = z.max((2.0 * x * aspect).min(1.7 * z));
    x = x.max((0.5 * z / aspect).min(1.7 * x));
    let cells = |z: f64, x: f64| 2.0 * z * x / (finest * finest);
    let area = cap / (COARSE * COARSE);
    let mut limited = false;
    if cells(z, x) > area {
        // shortest side for a given other
        let fit = |other: f64| area * finest * finest / (2.0 * other);
        // first give up the extra room
        x = fit(z).clamp(x0, x);
        z = fit(x).clamp(z0, z);
        // then depth beyond the target
        let least = (1.12 * reach.0).max(1.05 * slant);
        z = fit(x).clamp(least.min(z), z);
        if cells(z, x) > area {
            let k = (area / cells(z, x)).sqrt();
            (z, x) = (k * z, k * x);
        }
        limited = z < 1.02 * reach.0 || x < half || x < reach.1;
    }
    let per_lambda = (cosy / cells(z, x)).sqrt().clamp(COARSE, FINE);
    Plan {
        z,
        x,
        per_lambda,
        dx: finest / per_lambda,
        reach,
        limited,
    }
}

/// Everything heard after one shot.
#[derive(Clone, Debug, Default)]
struct Trace {
    /// Time of the first sample.
    first: f64,
    start: f64,
    dt: f64,
    aim: Aim,
    /// Samples × columns.
    raw: Vec<f32>,
    /// Matched filter, every other sample.
    probe: Vec<C64>,
    /// Pulse speed on this grid, m/s.
    speed: f64,
    /// No clean echoes before this.
    blind: f64,
    listen: Option<usize>,
    /// Chosen signal, aligned on the target.
    sum: Vec<f32>,
    /// Echo strength per filter position.
    level: Vec<f32>,
}

/// Samples between filter positions.
const STRIDE: usize = 2;

impl Trace {
    fn new(shot: &Shot, aim: &Aim, cols: &[Column], grid: &Fdtd, freq: f64) -> Self {
        let len = shot.pulse.length(freq);
        let (c, dt) = (grid.c0, grid.dt);
        let mut probe = Vec::new();
        if len.is_finite() {
            let step = STRIDE as f64 * dt;
            probe = (0..(len / step) as usize + 1)
                .map(|m| {
                    let t = (m as f64 + 0.5) * step;
                    let e = shot.pulse.envelope(freq, t);
                    e * C64::from_polar(1.0, TAU * freq * t)
                })
                .collect();
        }
        // last direct sound between elements
        let mut late = 0.0f64;
        for (n, d) in aim.delay.iter().enumerate() {
            for (m, s) in aim.shift.iter().enumerate() {
                late = late.max(d + (cols[n].x - cols[m].x).abs() / c - s);
            }
        }
        Self {
            first: grid.t + dt,
            start: shot.start,
            dt,
            aim: aim.clone(),
            probe,
            // undo the grid's known lag
            speed: c * grid.pulse_speed(freq, aim.angle.abs()),
            blind: if len.is_finite() { late + len } else { 0.0 },
            ..Default::default()
        }
    }

    /// Process new samples for one listener.
    fn update(&mut self, listen: Option<usize>) {
        let n = self.aim.shift.len();
        if n == 0 {
            return;
        }
        if listen != self.listen {
            self.listen = listen;
            self.sum.clear();
            self.level.clear();
        }
        let have = self.raw.len() / n;
        let heard = |m: usize, at: f64| {
            if at < 0.0 {
                return 0.0;
            }
            let i = at as usize;
            let f = (at - i as f64) as f32;
            let (a, b) = (self.raw[i * n + m], self.raw[(i + 1) * n + m]);
            a + (b - a) * f
        };
        let one = listen.filter(|m| *m < n);
        let late = match one {
            Some(_) => 0.0,
            None => self.aim.shift.iter().copied().fold(0.0, f64::max) / self.dt,
        };
        while (self.sum.len() as f64 + late + 2.0) < have as f64 {
            let k = self.sum.len() as f64;
            let v = match one {
                Some(m) => heard(m, k),
                None => {
                    let all = self.aim.shift.iter().enumerate();
                    all.map(|(m, s)| heard(m, k + s / self.dt)).sum::<f32>() / n as f32
                }
            };
            self.sum.push(v);
        }
        if self.probe.is_empty() {
            return;
        }
        let whole = 0.5 * self.probe.iter().map(|a| a.norm_sqr()).sum::<f64>();
        while self.level.len() * STRIDE + self.probe.len() * STRIDE < self.sum.len() {
            let from = self.level.len() * STRIDE;
            let hit: C64 = self
                .probe
                .iter()
                .zip(self.sum[from..].iter().step_by(STRIDE))
                .map(|(a, s)| a.conj() * *s as f64)
                .sum();
            self.level.push((hit.norm() / whole) as f32);
        }
    }

    /// Seconds after the shot started.
    fn since(&self, k: f64) -> f64 {
        self.first + k * self.dt - self.start
    }

    /// Two-way distance over two.
    fn range(&self, since: f64) -> f64 {
        0.5 * self.speed * (since - self.aim.lead)
    }

    /// Strongest echo past the blind zone.
    ///
    /// Time and strength.
    fn echo(&self) -> Option<(f64, f32)> {
        let time = |i: f64| self.since(i * STRIDE as f64);
        let from = (0..self.level.len()).find(|i| time(*i as f64) > self.blind)?;
        let (best, top) = self.level[from..]
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, v)| (i + from, *v))?;
        // a rising edge is no peak
        if best == from || best + 3 > self.level.len() || top < 0.001 {
            return None;
        }
        let (l, r) = (self.level[best - 1], self.level[best + 1]);
        let bend = (0.5 * (l - r) / (l - 2.0 * top + r).min(-1e-9)) as f64;
        Some((time(best as f64 + bend.clamp(-0.5, 0.5)), top))
    }

    /// Largest value once the burst fades.
    ///
    /// `soon`: count from here at latest.
    fn loudest(&self, soon: f64) -> f32 {
        let blind = self.blind.min(soon);
        self.sum
            .iter()
            .enumerate()
            .filter(|(k, _)| self.since(*k as f64) > blind)
            .fold(0.0, |m, (_, v)| m.max(v.abs()))
    }
}

/// What forces a fresh grid.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    spec: ArraySpec,
    medium: Medium,
    finest: f64,
    quality: usize,
    board: bool,
}

struct Sim {
    grid: Fdtd,
    key: Key,
    plan: Plan,
    cols: Vec<Column>,
    /// Visible rows of the grid.
    shown: std::ops::Range<usize>,
    shots: Vec<Shot>,
    /// When to fire next.
    next: f64,
    aim: Aim,
    trace: Trace,
    ghost: Option<Trace>,
    /// Loudest expected, relative to p₀.
    top: f64,
    drive_gen: u64,
    /// Obstacle colours, RGBA, top row first.
    cover: Vec<[u8; 4]>,
}

impl Sim {
    fn new(key: Key, plan: Plan, cfg: &Config) -> Self {
        let m = &cfg.medium;
        let spec = GridSpec {
            nz: (plan.z / plan.dx).ceil() as usize,
            nx: 2 * (plan.x / plan.dx).ceil() as usize,
            dx: plan.dx,
            layer_z: LAYER,
            layer_x: LAYER,
            open_back: !key.board,
        };
        let mut grid = Fdtd::new(spec, m.c(), m.rho(), m.alpha_np(cfg.spec.freq_hz));
        let fills = materials(m, cfg.spec.freq_hz);
        grid.set_fills(&fills.iter().map(|f| f.1).collect::<Vec<_>>());
        let cols = columns(&cfg.spec);
        let strips: Vec<Strip> = cols
            .iter()
            .map(|c| Strip {
                x: c.x,
                radius: cfg.spec.radius,
                count: c.members.len() as f64,
            })
            .collect();
        grid.set_strips(&strips);
        Self {
            shown: LAYER..LAYER + spec.nx,
            grid,
            key,
            plan,
            cols,
            shots: Vec::new(),
            next: 0.0,
            aim: Aim::default(),
            trace: Trace::default(),
            ghost: None,
            top: 1.0,
            drive_gen: 0,
            cover: Vec::new(),
        }
    }

    /// Cells computed per step.
    fn size(&self) -> usize {
        self.grid.rows * self.grid.cols
    }

    fn restart(&mut self) {
        self.grid.reset();
        self.shots.clear();
        self.next = 0.0;
        self.trace = Trace::default();
        self.ghost = None;
    }

    /// Loudest steady value on the beam.
    fn predict(&mut self, k: f64, alpha: f64) {
        let c = self.grid.c0;
        let drive: Vec<C64> = self
            .aim
            .weight
            .iter()
            .zip(&self.aim.delay)
            .map(|(w, d)| w * C64::from_polar(1.0, -k * c * d))
            .collect();
        let (s, co) = self.aim.angle.sin_cos();
        let far = self.plan.reach.0.min(self.plan.z) / co.max(0.2);
        self.top = (4..=24)
            .map(|i| {
                let r = far * i as f64 / 20.0;
                self.grid.steady(&drive, k, alpha, r * co, r * s).norm()
            })
            .fold(0.5, f64::max);
    }

    fn fire(&mut self, pulse: Pulse, period: f64) {
        let freq = self.key.spec.freq_hz;
        let start = self.next;
        self.next += period;
        // continuous: only the record restarts
        if self.shots.is_empty() || pulse != Pulse::Cw {
            let turn = C64::from_polar(1.0, TAU * freq * start);
            let steady = pulse == Pulse::Cw;
            self.shots.push(Shot {
                start,
                stop: f64::INFINITY,
                pulse,
                delay: self.aim.delay.clone(),
                weight: self
                    .aim
                    .weight
                    .iter()
                    .map(|w| if steady { w * turn } else { *w })
                    .collect(),
            });
        }
        let shot = self.shots.last().expect("just fired");
        let shot = Shot {
            start,
            ..shot.clone()
        };
        let new = Trace::new(&shot, &self.aim, &self.cols, &self.grid, freq);
        let mut old = std::mem::replace(&mut self.trace, new);
        if !old.sum.is_empty() {
            old.raw = Vec::new();
            self.ghost = Some(old);
        }
    }

    /// Blend a tone into the new law.
    fn retune(&mut self) -> bool {
        let freq = self.key.spec.freq_hz;
        let t = self.grid.t;
        let Some(last) = self.shots.last_mut() else {
            return true;
        };
        if t < last.start + 2.0 / freq {
            return false;
        }
        last.stop = t;
        let turn = C64::from_polar(1.0, TAU * freq * t);
        let late = self.aim.delay.iter().zip(&self.aim.weight);
        let weight = late
            .map(|(d, w)| w * turn * C64::from_polar(1.0, -TAU * freq * d))
            .collect();
        self.shots.push(Shot {
            start: t,
            stop: f64::INFINITY,
            pulse: Pulse::Cw,
            delay: vec![0.0; self.cols.len()],
            weight,
        });
        true
    }

    fn advance(&mut self, mut steps: usize, pulse: Pulse, period: f64) {
        let freq = self.key.spec.freq_hz;
        while steps > 0 {
            let (t, dt) = (self.grid.t, self.grid.dt);
            if t + 0.5 * dt >= self.next {
                self.fire(pulse, period);
            }
            let left = ((self.next - t) / dt).ceil().max(1.0);
            let n = (steps as f64).min(left) as usize;
            let shots = &self.shots;
            let heard = self.grid.run(n, |t, out| {
                out.fill(0.0);
                for s in shots {
                    s.play(freq, t, out);
                }
            });
            self.trace.raw.extend_from_slice(heard);
            steps -= n;
            let t = self.grid.t;
            self.shots.retain(|s| s.end(freq) > t);
        }
    }

    /// Strip velocities at this instant.
    fn drive_now(&self) -> Vec<f32> {
        let mut out = vec![0.0; self.cols.len()];
        for s in &self.shots {
            s.play(self.key.spec.freq_hz, self.grid.t, &mut out);
        }
        out
    }

    /// Recolour obstacles in some grid rows.
    fn paint_cover(&mut self, rows: std::ops::Range<usize>, fills: &[Fill], pal: &Palette) {
        let g = &self.grid;
        let (w, h) = (g.spec.nz, g.spec.nx);
        self.cover.resize(w * h, [0; 4]);
        let cells = g.cells();
        let id = |j: usize, i: usize| cells[j * g.cols + i];
        let line = mix(pal.bg, pal.ink, 0.85);
        let from = rows.start.max(self.shown.start);
        for j in from..rows.end.min(self.shown.end) {
            let row = self.shown.end - 1 - j;
            let out = &mut self.cover[row * w..][..w];
            for (col, out) in out.iter_mut().enumerate() {
                let i = g.left + col;
                let me = id(j, i);
                if me == 0 {
                    *out = [0; 4];
                    continue;
                }
                let edge = id(j - 1, i) != me
                    || id(j + 1, i) != me
                    || id(j, i + 1) != me
                    || (i > 0 && id(j, i - 1) != me);
                let stripe = (i + j) % 7 < 2;
                let (c, a) = match fills.get(me as usize) {
                    Some(Fill::Rigid) | None if edge => (line, 255),
                    Some(Fill::Rigid) | None => {
                        (mix(pal.bg, pal.ink, if stripe { 0.42 } else { 0.27 }), 255)
                    }
                    Some(Fill::Soft) if edge => (pal.bwd, 255),
                    Some(Fill::Soft) => (mix(pal.bg, pal.bwd, 0.15), 255),
                    // absorber: same speed, lossy
                    Some(Fill::Matter { .. }) if me == 2 => {
                        let dots = i % 5 < 2 && j % 5 < 2;
                        let c = mix(pal.bg, pal.ink, 0.5);
                        (
                            c,
                            if edge {
                                230
                            } else if dots {
                                170
                            } else {
                                60
                            },
                        )
                    }
                    Some(Fill::Matter { .. }) => (pal.fwd, if edge { 235 } else { 46 }),
                };
                *out = [c.r(), c.g(), c.b(), a];
            }
        }
    }
}

/// One dab of paint; id 0 erases.
#[derive(Clone, Copy, Debug)]
struct Dab {
    shape: Shape,
    id: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Look,
    Draw,
    Erase,
}

const WAVE_STEPS: usize = 512;
const GLOW_STEPS: usize = 64;

/// Colour tables for one theme.
#[derive(Default)]
struct Tables {
    made: Option<u64>,
    /// Glow rows of wave colours.
    wave: Vec<Color32>,
    level: Vec<Color32>,
    db: Vec<Color32>,
}

impl Tables {
    /// True when the colours changed.
    fn update(&mut self, pal: &Palette) -> bool {
        if self.made == Some(pal.key()) {
            return false;
        }
        self.made = Some(pal.key());
        let white = if pal.dark {
            Color32::from_rgb(255, 250, 235)
        } else {
            Color32::from_rgb(24, 20, 40)
        };
        let glow = mix(pal.e, pal.bwd, 0.6);
        // silence is the page, no middle entry
        let still = if pal.look.restyled() {
            1.5 / WAVE_STEPS as f32
        } else {
            0.0
        };
        self.wave = (0..GLOW_STEPS * WAVE_STEPS)
            .map(|n| {
                let g = (n / WAVE_STEPS) as f32 / (GLOW_STEPS - 1) as f32;
                let v = 2.0 * (n % WAVE_STEPS) as f32 / (WAVE_STEPS - 1) as f32 - 1.0;
                let base = mix(pal.bg, glow, 0.7 * g.powf(0.85));
                // weak echoes stay visible
                let m = (2.2 * (v.abs() - still).max(0.0)).tanh().powf(0.58);
                let c = mix(base, if v < 0.0 { pal.e } else { pal.h }, m);
                mix(c, white, 0.55 * ((m - 0.8) / 0.2).clamp(0.0, 1.0))
            })
            .collect();
        let ramp = |t: f32| mix(pal.bg, pal.level(t), (6.0 * t).min(1.0));
        self.level = (0..256).map(|i| ramp(i as f32 / 255.0)).collect();
        self.db = (0..256)
            .map(|i| ramp(1.0 - 20.0 * unlog(i).log10().abs() / DB_RANGE))
            .collect();
        true
    }
}

/// Value ≤ 1 for a log index.
fn unlog(i: usize) -> f32 {
    f32::from_bits(((127 << 4) - i as u32) << 19)
}

/// Sixteenths of an octave below one.
fn log_index(v: f32) -> usize {
    ((127i32 << 4) - (v.max(1e-9).to_bits() >> 19) as i32).clamp(0, 255) as usize
}

pub struct PulseView {
    pub quantity: Quantity,
    pub signal: Signal,
    pub cycles: f64,
    /// Chirp span over carrier.
    pub sweep: f64,
    /// Transducer quality factor.
    pub q: f64,
    /// True delays, else wrapped phases.
    pub true_delay: bool,
    /// Rigid board, else absorbing.
    pub board: bool,
    pub gain: f32,
    /// Peak-hold time in crossings.
    pub hold: f64,
    /// Time between shots, two-way trips.
    pub every: Option<f64>,
    /// Index into the material list.
    pub material: usize,
    /// Column listened to; none: all.
    pub listen: Option<usize>,
    /// The map alone, no echo trace.
    pub solo: bool,
    obstacle: Option<Obstacle>,
    /// Simulated seconds a frozen view starts at.
    start: Option<f64>,
    /// Materials of the obstacles drawn.
    fills: Vec<Fill>,
    turn: f64,
    /// Where the obstacle was put.
    placed: Option<(f64, f64)>,
    dabs: Vec<Dab>,
    tool: Tool,
    /// Brush radius, wavelengths.
    brush: f64,
    quality: usize,
    // running state
    sim: Option<Sim>,
    tables: Tables,
    texture: Option<TextureHandle>,
    /// Obstacles need drawing afresh.
    stale: bool,
    restart: bool,
    single: usize,
    last_t: Option<f64>,
    /// Simulated seconds still to run.
    owed: f64,
    catching_up: bool,
    /// Achieved share of the asked speed.
    pace: f64,
    /// Measured slow motion, natural log.
    slow: f64,
    /// Last pointer position while painting.
    stroke_at: Option<(f64, f64)>,
    painted: Option<(u64, u64)>,
    /// Bumped when colours must change.
    look: u64,
    geometry_gen: u64,
    y_top: f32,
}

impl Default for PulseView {
    fn default() -> Self {
        Self {
            quantity: Quantity::Trail,
            signal: Signal::Burst,
            cycles: 4.0,
            sweep: 0.3,
            q: 12.0,
            true_delay: true,
            board: true,
            gain: 1.0,
            hold: 2.5,
            every: None,
            material: 1,
            listen: None,
            solo: false,
            obstacle: Some(Obstacle::Cylinder),
            start: None,
            fills: Vec::new(),
            turn: 0.0,
            placed: None,
            dabs: Vec::new(),
            tool: Tool::Look,
            brush: 0.8,
            quality: 1,
            sim: None,
            tables: Tables::default(),
            texture: None,
            stale: true,
            restart: false,
            single: 0,
            last_t: None,
            owed: 0.0,
            catching_up: false,
            pace: 1.0,
            slow: 0.0,
            stroke_at: None,
            painted: None,
            look: 0,
            geometry_gen: 0,
            y_top: 0.05,
        }
    }
}

impl PulseView {
    /// Replace all obstacles by this one.
    pub fn set_obstacle(&mut self, o: Option<Obstacle>) {
        self.obstacle = o;
        self.placed = None;
        self.turn = 0.0;
        self.dabs.clear();
        self.stale = true;
        self.restart = true;
    }

    fn pulse(&self) -> Pulse {
        let cycles = self.cycles;
        match self.signal {
            Signal::Continuous => Pulse::Cw,
            Signal::Burst => Pulse::Burst { cycles },
            Signal::Chirp => Pulse::Chirp {
                cycles: 2.0 * cycles,
                sweep: self.sweep,
            },
            Signal::Ringing => Pulse::Ring { cycles, q: self.q },
        }
    }

    /// Material ids now in use.
    fn used(&self) -> impl Iterator<Item = u8> + '_ {
        let set = self.obstacle.map(|_| self.material as u8);
        set.into_iter().chain(self.dabs.iter().map(|d| d.id))
    }

    fn key(&self, cfg: &Config) -> Key {
        let c0 = cfg.medium.c();
        let fills = materials(&cfg.medium, cfg.spec.freq_hz);
        let slowest = self
            .used()
            .filter_map(|id| match fills.get(id as usize) {
                Some((_, Fill::Matter { c, .. })) => Some(*c),
                _ => None,
            })
            .fold(c0, f64::min);
        let top = match self.signal {
            Signal::Chirp => 1.0 + 0.5 * self.sweep,
            _ => 1.0,
        };
        Key {
            spec: cfg.spec,
            medium: cfg.medium,
            finest: slowest / (cfg.spec.freq_hz * top),
            quality: self.quality,
            board: self.board,
        }
    }

    /// Two-way trip to the far edge.
    fn window(&self, sim: &Sim) -> f64 {
        let own = self.pulse().length(sim.key.spec.freq_hz);
        let own = if own.is_finite() { own } else { 0.0 };
        2.0 * sim.plan.z / sim.grid.c0 + sim.aim.lead + own
    }

    fn period(&self, sim: &Sim, scanning: bool) -> f64 {
        let auto = if scanning { 0.22 } else { 1.0 };
        let trips = match self.signal {
            Signal::Continuous => 1.0,
            _ => self.every.unwrap_or(auto),
        };
        trips * self.window(sim)
    }

    /// Build, move or keep the grid.
    fn prepare(&mut self, ctx: &ViewCtx, aspect: f64) {
        let cfg = ctx.cfg;
        let key = self.key(cfg);
        if ctx.geometry_gen != self.geometry_gen {
            self.geometry_gen = ctx.geometry_gen;
            let known = materials(&cfg.medium, cfg.spec.freq_hz).len();
            let changed = self.sim.as_ref().is_some_and(|s| s.key != key);
            if changed {
                self.placed = None;
                self.stale = true;
            }
            if self.material >= known {
                self.material = 1;
            }
            self.dabs.retain(|d| (d.id as usize) < known);
            self.listen = None;
        }
        let extra = self.obstacle.map_or((0.0, 0.0), Obstacle::extra);
        let want = plan(cfg, key.finest, key.quality, aspect, extra);
        let painting = self.stroke_at.is_some();
        let keep = self.sim.as_ref().is_some_and(|s| {
            // a stroke in progress keeps its grid
            if painting || (s.key == key && s.plan == want) {
                return true;
            }
            let (z, x) = want.reach;
            let shape = ((want.z / want.x) / (s.plan.z / s.plan.x)).ln().abs();
            let fits = s.plan.limited || (z < 0.95 * s.plan.z && x < 0.95 * s.plan.x);
            let snug = want.z * want.x > 0.45 * s.plan.z * s.plan.x;
            let calm = ctx.interacting || shape < 0.3;
            s.key == key && fits && snug && calm && want.limited == s.plan.limited
        });
        if !keep {
            self.sim = Some(Sim::new(key, want, cfg));
            self.stale = true;
            self.restart = true;
        }
        let pulse = self.pulse();
        let true_delay = self.true_delay;
        let sim = self.sim.as_mut().expect("just built");
        let new = aim(
            cfg,
            ctx.solved.law,
            &ctx.solved.drive,
            &sim.cols,
            true_delay,
        );
        if new != sim.aim {
            sim.aim = new;
            let k = TAU / ctx.solved.wavelength;
            sim.predict(k, cfg.medium.alpha_np(cfg.spec.freq_hz));
            sim.drive_gen = 0;
        }
        if sim.drive_gen == 0 {
            let scanning = cfg.scan != sonic_core::Scan::Off;
            if pulse == Pulse::Cw {
                if sim.retune() {
                    sim.drive_gen = 1;
                }
            } else if scanning {
                // the next shot will use it
                sim.drive_gen = 1;
            } else if !ctx.interacting {
                self.restart = true;
                sim.drive_gen = 1;
            }
        }
        if self.stale {
            self.lay_obstacles(ctx);
        }
        if self.restart {
            self.restart = false;
            self.owed = 0.0;
            if let Some(s) = &mut self.sim {
                s.restart();
            }
            self.look += 1;
        }
    }

    /// Redraw every obstacle on the grid.
    fn lay_obstacles(&mut self, ctx: &ViewCtx) {
        self.stale = false;
        let Some(sim) = &mut self.sim else { return };
        sim.grid.cells_mut().fill(0);
        if let Some(o) = self.obstacle {
            let lam = ctx.solved.wavelength;
            let centre = ctx.cfg.law.target();
            let (z0, x0) = *self.placed.get_or_insert_with(|| match centre {
                Some(t) => (t[2], t[0]),
                None => {
                    let r = 0.6 * sim.plan.z;
                    let (s, c) = sim.aim.angle.sin_cos();
                    (r * c, r * s)
                }
            });
            for s in o.shapes(z0, x0, lam, half_width(&ctx.cfg.spec)) {
                let s = s.turned((z0, x0), self.turn);
                sim.grid.stamp(&s, self.material as u8);
            }
        }
        for d in &self.dabs {
            sim.grid.stamp(&d.shape, d.id);
        }
        sim.grid.refresh();
        let fills = materials(&ctx.cfg.medium, ctx.cfg.spec.freq_hz);
        let fills: Vec<Fill> = fills.iter().map(|f| f.1).collect();
        sim.cover.clear();
        sim.paint_cover(0..sim.grid.rows, &fills, &ctx.pal);
        self.fills = fills;
        self.look += 1;
    }

    /// Paint from the last point to here.
    fn dab(&mut self, ctx: &ViewCtx, z: f64, x: f64) {
        let r = self.brush * ctx.solved.wavelength;
        let id = match self.tool {
            Tool::Draw => self.material as u8,
            _ => 0,
        };
        let Some(sim) = &mut self.sim else { return };
        let from = self.stroke_at.unwrap_or((z, x));
        let far = (z - from.0).hypot(x - from.1);
        if self.stroke_at.is_some() && far < 0.25 * r {
            return;
        }
        let n = (far / (0.4 * r)).ceil().max(1.0) as usize;
        let (mut a, mut b) = (usize::MAX, 0);
        for i in 1..=n {
            let u = i as f64 / n as f64;
            let shape = Shape::Disc {
                z: from.0 + u * (z - from.0),
                x: from.1 + u * (x - from.1),
                r,
            };
            let rows = sim.grid.stamp(&shape, id);
            (a, b) = (a.min(rows.0), b.max(rows.1));
            self.dabs.push(Dab { shape, id });
        }
        self.stroke_at = Some((z, x));
        if a < b {
            sim.grid.refresh_rows(a, b);
            let fills = materials(&ctx.cfg.medium, ctx.cfg.spec.freq_hz);
            let fills: Vec<Fill> = fills.iter().map(|f| f.1).collect();
            sim.paint_cover(a.saturating_sub(1)..b + 1, &fills, &ctx.pal);
        }
        self.look += 1;
    }

    /// Follow the tab's clock.
    fn run(&mut self, ui: &Ui, ctx: &ViewCtx) {
        let scanning = ctx.cfg.scan != sonic_core::Scan::Off;
        let Some(sim) = &self.sim else { return };
        let rate = sim.plan.z / sim.grid.c0 / CROSSING;
        let period = self.period(sim, scanning);
        let (dt, size) = (sim.grid.dt, sim.size() as f64);
        match self.last_t {
            None if !ctx.playing => {
                // opened on a frozen clock
                self.owed = self.start.unwrap_or(ctx.t * rate);
                self.catching_up = true;
            }
            Some(t) if ctx.t < t => {
                if let Some(s) = &mut self.sim {
                    s.restart();
                }
                self.look += 1;
            }
            Some(t) => self.owed += (ctx.t - t) * rate,
            None => {}
        }
        self.last_t = Some(ctx.t);
        // slow drawing leaves room for more
        let frame = ui.input(|i| i.stable_dt) as f64;
        let share = (60.0 * frame).clamp(0.7, 2.0);
        let most = if self.catching_up { 4.0 } else { share };
        let most = (most * WORK / size).ceil();
        let asked = (self.owed / dt).floor();
        let steps = asked.min(most);
        self.owed -= steps * dt;
        if self.catching_up {
            self.catching_up = asked > most;
            ui.ctx().request_repaint();
        } else {
            if asked > 0.0 {
                self.pace += 0.05 * (steps / asked - self.pace);
            }
            self.owed = self.owed.min(most * dt);
        }
        let steps = steps as usize + std::mem::take(&mut self.single);
        let fade = if self.hold >= FOREVER {
            1.0
        } else {
            (-dt / (self.hold * CROSSING * rate)).exp()
        };
        if ctx.playing && steps > 0 && frame > 0.0 {
            // seconds shown per second simulated
            let slow = (frame / (steps as f64 * dt)).ln();
            let mix = if self.slow == 0.0 { 1.0 } else { 0.03 };
            self.slow += mix * (slow - self.slow);
        }
        let pulse = self.pulse();
        let listen = self.listen;
        if let Some(sim) = &mut self.sim {
            sim.grid.fade = fade as f32;
            sim.advance(steps, pulse, period);
            sim.trace.update(listen);
        }
    }

    /// Pressure that saturates the colours.
    fn scale(&self, sim: &Sim) -> f32 {
        (sim.top / self.gain as f64) as f32
    }

    /// Fields to pixels, only when changed.
    fn draw_texture(&mut self, ui: &Ui, pal: &Palette) {
        if self.tables.update(pal) {
            self.look += 1;
            if let Some(sim) = &mut self.sim {
                sim.cover.clear();
                sim.paint_cover(0..sim.grid.rows, &self.fills, pal);
            }
        }
        let Some(sim) = &self.sim else { return };
        let stamp = (sim.grid.steps, self.look);
        if self.painted == Some(stamp) && self.texture.is_some() {
            return;
        }
        self.painted = Some(stamp);
        let g = &sim.grid;
        let (w, h) = (g.spec.nz, g.spec.nx);
        let inv = 1.0 / self.scale(sim);
        let mid = 0.5 * (WAVE_STEPS - 1) as f32;
        let wave = |p: f32| (mid + mid * (p * inv).clamp(-1.0, 1.0)) as usize;
        let glow_top = (GLOW_STEPS - 1) as f32;
        let mut pixels = Vec::with_capacity(w * h);
        for row in 0..h {
            let at = (sim.shown.end - 1 - row) * g.cols + g.left;
            let (p, m) = (&g.pressure()[at..at + w], &g.peak()[at..at + w]);
            let t = &self.tables;
            match self.quantity {
                Quantity::Trail => pixels.extend(p.iter().zip(m).map(|(p, m)| {
                    let glow = ((m * inv).min(1.0) * glow_top) as usize;
                    t.wave[glow * WAVE_STEPS + wave(*p)]
                })),
                Quantity::Pressure => pixels.extend(p.iter().map(|p| t.wave[wave(*p)])),
                Quantity::Peak => pixels.extend(
                    m.iter()
                        .map(|m| t.level[((m * inv).min(1.0) * 255.0) as usize]),
                ),
                Quantity::PeakDb => pixels.extend(m.iter().map(|m| t.db[log_index(m * inv)])),
            }
            let cover = &sim.cover[row * w..][..w];
            for (px, c) in pixels[row * w..].iter_mut().zip(cover) {
                if c[3] != 0 {
                    let a = c[3] as u32;
                    let f = |x: u8, y: u8| ((x as u32 * (255 - a) + y as u32 * a) / 255) as u8;
                    *px = Color32::from_rgb(f(px.r(), c[0]), f(px.g(), c[1]), f(px.b(), c[2]));
                }
            }
        }
        let image = ColorImage::new([w, h], pixels);
        match &mut self.texture {
            Some(t) => t.set(image, TextureOptions::LINEAR),
            None => {
                self.texture = Some(ui.ctx().load_texture(
                    "pulse_map",
                    image,
                    TextureOptions::LINEAR,
                ));
            }
        }
    }

    /// The field, array, axes and pointer.
    fn draw_map(&mut self, ui: &mut Ui, ctx: &ViewCtx, frame: Rect) {
        let pal = ctx.pal;
        let hit = ui.allocate_rect(frame, Sense::click_and_drag());
        let Some(plan) = self.sim.as_ref().map(|s| s.plan) else {
            return;
        };
        let map = Map {
            frame,
            z: plan.z,
            x: plan.x,
        };
        if self.tool == Tool::Look {
            self.stroke_at = None;
        } else if let Some(p) = hit
            .interact_pointer_pos()
            .filter(|_| ui.input(|i| i.pointer.primary_down()))
        {
            let (z, x) = map.at(p);
            self.dab(ctx, z, x);
        } else if self.stroke_at.take().is_some() {
            // the grid may refine now
            ui.ctx().request_repaint();
        }
        self.draw_texture(ui, &pal);
        let Some(sim) = &self.sim else { return };
        let painter = ui.painter().clone();
        let clip = painter.with_clip_rect(frame.intersect(painter.clip_rect()));
        if let Some(t) = &self.texture {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            clip.image(t.id(), frame, uv, Color32::WHITE);
        }
        painter.rect_stroke(frame, 0.0, Stroke::new(1.0, pal.frame), StrokeKind::Outside);
        map.axes(&painter, &pal);
        self.draw_array(&painter, sim, &map, &pal);
        if !pal.look.quiet {
            self.draw_aim(&clip, ctx, sim, &map);
        }
        // time and slow motion
        let mut text = format!("t = {}", fmt::si(sim.grid.t, "s"));
        if ctx.playing && self.slow > 0.0 {
            // two digits: it wobbles
            let slow = self.slow.exp();
            let unit = 10f64.powf(slow.log10().floor() - 1.0);
            let slow = (slow / unit).round() * unit;
            text += &if slow < 1e6 {
                format!("   slowed {slow:.0}×")
            } else {
                format!("   slowed {:.1} million ×", slow / 1e6)
            };
        }
        if pal.look.quiet {
            // pictures keep the map clear
            let text = format!("t = {}", fmt::si_digits(sim.grid.t, "s", 3));
            let at = frame.left_top() + vec2(0.0, -4.0);
            let font = FontId::proportional(11.5);
            painter.text(at, Align2::LEFT_BOTTOM, text, font, pal.ink);
        } else {
            label(
                &clip,
                frame.left_top() + vec2(8.0, 6.0),
                &text,
                pal.ink,
                &pal,
            );
        }
        self.draw_scale(&painter, sim, frame, &pal);
        if let Some(p) = hit.hover_pos() {
            self.draw_pointer(&clip, ctx, sim, &map, p);
        }
    }

    /// Elements beside the map, coloured by drive.
    fn draw_array(&self, painter: &Painter, sim: &Sim, map: &Map, pal: &Palette) {
        let left = map.frame.left();
        let edge = pos2(left - 2.0, map.frame.top())..=pos2(left - 2.0, map.frame.bottom());
        if self.board {
            painter.line_segment([*edge.start(), *edge.end()], Stroke::new(2.0, pal.frame));
        }
        let half = map.length(self.radius(sim)).max(1.2);
        for ((c, v), w) in sim.cols.iter().zip(sim.drive_now()).zip(&sim.aim.weight) {
            if c.x.abs() > map.x {
                continue;
            }
            let y = map.pos(0.0, c.x).y;
            let r = Rect::from_x_y_ranges(left - 13.0..=left - 4.0, y - half..=y + half);
            if w.norm() < 1e-6 {
                painter.rect_stroke(r, 1.0, Stroke::new(1.0, pal.weak), StrokeKind::Inside);
                painter.line_segment([r.left_top(), r.right_bottom()], Stroke::new(1.0, pal.weak));
                continue;
            }
            let hue = if v < 0.0 { pal.e } else { pal.h };
            let c = mix(mix(pal.bg, pal.ink, 0.3), hue, v.abs().min(1.0).sqrt());
            painter.rect_filled(r, 1.5, c);
        }
    }

    fn radius(&self, sim: &Sim) -> f64 {
        sim.key.spec.radius
    }

    /// Target, beam axis, detected echo.
    fn draw_aim(&self, clip: &Painter, ctx: &ViewCtx, sim: &Sim, map: &Map) {
        let pal = ctx.pal;
        let ring = |p: Pos2| {
            // halo keeps it visible on any colour
            for (w, hue) in [(4.0, Palette::fade(pal.bg, 0.7)), (1.5, pal.mark)] {
                clip.circle_stroke(p, 6.0, Stroke::new(w, hue));
                for d in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
                    for s in [-1.0, 1.0] {
                        clip.line_segment([p + s * 4.0 * d, p + s * 10.0 * d], (w, hue));
                    }
                }
            }
        };
        match flat_law(ctx.solved.law) {
            Law::Steer { theta, .. } => {
                let end = map.pos(2.0 * map.z * theta.cos(), 2.0 * map.z * theta.sin());
                let line = [map.pos(0.0, 0.0), end];
                let faint = Stroke::new(1.0, Palette::fade(pal.mark, 0.6));
                clip.extend(Mark::dashed_line(&line, faint, 6.0, 6.0));
            }
            Law::TwoFoci { a, b } => {
                ring(map.pos(a[2], a[0]));
                ring(map.pos(b[2], b[0]));
            }
            law => {
                if let Some(t) = law.target() {
                    ring(map.pos(t[2], t[0]));
                }
            }
        }
        if let Some((t, _)) = self.echo(sim) {
            let r = sim.trace.range(t);
            // arc of equal range across the beam
            let arc: Vec<Pos2> = (-12..=12)
                .map(|i| {
                    let a = sim.trace.aim.angle + 0.02 * i as f64;
                    map.pos(r * a.cos(), r * a.sin())
                })
                .collect();
            clip.line(arc, Stroke::new(2.0, pal.mark));
        }
    }

    fn echo(&self, sim: &Sim) -> Option<(f64, f32)> {
        if self.signal == Signal::Continuous {
            return None;
        }
        sim.trace.echo()
    }

    /// Colour key in the top-right corner.
    ///
    /// Above the map in quiet pictures.
    fn draw_scale(&self, clip: &Painter, sim: &Sim, frame: Rect, pal: &Palette) {
        let quiet = pal.look.quiet;
        let top = self.scale(sim);
        let (w, h) = (110.0, 7.0);
        let at = if quiet {
            pos2(frame.right() - w, frame.top() - 13.0)
        } else {
            pos2(frame.right() - w - 12.0, frame.top() + 24.0)
        };
        let bar = Rect::from_min_size(at, vec2(w, h));
        if !quiet {
            let back = Rect::from_min_max(bar.min - vec2(34.0, 21.0), bar.max + vec2(8.0, 6.0));
            clip.rect_filled(back, 3.0, Palette::fade(pal.bg, 0.8));
        }
        let n = if quiet { 220 } else { 44 };
        let t = &self.tables;
        for i in 0..n {
            let u = (i as f32 + 0.5) / n as f32;
            let c = match self.quantity {
                Quantity::Trail | Quantity::Pressure => {
                    t.wave[(u * (WAVE_STEPS - 1) as f32) as usize]
                }
                Quantity::Peak => t.level[(u * 255.0) as usize],
                Quantity::PeakDb => t.db[log_index(10f32.powf((u - 1.0) * DB_RANGE / 20.0))],
            };
            let x = bar.left() + w * i as f32 / n as f32;
            let r = Rect::from_min_size(pos2(x, bar.top()), vec2(w / n as f32 + 0.5, h));
            clip.rect_filled(r, 0.0, c);
        }
        let top = fmt::automatic(|| fmt::sig(top as f64, 2));
        let (what, lo) = match self.quantity {
            Quantity::Trail | Quantity::Pressure => (format!("pressure  ±{top} p₀"), ""),
            Quantity::Peak => (format!("peak so far  0…{top} p₀"), ""),
            Quantity::PeakDb => (format!("peak, dB re {top} p₀"), "−40"),
        };
        let font = FontId::proportional(11.0);
        if quiet {
            let at = pos2(bar.left() - 6.0, bar.center().y);
            clip.text(at, Align2::RIGHT_CENTER, what, font, pal.ink);
            return;
        }
        let at = pos2(bar.right(), bar.top() - 4.0);
        clip.text(at, Align2::RIGHT_BOTTOM, what, font.clone(), pal.ink);
        let at = pos2(bar.left() - 4.0, bar.center().y);
        clip.text(at, Align2::RIGHT_CENTER, lo, font, pal.weak);
    }

    /// Values under the pointer, or the brush.
    fn draw_pointer(&self, clip: &Painter, ctx: &ViewCtx, sim: &Sim, map: &Map, p: Pos2) {
        let pal = ctx.pal;
        if self.tool != Tool::Look {
            let r = map.length(self.brush * ctx.solved.wavelength);
            let c = if self.tool == Tool::Erase {
                pal.weak
            } else {
                pal.mark
            };
            clip.circle_stroke(p, r, Stroke::new(1.5, c));
            return;
        }
        let (z, x) = map.at(p);
        let Some(i) = sim.grid.index(z, x) else {
            return;
        };
        let text = format!(
            "z {}, x {} mm   p {}   peak {} p₀",
            fmt::fixed(z * 1e3, 1),
            fmt::fixed(x * 1e3, 1),
            fmt::fixed(sim.grid.pressure()[i] as f64, 2),
            fmt::fixed(sim.grid.peak()[i] as f64, 2),
        );
        let right = p.x > map.frame.center().x;
        let at = p + if right {
            vec2(-230.0, 14.0)
        } else {
            vec2(12.0, 14.0)
        };
        let low = map.frame.bottom() - 22.0;
        label(clip, pos2(at.x, at.y.min(low)), &text, pal.ink, &pal);
    }

    /// What the elements hear, by range.
    fn draw_trace(&mut self, ui: &Ui, ctx: &ViewCtx, frame: Rect) {
        let pal = ctx.pal;
        let Some(sim) = &self.sim else { return };
        let c = sim.grid.c0;
        let tone = self.signal == Signal::Continuous;
        // same horizontal scale as the map
        let mm = (0.0, sim.plan.z * 1e3);
        let tr = &sim.trace;
        let ghost = sim.ghost.as_ref();
        // long ringing must not clip echoes
        let soon = 1.5 * sim.plan.reach.0 / c;
        let past = ghost.map_or(0.0, |g| g.loudest(soon));
        let want = (1.25 * tr.loudest(soon).max(past)).max(0.01);
        // grow at once, shrink slowly
        self.y_top = if want > self.y_top {
            want
        } else {
            self.y_top + 0.04 * (want - self.y_top)
        };
        let top = self.y_top as f64;
        let plot = Plot::new(ui, frame, mm, (-top, top));
        plot.background();
        let range = |t: &Trace, k: usize, per: usize| 1e3 * t.range(t.since((k * per) as f64));
        if !tone && !tr.sum.is_empty() {
            let edge = 1e3 * tr.range(tr.blind);
            plot.shade(mm.0, edge.min(mm.1), Palette::fade(pal.reference, 0.16));
        }
        plot.y_axis("");
        plot.zero_line();
        let line = |t: &Trace, w: f32, hue: Color32| {
            let pts = t.sum.iter().enumerate();
            plot.line(
                pts.map(|(k, v)| (range(t, k, 1), *v as f64)),
                Stroke::new(w, hue),
            );
        };
        if let Some(g) = ghost {
            line(g, 1.0, Palette::fade(pal.weak, 0.45));
        }
        line(tr, 1.3, pal.e);
        if !tone {
            let pts = tr.level.iter().enumerate();
            plot.line(
                pts.map(|(k, v)| (range(tr, k, STRIDE), *v as f64)),
                Stroke::new(1.6, pal.h),
            );
        }
        if let Some((t, v)) = self.echo(sim) {
            let at = 1e3 * tr.range(t);
            plot.vline_dashed(at, Stroke::new(1.0, pal.mark));
            plot.dot(at, v as f64, 3.5, pal.mark);
            // time without the grid's lag
            let t = 2e-3 * at / c + tr.aim.lead;
            let text = format!("echo {} = {} mm", fmt::si(t, "s"), fmt::place(at, 4));
            let left = at > 0.62 * mm.1;
            let to = pos2(
                plot.x_px(at) + if left { -8.0 } else { 8.0 },
                frame.top() + 5.0,
            );
            let side = if left {
                Align2::RIGHT_TOP
            } else {
                Align2::LEFT_TOP
            };
            plot.boxed_text(to, side, &text, pal.mark);
        }
        let edge = 1e3 * tr.range(tr.blind);
        if !tone && plot.x_px(edge) - frame.left() > 120.0 {
            let at = frame.left_bottom() + vec2(6.0, -4.0);
            plot.boxed_text(at, Align2::LEFT_BOTTOM, "blind: own burst", pal.weak);
        }
        let scanning = ctx.cfg.scan != sonic_core::Scan::Off;
        let trip = 2.0 * sim.plan.reach.0 / c;
        if !tone && !sim.plan.limited && self.period(sim, scanning) < trip + tr.aim.lead {
            let at = frame.center() + vec2(0.15 * frame.width(), 0.0);
            let what = "next shot fires before echoes return";
            plot.boxed_text(at, Align2::CENTER_CENTER, what, pal.weak);
        }
        plot.border();
        let who = match self.listen {
            Some(m) => format!("heard by column {}", m + 1),
            None => "heard by all, delayed and summed".to_owned(),
        };
        let what = if tone {
            format!("{who}, p₀")
        } else {
            format!("{who}, p₀; range = c·t/2")
        };
        let ink = pal.weak;
        let at = pos2(frame.right(), frame.bottom() + 3.0);
        let font = FontId::proportional(11.0);
        plot.painter()
            .text(at, Align2::RIGHT_TOP, what, font.clone(), ink);
        if !tone {
            let y = frame.bottom() + 9.5;
            let mut x = frame.left();
            for (name, hue) in [("signal", pal.e), ("matched filter", pal.h)] {
                let a = pos2(x, y);
                plot.painter()
                    .line_segment([a, a + vec2(14.0, 0.0)], Stroke::new(2.0, hue));
                let r = plot.painter().text(
                    a + vec2(18.0, 0.0),
                    Align2::LEFT_CENTER,
                    name,
                    font.clone(),
                    pal.ink,
                );
                x = r.right() + 12.0;
            }
        }
    }
}

/// Metres to screen points and back.
struct Map {
    frame: Rect,
    z: f64,
    x: f64,
}

impl Map {
    fn pos(&self, z: f64, x: f64) -> Pos2 {
        pos2(
            self.frame.left() + self.frame.width() * (z / self.z) as f32,
            self.frame.center().y - 0.5 * self.frame.height() * (x / self.x) as f32,
        )
    }

    fn at(&self, p: Pos2) -> (f64, f64) {
        (
            ((p.x - self.frame.left()) / self.frame.width()) as f64 * self.z,
            ((self.frame.center().y - p.y) / self.frame.height()) as f64 * 2.0 * self.x,
        )
    }

    fn length(&self, m: f64) -> f32 {
        self.frame.width() * (m / self.z) as f32
    }

    /// Ticks in millimetres, clear of the array.
    fn axes(&self, painter: &Painter, pal: &Palette) {
        let font = FontId::proportional(11.0);
        let (z, x) = (self.z * 1e3, self.x * 1e3);
        let (ticks, step) = nice_ticks(0.0, z, (self.frame.width() / 90.0) as f64);
        for t in ticks {
            let p = pos2(self.pos(t / 1e3, 0.0).x, self.frame.bottom());
            painter.line_segment([p, p + vec2(0.0, 3.0)], Stroke::new(1.0, pal.frame));
            let mut text = tick_label(t, step);
            if t == 0.0 {
                text = "z, mm".into();
            }
            let to = p + vec2(0.0, 4.0);
            painter.text(to, Align2::CENTER_TOP, text, font.clone(), pal.weak);
        }
        let (ticks, step) = nice_ticks(-x, x, (self.frame.height() / 60.0) as f64);
        for t in ticks {
            let p = pos2(self.frame.left() - 18.0, self.pos(0.0, t / 1e3).y);
            let text = tick_label(t, step);
            painter.text(p, Align2::RIGHT_CENTER, text, font.clone(), pal.weak);
        }
        let p = self.frame.left_top() + vec2(-18.0, 1.0);
        painter.text(p, Align2::RIGHT_BOTTOM, "x, mm", font, pal.weak);
    }
}

/// Text on a soft background patch.
fn label(clip: &Painter, at: Pos2, text: &str, ink: Color32, pal: &Palette) {
    let g = clip.layout_no_wrap(text.to_owned(), FontId::proportional(12.0), ink);
    let r = Rect::from_min_size(at, g.size()).expand2(vec2(5.0, 2.0));
    clip.rect_filled(r, 3.0, Palette::fade(pal.bg, 0.8));
    clip.galley(at, g, ink);
}

impl View for PulseView {
    fn title(&self) -> &'static str {
        "Time domain"
    }

    fn about(&self) -> &'static str {
        "Real wave solver with obstacles"
    }

    fn controls(&mut self, ui: &mut Ui, ctx: &ViewCtx) {
        ui.horizontal(|ui| {
            if ui.button("Restart").clicked() {
                self.restart = true;
            }
            let tip = "One solver step; pause first";
            if ui.button("Step").on_hover_text(tip).clicked() {
                self.single = 1;
                ui.ctx().request_repaint();
            }
            let tip = "Ten solver steps";
            if ui.button("Step 10").on_hover_text(tip).clicked() {
                self.single = 10;
                ui.ctx().request_repaint();
            }
        });
        ui.checkbox(&mut self.solo, "Map only");
        let look = (self.quantity, self.gain);
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.quantity, Quantity::Trail, "wave + glow")
                .on_hover_text("Pressure over the fading peak");
            ui.selectable_value(&mut self.quantity, Quantity::Pressure, "wave");
            ui.selectable_value(&mut self.quantity, Quantity::Peak, "peak")
                .on_hover_text("Largest |p| so far: the beam");
            ui.selectable_value(&mut self.quantity, Quantity::PeakDb, "peak, dB");
        });
        ui.add(
            Slider::new(&mut self.gain, 0.3..=30.0)
                .logarithmic(true)
                .text("brightness"),
        );
        if look != (self.quantity, self.gain) {
            self.look += 1;
        }
        ui.add(
            Slider::new(&mut self.hold, 0.3..=FOREVER)
                .logarithmic(true)
                .custom_formatter(|v, _| {
                    if v >= FOREVER {
                        "forever".into()
                    } else {
                        format!("{v:.1}")
                    }
                })
                .text("hold, crossings"),
        );

        ui.separator();
        ui.strong("Signal");
        let before = (self.pulse(), self.true_delay, self.board, self.every);
        ui.horizontal_wrapped(|ui| {
            let s = &mut self.signal;
            ui.selectable_value(s, Signal::Burst, "burst")
                .on_hover_text("Hann-windowed tone, ideal elements");
            ui.selectable_value(s, Signal::Ringing, "transducer")
                .on_hover_text("Plain burst; resonance rings on");
            ui.selectable_value(s, Signal::Chirp, "chirp")
                .on_hover_text("Swept tone, compressed on receive");
            ui.selectable_value(s, Signal::Continuous, "continuous");
        });
        if self.signal != Signal::Continuous {
            ui.add(Slider::new(&mut self.cycles, 1.5..=20.0).text("cycles"));
        }
        if self.signal == Signal::Chirp {
            ui.weak("twice as long, swept");
            ui.add(Slider::new(&mut self.sweep, 0.0..=0.6).text("span / f"));
        }
        if self.signal == Signal::Ringing {
            ui.add(Slider::new(&mut self.q, 1.0..=40.0).text("Q"))
                .on_hover_text("Transmit only; receivers are ideal");
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.true_delay, true, "true delays")
                .on_hover_text("Each element starts late as needed");
            ui.selectable_value(&mut self.true_delay, false, "phase only")
                .on_hover_text("All start together, phases wrapped");
        });
        if self.signal != Signal::Continuous {
            let mut own = self.every.is_some();
            ui.horizontal(|ui| {
                ui.checkbox(&mut own, "set shot spacing");
                self.every = own.then(|| self.every.unwrap_or(0.5));
            });
            if let Some(e) = &mut self.every {
                ui.add(Slider::new(e, 0.1..=2.0).text("two-way trips"));
            }
        }
        ui.checkbox(&mut self.board, "board reflects")
            .on_hover_text("Rigid plane between the elements");
        let after = (self.pulse(), self.true_delay, self.board, self.every);
        if before != after {
            self.restart = true;
        }

        ui.separator();
        ui.strong("Obstacles");
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(self.obstacle.is_none(), "none")
                .clicked()
            {
                pick = Some(None);
            }
            for (o, name, tip) in Obstacle::ALL {
                let on = self.obstacle == Some(o);
                if ui.selectable_label(on, name).on_hover_text(tip).clicked() {
                    pick = Some(Some(o));
                }
            }
        });
        let list = materials(&ctx.cfg.medium, ctx.cfg.spec.freq_hz);
        if let Some(o) = pick {
            // a layer must let sound in
            if o == Some(Obstacle::Layer) && self.material < 3 {
                self.material = 3.min(list.len() - 1);
            } else if o.is_some() && self.obstacle == Some(Obstacle::Layer) {
                self.material = 1;
            }
            self.set_obstacle(o);
        }
        ui.horizontal_wrapped(|ui| {
            ui.weak("made of");
            for (i, (name, fill)) in list.iter().enumerate().skip(1) {
                let tip = match fill {
                    Fill::Rigid => "Any solid, seen from a gas".to_owned(),
                    Fill::Soft => "Pressure release: echo inverted".to_owned(),
                    Fill::Matter { .. } if i == 2 => "Ideal: matched and lossy".to_owned(),
                    Fill::Matter { c, rho, .. } => format!("{c:.0} m/s, {rho} kg/m³"),
                };
                let on = self.material == i;
                if ui.selectable_label(on, *name).on_hover_text(tip).clicked() && !on {
                    self.material = i;
                    self.stale |= self.obstacle.is_some();
                    self.restart |= self.obstacle.is_some();
                }
            }
        });
        if self.obstacle.is_some() {
            let turn = Slider::new(&mut self.turn, -0.8..=0.8)
                .custom_formatter(|v, _| format!("{:.0}°", v.to_degrees()))
                .text("turn");
            if ui.add(turn).changed() {
                self.stale = true;
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.weak("mouse");
            ui.selectable_value(&mut self.tool, Tool::Look, "read");
            ui.selectable_value(&mut self.tool, Tool::Draw, "draw");
            ui.selectable_value(&mut self.tool, Tool::Erase, "erase");
            if ui.button("Clear all").clicked() {
                self.set_obstacle(None);
            }
        });
        if self.tool != Tool::Look {
            ui.add(
                Slider::new(&mut self.brush, 0.2..=4.0)
                    .logarithmic(true)
                    .text("brush, λ"),
            );
        }

        ui.separator();
        ui.strong("Receiver");
        let count = self.sim.as_ref().map_or(1, |s| s.cols.len());
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(self.listen.is_none(), "all, summed")
                .on_hover_text("Delays of the transmit law, reused")
                .clicked()
            {
                self.listen = None;
            }
            if ui
                .selectable_label(self.listen.is_some(), "one column")
                .clicked()
                && self.listen.is_none()
            {
                self.listen = Some(count / 2);
            }
        });
        if let Some(m) = &mut self.listen {
            let mut shown = *m + 1;
            ui.add(Slider::new(&mut shown, 1..=count).text("column"));
            *m = shown.min(count) - 1;
        }
        ui.horizontal(|ui| {
            ui.weak("grid");
            for (i, name) in ["fast", "normal", "fine"].into_iter().enumerate() {
                ui.selectable_value(&mut self.quality, i, name);
            }
        });
    }

    fn show(&mut self, ui: &mut Ui, ctx: &ViewCtx) {
        let area = ui.available_rect_before_wrap();
        // room for tick labels and the array
        let (left, right, head, foot) = (58.0, 12.0, 20.0, 22.0);
        let quiet = ctx.pal.look.quiet;
        // the map alone keeps its axis room
        let trace_h = if self.solo {
            -foot
        } else {
            (0.24 * area.height()).clamp(70.0, 170.0)
        };
        let room = Rect::from_min_max(
            pos2(area.left() + left, area.top() + head),
            pos2(area.right() - right, area.bottom() - trace_h - 2.0 * foot),
        );
        if room.width() < 60.0 || room.height() < 60.0 {
            return;
        }
        let aspect = (room.width() / room.height()) as f64;
        self.prepare(ctx, aspect.clamp(0.6, 2.6));
        self.run(ui, ctx);
        let Some(plan) = self.sim.as_ref().map(|s| s.plan) else {
            return;
        };
        let scale = (room.width() / plan.z as f32).min(room.height() / (2.0 * plan.x) as f32);
        let size = vec2(plan.z as f32, 2.0 * plan.x as f32) * scale;
        let spare = room.width() - size.x;
        let frame = Rect::from_min_size(room.min + vec2(0.5 * spare, 0.0), size);
        // one line of honesty above
        let mut note = "2-D slice: elements act as long strips, p falls as 1/√r".to_owned();
        let mut hue = ctx.pal.weak;
        if plan.limited {
            let lam = ctx.solved.wavelength;
            note = format!(
                "Grid limited to {:.0} × {:.0} λ: target or array cut off",
                plan.z / lam,
                2.0 * plan.x / lam
            );
            hue = ctx.pal.h;
        }
        if matches!(ctx.cfg.medium, Medium::Steel | Medium::Aluminium) {
            note += "; longitudinal waves only";
        }
        let at = pos2(frame.right(), frame.top() - 4.0);
        let font = FontId::proportional(11.0);
        if !quiet || plan.limited {
            ui.painter().text(at, Align2::RIGHT_BOTTOM, note, font, hue);
        }
        self.draw_map(ui, ctx, frame);
        if self.solo {
            return;
        }
        let y = frame.bottom() + foot;
        let trace = Rect::from_min_max(
            pos2(frame.left(), y),
            pos2(frame.right(), (area.bottom() - foot + 2.0).min(y + 340.0)),
        );
        self.draw_trace(ui, ctx, trace);
    }

    fn readout(&self, ctx: &ViewCtx) -> Vec<(String, String)> {
        let Some(sim) = &self.sim else {
            return Vec::new();
        };
        let g = &sim.grid;
        let c = g.c0;
        let spec = &ctx.cfg.spec;
        let k = TAU / ctx.solved.wavelength;
        // piston: p at 1 m is p₀·ka²/2
        let face = 2.0 * spec.source_pa_m / (k * spec.radius * spec.radius);
        let scanning = ctx.cfg.scan != sonic_core::Scan::Off;
        let mut rows = vec![
            ("Face pressure p₀ = ρc·v".into(), fmt::si(face, "Pa")),
            (
                "Grid".into(),
                format!(
                    "{} × {}, {:.0} per λ",
                    g.spec.nz, g.spec.nx, sim.plan.per_lambda
                ),
            ),
            ("Time step".into(), fmt::si(g.dt, "s")),
            (
                "Loudest expected".into(),
                format!("{} p₀", fmt::sig(sim.top, 3)),
            ),
        ];
        if let Some(t) = flat_law(ctx.solved.law).target() {
            // loudest within λ/3: targets may be solid
            let near = ctx.solved.wavelength / 3.0;
            let spots = (0..49).map(|n| ((n % 7) as f64 / 3.0 - 1.0, (n / 7) as f64 / 3.0 - 1.0));
            let v = spots
                .filter_map(|(a, b)| g.index(t[2] + a * near, t[0] + b * near))
                .fold(0.0, |m: f32, i| m.max(g.peak()[i])) as f64;
            if v > 1e-4 {
                rows.push(("Peak at target".into(), format!("{} p₀", fmt::sig(v, 3))));
            }
        }
        if self.signal != Signal::Continuous {
            let period = self.period(sim, scanning);
            rows.push((
                "Shots every".into(),
                format!("{} ({})", fmt::si(period, "s"), fmt::si(1.0 / period, "Hz")),
            ));
            let blind = sim.trace.range(sim.trace.blind).max(0.0);
            rows.push(("Blind to".into(), fmt::metres(blind)));
            let res = 0.5 * c * self.pulse().length(spec.freq_hz);
            rows.push(("Burst length c·T/2".into(), fmt::metres(res)));
            let echo = match self.echo(sim) {
                Some((t, v)) => format!(
                    "{}, {} p₀",
                    fmt::metres(sim.trace.range(t)),
                    fmt::sig(v as f64, 2)
                ),
                None => "–".into(),
            };
            rows.push(("Strongest echo".into(), echo));
        }
        if self.pace < 0.9 {
            rows.push((
                "Speed reached".into(),
                fmt::percent(self.pace.clamp(0.0, 1.0)),
            ));
        }
        rows
    }

    fn set(&mut self, key: &str, value: &str) {
        match (key, num(value), on(value)) {
            ("show", ..) => {
                self.quantity = match value {
                    "trail" => Quantity::Trail,
                    "wave" => Quantity::Pressure,
                    "peak" => Quantity::Peak,
                    "db" => Quantity::PeakDb,
                    _ => self.quantity,
                }
            }
            ("pane", ..) => self.solo = value == "map",
            // microseconds after the shot
            ("at", Some(v), _) if v >= 0.0 => self.start = Some(v * 1e-6),
            ("gain", Some(v), _) => self.gain = v.clamp(0.3, 30.0) as f32,
            ("hold", Some(v), _) => self.hold = v.clamp(0.3, FOREVER),
            ("cycles", Some(v), _) => self.cycles = v.clamp(1.5, 20.0),
            ("board", _, Some(v)) => self.board = v,
            ("grid", ..) => {
                let names = ["fast", "normal", "fine"];
                self.quality = names.iter().position(|n| *n == value).unwrap_or(1);
            }
            ("obstacle", ..) => {
                let found = Obstacle::ALL.iter().find(|o| o.1.contains(value));
                self.set_obstacle(found.map(|o| o.0).filter(|_| value != "none"));
            }
            _ => {}
        }
        self.look += 1;
        self.restart = true;
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::Setup;
    use sonic_core::{Layout, Scan};

    fn medical() -> Config {
        Config {
            spec: ArraySpec {
                layout: Layout::Line { n: 64 },
                pitch: 0.2567e-3,
                radius: 0.12e-3,
                freq_hz: 3.0e6,
                source_pa_m: 50.0,
            },
            medium: Medium::Tissue,
            law: Law::Focus {
                at: [0.0, 0.0, 0.03],
            },
            ..Default::default()
        }
    }

    /// Run one shot at an obstacle.
    fn shoot(v: &PulseView, cfg: &Config, scene: &[(Shape, u8)], trips: f64) -> Sim {
        shoot_beside(v, cfg, scene, (0.0, 0.0), trips)
    }

    /// Same, with room beside the target.
    fn shoot_beside(
        v: &PulseView,
        cfg: &Config,
        scene: &[(Shape, u8)],
        extra: (f64, f64),
        trips: f64,
    ) -> Sim {
        let mut s = Setup::default();
        s.cfg = cfg.clone();
        let solved = s.solve();
        let key = v.key(cfg);
        let p = plan(cfg, key.finest, key.quality, 1.2, extra);
        let mut sim = Sim::new(key, p, cfg);
        sim.aim = aim(cfg, solved.law, &solved.drive, &sim.cols, v.true_delay);
        for (shape, id) in scene {
            sim.grid.stamp(shape, *id);
        }
        sim.grid.refresh();
        let steps = trips * 2.0 * p.z / sim.grid.c0 / sim.grid.dt;
        sim.advance(steps as usize, v.pulse(), 1.0);
        sim.trace.update(v.listen);
        sim
    }

    fn front(z: f64, x: f64, r: f64) -> [(Shape, u8); 1] {
        [(Shape::Disc { z: z + r, x, r }, 1)]
    }

    #[test]
    fn echo_time_gives_the_range() {
        let cfg = Config::default();
        let lam = cfg.medium.wavelength(cfg.spec.freq_hz);
        let mut v = PulseView {
            quality: 0,
            ..Default::default()
        };
        for signal in [Signal::Burst, Signal::Chirp] {
            for true_delay in [true, false] {
                (v.signal, v.true_delay) = (signal, true_delay);
                let sim = shoot(&v, &cfg, &front(0.1, 0.0, 1.5 * lam), 1.2);
                let (t, _) = sim.trace.echo().expect("an echo");
                let r = sim.trace.range(t);
                // equal starts smear the arrival
                let slack = if true_delay { 0.1 } else { 0.25 };
                assert!((r - 0.1).abs() < slack * lam, "{signal:?} {r}");
            }
        }
    }

    /// One small source, two rods, two echoes.
    #[test]
    fn rods_answer_in_order_of_range() {
        let cfg = Config {
            spec: ArraySpec {
                layout: sonic_core::Layout::Line { n: 1 },
                radius: 5e-3,
                ..ArraySpec::default()
            },
            law: Law::Focus {
                at: [0.0, 0.0, 0.15],
            },
            ..Config::default()
        };
        let v = PulseView::default();
        let scene: Vec<(Shape, u8)> = Obstacle::Rods
            .shapes(0.15, 0.0, 8.58e-3, 0.0)
            .into_iter()
            .map(|s| (s, 1))
            .collect();
        for (i, (z, x)) in RODS.iter().enumerate() {
            // nearest point of each rod, slant range
            let far = (0.15 + z + ROD).hypot(*x) - ROD;
            let one = shoot_beside(&v, &cfg, &scene[i..=i], Obstacle::Rods.extra(), 1.0);
            let (t, _) = one.trace.echo().expect("rod answers");
            let got = one.trace.range(t);
            assert!((got - far).abs() < 6e-3, "{got} {far}");
        }
    }

    #[test]
    fn echo_works_off_axis_and_in_tissue() {
        // target 20° off axis, in tissue
        let mut cfg = medical();
        let (z, x) = (0.02, 0.007);
        cfg.law = Law::Focus { at: [x, 0.0, z] };
        let lam = cfg.medium.wavelength(cfg.spec.freq_hz);
        let v = PulseView {
            quality: 0,
            ..Default::default()
        };
        let shape = Shape::Disc { z, x, r: 0.4 * lam };
        let sim = shoot(&v, &cfg, &[(shape, 1)], 1.3);
        let (t, _) = sim.trace.echo().expect("an echo");
        let r = sim.trace.range(t);
        assert!((r - z.hypot(x) + 0.4 * lam).abs() < 0.3 * lam, "{r}");
    }

    #[test]
    fn empty_space_gives_no_echo() {
        for cfg in [Config::default(), medical()] {
            let v = PulseView {
                quality: 0,
                ..Default::default()
            };
            let sim = shoot(&v, &cfg, &[], 1.0);
            assert_eq!(sim.trace.echo(), None);
        }
    }

    #[test]
    fn grid_holds_the_target_or_says_so() {
        let mut cases = vec![Config::default(), medical()];
        for (medium, freq_hz, pitch, z) in [
            (Medium::Water { temp_c: 20.0 }, 1.0e6, 1.5e-3, 0.06),
            (Medium::Steel, 5.0e6, 0.6e-3, 0.04),
            (Medium::Tissue, 1.0e7, 1.0e-3, 0.3),
            (Medium::default(), 20.0e3, 10.0e-3, 0.02),
        ] {
            cases.push(Config {
                spec: ArraySpec {
                    layout: Layout::Line { n: 32 },
                    pitch,
                    radius: 0.45 * pitch,
                    freq_hz,
                    source_pa_m: 1.0,
                },
                medium,
                law: Law::Focus { at: [0.0, 0.0, z] },
                scan: Scan::Sector { half_angle: 0.4 },
                ..Default::default()
            });
        }
        for cfg in &cases {
            for (quality, (_, cap)) in CELLS.into_iter().enumerate() {
                for aspect in [0.6, 1.3, 2.6] {
                    let lam = cfg.medium.wavelength(cfg.spec.freq_hz);
                    let p = plan(cfg, lam, quality, aspect, (0.0, 0.0));
                    let cells = 2.0 * p.z * p.x / (p.dx * p.dx);
                    assert!(cells <= 1.01 * cap, "{cells}");
                    assert!(p.per_lambda >= COARSE);
                    let whole = p.z > p.reach.0 && p.x >= half_width(&cfg.spec);
                    assert!(whole || p.limited, "{p:?}");
                }
            }
        }
        assert!(!plan(&cases[0], 8.6e-3, 0, 1.3, (0.0, 0.0)).limited);
        assert!(!plan(&cases[1], 0.5133e-3, 1, 1.3, (0.0, 0.0)).limited);
        assert!(plan(&cases[4], 0.154e-3, 2, 1.3, (0.0, 0.0)).limited);
    }

    #[test]
    fn firing_times_match_the_phases() {
        // delays and wrapped phases: same tone
        let mut cfg = Config::default();
        let k = TAU / cfg.medium.wavelength(cfg.spec.freq_hz);
        let c = cfg.medium.c();
        let at = [0.02, 0.0, 0.08];
        for law in [
            Law::Focus { at },
            Law::Twin { at },
            Law::Steer {
                theta: 0.4,
                phi: PI,
            },
            Law::TwoFoci {
                a: at,
                b: [-0.02, 0.0, 0.08],
            },
        ] {
            cfg.law = law;
            let mut s = Setup::default();
            s.cfg = cfg.clone();
            let solved = s.solve();
            let cols = columns(&cfg.spec);
            assert_eq!(cols.len(), 8);
            assert!(cols.iter().all(|c| c.members.len() == 8));
            let real = aim(&cfg, law, &solved.drive, &cols, true);
            let wrapped = aim(&cfg, law, &solved.drive, &cols, false);
            let tone = |a: &Aim, i: usize| a.weight[i] * C64::from_polar(1.0, -k * c * a.delay[i]);
            let turn = tone(&real, 0) / tone(&wrapped, 0);
            for i in 0..8 {
                assert!(real.delay[i] >= 0.0 && wrapped.delay[i] == 0.0);
                let gap = tone(&real, i) - turn * tone(&wrapped, i);
                assert!(gap.norm() < 1e-6, "{law:?} column {i}");
            }
        }
    }

    #[test]
    fn dead_elements_weaken_their_column() {
        let mut s = Setup::default();
        s.cfg.dead = vec![0, 8, 3];
        let cfg = s.cfg.clone();
        let solved = s.solve();
        let cols = columns(&cfg.spec);
        let a = aim(&cfg, solved.law, &solved.drive, &cols, true);
        assert!((a.weight[0].norm() - 0.75).abs() < 1e-9);
        assert!((a.weight[3].norm() - 0.875).abs() < 1e-9);
        assert!((a.weight[5].norm() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn log_index_follows_decibels() {
        assert_eq!(log_index(1.0), 0);
        assert_eq!(log_index(0.0), 255);
        for i in 0..200 {
            assert_eq!(log_index(unlog(i)), i);
        }
        // −20 dB is 3.3 octaves
        let db = 20.0 * unlog(log_index(0.1)).log10();
        assert!((db + 20.0).abs() < 0.6, "{db}");
    }
}
