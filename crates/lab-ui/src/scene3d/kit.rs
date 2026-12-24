//! Ready-made scene pieces and screen overlays.

use egui::{pos2, vec2, Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Shape, Stroke};
use std::f32::consts::TAU;

use super::camera::Lens;
use super::{v3, Camera, Scene, V3};
use crate::render::Sun;

/// Axis colours x, y, z.
pub fn axis_colours(dark: bool) -> [Color32; 3] {
    if dark {
        [
            Color32::from_rgb(236, 104, 84),
            Color32::from_rgb(96, 200, 120),
            Color32::from_rgb(90, 160, 245),
        ]
    } else {
        [
            Color32::from_rgb(200, 60, 40),
            Color32::from_rgb(30, 140, 70),
            Color32::from_rgb(30, 90, 200),
        ]
    }
}

/// One light, ready to shade many normals.
///
/// Follows the camera unless the sun is fixed.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    /// Toward the light.
    l: V3,
    /// Between light and viewer.
    half: V3,
    back: V3,
    zenith: V3,
    sun: Sun,
    tint: [f32; 3],
}

/// Lamp direction: right, up, toward viewer.
const LAMP: V3 = v3(-0.45, 0.62, 0.6);

impl Light {
    pub fn new(cam: &Camera, sun: &Sun) -> Self {
        Self::with_lamp(cam, sun, LAMP)
    }

    /// `lamp`: right, up, back, used while following.
    pub fn with_lamp(cam: &Camera, sun: &Sun, lamp: V3) -> Self {
        let lens = cam.lens();
        Self::from_axes(&lens, sun, lamp)
    }

    fn from_axes(lens: &Lens, sun: &Sun, lamp: V3) -> Self {
        Self::facing(lens.right, lens.up, -lens.forward, sun, lamp)
    }

    /// For views with their own camera axes.
    pub fn facing(right: V3, up: V3, back: V3, sun: &Sun, lamp: V3) -> Self {
        let l = if sun.follow {
            (right * lamp.x + up * lamp.y + back * lamp.z).norm()
        } else {
            sun.dir()
        };
        Self::build(l, back, V3::Z, sun)
    }

    /// Same light in view axes: right, up, back.
    fn in_view(lens: &Lens, sun: &Sun) -> Self {
        let turn = |d: V3| v3(d.dot(lens.right), d.dot(lens.up), -d.dot(lens.forward));
        let l = if sun.follow {
            LAMP.norm()
        } else {
            turn(sun.dir())
        };
        Self::build(l, V3::Z, turn(V3::Z), sun)
    }

    fn build(l: V3, back: V3, zenith: V3, sun: &Sun) -> Self {
        Self {
            l,
            half: (l + back).norm(),
            back,
            zenith,
            sun: *sun,
            tint: sun.tint(),
        }
    }

    /// Unit vector toward the light.
    pub fn dir(&self) -> V3 {
        self.l
    }

    /// Diffuse and specular shade for normal `n`.
    #[inline]
    pub fn shade(&self, color: Color32, n: V3, spec: f32) -> Color32 {
        self.paint(color, n, [0.32, 0.68, spec])
    }

    /// Same with own ambient, diffuse, specular shares.
    #[inline]
    pub fn paint(&self, color: Color32, n: V3, own: [f32; 3]) -> Color32 {
        let [ambient, diffuse, spec] = own;
        let k = self.level(n, ambient, diffuse);
        let a = color.a() as f32 / 255.0;
        let shine = 255.0 * a * (spec * self.shine(n, 28) + self.rim(n));
        let f = |x: u8, t: f32| (x as f32 * (k[0] * t + k[1]) + shine * t + 0.5) as u8;
        let [r, g, b] = self.tint;
        Color32::from_rgba_premultiplied(
            f(color.r(), r),
            f(color.g(), g),
            f(color.b(), b),
            color.a(),
        )
    }

    /// Direct and ambient light on `n`.
    ///
    /// For a shader built with these shares.
    #[inline]
    pub fn level(&self, n: V3, ambient: f32, diffuse: f32) -> [f32; 2] {
        let mut sky = self.sun.ambient_like(ambient);
        if !self.sun.follow {
            // undersides see less sky
            sky *= 0.86 + 0.14 * n.dot(self.zenith);
        }
        let direct = self.sun.diffuse_like(ambient, diffuse);
        [direct * n.dot(self.l).max(0.0), sky]
    }

