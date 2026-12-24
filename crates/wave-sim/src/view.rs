//! The animated plots.

use egui::{pos2, vec2, Align2, Color32, FontId, Mesh, Pos2, Rect, Sense, Shape, Stroke, Ui};
use lab_ui::fmt;
use lab_ui::plot::{dashes, nice_ticks, tick_label};
use lab_ui::{Legend, Palette, Plot};
use rf_core::{Material, PlaneWave, C64};
use std::f64::consts::TAU;

use crate::state::{MediaState, Scene, Signal, View};

/// Draw the simulator into the free space.
pub fn show(ui: &mut Ui, st: &mut MediaState) {
    st.clock.tick(ui);
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    let outer = rect.shrink(4.0);
    let (main, power) = if st.show.power && outer.height() > 380.0 {
        let cut = outer.top() + outer.height() * 0.64;
        (
            Rect::from_min_max(outer.min, pos2(outer.right(), cut)),
            Some(Rect::from_min_max(pos2(outer.left(), cut), outer.max)),
        )
    } else {
        (outer, None)
    };
    match st.scene {
        Scene::Single => {
            let s = sample(st);
            match st.view {
                View::Graph => single_graph(ui, st, main, &s),
                View::Oblique => single_oblique(ui, st, main, &s),
            }
            if let Some(r) = power {
                single_power(ui, st, r);
            }
        }
        Scene::Boundary => boundary(ui, st, main, power),
    }
}

/// One-line description of a medium.
pub fn describe(m: &Material) -> String {
    let mut s = format!("εr = {}", fmt::sig(m.eps_r, 3));
    if m.mu_r != 1.0 {
        s += &format!(", μr = {}", fmt::sig(m.mu_r, 3));
    }
    if m.sigma > 0.0 {
        s += &format!(", σ = {}", fmt::si(m.sigma, "S/m"));
    } else {
        s += ", lossless";
    }
    s
}

struct Samples {
    span: f64,
    z: Vec<f64>,
    e: Vec<f64>,
    /// |η|·H, same scale as E.
    h: Vec<f64>,
    /// E with σ = 0.
    reference: Vec<f64>,
    env: Vec<f64>,
    wave: PlaneWave,
}

fn sample(st: &mut MediaState) -> Samples {
    let wave = st.wave();
    let span = st.span();
    let n = ((span / wave.wavelength()) * 48.0).clamp(300.0, 4000.0) as usize;
    let z: Vec<f64> = (0..=n).map(|i| span * i as f64 / n as f64).collect();
    let ideal = st.medium.lossless().wave(st.freq_hz);
    let env: Vec<f64> = z.iter().map(|z| (-wave.alpha * z).exp()).collect();
    let (e, h, reference);
    match st.signal {
        Signal::Sine => {
            // whole periods keep the phase continuous
            st.clock.wrap(1000.0);
            let phase = TAU * st.clock.t;
            let tau = wave.tau();
            e = z
                .iter()
                .zip(&env)
                .map(|(z, a)| a * (phase - wave.beta * z).cos())
                .collect();
            h = z
                .iter()
                .zip(&env)
                .map(|(z, a)| a * (phase - wave.beta * z - tau).cos())
                .collect();
            reference = z.iter().map(|z| (phase - ideal.beta * z).cos()).collect();
        }
        Signal::Pulse => {
            let f = st.freq_hz;
            let period = st.pulse().period * f;
            st.clock.wrap(period);
            let t = st.clock.t / f;
            let eta = wave.eta.norm();
            let v = ideal.v_phase();
            let pulse = st.pulse();
            e = z.iter().map(|&z| pulse.e(z, t)).collect();
            h = z.iter().map(|&z| pulse.h_scaled(z, t, eta)).collect();
            reference = z.iter().map(|&z| pulse.ideal(z, t, v)).collect();
        }
    }
    Samples {
        span,
        z,
        e,
        h,
        reference,
        env,
        wave,
    }
}

fn pairs<'a>(x: &'a [f64], y: &'a [f64]) -> impl Iterator<Item = (f64, f64)> + 'a {
    x.iter().copied().zip(y.iter().copied())
}

/// Axis label and divisor for metres.
fn metre_axis(span: f64, what: &str) -> (String, f64) {
    let (div, prefix) = fmt::si_scale(span);
    (format!("{what}  [{prefix}m]"), div)
}

