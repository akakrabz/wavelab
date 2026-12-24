//! The array and its beam in 3-D.

mod board;
mod bounds;
mod fronts;
mod iso;
mod path;
mod slices;
mod stage;
mod sum;

use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Shape, Slider, Ui};
use lab_ui::render::{backdrop, Fog, Scheme};
use lab_ui::scene3d::{
    colour_bar, gizmo, v3, Camera, CameraPreset, ColourBar, Light, Projection, Shadow, ShadowMap,
};
use lab_ui::theme::mix;
use lab_ui::{fmt, Palette};
use sonic_core::{spl_db, Law, Medium};

use super::{num, on, View, ViewCtx};
use bounds::Bounds;
use fronts::Fronts;
use iso::{Iso, Skin};
use path::Track;
pub use slices::Quantity;
use slices::{Slices, Tone};
use stage::Stage;
use sum::Kernel;

/// Evaluations per frame while refining.
const QUOTA: usize = 450_000;

/// Camera distance over box radius.
const FAR: f32 = 3.05;

/// Everything the user can switch.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// Planes by normal: x, y, z.
    pub planes: [bool; 3],
    pub quantity: Quantity,
    pub opacity: f32,
    pub range_db: f32,
    /// −3, −6 and −12 dB surfaces.
    pub levels: [bool; 3],
    /// One more level, dB below peak.
    pub custom: Option<f32>,
    pub surface: f32,
    /// Surfaces coloured by phase, not level.
    pub by_phase: bool,
    pub fronts: bool,
    /// Periods between drawn wavefronts.
    pub gap: f32,
    pub path: bool,
    pub bead: bool,
    pub board: bool,
    pub frame: bool,
    /// Target cross or beam axis.
    pub aim: bool,
    /// Colour key of the drive phase.
    pub keys: bool,
    /// Pressure scale re peak, not absolute.
    pub relative: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            planes: [true; 3],
            quantity: Quantity::Wave,
            opacity: 0.85,
            range_db: 40.0,
            levels: [false, true, true],
            custom: None,
            surface: 0.8,
            by_phase: false,
            fronts: false,
            gap: 6.0,
            path: true,
            bead: true,
            board: true,
            frame: true,
            aim: true,
            keys: true,
            relative: false,
        }
    }
}

const LEVELS: [f32; 3] = [-3.0, -6.0, -12.0];

#[derive(Default)]
pub struct SpaceView {
    pub look: Look,
    camera: Option<Camera>,
    /// Yaw and pitch wanted at the start.
    pose: Option<(f32, f32)>,
    /// Closer than the whole box; 0 unset.
    zoom: f32,
    stage: Option<Stage>,
    bounds: Option<Bounds>,
    kernel: Kernel,
    /// Generations the kernel was made for.
    made: Option<(u64, u64)>,
    /// Counts changes of box and medium.
    geo: u64,
    slices: Slices,
    iso: Iso,
    track: Track,
    /// Levels on show.
    drawn: Vec<(f32, Color32)>,
    /// Surfaces cut cleanly at the walls.
    section: bool,
    cycle: Vec<Color32>,
    /// Palette the cycle was made for.
    toned: Option<u64>,
    shadow: ShadowMap,
}

/// Pressure as the medium's users say it.
fn loud(pa: f64, medium: &Medium) -> String {
    if matches!(medium, Medium::Air { .. }) {
        format!("{} dB SPL", fmt::fixed(spl_db(pa), 1))
    } else {
        pascal(pa)
    }
}

/// Three digits and a prefix.
fn pascal(pa: f64) -> String {
    fmt::si_digits(pa, "Pa", 3)
}

