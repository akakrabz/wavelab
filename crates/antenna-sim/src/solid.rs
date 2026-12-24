//! 3-D pattern surface, painter only.

use egui::{pos2, vec2, Align2, Color32, FontId, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui};
use lab_ui::plot::arrow;
use lab_ui::render::plate;
use lab_ui::scene3d::{v3, zero_line, Light, Shadow};
use lab_ui::{fmt, Palette};
use rf_core::{Antenna, ArrayAxis, Symmetry};
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

use crate::state::{AntennaState, Scale, Solved};

type V3 = [f32; 3];

/// Ground under the pattern.
const GROUND: f32 = -1.12;

fn vec(a: V3) -> lab_ui::scene3d::V3 {
    v3(a[0], a[1], a[2])
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn scaled(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// Pattern sampled on a sphere grid.
///
/// The grid's pole is the array axis.
pub struct Surface {
    /// Rings from pole to pole.
    rings: usize,
    /// Points around each ring.
    around: usize,
    dir: Vec<V3>,
    /// Field relative to the maximum.
    level: Vec<f32>,
}

impl Surface {
    pub fn new(sol: &Solved) -> Self {
        let ant = &sol.ant;
        let arr = &ant.array;
        // evenly in angle, for round caps
        let mut polar: Vec<f64> = (0..=60).map(|k| PI * k as f64 / 60.0).collect();
        let pole_x = arr.n > 1 && arr.axis == ArrayAxis::X;
        if arr.n > 1 {
            // evenly in cos γ: same per lobe
            let lobes = arr.n as f64 * arr.kd() / PI;
            let extra = ((6.0 * lobes) as usize).clamp(24, 420);
            polar.extend((1..extra).map(|k| (1.0 - 2.0 * k as f64 / extra as f64).acos()));
            polar.sort_by(f64::total_cmp);
            polar.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        }
        let around = if ant.symmetry() == Symmetry::Sphere {
            36
        } else {
            48
        };
        let mut dir = Vec::with_capacity(polar.len() * around);
        let mut level = Vec::with_capacity(polar.len() * around);
        for a in &polar {
            for j in 0..around {
                let b = TAU * j as f64 / around as f64;
                let (s, c) = a.sin_cos();
                let v = if pole_x {
                    [c, s * b.cos(), s * b.sin()]
                } else {
                    [s * b.cos(), s * b.sin(), c]
                };
                dir.push([v[0] as f32, v[1] as f32, v[2] as f32]);
                level.push(sol.level_along(v) as f32);
            }
        }
        Self {
            rings: polar.len(),
            around,
            dir,
            level,
        }
    }
}

impl AntennaState {
    /// The surface grid, rebuilt on change.
    pub(crate) fn surface_for(&mut self, sol: &Solved) -> Rc<Surface> {
        match &self.surface {
            Some((ant, s)) if *ant == sol.ant => s.clone(),
            _ => {
                let s = Rc::new(Surface::new(sol));
                self.surface = Some((sol.ant, s.clone()));
                s
            }
        }
    }
}

/// Orthographic camera looking at the origin.
struct Camera {
    right: V3,
    up: V3,
    /// From the origin toward the eye.
    eye: V3,
    center: Pos2,
    /// Pixels per unit length.
    zoom: f32,
}

impl Camera {
    fn new(yaw: f32, pitch: f32, center: Pos2, zoom: f32) -> Self {
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        Self {
            right: [-sy, cy, 0.0],
            up: [-sp * cy, -sp * sy, cp],
            eye: [cp * cy, cp * sy, sp],
            center,
            zoom,
        }
    }

    fn project(&self, p: V3) -> Pos2 {
        self.center + vec2(dot(p, self.right), -dot(p, self.up)) * self.zoom
    }
}

/// Draw the surface; drags rotate it.
pub fn draw(ui: &mut Ui, st: &mut AntennaState, sol: &Solved, rect: Rect) {
    let pal = Palette::of(ui);
    let painter = ui.painter_at(rect);
    plate(&painter, rect, 2.0, &pal);
    let resp = ui
        .interact(rect, ui.scope_id().with("antenna_solid"), Sense::drag())
        .on_hover_cursor(egui::CursorIcon::Grab);
    if resp.dragged() {
        let d = resp.drag_delta();
        st.yaw -= 0.01 * d.x;
        st.pitch = (st.pitch + 0.01 * d.y).clamp(-1.5, 1.5);
    }
    let surf = st.surface_for(sol);
    let side = rect.width().min(rect.height());
    let center = rect.center() + vec2(0.0, 6.0);
    let cam = Camera::new(st.yaw, st.pitch, center, 0.36 * side);
    let (scale, floor) = (st.scale, st.floor_db);
    let map = move |v: f32| scale.map(v as f64, floor) as f32;

    // seen from below, no ground
    if cam.eye[2] > 0.05 {
        if pal.look.floor {
            ground(&painter, &cam, &pal);
        }
        if pal.look.casts() {
            shadow(ui, &painter, st, &surf, &cam, &map, &pal);
        }
    }
    painter.add(Shape::mesh(mesh(&surf, &cam, &map, &pal)));
    if pal.look.edges > 0.0 || pal.look.rings {
        ink(&painter, &surf, &cam, &map, &pal);
    }

    // radius of the surface along a direction
    let radius = |p: V3| -> f32 {
        let len = dot(p, p).sqrt().max(1e-9) as f64;
        map(sol.level_along(p.map(|v| v as f64 / len)) as f32)
    };
    // seen unless the surface is in front
    let seen = |p: V3| -> bool {
        (1..=48).all(|k| {
            let t = 0.03 * k as f32;
            let q = [
                p[0] + t * cam.eye[0],
                p[1] + t * cam.eye[1],
                p[2] + t * cam.eye[2],
            ];
            let len = dot(q, q).sqrt();
            len > 1.0 || len >= radius(q)
        })
    };
    let axes: [(V3, &str); 3] = [
        ([1.0, 0.0, 0.0], "x"),
        ([0.0, 1.0, 0.0], "y"),
        ([0.0, 0.0, 1.0], "z"),
    ];
    let (tail, tip, steps) = (-0.45f32, 1.24f32, 64);
    for (e, name) in axes {
        let at = |k: usize| scaled(e, tail + (tip - tail) * k as f32 / steps as f32);
        for k in 0..steps {
            let (a, b) = (at(k), at(k + 1));
            let mid = scaled([a[0] + b[0], a[1] + b[1], a[2] + b[2]], 0.5);
            // outside the surface and not hidden
            let r = dot(mid, mid).sqrt();
            if r >= radius(mid) && seen(mid) {
                let stroke = if tail + (tip - tail) * (k as f32 + 0.5) / steps as f32 > 0.0 {
                    Stroke::new(1.2, pal.frame)
                } else {
                    Stroke::new(1.0, pal.grid)
                };
                painter.line_segment([cam.project(a), cam.project(b)], stroke);
            }
        }
        let end = scaled(e, tip);
        if seen(end) {
            let (a, b) = (cam.project(scaled(e, tip - 0.1)), cam.project(end));
            arrow(&painter, a, b, Stroke::new(1.2, pal.frame));
        }
        let out = (cam.project(end) - cam.center).normalized() * 11.0;
        // patch: the label may cross the surface
        painter.circle_filled(cam.project(end) + out, 8.0, Palette::fade(pal.bg, 0.7));
        painter.text(
            cam.project(end) + out,
            Align2::CENTER_CENTER,
            name,
            FontId::proportional(13.0),
            pal.ink,
        );
    }
    elements(&painter, &cam, &sol.ant, &pal);
    legend(&painter, st, rect, &pal);

    if pal.look.quiet {
        return;
    }
    let title = match st.scale {
        Scale::Field => "3-D pattern  ·  r = |F(θ, φ)| / max",
        Scale::Power => "3-D pattern  ·  r = |F(θ, φ)|² / max",
        Scale::Db => "3-D pattern  ·  r = dB above the floor",
    };
    let font = FontId::proportional(12.0);
    painter.text(
        rect.left_top() + vec2(6.0, 4.0),
        Align2::LEFT_TOP,
        title,
        font,
        pal.ink,
    );
    painter.text(
        rect.left_bottom() + vec2(6.0, -4.0),
        Align2::LEFT_BOTTOM,
        "drag to rotate  ·  elements at the origin are not to scale",
        FontId::proportional(11.0),
        pal.weak,
    );
}

/// Visible quads, far ones first.
fn mesh(surf: &Surface, cam: &Camera, map: &dyn Fn(f32) -> f32, pal: &Palette) -> Mesh {
    let n = surf.dir.len();
    let radius: Vec<f32> = surf.level.iter().map(|v| map(*v)).collect();
    let pts: Vec<V3> = (0..n).map(|i| scaled(surf.dir[i], radius[i])).collect();
    // light from upper left, near the eye
    let lamp = v3(-0.48, 0.62, 0.62);
    let sun = &pal.look.sun;
    let light = Light::facing(vec(cam.right), vec(cam.up), vec(cam.eye), sun, lamp);
    let spec = if sun.follow { 0.0 } else { 0.3 };
    let mut quads: Vec<(f32, [usize; 4], Color32)> = Vec::new();
    for i in 0..surf.rings - 1 {
        for j in 0..surf.around {
            let k = (j + 1) % surf.around;
            let idx = [
                i * surf.around + j,
                (i + 1) * surf.around + j,
                (i + 1) * surf.around + k,
                i * surf.around + k,
            ];
            let [a, b, c, d] = idx.map(|q| pts[q]);
            let mid = scaled(
                [
                    a[0] + b[0] + c[0] + d[0],
                    a[1] + b[1] + c[1] + d[1],
                    a[2] + b[2] + c[2] + d[2],
                ],
                0.25,
            );
            let mut nrm = cross(sub(c, a), sub(d, b));
            let len = dot(nrm, nrm).sqrt();
            if len < 1e-12 {
                continue;
            }
            nrm = scaled(nrm, 1.0 / len);
            // outward: away from the origin
            if dot(nrm, mid) < 0.0 {
                nrm = scaled(nrm, -1.0);
            }
            if dot(nrm, cam.eye) <= 0.0 {
                continue;
            }
            let r = 0.25 * idx.iter().map(|q| radius[*q]).sum::<f32>();
            let color = light.paint(pal.level(r), vec(nrm), [0.6, 0.4, spec]);
            quads.push((dot(mid, cam.eye), idx, color));
        }
    }
    quads.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(4 * quads.len());
    mesh.reserve_triangles(2 * quads.len());
    for (_, idx, color) in quads {
        let base = mesh.vertices.len() as u32;
        for q in idx {
            mesh.colored_vertex(cam.project(pts[q]), color);
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    mesh
}

/// Every quad of the surface grid.
fn cells(surf: &Surface) -> impl Iterator<Item = [usize; 4]> + '_ {
    let n = surf.around;
    (0..surf.rings - 1).flat_map(move |i| {
        (0..n).map(move |j| {
            let k = (j + 1) % n;
            [i * n + j, (i + 1) * n + j, (i + 1) * n + k, i * n + k]
        })
    })
}

/// Fading grid under the pattern.
fn ground(painter: &egui::Painter, cam: &Camera, pal: &Palette) {
    let (n, step) = (6, 0.4f32);
    for i in -n..=n {
        for j in -n..n {
            let [a, s, t] = [i, j, j + 1].map(|k| k as f32 * step);
            let r = a.hypot(0.5 * (s + t)) / (n as f32 * step);
            let line = Stroke::new(0.8, Palette::fade(pal.frame, 0.5 * (1.0 - r * r).max(0.0)));
            let at = |x: f32, y: f32| cam.project([x, y, GROUND]);
            painter.line_segment([at(a, s), at(a, t)], line);
            painter.line_segment([at(s, a), at(t, a)], line);
        }
    }
}

/// Shadow of the pattern on the ground.
fn shadow(
    ui: &Ui,
    painter: &egui::Painter,
    st: &mut AntennaState,
    surf: &Surface,
    cam: &Camera,
    map: &dyn Fn(f32) -> f32,
    pal: &Palette,
) {
    let look = &pal.look;
    let shape = (surf.level.iter())
        .step_by(7)
        .fold(0, |k: u64, v| k.rotate_left(5) ^ v.to_bits() as u64);
    let key = [
        shape,
        look.sun_key(),
        pal.key(),
        map(0.5).to_bits() as u64,
        map(0.1).to_bits() as u64,
    ];
    let key = key.iter().fold(1, |k: u64, x| {
        (k ^ x).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
    });
    st.shade.update(ui, key, Color32::BLACK, || {
        let pts: Vec<_> = (surf.dir.iter().zip(&surf.level))
            .map(|(d, v)| vec(scaled(*d, map(*v))))
            .collect();
        let mut s = Shadow::new(look.sun.dir(), GROUND, pts.iter().copied(), 0.25, 3.5)?;
        for q in cells(surf) {
            s.face(&q.map(|i| pts[i]), 1.0);
        }
        s.done(0.75 * look.shadow, 0.05);
        Some(s)
    });
    if let Some((tex, q)) = st.shade.quad() {
        // orthographic: one quad is exact
        let mut m = Mesh::with_texture(tex);
        for (p, uv) in q
            .iter()
            .zip([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
        {
            m.vertices.push(egui::epaint::Vertex {
                pos: cam.project([p.x, p.y, p.z]),
                uv: pos2(uv.0, uv.1),
                color: Color32::WHITE,
            });
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        painter.add(Shape::mesh(m));
    }
}

/// Outline and height rings.
fn ink(
    painter: &egui::Painter,
    surf: &Surface,
    cam: &Camera,
    map: &dyn Fn(f32) -> f32,
    pal: &Palette,
) {
    let pts: Vec<V3> = (surf.dir.iter().zip(&surf.level))
        .map(|(d, v)| scaled(*d, map(*v)))
        .collect();
    // vertex normals from the faces around
    let mut normal = vec![[0.0f32; 3]; pts.len()];
    for q in cells(surf) {
        let [a, b, c, d] = q.map(|i| pts[i]);
        let mut n = cross(sub(c, a), sub(d, b));
        if dot(n, surf.dir[q[0]]) < 0.0 {
            n = scaled(n, -1.0);
        }
        for i in q {
            for (x, y) in normal[i].iter_mut().zip(n) {
                *x += y;
            }
        }
    }
    let edge = Stroke::new(pal.look.edges, Palette::fade(pal.ink, 0.75));
    let ring = Stroke::new(pal.look.edges.max(0.8), Palette::fade(pal.ink, 0.35));
    let line = |p: [lab_ui::scene3d::V3; 2], s: Stroke| {
        painter.line_segment(p.map(|p| cam.project([p.x, p.y, p.z])), s);
    };
    for q in cells(surf) {
        let p = q.map(|i| vec(pts[i]));
        let face = q.map(|i| dot(normal[i], cam.eye));
        if pal.look.edges > 0.0 {
            if let Some(l) = zero_line(p, face) {
                line(l, edge);
            }
        }
        // rings on the near side only
        if pal.look.rings && face.iter().all(|f| *f > 0.0) {
            for k in -9..=9 {
                if let Some(l) = zero_line(p, p.map(|p| p.z - 0.1 * k as f32)) {
                    line(l, ring);
                }
            }
        }
    }
}

/// The radiators, schematically, on top.
fn elements(painter: &egui::Painter, cam: &Camera, ant: &Antenna, pal: &Palette) {
    let n = ant.array.n.max(1);
    let along: V3 = match ant.array.axis {
        ArrayAxis::Z => [0.0, 0.0, 1.0],
        ArrayAxis::X => [1.0, 0.0, 0.0],
    };
    // longer rows for more elements
    let span = if n > 1 {
        (0.1 + 0.012 * n as f32).min(0.48)
    } else {
        0.0
    };
    let wire = matches!(
        ant.element,
        rf_core::Element::Dipole { .. } | rf_core::Element::Hertzian
    );
    // collinear wires must not overlap
    let half = if ant.array.axis == ArrayAxis::Z && n > 1 {
        (0.8 * span / n as f32).min(0.05)
    } else {
        0.05
    };
    for i in 0..n {
        let u = if n > 1 {
            span * (2.0 * i as f32 / (n - 1) as f32 - 1.0)
        } else {
            0.0
        };
        let c = scaled(along, u);
        if wire {
            let a = cam.project([c[0], c[1], c[2] - half]);
            let b = cam.project([c[0], c[1], c[2] + half]);
            painter.line_segment([a, b], Stroke::new(3.4, pal.bg));
            painter.line_segment([a, b], Stroke::new(1.5, pal.ink));
        } else {
            let p = cam.project(c);
            painter.circle_filled(p, 3.4, pal.bg);
            painter.circle_filled(p, 2.2, pal.ink);
        }
    }
}

/// Colour bar for the levels.
fn legend(painter: &egui::Painter, st: &AntennaState, rect: Rect, pal: &Palette) {
    let h = (0.34 * rect.height()).clamp(70.0, 150.0);
    let bar = Rect::from_min_size(pos2(rect.right() - 22.0, rect.top() + 26.0), vec2(10.0, h));
    let steps = 32;
    for k in 0..steps {
        let t = 1.0 - (k as f32 + 0.5) / steps as f32;
        let y0 = bar.top() + h * k as f32 / steps as f32;
        let cell = Rect::from_min_max(
            pos2(bar.left(), y0),
            pos2(bar.right(), y0 + h / steps as f32 + 0.5),
        );
        painter.rect_filled(cell, 0.0, pal.level(t));
    }
    let (top, bottom) = match st.scale {
        Scale::Db => (
            "0 dB".to_owned(),
            format!("{} dB", fmt::fixed(st.floor_db, 0)),
        ),
        _ => ("1".to_owned(), "0".to_owned()),
    };
    let font = FontId::proportional(11.0);
    painter.text(
        bar.left_top() - vec2(5.0, 0.0),
        Align2::RIGHT_TOP,
        top,
        font.clone(),
        pal.weak,
    );
    painter.text(
        bar.left_bottom() - vec2(5.0, 0.0),
        Align2::RIGHT_BOTTOM,
        bottom,
        font,
        pal.weak,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_is_right_handed() {
        let cam = Camera::new(0.62, 0.42, pos2(0.0, 0.0), 1.0);
        let e = cross(cam.right, cam.up);
        for (a, b) in e.iter().zip(cam.eye) {
            assert!((a - b).abs() < 1e-6);
        }
        // z points up the screen
        assert!(cam.project([0.0, 0.0, 1.0]).y < 0.0);
        // y points right
        assert!(cam.project([0.0, 1.0, 0.0]).x > 0.0);
    }

    #[test]
    fn surface_follows_the_pattern() {
        let mut st = AntennaState::default();
        let sol = st.solved();
        let surf = st.surface_for(&sol);
        assert_eq!(surf.dir.len(), surf.rings * surf.around);
        // half-wave dipole: null on z, peak sideways
        assert!(surf.level[0] < 1e-6);
        let mid = (surf.rings / 2) * surf.around;
        assert!((surf.level[mid] - 1.0).abs() < 1e-6);
        let again = st.surface_for(&sol);
        assert!(Rc::ptr_eq(&surf, &again));
    }
}
