//! 2-D acoustic wave solver, time domain.
//!
//! Staggered pressure and velocity, leapfrog.
//! Columns run along z, rows along x.
//! Lengths in y are infinite: line sources.
//! Pressures are relative to ρc·v₀.
//! Velocities are stored as ρc·v.

use std::f64::consts::{PI, TAU};

use crate::C64;

/// What fills a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fill {
    /// Does not move; echo +1.
    Rigid,
    /// Pressure stays zero; echo −1.
    Soft,
    /// `alpha` in Np/m at the carrier.
    Matter { c: f64, rho: f64, alpha: f64 },
}

impl Fill {
    pub fn lossless(c: f64, rho: f64) -> Self {
        Fill::Matter { c, rho, alpha: 0.0 }
    }
}

/// Size and edges of the grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridSpec {
    /// Visible cells along z.
    pub nz: usize,
    /// Visible cells along x.
    pub nx: usize,
    /// Cell side, metres.
    pub dx: f64,
    /// Absorbing cells at far z.
    pub layer_z: usize,
    /// Absorbing cells at both x ends.
    pub layer_x: usize,
    /// Absorb behind the array too.
    pub open_back: bool,
}

/// One round element, projected on x.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub x: f64,
    pub radius: f64,
    /// Elements stacked in this column.
    pub count: f64,
}

/// Outline of an obstacle, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Disc {
        z: f64,
        x: f64,
        r: f64,
    },
    /// Half sizes; `turn` in radians.
    Bar {
        z: f64,
        x: f64,
        hz: f64,
        hx: f64,
        turn: f64,
    },
}

impl Shape {
    pub fn contains(&self, z: f64, x: f64) -> bool {
        match *self {
            Shape::Disc { z: z0, x: x0, r } => (z - z0).hypot(x - x0) <= r,
            Shape::Bar {
                z: z0,
                x: x0,
                hz,
                hx,
                turn,
            } => {
                let (s, c) = turn.sin_cos();
                let (z, x) = (z - z0, x - x0);
                (z * c + x * s).abs() <= hz && (x * c - z * s).abs() <= hx
            }
        }
    }

    /// Centre and enclosing radius.
    fn bounds(&self) -> (f64, f64, f64) {
        match *self {
            Shape::Disc { z, x, r } => (z, x, r),
            Shape::Bar { z, x, hz, hx, .. } => (z, x, hz.hypot(hx)),
        }
    }

    /// Turned about a point.
    pub fn turned(self, about: (f64, f64), by: f64) -> Self {
        let (s, c) = by.sin_cos();
        let spin = |z: f64, x: f64| {
            let (z, x) = (z - about.0, x - about.1);
            (about.0 + z * c - x * s, about.1 + z * s + x * c)
        };
        match self {
            Shape::Disc { z, x, r } => {
                let (z, x) = spin(z, x);
                Shape::Disc { z, x, r }
            }
            Shape::Bar { z, x, hz, hx, turn } => {
                let (z, x) = spin(z, x);
                Shape::Bar {
                    z,
                    x,
                    hz,
                    hx,
                    turn: turn + by,
                }
            }
        }
    }
}

/// Default layer depth, cells.
pub const LAYER: usize = 14;
/// Steps advanced per sweep of the grid.
pub const BATCH: usize = 8;
/// Fraction of the stability limit.
const SAFETY: f64 = 0.99;
/// Keeps numbers out of slow denormals.
const TINY: f32 = 1e-18;
/// Layer reflection aimed for.
const LAYER_R: f64 = 1e-6;

#[derive(Clone, Copy, Debug)]
struct Props {
    fill: Fill,
    rho: f64,
    kappa: f64,
    /// Energy loss rate, 1/s.
    loss: f64,
}

/// Damping of one layer, per depth.
#[derive(Clone, Debug, Default)]
struct Taper {
    cell_a: Vec<f32>,
    cell_b: Vec<f32>,
    face_a: Vec<f32>,
    face_b: Vec<f32>,
}

impl Taper {
    /// Depth 0 touches the open field.
    fn new(depth: usize, courant: f64) -> Self {
        let d = depth.max(1) as f64;
        let top = -2.0 * courant * LAYER_R.ln() / d;
        let ab = |s: f64| {
            let b = (-top * s.powi(3)).exp();
            ((b - 1.0) as f32, b as f32)
        };
        let mut t = Self::default();
        for i in 0..depth {
            let (a, b) = ab((i as f64 + 0.5) / d);
            t.cell_a.push(a);
            t.cell_b.push(b);
            let (a, b) = ab(i as f64 / d);
            t.face_a.push(a);
            t.face_b.push(b);
        }
        t
    }

    fn reversed(mut self) -> Self {
        for v in [
            &mut self.cell_a,
            &mut self.cell_b,
            &mut self.face_a,
            &mut self.face_b,
        ] {
            v.reverse();
        }
        self
    }
}

/// The running simulation.
#[derive(Clone, Debug)]
pub struct Fdtd {
    pub spec: GridSpec,
    /// All cells along z, layers included.
    pub cols: usize,
    /// All cells along x, layers included.
    pub rows: usize,
    /// First visible column.
    pub left: usize,
    /// Reference sound speed, m/s.
    pub c0: f64,
    rho0: f64,
    /// Step, seconds.
    pub dt: f64,
    /// Time now, seconds.
    pub t: f64,
    pub steps: u64,
    /// Peak-hold factor per step.
    pub fade: f32,
    p: Vec<f32>,
    vz: Vec<f32>,
    vx: Vec<f32>,
    peak: Vec<f32>,
    fills: Vec<Props>,
    cells: Vec<u8>,
    /// Rows of background only.
    plain: Vec<bool>,
    ca: Vec<f32>,
    cb: Vec<f32>,
    bz: Vec<f32>,
    bx: Vec<f32>,
    ca0: f32,
    cb0: f32,
    b0: f32,
    courant: f64,
    far: Taper,
    near: Taper,
    side: Taper,
    /// Layer memory along z, per row.
    mem_z: Vec<f32>,
    /// Layer memory along x, per layer row.
    mem_x: Vec<f32>,
    strips: usize,
    /// Row to first footprint entry.
    foot_at: Vec<usize>,
    /// Strip, drive share, listening share.
    foot: Vec<(usize, f32, f32)>,
    signal: Vec<f32>,
    wall: Vec<f32>,
    heard: Vec<f32>,
    /// AVX2 available.
    wide: bool,
}

impl Fdtd {
    /// Quiet field in one medium.
    pub fn new(spec: GridSpec, c: f64, rho: f64, alpha: f64) -> Self {
        let left = if spec.open_back { spec.layer_z + 2 } else { 0 };
        let cols = left + spec.nz + spec.layer_z;
        let rows = spec.nx + 2 * spec.layer_x;
        let n = rows * cols;
        let mut me = Self {
            spec,
            cols,
            rows,
            left,
            c0: c,
            rho0: rho,
            dt: 0.0,
            t: 0.0,
            steps: 0,
            fade: 1.0,
            p: vec![0.0; n],
            vz: vec![0.0; n + rows],
            vx: vec![0.0; n + cols],
            peak: vec![0.0; n],
            fills: Vec::new(),
            cells: vec![0; n],
            plain: vec![true; rows],
            ca: vec![0.0; n],
            cb: vec![0.0; n],
            bz: vec![0.0; n + rows],
            bx: vec![0.0; n + cols],
            ca0: 1.0,
            cb0: 0.0,
            b0: 0.0,
            courant: 0.0,
            far: Taper::default(),
            near: Taper::default(),
            side: Taper::default(),
            mem_z: vec![0.0; 4 * rows * spec.layer_z],
            mem_x: vec![0.0; 4 * cols * spec.layer_x],
            strips: 0,
            foot_at: vec![0; rows + 1],
            foot: Vec::new(),
            signal: Vec::new(),
            wall: vec![0.0; BATCH * rows],
            heard: Vec::new(),
            wide: wide_vectors(),
        };
        me.set_fills(&[Fill::Matter { c, rho, alpha }]);
        me
    }