    /// Highlight on `n`, usual exponent `own`.
    #[inline]
    pub fn shine(&self, n: V3, own: i32) -> f32 {
        let h = n.dot(self.half).max(0.0);
        let p = if self.sun.gloss == Sun::GLOSS {
            h.powi(own)
        } else {
            h.powf(self.sun.gloss_like(own as f32))
        };
        p * self.sun.specular
    }

    /// Extra light where `n` turns away.
    #[inline]
    pub fn rim(&self, n: V3) -> f32 {
        if self.sun.rim <= 0.0 {
            return 0.0;
        }
        0.5 * self.sun.rim * (1.0 - n.dot(self.back).abs()).max(0.0).powi(3)
    }

    /// Colour of the direct light.
    pub fn tint(&self) -> [f32; 3] {
        self.tint
    }
}

/// Looks of a ticked wire box.
#[derive(Clone, Debug)]
pub struct BoxStyle {
    pub edge: Color32,
    pub width: f32,
    pub ink: Color32,
    pub halo: Option<Color32>,
    /// Tick spacing, world units.
    pub step: f32,
    /// Axis titles, e.g. "x / λ".
    pub names: [String; 3],
    pub label_size: f32,
    /// Labels drawn over everything.
    pub labels_on_top: bool,
}

/// Number with a true minus sign.
fn tick_text(v: f32, step: f32) -> String {
    let s = if step >= 0.999 {
        format!("{:.0}", v)
    } else {
        format!("{:.1}", v)
    };
    let s = if s == "-0" || s == "-0.0" {
        &s[1..]
    } else {
        &s
    };
    s.replace('-', "−")
}

/// Wire box, ticks on front edges.
pub fn wire_box(scene: &mut Scene, min: V3, max: V3, style: &BoxStyle) {
    let corner = |i: usize| {
        v3(
            if i & 1 == 0 { min.x } else { max.x },
            if i & 2 == 0 { min.y } else { max.y },
            if i & 4 == 0 { min.z } else { max.z },
        )
    };
    let piece = style.step.max(1e-3);
    for i in 0..8 {
        for bit in [1, 2, 4] {
            if i & bit == 0 {
                seg_line(
                    scene,
                    corner(i),
                    corner(i | bit),
                    piece,
                    style.width,
                    style.edge,
                );
            }
        }
    }
    let centre = (min + max) * 0.5;
    let lens = *scene.lens();
    for axis in 0..3 {
        // four parallel edges: pick by screen
        let mut best: Option<(f32, V3, V3)> = None;
        for k in 0..4 {
            let (lo, hi) = edge_of(axis, k, min, max);
            let mid = (lo + hi) * 0.5;
            let v = lens.view(mid);
            if v.z < lens.near {
                continue;
            }
            let p = lens.screen(v);
            let score = if axis == 2 { -p.x } else { p.y } - 1e-3 * v.z;
            if best.is_none_or(|b| score > b.0) {
                best = Some((score, lo, hi));
            }
        }
        let Some((_, lo, hi)) = best else {
            continue;
        };
        let dir = (hi - lo).norm();
        let mid = (lo + hi) * 0.5;
        let off = mid - centre;
        let out = (off - dir * off.dot(dir)).norm();
        let (a, b) = (get(lo, axis), get(hi, axis));
        let mut t = (a / piece).ceil() * piece;
        while t <= b + 1e-4 {
            let p = lo + dir * (t - a);
            scene.line(p, p + out * (0.14 * piece), style.width, style.edge);
            scene.label_ex(
                p + out * (0.42 * piece),
                tick_text(t, piece),
                style.label_size,
                style.ink,
                Align2::CENTER_CENTER,
                None,
                style.labels_on_top,
            );
            t += piece;
        }
        scene.label_ex(
            mid + out * (0.95 * piece) + dir * (0.5 * piece),
            style.names[axis].clone(),
            style.label_size + 1.0,
            style.ink,
            Align2::CENTER_CENTER,
            style.halo,
            style.labels_on_top,
        );
    }
}

fn get(p: V3, axis: usize) -> f32 {
    match axis {
        0 => p.x,
        1 => p.y,
        _ => p.z,
    }
}