fn single_graph(ui: &Ui, st: &MediaState, outer: Rect, s: &Samples) {
    let plot = Plot::new(ui, Plot::inner(outer), (0.0, s.span), (-1.42, 1.42));
    let pal = plot.pal;
    let lossy = s.wave.alpha > 0.0;
    let (label, div) = metre_axis(s.span, "distance z");
    plot.background();
    plot.x_axis(&label, |v, step| tick_label(v / div, step / div));
    plot.y_axis("E / E₀  and  |η|H / E₀");
    plot.zero_line();
    let mut legend = Vec::new();
    if st.show.envelope && lossy {
        let neg: Vec<f64> = s.env.iter().map(|a| -a).collect();
        plot.fill_between(&s.z, &neg, &s.env, Palette::fade(pal.e, 0.10));
        let stroke = Stroke::new(1.0, pal.weak);
        plot.dashed(pairs(&s.z, &s.env), stroke);
        plot.dashed(pairs(&s.z, &neg), stroke);
        legend.push(Legend::dashed("envelope e^(−αz)", pal.weak));
    }
    if st.show.reference && lossy {
        plot.dashed(pairs(&s.z, &s.reference), Stroke::new(1.3, pal.reference));
        legend.push(Legend::dashed("same medium, σ = 0", pal.reference));
    }
    if st.show.h {
        plot.line(pairs(&s.z, &s.h), Stroke::new(2.0, pal.h));
        legend.push(Legend::solid("|η|·H", pal.h));
    }
    if st.show.e {
        plot.line(pairs(&s.z, &s.e), Stroke::new(2.0, pal.e));
        legend.push(Legend::solid("E", pal.e));
    }
    legend.reverse();
    if st.show.markers {
        markers(&plot, &s.wave, s.span, 1.22);
    }
    plot.border();
    plot.legend(&legend);
}

/// λ bracket below, δ label on top.
fn markers(plot: &Plot, w: &PlaneWave, span: f64, y: f64) {
    let pal = plot.pal;
    let wl = w.wavelength();
    if wl <= span {
        let stroke = Stroke::new(1.2, pal.ink);
        let (a, b) = (plot.pos(0.0, -y), plot.pos(wl, -y));
        let p = plot.clipped();
        p.line_segment([a, b], stroke);
        for q in [a, b] {
            p.line_segment([q - vec2(0.0, 4.0), q + vec2(0.0, 4.0)], stroke);
        }
        plot.boxed_text(
            pos2((a.x + b.x) / 2.0, a.y + 5.0),
            Align2::CENTER_TOP,
            &format!("λ = {}", fmt::si(wl, "m")),
            pal.ink,
        );
    }
    let depth = w.depth();
    if depth < span {
        plot.vline_dashed(depth, Stroke::new(1.3, pal.mark));
        plot.boxed_text(
            plot.pos(depth, y) + vec2(5.0, 0.0),
            Align2::LEFT_CENTER,
            &format!("δ = {}", fmt::si(depth, "m")),
            pal.ink,
        );
    }
}

fn ribbon(base: &[Pos2], tip: &[Pos2], color: Color32) -> Shape {
    let mut mesh = Mesh::default();
    for (a, b) in base.iter().zip(tip) {
        mesh.colored_vertex(*a, color);
        mesh.colored_vertex(*b, color);
    }
    for i in 0..base.len().saturating_sub(1) as u32 {
        let a = 2 * i;
        mesh.add_triangle(a, a + 1, a + 2);
        mesh.add_triangle(a + 1, a + 3, a + 2);
    }
    Shape::mesh(mesh)
}

