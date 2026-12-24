//! Sinusoidal steady state along the line.

use egui::{pos2, vec2, Align2, Rect, Sense, Stroke, Ui};
use lab_ui::fmt;
use lab_ui::plot::tick_label;
use lab_ui::{Legend, Palette, Plot};
use rf_core::{dist_to_vmax, dist_to_vmin, LineSolution, Load, C64};
use std::f64::consts::TAU;

use crate::schematic::{self, Ends, Termination};
use crate::state::LineState;

/// Margins leaving room for circuit ends.
pub(crate) const SIDE: f32 = 74.0;
pub(crate) const SCHEMATIC_H: f32 = 88.0;
/// Space above a frame for its legend.
pub(crate) const LEGEND_H: f32 = 22.0;

/// Stack `n` plot frames under the schematic.
pub(crate) fn frames(area: Rect, n: usize) -> Vec<Rect> {
    let top = area.top() + SCHEMATIC_H;
    let h = (area.bottom() - top) / n as f32;
    (0..n)
        .map(|k| {
            let y0 = top + h * k as f32;
            Rect::from_min_max(
                pos2(area.left() + SIDE, y0 + LEGEND_H),
                pos2(area.right() - SIDE, y0 + h - 36.0),
            )
        })
        .collect()
}

fn load_text(load: &Load) -> (String, Termination) {
    match load.impedance() {
        None => ("open circuit".into(), Termination::Open),
        Some(z) if z.norm() == 0.0 => ("short circuit".into(), Termination::Short),
        Some(z) if z.im == 0.0 => (format!("Z_L = {} Ω", fmt::sig(z.re, 4)), Termination::Box),
        Some(z) => (format!("Z_L = {} Ω", fmt::complex(z, 3)), Termination::Box),
    }
}

/// Round a plot limit up a little.
pub(crate) fn headroom(x: f64) -> f64 {
    if x > 0.0 && x.is_finite() {
        x * 1.24
    } else {
        1.0
    }
}