/// The k-th of four edges along `axis`.
fn edge_of(axis: usize, k: usize, min: V3, max: V3) -> (V3, V3) {
    let pick = |bit: usize, lo: f32, hi: f32| if k & bit == 0 { lo } else { hi };
    match axis {
        0 => {
            let (y, z) = (pick(1, min.y, max.y), pick(2, min.z, max.z));
            (v3(min.x, y, z), v3(max.x, y, z))
        }
        1 => {
            let (x, z) = (pick(1, min.x, max.x), pick(2, min.z, max.z));
            (v3(x, min.y, z), v3(x, max.y, z))
        }
        _ => {
            let (x, y) = (pick(1, min.x, max.x), pick(2, min.y, max.y));
            (v3(x, y, min.z), v3(x, y, max.z))
        }
    }
}

/// Line in short pieces, for depth sorting.
pub fn seg_line(scene: &mut Scene, a: V3, b: V3, piece: f32, width: f32, color: Color32) {
    let n = ((b - a).len() / piece).ceil().clamp(1.0, 256.0) as usize;
    for i in 0..n {
        let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
        scene.line(a.lerp(b, t0), a.lerp(b, t1), width, color);
    }
}

/// Grid in the plane z = `z`.
pub fn ground_grid(
    scene: &mut Scene,
    z: f32,
    min: [f32; 2],
    max: [f32; 2],
    step: f32,
    color: Color32,
) {
    let step = step.max(1e-3);
    let mut x = (min[0] / step).ceil() * step;
    while x <= max[0] + 1e-4 {
        seg_line(scene, v3(x, min[1], z), v3(x, max[1], z), step, 1.0, color);
        x += step;
    }
    let mut y = (min[1] / step).ceil() * step;
    while y <= max[1] + 1e-4 {
        seg_line(scene, v3(min[0], y, z), v3(max[0], y, z), step, 1.0, color);
        y += step;
    }
}

/// Three labelled axis arrows.
pub fn axis_triad(scene: &mut Scene, origin: V3, len: f32, colours: [Color32; 3]) {
    for (i, (e, name)) in [(V3::X, "x"), (V3::Y, "y"), (V3::Z, "z")]
        .into_iter()
        .enumerate()
    {
        arrow(scene, origin, origin + e * len, 0.02 * len, colours[i]);
        scene.label(
            origin + e * (len * 1.12),
            name,
            13.0,
            colours[i],
            Align2::CENTER_CENTER,
        );
    }
}

/// Lit capped tube from `a` to `b`.
pub fn rod(scene: &mut Scene, a: V3, b: V3, radius: f32, color: Color32) {
    tube(scene, a, b, radius, radius, color, true);
}

/// Shaft and cone head.
pub fn arrow(scene: &mut Scene, from: V3, to: V3, radius: f32, color: Color32) {
    let len = (to - from).len();
    if len < 1e-6 {
        return;
    }
    let dir = (to - from) * (1.0 / len);
    let head = (7.0 * radius).min(0.4 * len);
    let neck = to - dir * head;
    tube(scene, from, neck, radius, radius, color, true);
    tube(scene, neck, to, 2.4 * radius, 0.0, color, true);
}

/// Sides of a tube.
const SIDES: usize = 14;

