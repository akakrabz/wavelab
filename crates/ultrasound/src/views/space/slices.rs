//! Three crossed pressure maps.

use egui::{Color32, ColorImage, TextureHandle, TextureOptions, Ui};
use lab_ui::scene3d::ColourBar;
use lab_ui::theme::mix;
use lab_ui::Palette;
use std::f32::consts::TAU;

use super::bounds::Bounds;
use super::stage::{Sheet, Stage};
use super::sum::{len, Adaptive, Detail, C, P};

/// What the slices show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quantity {
    /// Instantaneous pressure, animated.
    #[default]
    Wave,
    /// Pressure amplitude in dB.
    Level,
}

/// Colour lookup size.
const LUT: usize = 1024;
/// Signed values reach this × peak.
const OVER: f32 = 1.25;
/// Fewest pixels per wavelength for waves.
const FINE: f32 = 4.6;

/// In-plane axes of a normal.
pub fn spans(normal: usize) -> (usize, usize) {
    match normal {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    }
}

/// One plane's sample grid.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub normal: usize,
    at: f32,
    lo: [f32; 2],
    hi: [f32; 2],
    pub n: [usize; 2],
    /// First point in the shared list.
    start: usize,
}

impl Plane {
    fn point(&self, u: f32, v: f32) -> P {
        let (a, b) = spans(self.normal);
        let mut p = [0.0; 3];
        p[self.normal] = self.at;
        p[a] = self.lo[0] + (self.hi[0] - self.lo[0]) * u;
        p[b] = self.lo[1] + (self.hi[1] - self.lo[1]) * v;
        p
    }

    fn size(&self) -> [f32; 2] {
        [self.hi[0] - self.lo[0], self.hi[1] - self.lo[1]]
    }
}

pub type Planes = [Option<Plane>; 3];

/// Planes through the target.
///
/// The model fails touching the faces.
fn planes(b: &Bounds, on: [bool; 3], floor: f64) -> Planes {
    [0, 1, 2].map(|normal| {
        on[normal].then(|| {
            let (u, v) = spans(normal);
            let (mut lo, hi) = (b.lo(), b.hi());
            lo[2] = floor.min(0.05 * b.top);
            Plane {
                normal,
                at: b.cut[normal].clamp(lo[normal], hi[normal]) as f32,
                lo: [lo[u] as f32, lo[v] as f32],
                hi: [hi[u] as f32, hi[v] as f32],
                n: [2, 2],
                start: 0,
            }
        })
    })
}

/// Sample points for a level of detail.
pub fn layout(b: &Bounds, on: [bool; 3], floor: f64, els: usize, d: Detail) -> (Planes, Vec<P>) {
    let n = els.max(1);
    let total = match d {
        Detail::Moving => (320_000 / n).clamp(3500, 9000),
        Detail::Live => (850_000 / n).clamp(7500, 21_000),
        Detail::Still => (6_000_000 / n).clamp(27_000, 90_000),
    } as f32;
    let mut set = planes(b, on, floor);
    // envelopes vary slowest along z
    let slow = |normal: usize| if normal == 2 { 1.0 } else { 1.6 };
    let area: f32 = set
        .iter()
        .flatten()
        .map(|p| p.size()[0] * p.size()[1] / slow(p.normal))
        .sum();
    let h = (area / total).sqrt().max(1e-9);
    let mut pts = Vec::with_capacity(total as usize * 5 / 4);
    for p in set.iter_mut().flatten() {
        let s = p.size();
        p.n = [s[0] / h, s[1] / (h * slow(p.normal))].map(|x| (x as usize + 1).clamp(9, 400));
        p.start = pts.len();
        let [nu, nv] = p.n;
        for j in 0..nv {
            for i in 0..nu {
                pts.push(p.point(i as f32 / (nu - 1) as f32, j as f32 / (nv - 1) as f32));
            }
        }
    }
    (set, pts)
}

/// Pixel grid of one plane.
#[derive(Default)]
struct Sheen {
    size: [usize; 2],
    /// e^(−jk|p|) per pixel.
    carrier: Vec<C>,
    texture: Option<TextureHandle>,
}

#[derive(PartialEq, Clone, Copy)]
struct Shown {
    phase: f32,
    version: u64,
    look: u64,
}