    /// Material table; entry 0 is background.
    pub fn set_fills(&mut self, fills: &[Fill]) {
        let (c0, rho0) = (self.c0, self.rho0);
        self.fills = fills
            .iter()
            .map(|&fill| match fill {
                Fill::Matter { c, rho, alpha } => Props {
                    fill,
                    rho: rho / rho0,
                    kappa: rho * c * c / (rho0 * c0 * c0),
                    loss: 2.0 * alpha * c,
                },
                _ => Props {
                    fill,
                    rho: 1.0,
                    kappa: 0.0,
                    loss: 0.0,
                },
            })
            .collect();
        self.refresh();
    }

    /// Material index of every cell.
    pub fn cells(&self) -> &[u8] {
        &self.cells
    }

    /// Edit cells, then call a refresh.
    pub fn cells_mut(&mut self) -> &mut [u8] {
        &mut self.cells
    }

    /// Fill a shape; returns touched rows.
    ///
    /// Coefficients wait for a refresh.
    pub fn stamp(&mut self, shape: &Shape, id: u8) -> (usize, usize) {
        let (z, x, r) = shape.bounds();
        let clip = |v: f64, n: usize| v.clamp(0.0, n as f64) as usize;
        let (i0, i1) = (
            clip(self.col_at(z - r).floor(), self.cols),
            clip(self.col_at(z + r).ceil() + 1.0, self.cols),
        );
        let (j0, j1) = (
            clip(self.row_at(x - r).floor(), self.rows),
            clip(self.row_at(x + r).ceil() + 1.0, self.rows),
        );
        for j in j0..j1 {
            let x = self.x_of(j as f64);
            for i in i0..i1 {
                if shape.contains(self.z_of(i as f64), x) {
                    self.cells[j * self.cols + i] = id;
                }
            }
        }
        (j0, j1)
    }

    /// Recompute step and coefficients everywhere.
    pub fn refresh(&mut self) {
        self.courant = 0.0;
        self.refresh_rows(0, self.rows);
    }

    /// Same after editing rows `a..b`.
    pub fn refresh_rows(&mut self, a: usize, b: usize) {
        let (a, b) = (a.saturating_sub(1), (b + 1).min(self.rows));
        for j in a..b {
            self.plain[j] = self.cells[j * self.cols..][..self.cols]
                .iter()
                .all(|&c| c == 0);
        }
        let mut worst = 8.0f64;
        for j in a..b {
            if !self.is_plain(j) {
                worst = worst.max(self.stiffness(j));
            }
        }
        let limit = SAFETY * 2.0 / worst.sqrt();
        if self.courant == 0.0 || limit < self.courant {
            self.courant = limit;
            self.dt = limit * self.spec.dx / self.c0;
            let taper = |n| Taper::new(n, limit);
            self.far = taper(self.spec.layer_z);
            self.near = taper(if self.spec.open_back {
                self.spec.layer_z
            } else {
                0
            })
            .reversed();
            self.side = taper(self.spec.layer_x);
            let (ca, cb) = self.gain(&self.fills[0]);
            (self.ca0, self.cb0, self.b0) = (ca, cb, limit as f32);
            for j in 0..self.rows {
                self.coefficients(j);
            }
        } else {
            for j in a..b {
                self.coefficients(j);
            }
        }
    }

    /// Background here and next door.
    ///
    /// Layer rows always use cell factors.
    fn is_plain(&self, j: usize) -> bool {
        let lx = self.spec.layer_x;
        if j < lx || j + 1 >= self.rows - lx {
            return false;
        }
        let near = |k: usize| self.plain.get(k).copied().unwrap_or(true);
        near(j) && near(j + 1) && (j == 0 || near(j - 1))
    }

    fn props(&self, j: usize, i: usize) -> &Props {
        &self.fills[self.cells[j * self.cols + i] as usize]
    }

    /// Inverse density on a face.
    fn lightness(a: &Props, b: &Props) -> f64 {
        match (a.fill, b.fill) {
            (Fill::Rigid, _) | (_, Fill::Rigid) | (Fill::Soft, Fill::Soft) => 0.0,
            (Fill::Soft, _) => 1.0 / b.rho,
            (_, Fill::Soft) => 1.0 / a.rho,
            _ => 2.0 / (a.rho + b.rho),
        }
    }

    /// Gershgorin bound on one row.
    ///
    /// Leapfrog needs S²·bound ≤ 4.
    fn stiffness(&self, j: usize) -> f64 {
        let mut worst = 0.0f64;
        for i in 0..self.cols {
            let me = self.props(j, i);
            let mut sum = 0.0;
            let mut add = |o: &Props| {
                sum += Self::lightness(me, o) * (me.kappa + (me.kappa * o.kappa).sqrt());
            };
            if i > 0 {
                add(self.props(j, i - 1));
            }
            if i + 1 < self.cols {
                add(self.props(j, i + 1));
            }
            if j > 0 {
                add(self.props(j - 1, i));
            }
            if j + 1 < self.rows {
                add(self.props(j + 1, i));
            }
            worst = worst.max(sum);
        }
        worst
    }

    /// Pressure update factors of a cell.
    fn gain(&self, m: &Props) -> (f32, f32) {
        let half = 0.5 * m.loss * self.dt;
        match m.fill {
            Fill::Matter { .. } => (
                ((1.0 - half) / (1.0 + half)) as f32,
                (self.courant * m.kappa / (1.0 + half)) as f32,
            ),
            _ => (0.0, 0.0),
        }
    }

    fn coefficients(&mut self, j: usize) {
        if self.is_plain(j) {
            return;
        }
        let n = self.cols;
        for i in 0..n {
            let at = j * n + i;
            let me = *self.props(j, i);
            (self.ca[at], self.cb[at]) = self.gain(&me);
            if !matches!(me.fill, Fill::Matter { .. }) {
                self.p[at] = 0.0;
                self.peak[at] = 0.0;
            }
            if i > 0 {
                let f = j * (n + 1) + i;
                let b = self.courant * Self::lightness(&me, self.props(j, i - 1));
                self.bz[f] = b as f32;
                if b == 0.0 {
                    self.vz[f] = 0.0;
                }
            }
            if j + 1 < self.rows {
                let f = (j + 1) * n + i;
                let b = self.courant * Self::lightness(&me, self.props(j + 1, i));
                self.bx[f] = b as f32;
                if b == 0.0 {
                    self.vx[f] = 0.0;
                }
            }
        }
    }