/// Frustum from radius `ra` to `rb`.
///
/// Visible side only, one item.
fn tube(scene: &mut Scene, a: V3, b: V3, ra: f32, rb: f32, color: Color32, caps: bool) {
    let axis = b - a;
    let len = axis.len();
    if len < 1e-6 || color == Color32::TRANSPARENT {
        return;
    }
    let w = axis * (1.0 / len);
    let u = w.any_perp();
    let v = w.cross(u);
    let lens = *scene.lens();
    let light = Light::from_axes(&lens, &scene.sun, LAMP);
    // slope term tilts cone normals
    let slope = (ra - rb) / len;
    // unit circle by repeated rotation
    let (ds, dc) = (TAU / SIDES as f32).sin_cos();
    let mut ring = [V3::ZERO; SIDES];
    let (mut s, mut c) = (0.0f32, 1.0f32);
    for r in &mut ring {
        *r = u * c + v * s;
        (s, c) = (s * dc + c * ds, c * dc - s * ds);
    }
    let centre = a.lerp(b, 0.5);
    let seen: [bool; SIDES] = std::array::from_fn(|i| {
        let r = (ring[i] + ring[(i + 1) % SIDES]).norm();
        let mid = centre + r * (0.5 * (ra + rb));
        (r + w * slope).dot(lens.to_eye(mid)) > 0.0
    });
    let mut pts: Vec<(V3, Color32)> = Vec::with_capacity(48);
    let mut tris: Vec<[u16; 3]> = Vec::with_capacity(48);
    // ring vertices beside a visible side
    let mut at = [u16::MAX; SIDES];
    for i in 0..SIDES {
        if seen[i] || seen[(i + SIDES - 1) % SIDES] {
            at[i] = pts.len() as u16;
            let col = light.shade(color, (ring[i] + w * slope).norm(), 0.55);
            pts.push((a + ring[i] * ra, col));
            pts.push((b + ring[i] * rb, col));
        }
    }
    for i in 0..SIDES {
        if seen[i] {
            let (p, q) = (at[i], at[(i + 1) % SIDES]);
            tris.push([p, q, q + 1]);
            tris.push([p, q + 1, p + 1]);
        }
    }
    if caps {
        for (c, r, n) in [(a, ra, -w), (b, rb, w)] {
            if r <= 0.0 || n.dot(lens.to_eye(c)) <= 0.0 {
                continue;
            }
            let col = light.shade(color, n, 0.3);
            let first = pts.len() as u16;
            pts.extend(ring.iter().map(|e| (c + *e * r, col)));
            tris.extend((1..SIDES as u16 - 1).map(|k| [first, first + k, first + k + 1]));
        }
    }
    if pts.is_empty() {
        return;
    }
    let mut mid = V3::ZERO;
    let mut clipped = false;
    let mut flat: Vec<(Pos2, Color32)> = Vec::with_capacity(pts.len() + 4);
    for (p, col) in &pts {
        let v = lens.view(*p);
        clipped |= v.z < lens.near;
        mid += v;
        flat.push((lens.screen(v), *col));
    }
    if clipped {
        for t in tris {
            let t = t.map(|i| pts[i as usize]);
            scene.triangle(t.map(|v| v.0), t.map(|v| v.1));
        }
        return;
    }
    let mid = mid * (1.0 / pts.len() as f32);
    // soft outline along both silhouettes
    for i in 0..SIDES {
        let before = seen[(i + SIDES - 1) % SIDES];
        if before == seen[i] {
            continue;
        }
        let k = at[i] as usize;
        // one ring step into the visible side
        let j = if seen[i] {
            (i + 1) % SIDES
        } else {
            (i + SIDES - 1) % SIDES
        };
        let inner = flat[at[j] as usize].0;
        let (p, q) = (flat[k], flat[k + 1]);
        let along = q.0 - p.0;
        let n = vec2(-along.y, along.x);
        let l = n.length();
        if l < 1e-3 {
            continue;
        }
        let n = if n.dot(inner - p.0) > 0.0 { -n } else { n } / l;
        let first = flat.len() as u16;
        flat.push((p.0 + n, Color32::TRANSPARENT));
        flat.push((q.0 + n, Color32::TRANSPARENT));
        let k = k as u16;
        tris.push([k, k + 1, first + 1]);
        tris.push([k, first + 1, first]);
    }
    scene.body(&flat, &tris, mid);
}