/// Looks that change the colours.
#[derive(Clone, Copy, Debug)]
pub struct Tone {
    pub quantity: Quantity,
    pub opacity: f32,
    pub range_db: f32,
}

#[derive(Default)]
pub struct Slices {
    pub data: Adaptive<Planes>,
    sheen: [Sheen; 3],
    /// Levels below peak, dB, per point.
    db: Vec<f32>,
    lut: Vec<Color32>,
    look: u64,
    version: u64,
    geo: Option<(u64, bool, u32)>,
    painted: Option<Shown>,
    /// Peak that means full scale.
    peak: f32,
    px_per_wave: f32,
}

impl Slices {
    /// New values arrived.
    pub fn touch(&mut self, peak: f32) {
        self.version += 1;
        self.peak = peak.max(1e-30);
    }

    /// Waves finer than pixels show amplitude.
    pub fn shown_quantity(&self, tone: &Tone) -> Quantity {
        if self.px_per_wave < FINE {
            Quantity::Level
        } else {
            tone.quantity
        }
    }

    /// Pixel grids and carriers for a geometry.
    ///
    /// `detail`: pixels per usual pixel.
    fn fit(&mut self, geo: u64, wave: f32, quick: bool, detail: f32) {
        let key = Some((geo, quick, detail.to_bits()));
        if self.geo == key {
            return;
        }
        self.geo = key;
        self.painted = None;
        let Some((set, _)) = self.data.shown() else {
            return;
        };
        // same verdict for quick and fine maps
        let most_px = 352.0 * detail;
        self.px_per_wave = f32::INFINITY;
        for (p, s) in set.iter().zip(&mut self.sheen) {
            let Some(p) = p else {
                continue;
            };
            let size = p.size();
            let long = size[0].max(size[1]);
            self.px_per_wave = self.px_per_wave.min(most_px / long * wave);
            let most = if quick {
                (FINE * long / wave).clamp(224.0, most_px)
            } else {
                most_px
            };
            let per_m = (10.0 * detail / wave).clamp(192.0 / long, most / long);
            s.size = size.map(|x| ((x * per_m) as usize).max(24));
            let [w, h] = s.size;
            s.carrier.clear();
            s.carrier.reserve(w * h);
            for j in 0..h {
                for i in 0..w {
                    let q = p.point((i as f32 + 0.5) / w as f32, (j as f32 + 0.5) / h as f32);
                    let x = len(&q) / wave;
                    let (sin, cos) = (TAU * (x - x.floor())).sin_cos();
                    s.carrier.push([cos, -sin]);
                }
            }
        }
    }

    fn colours(&mut self, tone: &Tone, pal: &Palette) {
        let q = self.shown_quantity(tone);
        let how = (tone.opacity.to_bits() as u64) << 1 | u64::from(q == Quantity::Wave);
        let look = pal.key().rotate_left(33) ^ how;
        if self.look == look && !self.lut.is_empty() {
            return;
        }
        self.look = look;
        self.lut = (0..LUT)
            .map(|i| {
                let x = i as f32 / (LUT - 1) as f32;
                match q {
                    Quantity::Wave => signed(OVER * (2.0 * x - 1.0), tone.opacity, pal),
                    Quantity::Level => level(x, tone.opacity, pal),
                }
            })
            .collect();
    }