    /// Place the array on z = 0.
    ///
    /// Velocity follows the disc's chord length.
    /// Full drive peaks at one.
    pub fn set_strips(&mut self, strips: &[Strip]) {
        self.strips = strips.len();
        self.signal = vec![0.0; BATCH * strips.len()];
        let mut list = Vec::new();
        for (n, s) in strips.iter().enumerate() {
            let r = s.radius.max(0.5 * self.spec.dx);
            // ∫√(1−u²)du, clipped to the disc
            let area = |x: f64| {
                let u = ((x - s.x) / r).clamp(-1.0, 1.0);
                0.5 * (u * (1.0 - u * u).sqrt() + u.asin()) * r
            };
            let from = list.len();
            for j in 0..self.rows {
                let x = self.x_of(j as f64);
                let (a, b) = (x - 0.5 * self.spec.dx, x + 0.5 * self.spec.dx);
                let w = (area(b) - area(a)) / self.spec.dx;
                if w > 1e-9 {
                    list.push((j, n, w * s.count, w));
                }
            }
            let sum: f64 = list[from..].iter().map(|e| e.3).sum();
            for e in &mut list[from..] {
                e.3 /= sum;
            }
        }
        let mut cover = vec![0.0; self.rows];
        for e in &list {
            cover[e.0] += e.2;
        }
        let top = cover.iter().copied().fold(1e-12, f64::max);
        list.sort_by_key(|e| e.0);
        self.foot = list
            .iter()
            .map(|e| (e.1, (e.2 / top) as f32, e.3 as f32))
            .collect();
        self.foot_at = (0..=self.rows)
            .map(|j| list.partition_point(|e| e.0 < j))
            .collect();
    }

    /// x of a (fractional) row centre.
    pub fn x_of(&self, row: f64) -> f64 {
        (row + 0.5 - 0.5 * self.rows as f64) * self.spec.dx
    }

    /// z of a (fractional) column centre.
    pub fn z_of(&self, col: f64) -> f64 {
        (col + 0.5 - self.left as f64) * self.spec.dx
    }

    pub fn row_at(&self, x: f64) -> f64 {
        x / self.spec.dx + 0.5 * self.rows as f64 - 0.5
    }

    pub fn col_at(&self, z: f64) -> f64 {
        z / self.spec.dx + self.left as f64 - 0.5
    }

    /// Cell index holding a point.
    pub fn index(&self, z: f64, x: f64) -> Option<usize> {
        let (i, j) = (self.col_at(z).round(), self.row_at(x).round());
        let inside = i >= 0.0 && j >= 0.0 && i < self.cols as f64 && j < self.rows as f64;
        inside.then(|| j as usize * self.cols + i as usize)
    }

    /// Pressure of all cells, row by row.
    pub fn pressure(&self) -> &[f32] {
        &self.p
    }

    /// Fading maximum of |pressure|.
    pub fn peak(&self) -> &[f32] {
        &self.peak
    }

    pub fn clear_peak(&mut self) {
        self.peak.fill(0.0);
    }

    /// Silence; time back to zero.
    pub fn reset(&mut self) {
        for v in [
            &mut self.p,
            &mut self.vz,
            &mut self.vx,
            &mut self.peak,
            &mut self.mem_z,
            &mut self.mem_x,
        ] {
            v.fill(0.0);
        }
        self.t = 0.0;
        self.steps = 0;
    }

    /// Acoustic energy, arbitrary but consistent units.
    pub fn energy(&self) -> f64 {
        let sq = |v: &f32| (*v as f64).powi(2);
        let mut sum = 0.0;
        for j in 0..self.rows {
            for i in 0..self.cols {
                let m = self.props(j, i);
                if !matches!(m.fill, Fill::Matter { .. }) {
                    continue;
                }
                let at = j * self.cols + i;
                sum += sq(&self.p[at]) / m.kappa;
                sum += m.rho * sq(&self.vz[at + j]);
                sum += m.rho * sq(&self.vx[at]);
            }
        }
        0.5 * sum
    }

    /// Advance; `drive(t, out)` fills strip velocities.
    ///
    /// Returns pressures heard: steps × strips.
    pub fn run(&mut self, steps: usize, mut drive: impl FnMut(f64, &mut [f32])) -> &[f32] {
        let n = self.strips;
        self.heard.clear();
        self.heard.resize(steps * n, 0.0);
        let mut done = 0;
        while done < steps {
            let batch = (steps - done).min(BATCH);
            for k in 0..batch {
                // velocities live half a step later
                let t = self.t + (k as f64 + 0.5) * self.dt;
                let out = &mut self.signal[k * n..(k + 1) * n];
                drive(t, out);
                let wall = &mut self.wall[k * self.rows..][..self.rows];
                for (w, at) in wall.iter_mut().zip(self.foot_at.windows(2)) {
                    *w = self.foot[at[0]..at[1]]
                        .iter()
                        .map(|&(s, share, _)| share * out[s])
                        .sum();
                }
            }
            self.sweep(batch, done);
            self.t += batch as f64 * self.dt;
            self.steps += batch as u64;
            done += batch;
        }
        &self.heard
    }

    /// Several steps in one pass.
    ///
    /// Each step trails by one row.
    /// Few rows stay in cache.
    fn sweep(&mut self, batch: usize, done: usize) {
        for front in 0..self.rows + batch - 1 {
            for k in front.saturating_sub(self.rows - 1)..batch.min(front + 1) {
                let j = front - k;
                if j == 0 {
                    self.along(0, k);
                }
                if j + 1 < self.rows {
                    self.along(j + 1, k);
                }
                self.across(j, k, done + k);
            }
        }
    }

    /// Velocity along z, one row.
    fn along(&mut self, j: usize, k: usize) {
        let n = self.cols;
        let lz = self.spec.layer_z;
        let (plain, wide) = (self.is_plain(j), self.wide);
        let wall = self.wall[k * self.rows + j];
        let far = n - lz;
        let near = if self.spec.open_back { lz } else { 0 };
        let mem_v = &mut self.mem_z[4 * lz * j..][..2 * lz];
        {
            let p = &self.p[j * n..][..n];
            let v = &mut self.vz[j * (n + 1)..][..n + 1];
            let b = &self.bz[j * (n + 1)..][..n + 1];
            v[0] = if self.spec.open_back { 0.0 } else { wall };
            if plain {
                pull(wide, &mut v[1..n], &p[..n - 1], &p[1..], self.b0);
            } else {
                pull_by(wide, &mut v[1..n], &p[..n - 1], &p[1..], &b[1..n]);
            }
            let b_at = |i: usize| if plain { self.b0 } else { b[i] };
            for (m, q) in mem_v.iter_mut().enumerate().take(lz) {
                let i = far + m;
                let d = p[i] - p[i - 1];
                *q = self.far.face_b[m] * *q + self.far.face_a[m] * d + TINY;
                v[i] -= b_at(i) * *q;
            }
            for m in 1..near {
                let d = p[m] - p[m - 1];
                let q = &mut mem_v[lz + m];
                // face m lies above cell m−1
                *q = self.near.face_b[m - 1] * *q + self.near.face_a[m - 1] * d + TINY;
                v[m] -= b_at(m) * *q;
            }
        }
    }