/// E up, H toward the viewer.
fn single_oblique(ui: &Ui, st: &MediaState, outer: Rect, s: &Samples) {
    // same left and right as the plots
    let inner = Plot::inner(outer);
    let frame = Rect::from_min_max(
        pos2(inner.left(), outer.top() + 8.0),
        pos2(inner.right(), outer.bottom() - 8.0),
    );
    let plot = Plot::new(ui, frame, (0.0, 1.0), (0.0, 1.0));
    let pal = plot.pal;
    plot.background();
    let p = plot.clipped();
    let amp = frame.height() * 0.30;
    let up = vec2(0.0, -amp);
    // ŷ = ẑ×x̂ points at viewer
    let out = vec2(-0.62, 0.50) * amp;
    let origin = pos2(
        frame.left() + 0.87 * amp + 52.0,
        frame.center().y - 0.06 * frame.height(),
    );
    let z_len = frame.right() - 40.0 - origin.x;
    let base: Vec<Pos2> =
        s.z.iter()
            .map(|z| origin + vec2((z / s.span) as f32 * z_len, 0.0))
            .collect();
    let lift = |v: &[f64], dir: egui::Vec2| -> Vec<Pos2> {
        base.iter()
            .zip(v)
            .map(|(b, y)| *b + dir * *y as f32)
            .collect()
    };
    let font = FontId::proportional(12.0);
    let axis = Stroke::new(1.2, pal.frame);
    // axes
    lab_ui::plot::arrow(p, origin, origin + vec2(z_len + 22.0, 0.0), axis);
    p.text(
        origin + vec2(z_len + 26.0, 0.0),
        Align2::LEFT_CENTER,
        "z",
        font.clone(),
        pal.ink,
    );
    lab_ui::plot::arrow(p, origin, origin + up * 1.32, axis);
    p.text(
        origin + up * 1.36,
        Align2::CENTER_BOTTOM,
        "E  (x̂)",
        font.clone(),
        pal.e,
    );
    lab_ui::plot::arrow(p, origin, origin + out * 1.32, axis);
    p.text(
        origin + out * 1.4,
        Align2::CENTER_TOP,
        "H  (ŷ)",
        font.clone(),
        pal.h,
    );
    // distance ticks along z
    let (label, div) = metre_axis(s.span, "distance z");
    let (ticks, step) = nice_ticks(0.0, s.span, (z_len / 95.0).clamp(2.0, 12.0) as f64);
    for t in ticks {
        let q = origin + vec2((t / s.span) as f32 * z_len, 0.0);
        p.line_segment([q - vec2(0.0, 3.0), q + vec2(0.0, 3.0)], axis);
        p.text(
            pos2(q.x, frame.bottom() - 34.0),
            Align2::CENTER_TOP,
            tick_label(t / div, step / div),
            FontId::proportional(11.0),
            pal.weak,
        );
    }
    p.text(
        pos2(origin.x + z_len / 2.0, frame.bottom() - 19.0),
        Align2::CENTER_TOP,
        label,
        font,
        pal.ink,
    );
    let sticks = (s.z.len() / 70).max(1);
    let mut legend = Vec::new();
    if st.show.h {
        let tip = lift(&s.h, out);
        p.add(ribbon(&base, &tip, Palette::fade(pal.h, 0.16)));
        for i in (0..tip.len()).step_by(sticks) {
            p.line_segment(
                [base[i], tip[i]],
                Stroke::new(1.0, Palette::fade(pal.h, 0.55)),
            );
        }
        p.line(tip, Stroke::new(2.0, pal.h));
        legend.push(Legend::solid("|η|·H", pal.h));
    }
    if st.show.envelope && s.wave.alpha > 0.0 {
        let neg: Vec<f64> = s.env.iter().map(|a| -a).collect();
        let stroke = Stroke::new(1.0, pal.weak);
        p.extend(dashes(&lift(&s.env, up), stroke, 6.0, 4.0));
        p.extend(dashes(&lift(&neg, up), stroke, 6.0, 4.0));
        legend.push(Legend::dashed("envelope e^(−αz)", pal.weak));
    }
    if st.show.reference && s.wave.alpha > 0.0 {
        let stroke = Stroke::new(1.3, pal.reference);
        p.extend(Shape::dashed_line(
            &lift(&s.reference, up),
            stroke,
            6.0,
            4.0,
        ));
        legend.push(Legend::dashed("E, same medium, σ = 0", pal.reference));
    }
    if st.show.e {
        let tip = lift(&s.e, up);
        p.add(ribbon(&base, &tip, Palette::fade(pal.e, 0.16)));
        for i in (0..tip.len()).step_by(sticks) {
            p.line_segment(
                [base[i], tip[i]],
                Stroke::new(1.0, Palette::fade(pal.e, 0.55)),
            );
        }
        p.line(tip, Stroke::new(2.0, pal.e));
        legend.push(Legend::solid("E", pal.e));
    }
    legend.reverse();
    plot.title("E × H points along +z");
    plot.border();
    plot.legend(&legend);
}