    /// Bring the textures up to date.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        ui: &Ui,
        geo: u64,
        wave: f32,
        quick: bool,
        tone: &Tone,
        turns: f64,
        pal: &Palette,
    ) {
        self.fit(geo, wave, quick, pal.look.detail);
        self.colours(tone, pal);
        let q = self.shown_quantity(tone);
        let phase = if q == Quantity::Wave {
            (turns.rem_euclid(1.0)) as f32 * TAU
        } else {
            tone.range_db
        };
        let key = Shown {
            phase,
            version: self.version,
            look: self.look,
        };
        if self.painted == Some(key) {
            return;
        }
        let Some((set, field)) = self.data.shown() else {
            return;
        };
        if q == Quantity::Level {
            let k = 1.0 / (self.peak * self.peak);
            self.db.clear();
            self.db.extend(field.val.iter().map(|v| {
                let m = (v[0] * v[0] + v[1] * v[1]) * k;
                10.0 * m.max(1e-12).log10()
            }));
        }
        let (sin, cos) = phase.sin_cos();
        let spin = [cos / self.peak, sin / self.peak];
        for (p, s) in set.iter().zip(&mut self.sheen) {
            let Some(p) = p else {
                continue;
            };
            let img = match q {
                Quantity::Wave => wave_image(p, &field.val[p.start..], s, spin, &self.lut),
                Quantity::Level => level_image(p, &self.db[p.start..], s, tone.range_db, &self.lut),
            };
            match &mut s.texture {
                Some(t) => t.set(img, TextureOptions::LINEAR),
                None => {
                    s.texture = Some(ui.ctx().load_texture(
                        "ultrasound_slice",
                        img,
                        TextureOptions::LINEAR,
                    ));
                }
            }
        }
        self.painted = Some(key);
    }

    /// Meshes for the stage, by normal.
    pub fn sheets(&self, stage: &Stage, b: &Bounds) -> [Sheet; 3] {
        let empty = || Sheet {
            parts: [None, None, None, None],
        };
        let mut out = [empty(), empty(), empty()];
        let Some((set, _)) = self.data.shown() else {
            return out;
        };
        for (p, s) in set.iter().zip(&self.sheen) {
            let (Some(p), Some(tex)) = (p, &s.texture) else {
                continue;
            };
            let (a, c) = spans(p.normal);
            let split = [a, c].map(|i| b.cut[i] as f32);
            let size = p.size();
            for (part, slot) in out[p.normal].parts.iter_mut().enumerate() {
                // each side of the crossing line
                let range = |i: usize| {
                    let mid = split[i].clamp(p.lo[i], p.hi[i]);
                    if part >> i & 1 == 0 {
                        (p.lo[i], mid)
                    } else {
                        (mid, p.hi[i])
                    }
                };
                let (ru, rv) = (range(0), range(1));
                let cells =
                    |r: (f32, f32), i: usize| (14.0 * (r.1 - r.0) / size[i]).ceil() as usize;
                let n = [cells(ru, 0), cells(rv, 1)];
                if n[0] == 0 || n[1] == 0 {
                    continue;
                }
                *slot = stage.sheet_part(tex.id(), n, |u, v| {
                    let u = (ru.0 + (ru.1 - ru.0) * u - p.lo[0]) / size[0];
                    let v = (rv.0 + (rv.1 - rv.0) * v - p.lo[1]) / size[1];
                    (b.world(p.point(u, v).map(|x| x as f64)), [u, v])
                });
            }
        }
        out
    }

    /// Thin borders and crossing lines.
    pub fn outline(&self, stage: &mut Stage, b: &Bounds, pal: &Palette) {
        let Some((set, _)) = self.data.shown() else {
            return;
        };
        let c = Palette::fade(pal.weak, if pal.dark { 0.35 } else { 0.5 });
        for p in set.iter().flatten() {
            let w = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
                .map(|(u, v)| b.world(p.point(u, v).map(|x| x as f64)));
            for i in 0..4 {
                stage.line(w[i], w[(i + 1) % 4], 1.0, c);
            }
        }
    }

    pub fn colour_bar(&self, tone: &Tone, peak: &str, floor: &str, bg: Color32) -> ColourBar {
        let q = self.shown_quantity(tone);
        // as seen over the background
        let solid = |c: Color32| {
            let k = 1.0 - c.a() as f32 / 255.0;
            let f = |x: u8, y: u8| (x as f32 + k * y as f32).min(255.0) as u8;
            Color32::from_rgb(f(c.r(), bg.r()), f(c.g(), bg.g()), f(c.b(), bg.b()))
        };
        let stops = (0..25)
            .map(|i| {
                let x = i as f32 / 24.0;
                let x = match q {
                    Quantity::Wave => 0.5 + (x - 0.5) / OVER,
                    Quantity::Level => x,
                };
                let c = self.lut.get((x * (LUT - 1) as f32) as usize);
                solid(*c.unwrap_or(&Color32::GRAY))
            })
            .collect();
        match q {
            Quantity::Wave => ColourBar {
                title: "p(t)".into(),
                lo: format!("−{peak}"),
                hi: format!("+{peak}"),
                mid: Some("0".into()),
                stops,
            },
            Quantity::Level => ColourBar {
                title: "|p|".into(),
                lo: floor.into(),
                hi: peak.into(),
                mid: Some(format!("−{:.0} dB", 0.5 * tone.range_db)),
                stops,
            },
        }
    }

    /// Side lengths of the pixel maps.
    pub fn pixels(&self) -> Option<[usize; 2]> {
        self.sheen
            .iter()
            .map(|s| s.size)
            .max_by_key(|s| s[0] * s[1])
            .filter(|s| s[0] > 0)
    }
}