    /// Velocity along x, then pressure.
    fn across(&mut self, j: usize, k: usize, heard_at: usize) {
        let n = self.cols;
        let (lz, lx) = (self.spec.layer_z, self.spec.layer_x);
        let (plain, wide) = (self.is_plain(j), self.wide);
        let wall = self.wall[k * self.rows + j];
        let far = n - lz;
        let near = if self.spec.open_back { lz } else { 0 };
        let mem_p = &mut self.mem_z[4 * lz * j + 2 * lz..][..2 * lz];

        // most rows: three updates in one loop
        let inner = j >= lx && j + 1 < self.rows - lx;
        if inner {
            let (p, next) = self.p[j * n..][..2 * n].split_at_mut(n);
            let (x0, x1) = self.vx[j * n..][..2 * n].split_at_mut(n);
            let vz = &self.vz[j * (n + 1)..][..n + 1];
            let peak = &mut self.peak[j * n..][..n];
            let (z0, z1) = (&vz[..n], &vz[1..]);
            if plain {
                let k = [self.b0, self.ca0, self.cb0, self.fade];
                advance(wide, p, x1, peak, next, x0, z0, z1, k);
            } else {
                let own = [
                    &self.bx[(j + 1) * n..][..n],
                    &self.ca[j * n..][..n],
                    &self.cb[j * n..][..n],
                ];
                let [b, ca, cb] = own;
                advance_by(wide, p, x1, peak, next, x0, z0, z1, b, ca, cb, self.fade);
            }
        } else if j + 1 < self.rows {
            let (p0, p1) = self.p[j * n..][..2 * n].split_at(n);
            let v = &mut self.vx[(j + 1) * n..][..n];
            let b = &self.bx[(j + 1) * n..][..n];
            pull_by(wide, v, p0, p1, b);
            // face j+½: depth from either end
            let side = if j + 1 < lx {
                Some((lx - 1 - j, j))
            } else if j + 1 >= self.rows - lx {
                let d = j + 1 - (self.rows - lx);
                Some((d, lx + d))
            } else {
                None
            };
            if let Some((depth, slot)) = side {
                let (fa, fb) = (self.side.face_a[depth], self.side.face_b[depth]);
                let m = &mut self.mem_x[slot * n..][..n];
                remember(wide, m, p0, p1, fa, fb);
                drain(wide, v, m, b);
            }
        }

        // pressure
        let p = &mut self.p[j * n..][..n];
        let vz = &self.vz[j * (n + 1)..][..n + 1];
        let (x0, x1) = self.vx[j * n..][..2 * n].split_at(n);
        let cb = &self.cb[j * n..][..n];
        if !inner {
            let ca = &self.ca[j * n..][..n];
            push(wide, p, &vz[..n], &vz[1..], x0, x1, ca, cb);
        }
        let cb_at = |i: usize| if plain { self.cb0 } else { cb[i] };
        for (m, q) in mem_p.iter_mut().enumerate().take(lz) {
            let i = far + m;
            let d = vz[i + 1] - vz[i];
            *q = self.far.cell_b[m] * *q + self.far.cell_a[m] * d + TINY;
            p[i] -= cb_at(i) * *q;
        }
        for m in 0..near {
            let d = vz[m + 1] - vz[m];
            let q = &mut mem_p[lz + m];
            *q = self.near.cell_b[m] * *q + self.near.cell_a[m] * d + TINY;
            p[m] -= cb_at(m) * *q;
        }
        let side = if j < lx {
            Some((lx - 1 - j, 2 * lx + j))
        } else if j >= self.rows - lx {
            let d = j - (self.rows - lx);
            Some((d, 3 * lx + d))
        } else {
            None
        };
        if let Some((depth, slot)) = side {
            let (a, b) = (self.side.cell_a[depth], self.side.cell_b[depth]);
            let m = &mut self.mem_x[slot * n..][..n];
            remember(wide, m, x0, x1, a, b);
            drain(wide, p, m, cb);
        }
        if self.spec.open_back {
            // a sheet pushes both ways
            p[self.left] += 2.0 * cb_at(self.left) * wall;
        }
        if !inner {
            hold(wide, &mut self.peak[j * n..][..n], p, self.fade);
        }
        let face = p[self.left];
        let heard = &mut self.heard[heard_at * self.strips..][..self.strips];
        for &(s, _, share) in &self.foot[self.foot_at[j]..self.foot_at[j + 1]] {
            heard[s] += share * face;
        }
    }

    /// Pulse speed on this grid over c.
    ///
    /// Leapfrog waves lag slightly.
    /// `angle` from the z axis.
    pub fn pulse_speed(&self, freq_hz: f64, angle: f64) -> f64 {
        let (h, dt) = (self.spec.dx, self.dt);
        let s = self.c0 * dt / h;
        let (sin, cos) = angle.sin_cos();
        let w = TAU * freq_hz * dt;
        let want = ((0.5 * w).sin() / s).powi(2);
        // Newton for the grid's k·h
        let mut k = w / s;
        for _ in 0..8 {
            let (a, b) = (0.5 * k * cos, 0.5 * k * sin);
            let f = a.sin().powi(2) + b.sin().powi(2) - want;
            let slope = 0.5 * (cos * (2.0 * a).sin() + sin * (2.0 * b).sin());
            k -= f / slope;
        }
        s * (cos * (k * cos).sin() + sin * (k * sin).sin()) / w.sin()
    }

    /// Exact steady field of the strips.
    ///
    /// Sum of cylindrical waves, no obstacles.
    pub fn steady(&self, drive: &[C64], k: f64, alpha: f64, z: f64, x: f64) -> C64 {
        let mut sum = C64::new(0.0, 0.0);
        for j in 0..self.rows {
            let own = &self.foot[self.foot_at[j]..self.foot_at[j + 1]];
            if own.is_empty() {
                continue;
            }
            let v: C64 = own
                .iter()
                .map(|&(s, share, _)| drive[s] * share as f64)
                .sum();
            let r = z.hypot(x - self.x_of(j as f64)).max(0.25 * self.spec.dx);
            sum += v * hankel0(k * r) * (-alpha * r).exp();
        }
        0.5 * k * self.spec.dx * sum
    }
}

/// AVX2 on this machine?
fn wide_vectors() -> bool {
    #[cfg(target_arch = "x86_64")]
    return std::arch::is_x86_feature_detected!("avx2");
    #[cfg(not(target_arch = "x86_64"))]
    false
}