fn single_power(ui: &Ui, st: &MediaState, outer: Rect) {
    let w = st.wave();
    let span = st.span();
    let plot = Plot::new(ui, Plot::inner(outer), (0.0, span), (0.0, 1.12));
    let pal = plot.pal;
    let (label, div) = metre_axis(span, "distance z");
    plot.background();
    plot.x_axis(&label, |v, step| tick_label(v / div, step / div));
    plot.y_axis("fraction left");
    let n = 240;
    let zs = (0..=n).map(|i| span * i as f64 / n as f64);
    plot.line(
        zs.clone().map(|z| (z, (-w.alpha * z).exp())),
        Stroke::new(2.0, pal.e),
    );
    plot.line(
        zs.map(|z| (z, (-2.0 * w.alpha * z).exp())),
        Stroke::new(2.0, pal.mark),
    );
    let depth = w.depth();
    if depth < span {
        plot.vline_dashed(depth, Stroke::new(1.3, pal.mark));
        for (y, text) in [
            ((-1f64).exp(), "37 % of E"),
            ((-2f64).exp(), "13.5 % of power"),
        ] {
            plot.dot(depth, y, 3.5, pal.ink);
            plot.boxed_text(
                plot.pos(depth, y) + vec2(7.0, -2.0),
                Align2::LEFT_BOTTOM,
                text,
                pal.ink,
            );
        }
    } else if w.alpha == 0.0 {
        plot.boxed_text(
            plot.frame.center(),
            Align2::CENTER_CENTER,
            "lossless: nothing is absorbed",
            pal.ink,
        );
    } else {
        let left = (-2.0 * w.alpha * span).exp();
        plot.boxed_text(
            plot.frame.center(),
            Align2::CENTER_CENTER,
            &format!(
                "{} of the power survives this window; δ = {}",
                fmt::percent(left),
                fmt::si(depth, "m")
            ),
            pal.ink,
        );
    }
    plot.border();
    plot.legend(&[
        Legend::solid("amplitude  e^(−αz)", pal.e),
        Legend::solid("average power  e^(−2αz)", pal.mark),
    ]);
}