/// Two hues, clear at zero.
fn signed(v: f32, opacity: f32, pal: &Palette) -> Color32 {
    let m = v.abs().min(1.0);
    let base = if v < 0.0 { pal.e } else { pal.h };
    // lift weak lobes, keep the order
    let a = m.powf(0.72);
    let tip = if pal.dark {
        Color32::from_rgb(255, 248, 230)
    } else {
        Color32::from_rgb(30, 20, 40)
    };
    let c = mix(base, tip, 0.55 * ((m - 0.55) / 0.45).clamp(0.0, 1.0));
    ink(c, a * opacity, pal.dark)
}

/// Level map, clear at the floor.
fn level(t: f32, opacity: f32, pal: &Palette) -> Color32 {
    ink(pal.level(t), t.powf(1.8) * opacity, pal.dark)
}

/// Premultiplied; glows a little when dark.
pub fn ink(c: Color32, a: f32, dark: bool) -> Color32 {
    let a = a.clamp(0.0, 1.0);
    let f = |x: u8| (x as f32 * a).round() as u8;
    let cover = if dark { 0.8 * a } else { a };
    Color32::from_rgba_premultiplied(f(c.r()), f(c.g()), f(c.b()), (cover * 255.0) as u8)
}

/// Grid neighbour and weight of a pixel.
fn between(i: usize, pixels: usize, nodes: usize) -> (usize, f32) {
    let x = (i as f32 + 0.5) / pixels as f32 * (nodes - 1) as f32;
    let k = (x as usize).min(nodes - 2);
    (k, x - k as f32)
}

fn wave_image(p: &Plane, val: &[C], s: &Sheen, spin: C, lut: &[Color32]) -> ColorImage {
    let ([nu, nv], [w, h]) = (p.n, s.size);
    let across: Vec<(usize, f32)> = (0..w).map(|i| between(i, w, nu)).collect();
    let mid = 0.5 * (LUT - 1) as f32;
    let gain = mid / OVER;
    let top = (LUT - 1) as f32;
    let mut row = vec![[0.0f32; 2]; nu];
    let mut px = Vec::with_capacity(w * h);
    for (j, carrier) in s.carrier.chunks(w).enumerate() {
        let (k, f) = between(j, h, nv);
        let (a, b) = (&val[k * nu..(k + 1) * nu], &val[(k + 1) * nu..(k + 2) * nu]);
        for ((r, a), b) in row.iter_mut().zip(a).zip(b) {
            let z = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
            *r = [
                gain * (z[0] * spin[0] - z[1] * spin[1]),
                gain * (z[0] * spin[1] + z[1] * spin[0]),
            ];
        }
        px.extend(across.iter().zip(carrier).map(|((i, f), c)| {
            let (a, b) = (row[*i], row[*i + 1]);
            let re = a[0] + (b[0] - a[0]) * f;
            let im = a[1] + (b[1] - a[1]) * f;
            let v = mid + re * c[0] - im * c[1];
            lut[v.clamp(0.0, top) as usize]
        }));
    }
    ColorImage::new([w, h], px)
}