/// A row loop, built for two targets.
///
/// Own functions: slices are known disjoint.
/// That is what lets loops vectorise.
macro_rules! kernel {
    ($(#[$doc:meta])* fn $name:ident($($a:ident: $t:ty),* $(,)?) $body:block) => {
        $(#[$doc])*
        #[inline(never)]
        #[allow(clippy::too_many_arguments)]
        fn $name(wide: bool, $($a: $t),*) {
            #[inline(always)]
            #[allow(clippy::too_many_arguments)]
            fn body($($a: $t),*) $body
            #[cfg(target_arch = "x86_64")]
            {
                #[target_feature(enable = "avx2")]
                #[allow(clippy::too_many_arguments)]
                fn fast($($a: $t),*) {
                    body($($a),*)
                }
                if wide {
                    // SAFETY: `wide` means AVX2 was detected.
                    return unsafe { fast($($a),*) };
                }
            }
            let _ = wide;
            body($($a),*)
        }
    };
}

kernel! {
    /// v −= k·(b − a)
    fn pull(v: &mut [f32], a: &[f32], b: &[f32], k: f32) {
        let n = v.len();
        let (a, b) = (&a[..n], &b[..n]);
        for i in 0..n {
            v[i] -= k * (b[i] - a[i]);
        }
    }
}

kernel! {
    fn pull_by(v: &mut [f32], a: &[f32], b: &[f32], k: &[f32]) {
        let n = v.len();
        let (a, b, k) = (&a[..n], &b[..n], &k[..n]);
        for i in 0..n {
            v[i] -= k[i] * (b[i] - a[i]);
        }
    }
}

kernel! {
    /// Layer memory of a difference.
    fn remember(m: &mut [f32], a: &[f32], b: &[f32], ka: f32, kb: f32) {
        let n = m.len();
        let (a, b) = (&a[..n], &b[..n]);
        for i in 0..n {
            m[i] = kb * m[i] + ka * (b[i] - a[i]) + TINY;
        }
    }
}

kernel! {
    fn drain(v: &mut [f32], m: &[f32], k: &[f32]) {
        for ((v, m), k) in v.iter_mut().zip(m).zip(k) {
            *v -= k * m;
        }
    }
}

kernel! {
    /// Pressure falls where flow spreads.
    fn push(
        p: &mut [f32],
        z0: &[f32],
        z1: &[f32],
        x0: &[f32],
        x1: &[f32],
        ca: &[f32],
        cb: &[f32],
    ) {
        let n = p.len();
        let (z0, z1, x0, x1) = (&z0[..n], &z1[..n], &x0[..n], &x1[..n]);
        let (ca, cb) = (&ca[..n], &cb[..n]);
        for i in 0..n {
            p[i] = ca[i] * p[i] - cb[i] * ((z1[i] - z0[i]) + (x1[i] - x0[i])) + TINY;
        }
    }
}

kernel! {
    fn hold(peak: &mut [f32], p: &[f32], fade: f32) {
        for (m, p) in peak.iter_mut().zip(p) {
            let (a, b) = (*m * fade, p.abs());
            *m = if a > b { a } else { b };
        }
    }
}

kernel! {
    /// `pull`, `push` and `hold` in one.
    fn advance(
        p: &mut [f32],
        x1: &mut [f32],
        peak: &mut [f32],
        p1: &[f32],
        x0: &[f32],
        z0: &[f32],
        z1: &[f32],
        k: [f32; 4],
    ) {
        let n = p.len();
        let (x1, peak) = (&mut x1[..n], &mut peak[..n]);
        let (p1, x0, z0, z1) = (&p1[..n], &x0[..n], &z0[..n], &z1[..n]);
        let [b, ca, cb, fade] = k;
        for i in 0..n {
            let x = x1[i] - b * (p1[i] - p[i]);
            let q = ca * p[i] - cb * ((z1[i] - z0[i]) + (x - x0[i])) + TINY;
            x1[i] = x;
            p[i] = q;
            let (old, new) = (peak[i] * fade, q.abs());
            peak[i] = if old > new { old } else { new };
        }
    }
}

kernel! {
    /// Same with factors per cell.
    fn advance_by(
        p: &mut [f32],
        x1: &mut [f32],
        peak: &mut [f32],
        p1: &[f32],
        x0: &[f32],
        z0: &[f32],
        z1: &[f32],
        b: &[f32],
        ca: &[f32],
        cb: &[f32],
        fade: f32,
    ) {
        let n = p.len();
        let (x1, peak) = (&mut x1[..n], &mut peak[..n]);
        let (p1, x0, z0, z1) = (&p1[..n], &x0[..n], &z0[..n], &z1[..n]);
        let (b, ca, cb) = (&b[..n], &ca[..n], &cb[..n]);
        for i in 0..n {
            let x = x1[i] - b[i] * (p1[i] - p[i]);
            let q = ca[i] * p[i] - cb[i] * ((z1[i] - z0[i]) + (x - x0[i])) + TINY;
            x1[i] = x;
            p[i] = q;
            let (old, new) = (peak[i] * fade, q.abs());
            peak[i] = if old > new { old } else { new };
        }
    }
}

/// Outgoing cylindrical wave H₀⁽²⁾(x), x > 0.
///
/// Abramowitz & Stegun 9.4.1–9.4.3.
pub fn hankel0(x: f64) -> C64 {
    let poly = |c: &[f64], t: f64| c.iter().rev().fold(0.0, |s, a| s * t + a);
    if x < 3.0 {
        let t = (x / 3.0).powi(2);
        let j = poly(
            &[
                1.0,
                -2.249_999_7,
                1.265_620_8,
                -0.316_386_6,
                0.044_447_9,
                -0.003_944_4,
                0.000_21,
            ],
            t,
        );
        let y = 2.0 / PI * (0.5 * x).ln() * j
            + poly(
                &[
                    0.367_466_91,
                    0.605_593_66,
                    -0.743_503_84,
                    0.253_001_17,
                    -0.042_612_14,
                    0.004_279_16,
                    -0.000_248_46,
                ],
                t,
            );
        C64::new(j, -y)
    } else {
        let t = 3.0 / x;
        let f = poly(
            &[
                0.797_884_56,
                -0.000_000_77,
                -0.005_527_4,
                -0.000_095_12,
                0.001_372_37,
                -0.000_725_73,
                0.000_135_58,
            ],
            t,
        );
        let th = x - std::f64::consts::FRAC_PI_4
            + poly(
                &[
                    0.0,
                    -0.041_663_97,
                    -0.000_039_54,
                    0.002_625_73,
                    -0.000_541_25,
                    -0.000_293_33,
                    0.000_135_58,
                ],
                t,
            );
        C64::from_polar(f / x.sqrt(), -th)
    }
}

/// What each element plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pulse {
    /// Continuous, two-cycle soft start.
    Cw,
    /// Tone burst, Hann window.
    Burst { cycles: f64 },
    /// Swept tone, Hann window.
    ///
    /// `sweep`: frequency span over carrier.
    Chirp { cycles: f64, sweep: f64 },
    /// Plain burst into a resonant transducer.
    ///
    /// Envelope lags by Q/(πf).
    Ring { cycles: f64, q: f64 },
}

impl Pulse {
    /// Duration, seconds.
    pub fn length(&self, freq_hz: f64) -> f64 {
        match *self {
            Pulse::Cw => f64::INFINITY,
            Pulse::Burst { cycles } | Pulse::Chirp { cycles, .. } => cycles / freq_hz,
            // ringing down to 0.1 %
            Pulse::Ring { cycles, q } => (cycles + 7.0 * q / PI) / freq_hz,
        }
    }

    /// Complex envelope `t` after its start.
    ///
    /// Carrier phase counts from the start.
    pub fn envelope(&self, freq_hz: f64, t: f64) -> C64 {
        let zero = C64::new(0.0, 0.0);
        if t <= 0.0 {
            return zero;
        }
        let len = self.length(freq_hz);
        if t >= len {
            return zero;
        }
        let hann = (PI * t / len).sin().powi(2);
        match *self {
            Pulse::Cw => {
                let u = (t * freq_hz / 2.0).min(1.0);
                C64::new(u * u * (3.0 - 2.0 * u), 0.0)
            }
            Pulse::Burst { .. } => C64::new(hann, 0.0),
            Pulse::Chirp { sweep, .. } => {
                let s = t - 0.5 * len;
                C64::from_polar(hann, PI * sweep * freq_hz * s * s / len)
            }
            Pulse::Ring { cycles, q } => {
                let rate = PI * freq_hz / q.max(1e-3);
                let on = cycles / freq_hz;
                let up = 1.0 - (-rate * t.min(on)).exp();
                C64::new(up * (-rate * (t - on).max(0.0)).exp(), 0.0)
            }
        }
    }
}

/// One firing of the whole array.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub start: f64,
    /// Fades out from here on.
    pub stop: f64,
    pub pulse: Pulse,
    /// Firing delay per strip, seconds.
    pub delay: Vec<f64>,
    /// Amplitude and extra phase per strip.
    pub weight: Vec<C64>,
}

impl Shot {
    /// Last moment it sounds.
    pub fn end(&self, freq_hz: f64) -> f64 {
        let late = self.delay.iter().copied().fold(0.0, f64::max);
        (self.start + late + self.pulse.length(freq_hz)).min(self.stop + 2.0 / freq_hz)
    }