/// Lit ball: shaded disc facing the viewer.
pub fn sphere(scene: &mut Scene, c: V3, r: f32, color: Color32) {
    let lens = *scene.lens();
    let v = lens.view(c);
    if v.z < lens.near || r <= 0.0 || color == Color32::TRANSPARENT {
        return;
    }
    let (at, px) = (lens.screen(v), r * lens.scale(v.z));
    let light = Light::in_view(&lens, &scene.sun);
    let k = (6.0 + 1.6 * px).clamp(8.0, 40.0) as usize;
    let rings: &[f32] = if px < 5.0 {
        &[0.6, 1.0]
    } else {
        &[0.35, 0.65, 0.88, 1.0]
    };
    let mut pts = Vec::with_capacity(1 + (rings.len() + 1) * k);
    let mut tris: Vec<[u16; 3]> = Vec::with_capacity(2 * (rings.len() + 1) * k);
    pts.push((at, light.shade(color, V3::Z, 0.6)));
    let (ds, dc) = (TAU / k as f32).sin_cos();
    let n = k as u16;
    for (m, &x) in rings.iter().chain([&1.0]).enumerate() {
        let rim = m == rings.len();
        let m = m as u16;
        let z = (1.0 - x * x).sqrt();
        // half a point either side
        let dist = match m as usize + 1 {
            i if i == rings.len() => (px - 0.5).max(0.0),
            _ if rim => px + 0.5,
            _ => x * px,
        };
        let (mut s, mut c) = (0.0f32, 1.0f32);
        for j in 0..n {
            let col = if rim {
                Color32::TRANSPARENT
            } else {
                light.shade(color, v3(x * c, x * s, z), 0.6)
            };
            pts.push((at + vec2(c, -s) * dist, col));
            (s, c) = (s * dc + c * ds, c * dc - s * ds);
            let next = (j + 1) % n;
            let (p, q) = (1 + m * n + j, 1 + m * n + next);
            if m == 0 {
                tris.push([0, p, q]);
            } else {
                tris.push([p - n, p, q]);
                tris.push([p - n, q, q - n]);
            }
        }
    }
    // sorted where it is nearest
    let front = v3(v.x, v.y, (v.z - r).max(lens.near));
    scene.body(&pts, &tris, front);
}

/// Where `f` crosses zero on a quad.
///
/// Outlines: `f` is how much it faces us.
pub fn zero_line(p: [V3; 4], f: [f32; 4]) -> Option<[V3; 2]> {
    let mut ends = [V3::ZERO; 2];
    let mut n = 0;
    for i in 0..4 {
        let j = (i + 1) % 4;
        if (f[i] < 0.0) != (f[j] < 0.0) && n < 2 {
            ends[n] = p[i].lerp(p[j], f[i] / (f[i] - f[j]));
            n += 1;
        }
    }
    (n == 2).then_some(ends)
}

/// Colour map with labelled ends.
#[derive(Clone, Debug, Default)]
pub struct ColourBar {
    pub title: String,
    pub lo: String,
    pub hi: String,
    pub mid: Option<String>,
    /// Low to high.
    pub stops: Vec<Color32>,
}

/// Vertical colour bar in `rect`.
pub fn colour_bar(painter: &Painter, rect: Rect, bar: &ColourBar, ink: Color32, weak: Color32) {
    if bar.stops.len() < 2 {
        return;
    }
    let mut mesh = Mesh::default();
    let n = bar.stops.len();
    for (i, c) in bar.stops.iter().enumerate() {
        let y = rect.bottom() - rect.height() * i as f32 / (n - 1) as f32;
        mesh.colored_vertex(pos2(rect.left(), y), *c);
        mesh.colored_vertex(pos2(rect.right(), y), *c);
        if i > 0 {
            let k = 2 * i as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k + 1, k);
        }
    }
    painter.add(Shape::mesh(mesh));
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, weak), egui::StrokeKind::Outside);
    let font = FontId::proportional(11.0);
    let x = rect.left() - 5.0;
    painter.text(
        pos2(x, rect.top()),
        Align2::RIGHT_TOP,
        &bar.hi,
        font.clone(),
        weak,
    );
    painter.text(
        pos2(x, rect.bottom()),
        Align2::RIGHT_BOTTOM,
        &bar.lo,
        font.clone(),
        weak,
    );
    if let Some(m) = &bar.mid {
        painter.text(
            pos2(x, rect.center().y),
            Align2::RIGHT_CENTER,
            m,
            font,
            weak,
        );
    }
    painter.text(
        pos2(rect.right(), rect.top() - 5.0),
        Align2::RIGHT_BOTTOM,
        &bar.title,
        FontId::proportional(12.0),
        ink,
    );
}