fn level_image(p: &Plane, db: &[f32], s: &Sheen, range: f32, lut: &[Color32]) -> ColorImage {
    let ([nu, nv], [w, h]) = (p.n, s.size);
    let across: Vec<(usize, f32)> = (0..w).map(|i| between(i, w, nu)).collect();
    let top = (LUT - 1) as f32;
    let gain = top / range;
    let mut row = vec![0.0f32; nu];
    let mut px = Vec::with_capacity(w * h);
    for j in 0..h {
        let (k, f) = between(j, h, nv);
        let (a, b) = (&db[k * nu..(k + 1) * nu], &db[(k + 1) * nu..(k + 2) * nu]);
        for ((r, a), b) in row.iter_mut().zip(a).zip(b) {
            *r = top + gain * (a + (b - a) * f);
        }
        px.extend(across.iter().map(|(i, f)| {
            let v = row[*i] + (row[*i + 1] - row[*i]) * f;
            lut[v.clamp(0.0, top) as usize]
        }));
    }
    ColorImage::new([w, h], px)
}

#[cfg(test)]
mod tests {
    use super::super::sum::Kernel;
    use super::*;
    use crate::setup::Config;
    use sonic_core::{Beam, Law};

    /// Pixels equal the core model.
    #[test]
    fn slices_match_direct_evaluation() {
        let cfg = Config {
            law: Law::Vortex {
                at: [0.01, 0.005, 0.1],
                charge: 1,
            },
            ..Config::default()
        };
        let wave = cfg.medium.wavelength(cfg.spec.freq_hz);
        let k = std::f64::consts::TAU / wave;
        let drive = cfg.law.drive(&cfg.spec.positions(), k);
        let beam = Beam::new(&cfg.spec, &cfg.medium, &drive);
        let kernel = Kernel::new(&beam);
        let b = Bounds::new(&cfg, wave);
        let mut s = Slices::default();
        let lay = |d| layout(&b, [true; 3], 2e-3, 64, d);
        s.data.update(1, 1, &kernel, lay, 0);
        while !s.data.is_fine() {
            s.data.update(1, 1, &kernel, lay, 4_000_000);
        }
        let peak = beam.pressure([0.018, 0.005, 0.1]).norm();
        s.touch(peak as f32);
        s.fit(1, wave as f32, false, 1.0);
        // identity map: value is the index
        let ramp: Vec<Color32> = (0..LUT)
            .map(|i| Color32::from_rgba_premultiplied((i >> 8) as u8, i as u8, 0, 0))
            .collect();
        let value = |c: Color32| {
            let i = (c.r() as f32) * 256.0 + c.g() as f32;
            OVER * (2.0 * i / (LUT - 1) as f32 - 1.0)
        };
        let phase = 0.7f32;
        let (sin, cos) = phase.sin_cos();
        let (set, field) = s.data.shown().unwrap();
        for p in set.iter().flatten() {
            let sheen = &s.sheen[p.normal];
            let spin = [cos / s.peak, sin / s.peak];
            let img = wave_image(p, &field.val[p.start..], sheen, spin, &ramp);
            let [w, h] = sheen.size;
            for (fu, fv) in [(0.5, 0.6), (0.62, 0.55), (0.3, 0.8), (0.4, 0.45)] {
                let (i, j) = ((fu * w as f32) as usize, (fv * h as f32) as usize);
                let at = p.point((i as f32 + 0.5) / w as f32, (j as f32 + 0.5) / h as f32);
                let want = beam.pressure(at.map(|x| x as f64))
                    * sonic_core::C64::from_polar(1.0 / peak, phase as f64);
                let got = value(img.pixels[j * w + i]) as f64;
                assert!(
                    (got - want.re).abs() < 0.02,
                    "normal {} at {at:?}: {got} vs {}",
                    p.normal,
                    want.re
                );
            }
        }
    }

    #[test]
    fn layouts_respect_budgets() {
        let cfg = Config::default();
        let b = Bounds::new(&cfg, 8.6e-3);
        for (els, d, most) in [
            (64, Detail::Live, 19_000),
            (400, Detail::Live, 9_000),
            (64, Detail::Moving, 6_500),
            (400, Detail::Still, 36_000),
        ] {
            let (set, pts) = layout(&b, [true; 3], 2e-3, els, d);
            assert!(pts.len() < most, "{els} {d:?}: {}", pts.len());
            let sum: usize = set.iter().flatten().map(|p| p.n[0] * p.n[1]).sum();
            assert_eq!(sum, pts.len());
        }
        let (_, pts) = layout(&b, [false, true, false], 2e-3, 64, Detail::Live);
        assert!(!pts.is_empty());
    }
}