    /// Add strip velocities at time `t`.
    pub fn play(&self, freq_hz: f64, t: f64, out: &mut [f32]) {
        let w = TAU * freq_hz;
        let u = ((t - self.stop) * freq_hz / 2.0).clamp(0.0, 1.0);
        let gate = 1.0 - u * u * (3.0 - 2.0 * u);
        if gate == 0.0 || t <= self.start {
            return;
        }
        for ((o, d), a) in out.iter_mut().zip(&self.delay).zip(&self.weight) {
            let s = t - self.start - d;
            let e = self.pulse.envelope(freq_hz, s);
            if e.re != 0.0 || e.im != 0.0 {
                *o += (gate * (a * e * C64::from_polar(1.0, w * s)).re) as f32;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: f64 = 343.0;
    const RHO: f64 = 1.2;
    const F: f64 = 40e3;
    const LAM: f64 = C / F;

    /// Rigid sides: a plane-wave duct.
    fn duct(nz: usize, per_lambda: f64) -> Fdtd {
        let mut g = Fdtd::new(
            GridSpec {
                nz,
                nx: 4,
                dx: LAM / per_lambda,
                layer_z: LAYER,
                layer_x: 0,
                open_back: false,
            },
            C,
            RHO,
            0.0,
        );
        // one huge strip: flat piston
        g.set_strips(&[Strip {
            x: 0.0,
            radius: 1e3 * LAM,
            count: 1.0,
        }]);
        g
    }

    fn shot(pulse: Pulse, n: usize) -> Shot {
        Shot {
            start: 0.0,
            stop: f64::INFINITY,
            pulse,
            delay: vec![0.0; n],
            weight: vec![C64::new(1.0, 0.0); n],
        }
    }

    /// Record |max| and its time.
    fn watch(g: &mut Fdtd, s: &Shot, until: f64, cells: &[usize]) -> Vec<(f64, f64)> {
        let mut best = vec![(0.0, 0.0); cells.len()];
        while g.t < until {
            g.run(1, |t, out| {
                out.fill(0.0);
                s.play(F, t, out);
            });
            for (b, &i) in best.iter_mut().zip(cells) {
                let v = g.p[i] as f64;
                if v.abs() > f64::abs(b.0) {
                    *b = (v, g.t);
                }
            }
        }
        best
    }

    /// Correlate two records; lag in steps.
    fn lag(a: &[f64], b: &[f64], guess: f64) -> f64 {
        let score = |m: usize| a.iter().zip(&b[m..]).map(|(x, y)| x * y).sum::<f64>();
        let from = guess as usize - 12;
        let m = (from..from + 24)
            .max_by(|x, y| score(*x).total_cmp(&score(*y)))
            .unwrap();
        // parabola through the top
        let (l, c, r) = (score(m - 1), score(m), score(m + 1));
        m as f64 + 0.5 * (l - r) / (l - 2.0 * c + r)
    }

    #[test]
    fn plane_pulse_travels_at_c() {
        for n in [12.0, 20.0] {
            let mut g = duct((26.0 * n) as usize, n);
            let s = shot(Pulse::Burst { cycles: 5.0 }, 1);
            let (a, b) = ((2.0 * n) as usize, (22.0 * n) as usize);
            let (mut ra, mut rb) = (Vec::new(), Vec::new());
            while g.t < 32.0 / F {
                g.run(1, |t, out| {
                    out.fill(0.0);
                    s.play(F, t, out);
                });
                ra.push(g.p[a] as f64);
                rb.push(g.p[b] as f64);
            }
            let ideal = (b - a) as f64 * g.spec.dx / C / g.dt;
            let got = ideal / lag(&ra[..ra.len() - ideal as usize - 40], &rb, ideal);
            // grid dispersion relation, along an axis
            let sc = g.dt * C / g.spec.dx;
            let half = ((PI * sc / n).sin() / sc).asin();
            let grid = PI / n / half;
            assert!((got - grid).abs() < 2e-3, "N={n}: {got} vs {grid}");
            assert!((got - 1.0).abs() < 9e-3, "N={n}: {got}");
        }
    }

    #[test]
    fn pulse_envelope_moves_at_grid_speed() {
        let n = 10.0;
        let mut g = duct(280, n);
        let s = shot(Pulse::Burst { cycles: 8.0 }, 1);
        let (a, b) = (40, 240);
        let mut sums = [[0.0f64; 2]; 2];
        while g.t < 40.0 / F {
            g.run(1, |t, out| {
                out.fill(0.0);
                s.play(F, t, out);
            });
            // energy centroid at each probe
            for (m, i) in sums.iter_mut().zip([a, b]) {
                let e = (g.p[i] as f64).powi(2);
                m[0] += e;
                m[1] += e * g.t;
            }
        }
        let took = sums[1][1] / sums[1][0] - sums[0][1] / sums[0][0];
        let speed = 200.0 * g.spec.dx / took / C;
        let want = g.pulse_speed(F, 0.0);
        assert!((0.96..0.99).contains(&want), "{want}");
        assert!((speed - want).abs() < 2e-3, "{speed} vs {want}");
        // the diagonal is nearly exact
        assert!((g.pulse_speed(F, PI / 4.0) - 1.0).abs() < 2e-3);
    }

    #[test]
    fn piston_face_reads_one() {
        let mut g = duct(200, 16.0);
        let s = shot(Pulse::Cw, 1);
        let probe = g.index(5.0 * LAM, 0.0).unwrap();
        let best = watch(&mut g, &s, 16.0 / F, &[probe]);
        assert!((best[0].0.abs() - 1.0).abs() < 0.02, "{best:?}");
    }

    #[test]
    fn echoes_match_impedance_steps() {
        let cases = [
            // water to steel, acrylic, fat
            (1482.0, 998.0, Fill::lossless(5900.0, 7850.0)),
            (1482.0, 998.0, Fill::lossless(2730.0, 1190.0)),
            (1482.0, 998.0, Fill::lossless(1450.0, 950.0)),
            // density alone, speed alone
            (343.0, 1.2, Fill::lossless(343.0, 6.0)),
            (343.0, 1.2, Fill::lossless(600.0, 1.2)),
            (343.0, 1.2, Fill::Rigid),
            (343.0, 1.2, Fill::Soft),
        ];
        for (c, rho, fill) in cases {
            let f = 1e6;
            let lam = c / f;
            let n = 24.0;
            let mut g = Fdtd::new(
                GridSpec {
                    nz: 24 * 24,
                    nx: 3,
                    dx: lam / n,
                    layer_z: LAYER,
                    layer_x: 0,
                    open_back: true,
                },
                c,
                rho,
                0.0,
            );
            g.set_strips(&[Strip {
                x: 0.0,
                radius: 1e3 * lam,
                count: 1.0,
            }]);
            let edge = g.index(12.0 * lam, 0.0).unwrap() % g.cols;
            let cols = g.cols;
            g.set_fills(&[Fill::lossless(c, rho), fill]);
            for (at, m) in g.cells_mut().iter_mut().enumerate() {
                *m = u8::from(at % cols >= edge);
            }
            g.refresh();
            let s = shot(Pulse::Burst { cycles: 4.0 }, 1);
            let probe = cols + g.index(6.0 * lam, 0.0).unwrap() % cols;
            let (mut hit, mut echo) = (0.0f64, 0.0f64);
            while g.t < 24.0 / f {
                g.run(1, |t, out| {
                    out.fill(0.0);
                    s.play(f, t, out);
                });
                let v = g.p[probe] as f64;
                let best = if g.t < 12.0 / f { &mut hit } else { &mut echo };
                if v.abs() > best.abs() {
                    *best = v;
                }
            }
            let want = match fill {
                Fill::Rigid => 1.0,
                Fill::Soft => -1.0,
                Fill::Matter { c: c2, rho: r2, .. } => (r2 * c2 - rho * c) / (r2 * c2 + rho * c),
            };
            let got = echo / hit;
            assert!((got - want).abs() < 0.02, "{fill:?}: {got} vs {want}");
        }
    }

    /// Eight 9 mm elements, 10 mm pitch.
    fn array(nz: usize, nx: usize, n: f64) -> Fdtd {
        let mut g = Fdtd::new(
            GridSpec {
                nz,
                nx,
                dx: LAM / n,
                layer_z: LAYER,
                layer_x: LAYER,
                open_back: false,
            },
            C,
            RHO,
            0.0,
        );
        g.set_strips(&strips());
        g
    }

    fn strips() -> Vec<Strip> {
        (0..8)
            .map(|i| Strip {
                x: (i as f64 - 3.5) * 10e-3,
                radius: 4.5e-3,
                count: 1.0,
            })
            .collect()
    }

    fn focus(at: (f64, f64), pulse: Pulse) -> Shot {
        let path: Vec<f64> = strips().iter().map(|s| at.0.hypot(at.1 - s.x)).collect();
        let most = path.iter().copied().fold(0.0, f64::max);
        Shot {
            delay: path.iter().map(|r| (most - r) / C).collect(),
            ..shot(pulse, 8)
        }
    }

    #[test]
    fn layer_reflection_is_low() {
        // same pulse, near and distant edges
        let n = 12.0;
        let mut small = array(150, 160, n);
        let mut large = array(400, 560, n);
        let s = focus((0.05, 0.02), Pulse::Burst { cycles: 3.0 });
        let shift = (large.rows - small.rows) / 2;
        let (mut top, mut worst) = (0.0f32, 0.0f32);
        for _ in 0..60 {
            for g in [&mut small, &mut large] {
                g.run(8, |t, out| {
                    out.fill(0.0);
                    s.play(F, t, out);
                });
            }
            for j in LAYER..small.rows - LAYER {
                for i in 0..small.spec.nz {
                    let a = small.p[j * small.cols + i];
                    let b = large.p[(j + shift) * large.cols + i];
                    top = top.max(b.abs());
                    worst = worst.max((a - b).abs());
                }
            }
        }
        let db = 20.0 * (worst / top).log10();
        println!("layer reflection {db:.1} dB");
        assert!(db < -50.0, "{db}");
    }

    #[test]
    fn energy_stays_bounded() {
        // closed box with a steel block
        let mut g = Fdtd::new(
            GridSpec {
                nz: 90,
                nx: 80,
                dx: LAM / 12.0,
                layer_z: 0,
                layer_x: 0,
                open_back: false,
            },
            1482.0,
            998.0,
            0.0,
        );
        g.set_strips(&strips()[3..5]);
        g.set_fills(&[
            Fill::lossless(1482.0, 998.0),
            Fill::lossless(5900.0, 7850.0),
            Fill::Rigid,
            Fill::Soft,
        ]);
        let cols = g.cols;
        for j in 30..50 {
            for i in 40..60 {
                g.cells_mut()[j * cols + i] = 1 + (j / 7 % 3) as u8;
            }
        }
        g.refresh();
        let s = shot(Pulse::Burst { cycles: 3.0 }, 2);
        let f = 1482.0 / LAM;
        let step = |g: &mut Fdtd, n| {
            g.run(n, |t, out| {
                out.fill(0.0);
                s.play(f, t, out);
            });
        };
        while g.t < 4.0 / f {
            step(&mut g, 8);
        }
        let start = g.energy();
        assert!(start > 0.0);
        for _ in 0..60 {
            step(&mut g, 200);
            let e = g.energy() / start;
            assert!((0.9..1.1).contains(&e), "{e}");
        }
    }

    #[test]
    fn open_edges_drain_the_grid() {
        let mut g = array(150, 200, 12.0);
        let s = focus((0.05, 0.0), Pulse::Burst { cycles: 3.0 });
        let play = |t: f64, out: &mut [f32]| {
            out.fill(0.0);
            s.play(F, t, out);
        };
        g.run(150, play);
        let start = g.energy();
        g.run(4000, play);
        assert!(g.energy() / start < 1e-5, "{}", g.energy() / start);
        // and stays quiet for long
        g.run(20_000, play);
        assert!(g.energy() / start < 1e-5);
    }

    #[test]
    fn burst_peaks_at_the_focus_on_time() {
        let at = (0.1, 0.015);
        let mut g = array(260, 200, 16.0);
        let pulse = Pulse::Burst { cycles: 6.0 };
        let s = focus(at, pulse);
        let here = g.index(at.0, at.1).unwrap();
        let best = watch(&mut g, &s, 0.7e-3, &[here])[0];
        // latest element plus half the burst
        let late = s.delay.iter().copied().fold(0.0, f64::max);
        let near = strips()
            .iter()
            .zip(&s.delay)
            .find(|(_, d)| **d == late)
            .map(|(e, _)| at.0.hypot(at.1 - e.x))
            .unwrap();
        let want = late + near / C + 0.5 * pulse.length(F);
        assert!((best.1 - want).abs() < 0.6 / F, "{} vs {want}", best.1);
        // nothing louder across the beam
        let col = here % g.cols;
        let loudest = (LAYER..g.rows - LAYER)
            .max_by(|a, b| g.peak[a * g.cols + col].total_cmp(&g.peak[b * g.cols + col]))
            .unwrap();
        assert!((g.x_of(loudest as f64) - at.1).abs() < 0.2 * LAM);
        // and close to the exact strength
        let k = TAU / LAM;
        let drive: Vec<C64> = s
            .delay
            .iter()
            .map(|d| C64::from_polar(1.0, -TAU * F * d))
            .collect();
        let exact = g.steady(&drive, k, 0.0, at.0, at.1).norm();
        assert!(
            (best.0.abs() / exact - 1.0).abs() < 0.06,
            "{best:?} {exact}"
        );
    }

    /// Steady amplitude after settling.
    fn settle(g: &mut Fdtd, s: &Shot, until: f64) {
        let play = |t: f64, out: &mut [f32]| {
            out.fill(0.0);
            s.play(F, t, out);
        };
        while g.t < until {
            g.run(8, play);
        }
        g.clear_peak();
        let period = (2.0 / F / g.dt) as usize;
        g.run(period, play);
    }

    #[test]
    fn steady_array_matches_cylindrical_waves() {
        let theta = 20f64.to_radians();
        let k = TAU / LAM;
        let mut g = array(280, 360, 20.0);
        let delay: Vec<f64> = strips()
            .iter()
            .map(|s| (s.x + 0.04) * theta.sin() / C)
            .collect();
        let s = Shot {
            delay: delay.clone(),
            ..shot(Pulse::Cw, 8)
        };
        settle(&mut g, &s, 1.1e-3);
        let drive: Vec<C64> = delay
            .iter()
            .map(|d| C64::from_polar(1.0, -TAU * F * d))
            .collect();
        let (mut top, mut worst, mut sum, mut n) = (0.0f64, 0.0f64, 0.0, 0);
        for deg in -40..=40 {
            let a = (deg as f64).to_radians();
            let r = 0.105;
            let (z, x) = (r * a.cos(), r * a.sin());
            let at = g.index(z, x).unwrap();
            let (z, x) = (g.z_of((at % g.cols) as f64), g.x_of((at / g.cols) as f64));
            let got = g.peak[at] as f64;
            let want = g.steady(&drive, k, 0.0, z, x).norm();
            top = top.max(want);
            worst = worst.max((got - want).abs());
            sum += (got - want).powi(2);
            n += 1;
        }
        let rms = (sum / n as f64).sqrt() / top;
        println!("CW pattern: rms {rms:.4}, worst {:.4}", worst / top);
        assert!(rms < 0.02, "{rms}");
        assert!(worst / top < 0.05, "{}", worst / top);
    }

    #[test]
    fn steered_beam_points_right() {
        // four small elements: far field is close
        let theta = 20f64.to_radians();
        let four: Vec<Strip> = (0..4)
            .map(|i| Strip {
                x: (i as f64 - 1.5) * 0.6 * LAM,
                radius: 0.1 * LAM,
                count: 1.0,
            })
            .collect();
        let mut g = array(230, 300, 16.0);
        g.set_strips(&four);
        let s = Shot {
            delay: four.iter().map(|e| (e.x + LAM) * theta.sin() / C).collect(),
            ..shot(Pulse::Cw, 4)
        };
        settle(&mut g, &s, 0.8e-3);
        let r = 12.0 * LAM;
        // centre of the main lobe, power weighted
        let (mut sum, mut moment) = (0.0, 0.0);
        for deg in 0..=40 {
            let a = (deg as f64).to_radians();
            let v = g.peak[g.index(r * a.cos(), r * a.sin()).unwrap()] as f64;
            sum += v.powi(4);
            moment += v.powi(4) * deg as f64;
        }
        let aim = moment / sum;
        assert!((aim - 20.0).abs() < 1.5, "aimed at {aim}");
    }

    #[test]
    fn absorption_follows_alpha() {
        let alpha = 6.0;
        let mut g = duct(320, 16.0);
        g.set_fills(&[Fill::Matter {
            c: C,
            rho: RHO,
            alpha,
        }]);
        let (a, b) = (32, 288);
        let s = shot(Pulse::Burst { cycles: 8.0 }, 1);
        let best = watch(&mut g, &s, 30.0 / F, &[a, b]);
        let want = (-alpha * 256.0 * g.spec.dx).exp();
        let got = best[1].0.abs() / best[0].0.abs();
        assert!((got / want - 1.0).abs() < 0.03, "{got} vs {want}");
    }

    #[test]
    fn batched_steps_change_nothing() {
        let s = focus((0.03, 0.01), Pulse::Burst { cycles: 3.0 });
        let play = |t: f64, out: &mut [f32]| {
            out.fill(0.0);
            s.play(F, t, out);
        };
        let make = || {
            let mut g = array(60, 90, 10.0);
            g.set_fills(&[
                Fill::lossless(C, RHO),
                Fill::Rigid,
                Fill::lossless(1007.0, 0.166),
            ]);
            let cols = g.cols;
            for j in 50..70 {
                for i in 20..34 {
                    g.cells_mut()[j * cols + i] = if j < 60 { 1 } else { 2 };
                }
            }
            g.refresh();
            g
        };
        let (mut one, mut many) = (make(), make());
        let mut heard = Vec::new();
        for _ in 0..203 {
            heard.extend_from_slice(one.run(1, play));
        }
        let together = many.run(203, play).to_vec();
        assert_eq!(heard.len(), together.len());
        for (a, b) in one.p.iter().zip(&many.p) {
            assert!((a - b).abs() < 1e-6);
        }
        for (a, b) in heard.iter().zip(&together) {
            assert!((a - b).abs() < 1e-6);
        }
    }

    #[test]
    fn open_back_sends_the_same_wave() {
        let mut waves = Vec::new();
        for open_back in [false, true] {
            let mut g = Fdtd::new(
                GridSpec {
                    open_back,
                    ..duct(160, 16.0).spec
                },
                C,
                RHO,
                0.0,
            );
            g.set_strips(&[Strip {
                x: 0.0,
                radius: 1e3 * LAM,
                count: 1.0,
            }]);
            let probe = g.index(5.0 * LAM, 0.0).unwrap();
            let s = shot(Pulse::Burst { cycles: 4.0 }, 1);
            waves.push(watch(&mut g, &s, 14.0 / F, &[probe])[0]);
            g.run(1500, |_, out| out.fill(0.0));
            assert!(g.energy() < 1e-4, "{}", g.energy());
        }
        assert!((waves[0].0.abs() - waves[1].0.abs()).abs() < 0.02);
    }

    #[test]
    fn shapes_fill_their_area() {
        let mut g = array(200, 200, 12.0);
        let disc = Shape::Disc {
            z: 0.05,
            x: 0.01,
            r: 0.012,
        };
        let bar = Shape::Bar {
            z: 0.09,
            x: -0.02,
            hz: 0.002,
            hx: 0.02,
            turn: 0.6,
        };
        let cell = g.spec.dx * g.spec.dx;
        for (id, s, want) in [
            (1, disc, PI * 0.012f64.powi(2)),
            (2, bar.turned((0.0, 0.0), 0.0), 4.0 * 0.002 * 0.02),
        ] {
            let (a, b) = g.stamp(&s, id);
            assert!(a < b);
            let n = g.cells().iter().filter(|&&c| c == id).count();
            assert!((n as f64 * cell / want - 1.0).abs() < 0.04, "{s:?}");
        }
        let Shape::Disc { z, x, .. } = disc.turned((0.05, 0.0), PI / 2.0) else {
            unreachable!()
        };
        assert!((z - 0.04).abs() < 1e-12 && x.abs() < 1e-12);
    }

    #[test]
    fn ringing_follows_quality_factor() {
        let p = Pulse::Ring {
            cycles: 10.0,
            q: 20.0,
        };
        let tau = 20.0 / (PI * F);
        let top = p.envelope(F, 10.0 / F).re;
        assert!((top - (1.0 - (-10.0 / F / tau).exp())).abs() < 1e-9);
        let later = p.envelope(F, 10.0 / F + tau).re;
        assert!((later / top - (-1.0f64).exp()).abs() < 1e-9);
        assert!(p.envelope(F, 0.999 * p.length(F)).re < 2e-3);
    }

    #[test]
    fn hankel_reference_values() {
        // tabulated J₀ and Y₀
        for (x, j, y) in [
            (1.0, 0.765_197_69, 0.088_256_96),
            (5.0, -0.177_596_77, -0.308_517_63),
            (20.0, 0.167_024_66, 0.062_640_60),
        ] {
            let h = hankel0(x);
            assert!((h.re - j).abs() < 1e-6 && (h.im + y).abs() < 1e-6, "{h}");
        }
    }

    /// Run with `--ignored --nocapture`.
    #[test]
    #[ignore = "timing report, run by hand"]
    fn cell_rate() {
        use std::time::Instant;
        let s = focus((0.1, 0.0), Pulse::Cw);
        for (name, blocked) in [("plain", false), ("obstacles", true)] {
            let mut g = array(400 - LAYER, 300 - 2 * LAYER, 16.0);
            if blocked {
                g.set_fills(&[Fill::lossless(C, RHO), Fill::Rigid]);
                let cols = g.cols;
                for j in 0..300 {
                    g.cells_mut()[j * cols + 200] = 1;
                }
                g.refresh();
            }
            let mut best = f64::INFINITY;
            for _ in 0..40 {
                let t0 = Instant::now();
                g.run(8, |t, out| {
                    out.fill(0.0);
                    s.play(F, t, out);
                });
                best = best.min(t0.elapsed().as_secs_f64());
            }
            let cells = 8.0 * (g.rows * g.cols) as f64;
            println!(
                "{name}: {:.0} Mcell/s, {:.2} ms per 8 steps",
                cells / best / 1e6,
                best * 1e3
            );
        }
    }
}