/// Corner axis gizmo following the camera.
pub fn gizmo(painter: &Painter, cam: &Camera, centre: Pos2, size: f32, dark: bool, bg: Color32) {
    let cols = axis_colours(dark);
    painter.circle_filled(centre, size * 1.25, bg.gamma_multiply(0.75));
    let mut axes: Vec<(f32, usize, f32)> = Vec::with_capacity(6);
    for (i, e) in [V3::X, V3::Y, V3::Z].into_iter().enumerate() {
        for sign in [1.0, -1.0] {
            axes.push((cam.rotate(e * sign).z, i, sign));
        }
    }
    // far first
    axes.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, i, sign) in axes {
        let e = [V3::X, V3::Y, V3::Z][i] * sign;
        let r = cam.rotate(e);
        let tip = centre + vec2(r.x, -r.y) * size;
        if sign > 0.0 {
            painter.line_segment([centre, tip], Stroke::new(2.0, cols[i]));
            painter.circle_filled(tip, 7.0, cols[i]);
            painter.text(
                tip,
                Align2::CENTER_CENTER,
                ["x", "y", "z"][i],
                FontId::proportional(10.5),
                Color32::from_gray(15),
            );
        } else {
            painter.circle_stroke(tip, 3.5, Stroke::new(1.2, cols[i].gamma_multiply(0.7)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_read_well() {
        assert_eq!(tick_text(-2.0, 1.0), "−2");
        assert_eq!(tick_text(-0.0, 1.0), "0");
        assert_eq!(tick_text(0.5, 0.5), "0.5");
    }

    #[test]
    fn helpers_fill_the_scene() {
        let mut cam = Camera::new(V3::ZERO, 0.3, 0.4, 12.0);
        cam.set_viewport(Rect::from_min_size(Pos2::ZERO, vec2(640.0, 480.0)));
        let mut s = Scene::new(cam);
        let style = BoxStyle {
            edge: Color32::GRAY,
            width: 1.0,
            ink: Color32::WHITE,
            halo: None,
            step: 1.0,
            names: ["x".into(), "y".into(), "z".into()],
            label_size: 11.0,
            labels_on_top: false,
        };
        wire_box(&mut s, v3(-2.0, -2.0, -2.0), v3(2.0, 2.0, 2.0), &style);
        let n = s.len();
        // 12 edges of 4 pieces, plus ticks
        assert!(n > 48 + 3 * 5, "{n}");
        rod(&mut s, V3::ZERO, V3::Z, 0.1, Color32::GOLD);
        sphere(&mut s, V3::X, 0.3, Color32::RED);
        arrow(&mut s, V3::ZERO, V3::Y * 2.0, 0.05, Color32::WHITE);
        assert!(s.triangles() > 100);
    }

    #[test]
    fn a_fixed_sun_lights_world_sides() {
        let mut cam = Camera::new(V3::ZERO, 0.3, 0.4, 12.0);
        let sun = Sun {
            follow: false,
            azimuth: 0.0,
            elevation: 20.0,
            ..Sun::default()
        };
        let grey = Color32::from_gray(120);
        let mut seen = Vec::new();
        for yaw in [0.3, 2.0, -2.5] {
            cam.yaw = yaw;
            let l = Light::new(&cam, &sun);
            let (day, night) = (l.shade(grey, V3::X, 0.0), l.shade(grey, -V3::X, 0.0));
            assert!(day.r() > 2 * night.r(), "{yaw}");
            seen.push(day);
            // a ball agrees with a flat face
            let lens = cam.lens();
            let d = V3::X;
            let n = v3(d.dot(lens.right), d.dot(lens.up), -d.dot(lens.forward));
            let ball = Light::in_view(&lens, &sun).shade(grey, n, 0.0);
            assert!(ball.r().abs_diff(day.r()) <= 1);
        }
        assert!(seen.iter().all(|c| *c == seen[0]), "camera does not matter");
    }

    #[test]
    fn zero_lines_cross_a_quad() {
        let p = [V3::ZERO, V3::X, V3::X + V3::Y, V3::Y];
        assert_eq!(zero_line(p, [1.0; 4]), None);
        let [a, b] = zero_line(p, [-1.0, 1.0, 1.0, -1.0]).unwrap();
        assert!((a.x - 0.5).abs() < 1e-6 && (b.x - 0.5).abs() < 1e-6);
    }

    #[test]
    fn rod_draws_only_its_front() {
        let mut cam = Camera::new(V3::ZERO, 0.0, 0.0, 10.0);
        cam.set_viewport(Rect::from_min_size(Pos2::ZERO, vec2(640.0, 480.0)));
        let mut s = Scene::new(cam);
        tube(&mut s, -V3::Z, V3::Z, 0.1, 0.1, Color32::WHITE, false);
        // about half of 14 sides, two rims
        assert_eq!(s.len(), 1);
        let sides = s.triangles() / 2 - 2;
        assert!((6..=8).contains(&sides), "{sides}");
    }
}