pub fn show(ui: &mut Ui, st: &mut LineState) {
    st.clock.tick(ui);
    st.clock.wrap(1000.0);
    let area = ui.available_rect_before_wrap().shrink(4.0);
    let response = ui.allocate_rect(area, Sense::click_and_drag());
    let pal = Palette::of(ui);
    let circuit = st.circuit();
    let sol = circuit.solve();
    let len = circuit.len_wl;

    let mut kinds = vec![Kind::Voltage];
    // short windows get fewer plots
    if st.show.current && area.height() > 340.0 {
        kinds.push(Kind::Current);
    }
    if st.show.impedance && area.height() > 520.0 {
        kinds.push(Kind::Impedance);
    }
    let rects = frames(area, kinds.len());
    let (x0, x1) = (rects[0].left(), rects[0].right());

    // drag anywhere to move the probe
    if response.dragged() || response.clicked() {
        if let Some(p) = response.interact_pointer_pos() {
            st.probe = (((p.x - x0) / (x1 - x0)) as f64).clamp(0.0, 1.0);
        }
    }

    // the sketch has no room for powers of ten
    let ends = fmt::automatic(|| {
        let (load, termination) = load_text(&circuit.load);
        let zg = if circuit.zg.im == 0.0 {
            format!("{} Ω", fmt::sig(circuit.zg.re, 3))
        } else {
            format!("{} Ω", fmt::complex(circuit.zg, 3))
        };
        Ends {
            source: format!("{} V", fmt::sig(circuit.vg, 3)),
            zg,
            line: format!(
                "Z₀ = {} Ω,  length {} λ{}",
                fmt::sig(circuit.z0, 3),
                fmt::sig(len, 3),
                if circuit.loss_db > 0.0 {
                    format!(",  loss {} dB", fmt::capped(circuit.loss_db, 3, 3))
                } else {
                    String::new()
                }
            ),
            load,
            termination,
        }
    });
    let strip = Rect::from_min_max(area.min, pos2(area.right(), area.top() + SCHEMATIC_H));
    let probe_px = x0 + (x1 - x0) * st.probe as f32;
    schematic::draw(ui.painter(), &pal, strip, x0, x1, &ends, Some(probe_px));

    let n = ((len * 72.0) as usize).clamp(240, 2400);
    let ss: Vec<f64> = (0..=n).map(|k| k as f64 / n as f64).collect();
    // x is minus distance from load
    let xs: Vec<f64> = ss.iter().map(|s| (s - 1.0) * len).collect();
    let rot = C64::from_polar(1.0, TAU * st.clock.t);
    let probe_x = (st.probe - 1.0) * len;
    let last = kinds.len() - 1;
    for (k, (kind, rect)) in kinds.iter().zip(&rects).enumerate() {
        let ctx = Ctx {
            sol: &sol,
            ss: &ss,
            xs: &xs,
            rot,
            len,
            probe_s: st.probe,
            probe_x,
            x_label: k == last,
        };
        match kind {
            Kind::Voltage => voltage(ui, st, *rect, &ctx),
            Kind::Current => current(ui, st, *rect, &ctx),
            Kind::Impedance => impedance(ui, *rect, &ctx),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Voltage,
    Current,
    Impedance,
}

struct Ctx<'a> {
    sol: &'a LineSolution,
    ss: &'a [f64],
    xs: &'a [f64],
    rot: C64,
    len: f64,
    probe_s: f64,
    probe_x: f64,
    x_label: bool,
}

fn x_axis(plot: &Plot, ctx: &Ctx) {
    let label = if ctx.x_label {
        "distance from the load  d  [λ]      (generator at the left end)"
    } else {
        ""
    };
    plot.x_axis(label, |v, step| tick_label(-v, step));
}

fn pairs<'a>(x: &'a [f64], y: &'a [f64]) -> impl Iterator<Item = (f64, f64)> + 'a {
    x.iter().copied().zip(y.iter().copied())
}

/// Shared drawing of a travelling quantity.
#[allow(clippy::too_many_arguments)]
fn wave_plot(
    ui: &Ui,
    st: &LineState,
    rect: Rect,
    ctx: &Ctx,
    title: &str,
    unit: &str,
    color: egui::Color32,
    total: &dyn Fn(f64) -> C64,
    fwd: &dyn Fn(f64) -> C64,
    bwd: &dyn Fn(f64) -> C64,
) -> (Plot, f64) {
    let mag: Vec<f64> = ctx.ss.iter().map(|&s| total(s).norm()).collect();
    let mut peak = mag.iter().copied().fold(0.0, f64::max);
    if st.show.parts {
        peak = peak.max(fwd(0.0).norm()).max(bwd(1.0).norm());
    }
    let (div, prefix) = fmt::si_scale(peak);
    let top = headroom(peak / div);
    let plot = Plot::new(ui, rect, (-ctx.len, 0.0), (-top, top));
    let pal = plot.pal;
    plot.background();
    x_axis(&plot, ctx);
    plot.y_axis(&format!("{title}  [{prefix}{unit}]"));
    plot.zero_line();
    let mut legend = vec![Legend::solid("total, now", color)];
    if st.show.envelope {
        let hi: Vec<f64> = mag.iter().map(|m| m / div).collect();
        let lo: Vec<f64> = hi.iter().map(|m| -m).collect();
        plot.fill_between(ctx.xs, &lo, &hi, Palette::fade(color, 0.10));
        let stroke = Stroke::new(1.0, pal.weak);
        plot.dashed(pairs(ctx.xs, &hi), stroke);
        plot.dashed(pairs(ctx.xs, &lo), stroke);
        legend.push(Legend::dashed("envelope (magnitude)", pal.weak));
    }
    let now = |f: &dyn Fn(f64) -> C64| -> Vec<f64> {
        ctx.ss.iter().map(|&s| (f(s) * ctx.rot).re / div).collect()
    };
    if st.show.parts {
        plot.dashed(pairs(ctx.xs, &now(fwd)), Stroke::new(1.4, pal.fwd));
        plot.dashed(pairs(ctx.xs, &now(bwd)), Stroke::new(1.4, pal.bwd));
        legend.push(Legend::dashed("forward wave", pal.fwd));
        legend.push(Legend::dashed("reflected wave", pal.bwd));
    }
    plot.line(pairs(ctx.xs, &now(total)), Stroke::new(2.0, color));
    plot.vline(ctx.probe_x, Stroke::new(1.3, pal.mark));
    let here = (total(ctx.probe_s) * ctx.rot).re / div;
    plot.dot(ctx.probe_x, here, 4.0, pal.mark);
    plot.border();
    plot.legend_above(&legend);
    (plot, div)
}

fn voltage(ui: &Ui, st: &LineState, rect: Rect, ctx: &Ctx) {
    let sol = ctx.sol;
    let (plot, div) = wave_plot(
        ui,
        st,
        rect,
        ctx,
        "voltage",
        "V",
        Palette::of(ui).e,
        &|s| sol.v(s),
        &|s| sol.v_inc(s),
        &|s| sol.v_ref(s),
    );
    // maxima and minima, lossless only
    let g = sol.gamma_load;
    if !sol.lossless() || g.norm() < 1e-6 || !st.show.envelope {
        return;
    }
    let pal = plot.pal;
    for (first, name) in [(dist_to_vmax(g), "V max"), (dist_to_vmin(g), "V min")] {
        let mut d = first;
        let mut labelled = false;
        while d <= ctx.len + 1e-9 {
            let s = 1.0 - d / ctx.len;
            let y = sol.v(s).norm() / div;
            plot.dot(-d, y, 3.0, pal.ink);
            if !labelled {
                let at = plot.pos(-d, y) + vec2(0.0, -6.0);
                plot.boxed_text(
                    at,
                    Align2::CENTER_BOTTOM,
                    &format!("{name}, d = {} λ", fmt::fixed(d, 3)),
                    pal.ink,
                );
                labelled = true;
            }
            d += 0.5;
        }
    }
}

fn current(ui: &Ui, st: &LineState, rect: Rect, ctx: &Ctx) {
    let sol = ctx.sol;
    wave_plot(
        ui,
        st,
        rect,
        ctx,
        "current",
        "A",
        Palette::of(ui).h,
        &|s| sol.i(s),
        &|s| sol.v_inc(s) / sol.z0,
        &|s| -sol.v_ref(s) / sol.z0,
    );
}

fn impedance(ui: &Ui, rect: Rect, ctx: &Ctx) {
    let sol = ctx.sol;
    let z0 = sol.z0;
    let lim = z0 * sol.swr().min(6.0) * 1.15;
    let plot = Plot::new(ui, rect, (-ctx.len, 0.0), (-lim, lim));
    let pal = plot.pal;
    plot.background();
    x_axis(&plot, ctx);
    plot.y_axis("impedance seen toward the load  [Ω]");
    plot.zero_line();
    plot.hline_dashed(z0, Stroke::new(1.0, pal.weak));
    // break the curve across poles
    let curve = |part: &dyn Fn(C64) -> f64| -> Vec<(f64, f64)> {
        let mut out = Vec::with_capacity(ctx.ss.len());
        let mut prev = f64::NAN;
        for (&s, &x) in ctx.ss.iter().zip(ctx.xs) {
            let z = sol.z_at(s);
            // a sample on a pole is noise
            let y = if z.norm() < 1e6 * z0 {
                part(z)
            } else {
                f64::NAN
            };
            if (y - prev).abs() > 1.5 * lim {
                out.push((x, f64::NAN));
            }
            out.push((x, y));
            prev = y;
        }
        out
    };
    plot.dashed(curve(&|z| z.im), Stroke::new(1.6, pal.ink));
    plot.line(curve(&|z| z.re), Stroke::new(2.0, pal.ink));
    plot.vline(ctx.probe_x, Stroke::new(1.3, pal.mark));
    let z = sol.z_at(ctx.probe_s);
    for y in [z.re, z.im] {
        if y.abs() <= lim {
            plot.dot(ctx.probe_x, y, 4.0, pal.mark);
        }
    }
    plot.boxed_text(
        pos2(plot.frame.left() + 6.0, plot.y_px(z0) - 2.0),
        Align2::LEFT_BOTTOM,
        "Z₀",
        pal.weak,
    );
    plot.border();
    plot.legend_above(&[
        Legend::solid("resistance R(d)", pal.ink),
        Legend::dashed("reactance X(d)", pal.ink),
    ]);
}