fn boundary(ui: &Ui, st: &mut MediaState, main: Rect, power: Option<Rect>) {
    st.clock.wrap(1000.0);
    let phase = C64::from_polar(1.0, TAU * st.clock.t);
    let i = st.interface();
    let (l1, l2) = st.boundary_spans();
    let split = |outer: Rect| {
        let inner = Plot::inner(outer);
        let mid = inner.center().x;
        (
            Rect::from_min_max(inner.min, pos2(mid, inner.bottom())),
            Rect::from_min_max(pos2(mid, inner.top()), inner.max),
        )
    };
    let grid = |l: f64, wl: f64| -> Vec<f64> {
        let n = ((l / wl) * 48.0).clamp(200.0, 3000.0) as usize;
        (0..=n).map(|k| l * k as f64 / n as f64).collect()
    };
    let z1: Vec<f64> = grid(l1, i.w1.wavelength()).iter().map(|z| z - l1).collect();
    let z2 = grid(l2, i.w2.wavelength());
    let eta1 = i.w1.eta.norm();
    let (lab1, div1) = metre_axis(l1, "z in medium 1");
    let (lab2, div2) = metre_axis(l2, "z in medium 2");
    let fmt1 = |v: f64, step: f64| tick_label(v / div1, step / div1);
    let fmt2 = |v: f64, step: f64| {
        if v == 0.0 {
            String::new()
        } else {
            tick_label(v / div2, step / div2)
        }
    };

    let (fl, fr) = split(main);
    let yr = (-2.4, 2.4);
    let left = Plot::new(ui, fl, (-l1, 0.0), yr);
    let right = Plot::new(ui, fr, (0.0, l2), yr);
    let pal = left.pal;
    let tint = Palette::fade(pal.weak, 0.10);
    left.background();
    right.background();
    right.shade(0.0, l2, tint);
    left.x_axis(&lab1, fmt1);
    right.x_axis(&lab2, fmt2);
    left.y_axis("");
    right.y_grid();
    left.zero_line();
    right.zero_line();
    let mut legend = Vec::new();
    for (plot, zs) in [(&left, &z1), (&right, &z2)] {
        let field = |f: &dyn Fn(f64) -> C64| -> Vec<f64> {
            zs.iter().map(|&z| (f(z) * phase).re).collect()
        };
        if st.show.envelope {
            let hi: Vec<f64> = zs.iter().map(|&z| i.e(z).norm()).collect();
            let lo: Vec<f64> = hi.iter().map(|a| -a).collect();
            plot.fill_between(zs, &lo, &hi, Palette::fade(pal.e, 0.10));
            let stroke = Stroke::new(1.0, pal.weak);
            plot.dashed(pairs(zs, &hi), stroke);
            plot.dashed(pairs(zs, &lo), stroke);
        }
        if st.show.parts && zs[0] < 0.0 {
            let inc = field(&|z| i.e_inc(z));
            let back = field(&|z| i.e_ref(z));
            plot.dashed(pairs(zs, &inc), Stroke::new(1.4, pal.fwd));
            plot.dashed(pairs(zs, &back), Stroke::new(1.4, pal.bwd));
        }
        if st.show.h {
            let h = field(&|z| i.h(z) * eta1);
            plot.line(pairs(zs, &h), Stroke::new(2.0, pal.h));
        }
        if st.show.e {
            let e = field(&|z| i.e(z));
            plot.line(pairs(zs, &e), Stroke::new(2.0, pal.e));
        }
    }
    if st.show.e {
        legend.push(Legend::solid("E", pal.e));
    }
    if st.show.h {
        legend.push(Legend::solid("|η₁|·H", pal.h));
    }
    if st.show.parts {
        legend.push(Legend::dashed("incident E", pal.fwd));
        legend.push(Legend::dashed("reflected E", pal.bwd));
    }
    if st.show.envelope {
        legend.push(Legend::dashed("|E| envelope", pal.weak));
    }
    left.title(&format!("medium 1 · {}", describe(&st.medium1)));
    right.title(&format!("medium 2 · {}", describe(&st.medium)));
    if st.show.markers {
        let d2 = i.w2.depth();
        if d2 < l2 {
            right.vline_dashed(d2, Stroke::new(1.3, pal.mark));
            right.boxed_text(
                right.pos(d2, -2.1) + vec2(5.0, 0.0),
                Align2::LEFT_CENTER,
                &format!("δ₂ = {}", fmt::si(d2, "m")),
                pal.ink,
            );
        }
    }
    left.border();
    right.border();
    left.vline(0.0, Stroke::new(2.0, pal.ink));
    right.legend(&legend);

    let Some(outer) = power else { return };
    let (fl, fr) = split(outer);
    let s_inc = i.s_incident();
    let top = (i.s_avg(-l1) / s_inc).max(1.0) * 1.15;
    let left = Plot::new(ui, fl, (-l1, 0.0), (0.0, top));
    let right = Plot::new(ui, fr, (0.0, l2), (0.0, top));
    left.background();
    right.background();
    right.shade(0.0, l2, tint);
    left.x_axis(&lab1, fmt1);
    right.x_axis(&lab2, fmt2);
    left.y_axis("net average power flow / incident");
    right.y_grid();
    for (plot, zs) in [(&left, &z1), (&right, &z2)] {
        plot.line(
            zs.iter().map(|&z| (z, i.s_avg(z) / s_inc)),
            Stroke::new(2.0, pal.mark),
        );
    }
    left.hline_dashed(1.0, Stroke::new(1.0, pal.weak));
    let crossing = i.transmitted_fraction();
    right.dot(0.0, crossing, 3.5, pal.ink);
    right.boxed_text(
        right.pos(0.0, crossing) + vec2(8.0, -4.0),
        Align2::LEFT_BOTTOM,
        &format!("{} crosses the boundary", fmt::percent(crossing)),
        pal.ink,
    );
    left.boxed_text(
        left.pos(-l1, 1.0) + vec2(8.0, 3.0),
        Align2::LEFT_TOP,
        "incident alone = 1",
        pal.weak,
    );
    left.border();
    right.border();
    left.vline(0.0, Stroke::new(2.0, pal.ink));
}