fn level_colour(db: f32, pal: &Palette) -> Color32 {
    // near the peak, half, below
    let rank = if db >= -4.5 {
        0
    } else if db >= -9.0 {
        1
    } else {
        2
    };
    if pal.look.look.scheme() != Scheme::Theme {
        return pal.level([1.0, 0.72, 0.42][rank]);
    }
    let c: [[u8; 3]; 3] = if pal.dark {
        [[255, 226, 110], [64, 214, 178], [128, 122, 250]]
    } else {
        [[214, 140, 0], [0, 146, 116], [112, 100, 214]]
    };
    let c = c[rank];
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Whole decibels stay whole.
fn level_name(db: f32) -> String {
    let whole = (db - db.round()).abs() < 0.05;
    fmt::fixed(db as f64, usize::from(!whole))
}

/// "−6, −12 dB"
fn level_names(levels: &[(f32, Color32)]) -> String {
    let list: Vec<String> = levels.iter().map(|l| level_name(l.0)).collect();
    format!("{} dB", list.join(", "))
}

impl SpaceView {
    /// Geometry count with the plane choice.
    fn slice_geo(&self) -> u64 {
        let bits = self.look.planes.iter();
        bits.fold(self.geo, |g, on| g << 1 | u64::from(*on))
    }

    fn levels(&self, pal: &Palette) -> Vec<(f32, Color32)> {
        let mut out: Vec<(f32, Color32)> = LEVELS
            .iter()
            .zip(self.look.levels)
            .filter(|(_, on)| *on)
            .map(|(db, _)| (*db, level_colour(*db, pal)))
            .collect();
        if let Some(db) = self.look.custom {
            let c = if pal.dark {
                Color32::from_rgb(240, 140, 200)
            } else {
                Color32::from_rgb(190, 60, 130)
            };
            out.push((db, pal.tint(c)));
        }
        out
    }

    /// Sums, surfaces and scan path.
    fn solve(&mut self, ctx: &ViewCtx) {
        let beam = &ctx.solved.beam;
        let wave = ctx.solved.wavelength;
        let made = (ctx.geometry_gen, ctx.drive_gen);
        let b = Bounds::new(ctx.cfg, wave);
        let fresh = self.made.is_none_or(|m| m.0 != made.0);
        if fresh {
            self.kernel = Kernel::new(beam);
        } else if self.made != Some(made) {
            self.kernel.set_weights(&beam.weights);
        }
        self.made = Some(made);
        if fresh || self.bounds != Some(b) {
            self.geo += 1;
            self.fit_camera(&b, ctx.pal.look.quiet);
            self.bounds = Some(b);
        }
        let els = &beam.elements;
        let detail = ctx.pal.look.detail;
        let floor = (0.5 * ctx.cfg.spec.radius).max(0.25 * wave);
        let quota = if ctx.interacting { QUOTA / 3 } else { QUOTA };
        let on = self.look.planes;
        let new_volume = self.iso.data.update(
            self.geo,
            ctx.drive_gen,
            &self.kernel,
            |d| iso::layout(&b, els, wave, detail, d),
            quota,
        );
        // one refinement at a time
        let quota = if self.iso.data.busy() { 0 } else { quota };
        let slice_geo = self.slice_geo();
        let new_slices = self.slices.data.update(
            slice_geo,
            ctx.drive_gen,
            &self.kernel,
            |d| slices::layout(&b, on, floor, els.len(), d),
            quota,
        );
        if new_volume {
            let near = b.aimed.then(|| ctx.solved.law.target()).flatten();
            self.iso
                .find_peak(&self.kernel, near, ctx.solved.law.is_trap());
        }
        if new_volume || new_slices {
            self.slices.touch(self.iso.peak);
        }
        let levels = self.levels(&ctx.pal);
        // a fixed sun shows ragged ends: cut them
        let section = !ctx.pal.look.sun.follow;
        if new_volume || levels != self.drawn || section != self.section {
            self.iso.extract(&levels, section, detail);
            self.drawn = levels;
            self.section = section;
        }
        let near = iso::periods(els, b.cut, wave).map(|p| (0.8 * p) as f32);
        self.track
            .update(ctx.cfg, &b, els, &self.kernel, near, ctx.interacting);
        if self.toned != Some(ctx.pal.key()) {
            self.toned = Some(ctx.pal.key());
            self.cycle = board::cycle(ctx.pal.dark);
        }
    }

    /// Whole box in view, zoom kept.
    fn fit_camera(&mut self, b: &Bounds, quiet: bool) {
        let (mut mid, r) = b.ball();
        // captions cover the top
        mid.z -= if quiet { 0.03 } else { 0.07 } * r;
        let far = if quiet { 1.06 * FAR } else { FAR } * r;
        match (&mut self.camera, self.bounds) {
            (Some(cam), Some(old)) => {
                let (_, was) = old.ball();
                if (was - r).abs() < 1e-3 * r && old.unit == b.unit {
                    return;
                }
                let k = r / was;
                let (t, d) = (cam.target * k, cam.distance * k);
                let (yaw, pitch, projection) = (cam.yaw, cam.pitch, cam.projection);
                cam.look(CameraPreset::Iso);
                let mut new = Camera::new(mid, cam.yaw, cam.pitch, far);
                new.set_viewport(cam.viewport());
                (new.target, new.distance) = (t, d);
                (new.yaw, new.pitch, new.projection) = (yaw, pitch, projection);
                *cam = new;
            }
            _ => {
                let (yaw, pitch) = self.pose.take().unwrap_or((-0.72, 0.36));
                let zoom = if self.zoom > 0.0 { self.zoom } else { 1.0 };
                self.camera = Some(Camera::new(mid, yaw, pitch, far / zoom));
            }
        }
    }

    fn fill(&mut self, ctx: &ViewCtx, stage: &mut Stage, b: &Bounds) {
        let (pal, look, solved) = (&ctx.pal, &self.look, ctx.solved);
        let els = &solved.beam.elements;
        if look.frame {
            b.draw(stage, pal);
        }
        let board = self.board(ctx);
        if look.board {
            board.draw(stage, b, pal);
        }
        if pal.look.floor {
            ground(stage, b, board.ground(b), pal);
        }
        self.slices.outline(stage, b, pal);
        let skin = Skin {
            opacity: look.surface,
            cycle: look.by_phase.then_some(self.cycle.as_slice()),
            pal,
            ring: ring_step(solved.wavelength, b.top),
        };
        self.iso.draw(stage, b, &skin);
        if look.fronts {
            Fronts {
                law: &solved.law,
                els,
                amp: &solved.drive.amp,
                phase: &solved.drive.phase,
                wave: solved.wavelength,
                turns: ctx.t,
                gap: look.gap as f64,
            }
            .draw(stage, b, pal);
        }
        if look.path {
            self.track.draw(stage, b, ctx.cfg, ctx.scan_phase, pal);
        }
        if solved.law != Law::Flat {
            let at = b.spot(ctx.cfg, ctx.scan_phase);
            if look.bead && solved.law.is_trap() {
                let c = if pal.dark {
                    Color32::from_rgb(236, 238, 244)
                } else {
                    Color32::from_rgb(120, 126, 140)
                };
                let light = Light::new(stage.camera(), &pal.look.sun);
                let r = b.scale(0.18 * solved.wavelength);
                path::bead(stage, b.world(at), r, pal.tint(c), &light);
            }
            if !look.aim {
                return;
            }
            let far = |p| fmt::metres(sonic_core::norm(p));
            let name = match solved.law {
                Law::Steer { .. } => "beam axis".to_owned(),
                Law::TwoFoci { .. } => format!("A {}", far(at)),
                _ => far(at),
            };
            path::target(stage, b, at, name, pal);
            if let Law::TwoFoci { b: other, .. } = solved.law {
                path::target(stage, b, other, format!("B {}", far(other)), pal);
            }
        }
    }

    /// Shadow on the ground, seen from above.
    fn show_shadow(
        &mut self,
        ui: &Ui,
        painter: &egui::Painter,
        ctx: &ViewCtx,
        b: &Bounds,
        stage: &Stage,
    ) {
        let bits = |x: f32| x.to_bits() as u64;
        let looks = bits(self.look.surface) << 1 | u64::from(self.look.board);
        let key = [
            ctx.geometry_gen,
            self.iso.version,
            ctx.pal.look.sun_key(),
            ctx.pal.key(),
            looks,
        ];
        let key = key.iter().fold(self.geo, |k, x| {
            (k ^ x).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
        });
        let ink = if ctx.pal.dark {
            Color32::BLACK
        } else {
            mix(ctx.pal.ink, Color32::from_rgb(40, 50, 90), 0.5)
        };
        let mut map = std::mem::take(&mut self.shadow);
        map.update(ui, key, ink, || self.cast(ctx, b));
        if let Some((tex, q)) = map.quad() {
            // from below the ground hides it
            if stage.camera().eye().z > q[0].z {
                let at = |u: f32, v: f32| {
                    let p = q[0].lerp(q[1], u).lerp(q[3].lerp(q[2], u), v);
                    (p, [u, v])
                };
                if let Some(m) = stage.sheet_part(tex, [24, 24], at) {
                    painter.add(Shape::mesh(m));
                }
            }
        }
        self.shadow = map;
    }

    fn board<'a>(&'a self, ctx: &'a ViewCtx) -> board::Board<'a> {
        let solved = ctx.solved;
        board::Board {
            els: &solved.beam.elements,
            radius: ctx.cfg.spec.radius,
            phase: &solved.drive.phase,
            amp: &solved.drive.amp,
            turns: ctx.t,
            cycle: &self.cycle,
        }
    }

    /// Board and surfaces on the ground.
    fn cast(&self, ctx: &ViewCtx, b: &Bounds) -> Option<Shadow> {
        let look = &ctx.pal.look;
        let board = self.board(ctx);
        let on = self.look.board;
        let (_, r) = b.ball();
        let slab = on.then(|| board.corners(b)).into_iter().flatten();
        let shells = self.iso.points().map(|p| b.world(p.map(|x| x as f64)));
        let mut s = Shadow::new(
            look.sun.dir(),
            board.ground(b),
            slab.chain(shells),
            0.12 * r,
            3.0 * r,
        )?;
        if on {
            board.cast(&mut s, b);
            s.done(look.shadow, 0.006 * r);
        }
        // sound is no solid: a lighter shade
        self.iso.cast(&mut s, b);
        s.done(0.55 * look.shadow * self.look.surface, 0.025 * r);
        Some(s)
    }

    fn tone(&self) -> Tone {
        Tone {
            quantity: self.look.quantity,
            opacity: self.look.opacity,
            range_db: self.look.range_db,
        }
    }

    fn any_plane(&self) -> bool {
        self.look.planes.iter().any(|p| *p)
    }

    fn captions(&self, ctx: &ViewCtx) -> [String; 3] {
        let mut what = Vec::new();
        let planes: Vec<&str> = [(1, "x–z"), (0, "y–z"), (2, "x–y")]
            .iter()
            .filter(|(i, _)| self.look.planes[*i])
            .map(|p| p.1)
            .collect();
        if !planes.is_empty() {
            let q = match self.slices.shown_quantity(&self.tone()) {
                Quantity::Wave => "p(t)",
                Quantity::Level => "|p|, dB",
            };
            what.push(format!("{q} on {}", planes.join(", ")));
        }
        if !self.drawn.is_empty() {
            what.push(format!("|p| surfaces at {}", level_names(&self.drawn)));
        }
        if self.look.fronts {
            what.push("element wavefronts".into());
        }
        let first = what.join("  ·  ");
        let wave = ctx.solved.wavelength;
        let second = format!(
            "{} elements  ·  {}  ·  λ = {}",
            ctx.cfg.spec.layout.len(),
            fmt::si(ctx.cfg.spec.freq_hz, "Hz"),
            fmt::metres(wave)
        );
        let mut third =
            "linear piston sum, as in Beam  ·  1 wave period per clock second".to_owned();
        if bounds::scanned(ctx.cfg) {
            third += "  ·  settled field at each scan step";
        }
        if self.look.bead && ctx.solved.law.is_trap() {
            third += "  ·  bead: marker only, no force computed";
        }
        let coarse = self.look.quantity == Quantity::Wave
            && self.slices.shown_quantity(&self.tone()) == Quantity::Level;
        if coarse && self.any_plane() {
            third += "  ·  waves finer than pixels: amplitude shown";
        }
        [first, second, third]
    }

    fn overlays(&self, painter: &egui::Painter, rect: Rect, ctx: &ViewCtx) {
        let pal = &ctx.pal;
        let room = (rect.width() - 120.0).max(160.0);
        let mut at = rect.left_top() + vec2(10.0, 8.0);
        let fonts = [
            (FontId::proportional(13.0), pal.ink),
            (FontId::monospace(11.0), pal.weak),
            (FontId::proportional(11.0), pal.weak),
        ];
        let quiet = pal.look.quiet;
        for (text, (font, color)) in self.captions(ctx).into_iter().zip(fonts) {
            if text.is_empty() || quiet {
                continue;
            }
            let g = painter.layout(text, font, color, room);
            let h = g.size().y;
            painter.galley(at, g, color);
            at.y += h + 3.0;
        }
        at.y += 3.0;
        for (db, color) in &self.drawn {
            let r = Rect::from_min_size(at + vec2(0.0, 2.0), vec2(10.0, 10.0));
            painter.rect_filled(r, 2.0, *color);
            painter.text(
                at + vec2(16.0, 0.0),
                Align2::LEFT_TOP,
                format!("{} dB", level_name(*db)),
                FontId::proportional(11.0),
                pal.weak,
            );
            at.y += 15.0;
        }
        if !quiet {
            hint(painter, rect, pal);
        }
        if let Some(cam) = self.camera.as_ref().filter(|_| !quiet) {
            let c = rect.right_bottom() + vec2(-46.0, -46.0);
            gizmo(painter, cam, c, 28.0, pal.dark, pal.gizmo_plate());
        }
        let bars = self.bars(ctx);
        let n = bars.len().max(1) as f32;
        let room = (rect.height() - 130.0).max(120.0);
        let tall = ((room - (n - 1.0) * 40.0) / n).clamp(44.0, 170.0);
        for (i, bar) in bars.iter().enumerate() {
            let top = rect.top() + 30.0 + i as f32 * (tall + 40.0);
            let r = Rect::from_min_size(pos2(rect.right() - 24.0, top), vec2(10.0, tall));
            colour_bar(painter, r, bar, pal.ink, pal.weak);
        }
    }

    fn bars(&self, ctx: &ViewCtx) -> Vec<ColourBar> {
        let mut out = Vec::new();
        let peak = self.iso.peak as f64;
        let air = matches!(ctx.cfg.medium, Medium::Air { .. });
        let tone = self.tone();
        if self.any_plane() {
            let range = tone.range_db as f64;
            let (hi, lo) = match self.slices.shown_quantity(&tone) {
                Quantity::Wave if self.look.relative => ("1".into(), String::new()),
                Quantity::Level if self.look.relative => ("0 dB".into(), format!("−{range:.0} dB")),
                Quantity::Wave => (pascal(peak), String::new()),
                Quantity::Level if air => (
                    format!("{} dB", fmt::fixed(spl_db(peak), 0)),
                    format!("{} dB", fmt::fixed(spl_db(peak) - range, 0)),
                ),
                Quantity::Level => (pascal(peak), format!("−{range:.0} dB")),
            };
            out.push(self.slices.colour_bar(&tone, &hi, &lo, ctx.pal.bg));
        }
        if self.look.keys && (self.look.board || self.look.by_phase) {
            out.push(ColourBar {
                title: "drive phase".into(),
                lo: "0°".into(),
                hi: "360°".into(),
                mid: Some("180°".into()),
                stops: self.cycle.iter().step_by(5).copied().collect(),
            });
        }
        if self.look.path && !self.track.is_empty() {
            let (lo, hi) = self.track.scale();
            let text = |p: f32| {
                if air {
                    format!("{} dB", fmt::fixed(spl_db(p as f64), 1))
                } else {
                    pascal(p as f64)
                }
            };
            out.push(ColourBar {
                title: if ctx.cfg.law.target().is_some() {
                    "at target".into()
                } else {
                    "on beam axis".into()
                },
                lo: text(lo),
                hi: text(hi),
                mid: None,
                stops: (0..17).map(|i| ctx.pal.level(i as f32 / 16.0)).collect(),
            });
        }
        out
    }
}

/// Mouse help in the lower left corner.
fn hint(painter: &egui::Painter, rect: Rect, pal: &Palette) {
    let hint = if rect.width() > 560.0 {
        "drag: rotate  ·  right-drag or shift-drag: pan  ·  scroll: zoom  ·  double-click: reset"
    } else {
        "drag rotate · right-drag pan · scroll zoom"
    };
    let g = painter.layout_no_wrap(hint.into(), FontId::proportional(11.0), pal.weak);
    let p = rect.left_bottom() + vec2(10.0, -8.0 - g.size().y);
    let back = Rect::from_min_size(p, g.size()).expand2(vec2(6.0, 3.0));
    painter.rect_filled(back, 4.0, Palette::fade(pal.bg, 0.8));
    painter.galley(p, g, pal.weak);
}

/// Whole wavelengths between height rings.
///
/// About 24 rings at most.
fn ring_step(wave: f64, top: f64) -> f64 {
    wave * (top / wave / 24.0).ceil().max(1.0)
}

/// Grid on the ground, fading outward.
fn ground(stage: &mut Stage, b: &Bounds, z: f32, pal: &Palette) {
    let step = b.step;
    let n = 8;
    let far = n as f32 * step;
    let color = Palette::fade(pal.frame, 0.5);
    let shade = |x: f32, y: f32| {
        let r = x.hypot(y) / far;
        Palette::fade(color, (1.0 - r * r).max(0.0))
    };
    for i in -n..=n {
        let a = i as f32 * step;
        for j in -n..n {
            let (s, t) = (j as f32 * step, (j + 1) as f32 * step);
            let c = shade(a, s + 0.5 * step);
            if c.a() > 2 {
                stage.floor.line(v3(a, s, z), v3(a, t, z), 0.8, c);
                stage.floor.line(v3(s, a, z), v3(t, a, z), 0.8, c);
            }
        }
    }
}

impl View for SpaceView {
    fn title(&self) -> &'static str {
        "3-D"
    }

    fn about(&self) -> &'static str {
        "Array, slices and focus in space"
    }

    fn controls(&mut self, ui: &mut Ui, ctx: &ViewCtx) {
        ui.horizontal_wrapped(|ui| {
            ui.weak("camera");
            let Some(cam) = &mut self.camera else {
                return;
            };
            for p in CameraPreset::ALL {
                if ui.button(p.name()).clicked() {
                    cam.reset();
                    cam.look(p);
                }
            }
            if let Some(b) = &self.bounds {
                let near = ui.button("Focus").on_hover_text("Close-up of the target");
                if near.clicked() {
                    cam.target = b.world(b.cut);
                    cam.distance = 0.4 * FAR * b.ball().1;
                }
            }
            let mut flat = cam.projection == Projection::Orthographic;
            if ui.checkbox(&mut flat, "no perspective").changed() {
                cam.projection = if flat {
                    Projection::Orthographic
                } else {
                    Projection::Perspective
                };
            }
        });
        let look = &mut self.look;
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.weak("slices");
            for (i, name) in [(1, "x–z"), (0, "y–z"), (2, "x–y")] {
                ui.toggle_value(&mut look.planes[i], name);
            }
        });
        if look.planes.iter().any(|p| *p) {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut look.quantity, Quantity::Wave, "p(t), animated");
                ui.selectable_value(&mut look.quantity, Quantity::Level, "|p| in dB");
            });
            if look.quantity == Quantity::Level {
                ui.add(Slider::new(&mut look.range_db, 15.0..=70.0).text("range, dB"));
            }
            ui.add(Slider::new(&mut look.opacity, 0.1..=1.0).text("slice opacity"));
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.weak("|p| surfaces");
            for (on, db) in look.levels.iter_mut().zip(LEVELS) {
                ui.toggle_value(on, format!("−{:.0} dB", -db));
            }
            let mut own = look.custom.is_some();
            if ui.toggle_value(&mut own, "level…").changed() {
                look.custom = own.then_some(-9.0);
            }
        });
        if let Some(db) = &mut look.custom {
            ui.add(Slider::new(db, -30.0..=-0.5).text("dB re peak"));
        }
        if look.custom.is_some() || look.levels.iter().any(|l| *l) {
            ui.add(Slider::new(&mut look.surface, 0.1..=1.0).text("surface opacity"));
            ui.checkbox(&mut look.by_phase, "Colour surfaces by phase")
                .on_hover_text("Phase left after a spherical wave from the array centre");
        }
        ui.separator();
        ui.checkbox(&mut look.fronts, "Element wavefronts")
            .on_hover_text("One crest per element, with its true delay");
        if look.fronts {
            ui.add(Slider::new(&mut look.gap, 1.0..=20.0).text("every … periods"));
        }
        if bounds::scanned(ctx.cfg) {
            ui.checkbox(&mut look.path, "Scan path and trail");
        }
        if ctx.solved.law.is_trap() {
            ui.checkbox(&mut look.bead, "Bead at the target")
                .on_hover_text("Marker only: no force is computed here");
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut look.board, "Array");
            ui.checkbox(&mut look.frame, "Box");
            ui.checkbox(&mut look.aim, "Aim");
            ui.checkbox(&mut look.keys, "Phase key");
            ui.checkbox(&mut look.relative, "Scale re peak");
        });
    }

    fn show(&mut self, ui: &mut Ui, ctx: &ViewCtx) {
        let rect = ui.available_rect_before_wrap();
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        self.solve(ctx);
        let (Some(b), Some(cam)) = (self.bounds, &mut self.camera) else {
            return;
        };
        cam.set_viewport(rect);
        if cam.interact(&resp, ui) || self.iso.data.busy() || self.slices.data.busy() {
            ui.ctx().request_repaint();
        }
        let mut view = *cam;
        // tall windows: step back to fit
        let narrow = rect.height() / rect.width().max(1.0);
        view.distance *= narrow.clamp(1.0, 3.0);
        let quick = !self.slices.data.is_fine();
        let tone = self.tone();
        let slice_geo = self.slice_geo();
        self.slices.paint(
            ui,
            slice_geo,
            ctx.solved.wavelength as f32,
            quick,
            &tone,
            ctx.t,
            &ctx.pal,
        );
        let mut stage = self.stage.take().unwrap_or_else(|| Stage::new(view));
        let fog = Fog::new(&ctx.pal, view.distance, b.ball().1);
        stage.clear(view, b.world(b.cut), fog);
        self.fill(ctx, &mut stage, &b);
        let sheets = self.slices.sheets(&stage, &b);
        let painter = ui.painter_at(rect);
        let own = if ctx.pal.dark {
            [Color32::from_rgb(27, 32, 46), Color32::from_rgb(9, 10, 15)]
        } else {
            [
                Color32::from_rgb(252, 252, 250),
                Color32::from_rgb(226, 231, 238),
            ]
        };
        backdrop(&painter, rect, &ctx.pal, own);
        if ctx.pal.look.casts() {
            self.show_shadow(ui, &painter, ctx, &b, &stage);
        }
        stage.paint(&painter, sheets);
        self.overlays(&painter, rect, ctx);
        self.stage = Some(stage);
    }

    fn readout(&self, ctx: &ViewCtx) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let medium = &ctx.cfg.medium;
        let peak = self.iso.peak as f64;
        if peak > 0.0 {
            out.push(("0 dB (peak)".into(), loud(peak, medium)));
            if matches!(medium, Medium::Air { .. }) {
                out.push(("Peak pressure".into(), pascal(peak)));
            }
            let at = self
                .iso
                .peak_at
                .map(|x| fmt::fixed(x as f64 * 1e3, if x.abs() < 0.01 { 2 } else { 1 }));
            out.push(("Peak at x, y, z".into(), format!("{} mm", at.join(", "))));
        }
        if !self.track.is_empty() {
            let (lo, hi) = self.track.range();
            let text = |p: f32| loud(p as f64, medium);
            let span = 20.0 * (hi as f64 / (lo as f64).max(1e-30)).log10();
            out.push(("Best in scan".into(), text(hi)));
            out.push((
                "Worst in scan".into(),
                format!("{} dB", fmt::fixed(-span, 1)),
            ));
        }
        let state = |fine: bool| if fine { "" } else { ", coarse" };
        if let (true, Some(p), Some((_, f))) = (
            self.any_plane(),
            self.slices.pixels(),
            self.slices.data.shown(),
        ) {
            let k = f.pts.len() as f64 / 1e3;
            out.push(("Slice maps".into(), format!("up to {}×{} px", p[0], p[1])));
            out.push((
                "Slice samples".into(),
                format!("{k:.1}k{}", state(self.slices.data.is_fine())),
            ));
        }
        if let (false, Some((v, _))) = (self.drawn.is_empty(), self.iso.data.shown()) {
            let n = v.n;
            out.push((
                "Volume grid".into(),
                format!(
                    "{}×{}×{}{}",
                    n[0],
                    n[1],
                    n[2],
                    state(self.iso.data.is_fine())
                ),
            ));
            let list = level_names(&self.drawn);
            out.push(("Surfaces".into(), format!("{list} re peak")));
            out.push(("Surface patches".into(), self.iso.quads().to_string()));
        }
        out
    }

    fn set(&mut self, key: &str, value: &str) {
        let look = &mut self.look;
        match (key, num(value), on(value)) {
            ("slices", ..) => {
                look.planes = [("yz", 0), ("xz", 1), ("xy", 2)].map(|(n, _)| value.contains(n));
            }
            ("show", ..) => match value {
                "wave" => look.quantity = Quantity::Wave,
                "db" => look.quantity = Quantity::Level,
                _ => {}
            },
            ("levels", ..) => {
                let list = || value.split('+');
                look.levels = ["3", "6", "12"].map(|l| list().any(|v| v == l));
                look.custom = list()
                    .filter_map(num)
                    .find(|v| *v > 0.0 && ![3.0, 6.0, 12.0].contains(v))
                    .map(|v| -v as f32);
            }
            ("range", Some(v), _) => look.range_db = v.clamp(15.0, 70.0) as f32,
            ("opacity", Some(v), _) => look.opacity = v.clamp(0.0, 1.0) as f32,
            ("surface", Some(v), _) => look.surface = v.clamp(0.0, 1.0) as f32,
            ("phase", _, Some(v)) => look.by_phase = v,
            ("fronts", _, Some(v)) => look.fronts = v,
            ("path", _, Some(v)) => look.path = v,
            ("board", _, Some(v)) => look.board = v,
            ("frame", _, Some(v)) => look.frame = v,
            ("aim", _, Some(v)) => look.aim = v,
            ("keys", _, Some(v)) => look.keys = v,
            ("bar", ..) => look.relative = value == "rel",
            ("cam", ..) => {
                if let Some((a, b)) = value.split_once(',') {
                    if let (Some(a), Some(b)) = (num(a), num(b)) {
                        self.pose = Some((a.to_radians() as f32, b.to_radians() as f32));
                    }
                }
            }
            ("zoom", Some(v), _) => self.zoom = v.clamp(0.2, 10.0) as f32,
            _ => {}
        }
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::{Config, Setup};
    use sonic_core::{ArraySpec, Layout, Scan};

    /// Draw some frames without a window.
    fn frames(cfg: Config, look: Look, n: usize) -> SpaceView {
        let mut setup = Setup::default();
        setup.cfg = cfg;
        let mut view = SpaceView {
            look,
            ..SpaceView::default()
        };
        let egui_ctx = egui::Context::default();
        for i in 0..n {
            setup.clock.t = 0.21 * i as f64;
            setup.solve();
            let ctx = ViewCtx {
                cfg: &setup.cfg,
                solved: setup.solved(),
                geometry_gen: setup.geometry_gen,
                drive_gen: setup.drive_gen,
                t: setup.clock.t,
                playing: true,
                scan_phase: setup.scan_phase(),
                pal: Palette::new(true),
                interacting: false,
            };
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(700.0, 500.0))),
                ..Default::default()
            };
            let mut out = egui_ctx.run_ui(input, |ui| {
                view.controls(ui, &ctx);
                view.show(ui, &ctx);
            });
            assert!(!view.readout(&ctx).is_empty());
            let shapes = std::mem::take(&mut out.shapes);
            out.drop_without_applying_deltas();
            let prims = egui_ctx.tessellate(shapes, 1.0);
            for p in prims {
                if let egui::epaint::Primitive::Mesh(m) = p.primitive {
                    assert!(m.vertices.iter().all(|v| v.pos.is_finite()));
                }
            }
        }
        view
    }

    #[test]
    fn every_law_scan_and_size_draws() {
        let at = [0.01, 0.0, 0.08];
        let laws = [
            Law::Flat,
            Law::Steer {
                theta: 1.4,
                phi: -2.0,
            },
            Law::Focus { at },
            Law::Twin { at },
            Law::Vortex { at, charge: -2 },
            Law::Bottle { at },
            Law::TwoFoci {
                a: at,
                b: [-0.01, 0.0, 0.08],
            },
        ];
        let scans = [
            Scan::Off,
            Scan::Sector { half_angle: 0.6 },
            Scan::Circle { radius: 0.02 },
            Scan::Raster {
                width: 0.03,
                height: 0.03,
                lines: 3,
            },
        ];
        let layouts = [
            Layout::Grid { nx: 3, ny: 4 },
            Layout::Line { n: 1 },
            Layout::Spiral { n: 20 },
            Layout::Hex { rings: 1 },
        ];
        let look = Look {
            fronts: true,
            levels: [true; 3],
            custom: Some(-20.0),
            by_phase: true,
            ..Look::default()
        };
        for (i, law) in laws.into_iter().enumerate() {
            for (j, scan) in scans.into_iter().enumerate() {
                let cfg = Config {
                    spec: ArraySpec {
                        layout: layouts[(i + j) % 4],
                        ..ArraySpec::default()
                    },
                    law,
                    scan,
                    dead: vec![0],
                    ..Config::default()
                };
                frames(cfg, look.clone(), 3);
            }
        }
        // short waves, wide pistons, metal
        let cfg = Config {
            spec: ArraySpec {
                freq_hz: 10.0e6,
                ..ArraySpec::default()
            },
            medium: Medium::Steel,
            ..Config::default()
        };
        frames(cfg, look, 2);
    }

    #[test]
    fn focus_is_the_zero_decibel_point() {
        let view = frames(Config::default(), Look::default(), 3);
        let mut setup = Setup::default();
        let beam = &setup.solve().beam;
        let top = beam.pressure([0.0, 0.0, 0.1]).norm();
        let peak = view.iso.peak as f64;
        assert!(peak >= 0.999 * top && peak < 1.1 * top, "{peak} {top}");
        let at = view.iso.peak_at;
        assert!(at[0].abs() < 1e-3 && at[2] > 0.06, "{at:?}");
        // −6 dB means half the peak
        let six = view.iso.shells.iter().find(|s| s.db == -6.0).unwrap();
        assert!(six.surface.quads.len() > 200);
        for p in six.surface.pos.iter().step_by(97) {
            let v = beam.pressure(p.map(|x| x as f64)).norm() / peak;
            assert!((v - 0.501).abs() < 0.05, "{v} at {p:?}");
        }
    }
}
