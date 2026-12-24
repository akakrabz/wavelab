//! Step and pulse transients, bounce diagram.

use egui::{pos2, vec2, Align2, Rect, Sense, Stroke, Ui};
use lab_ui::fmt;
use lab_ui::plot::tick_label;
use lab_ui::{Legend, Palette, Plot};
use rf_core::{Bounce, Source};

use crate::schematic::{self, Ends, Termination};
use crate::state::LineState;
use crate::steady::{LEGEND_H, SCHEMATIC_H, SIDE};

/// What voltages of this line are measured against.
///
/// Late echoes and settled values round to it instead of growing digits.
pub(crate) fn volts(b: &Bounce) -> f64 {
    let last = b.v_final().abs();
    let first = b.v_first().abs();
    if last.is_finite() {
        first.max(0.1 * last)
    } else {
        first
    }
}

/// Value range of a quantity, padded.
fn range(b: &Bounce, t_max: f64, parts: bool, current: bool) -> (f64, f64) {
    let k = if current { 1.0 / b.z0 } else { 1.0 };
    let (mut lo, mut hi) = (0.0f64, 0.0f64);
    let mut see = |v: f64| {
        if v.is_finite() {
            lo = lo.min(v);
            hi = hi.max(v);
        }
    };
    if b.source != Source::Step {
        // a pulse alone, between the ends
        for leg in b.legs(t_max) {
            let sign = if current && !leg.forward { -1.0 } else { 1.0 };
            see(sign * leg.amp * k);
        }
    }
    let n = (t_max * 8.0).ceil() as usize;
    for i in 0..=n {
        let t = i as f64 / 8.0 + 1e-6;
        for s in [0.0, 1.0] {
            let (f, r) = (b.v_fwd(s, t), b.v_bwd(s, t));
            if current {
                see((f - r) * k);
            } else {
                see(f + r);
            }
            if parts {
                see(f * k);
                see(if current { -r * k } else { r });
            }
        }
    }
    let span = (hi - lo).max(1e-12);
    (lo - 0.10 * span, hi + 0.16 * span)
}

fn ends(st: &LineState, b: &Bounce) -> Ends {
    let (load, termination) = if b.rl.is_infinite() {
        ("open circuit".to_owned(), Termination::Open)
    } else if b.rl == 0.0 {
        ("short circuit".to_owned(), Termination::Short)
    } else {
        (format!("R_L = {} Ω", fmt::sig(b.rl, 3)), Termination::Box)
    };
    let source = match b.source {
        Source::Step => format!("{} V step", fmt::sig(b.vg, 3)),
        Source::Pulse { .. } => format!("{} V pulse", fmt::sig(b.vg, 3)),
    };
    Ends {
        source,
        zg: format!("{} Ω", fmt::sig(b.rg, 3)),
        line: format!(
            "Z₀ = {} Ω,  one-way delay T = {}",
            fmt::sig(b.z0, 3),
            fmt::si(st.delay(), "s")
        ),
        load,
        termination,
    }
}

pub fn show(ui: &mut Ui, st: &mut LineState) {
    st.tclock.tick(ui);
    // hold at the end, then loop
    if st.tclock.t < 0.0 || (st.tclock.playing && st.tclock.t > st.t_max + 1.2) {
        st.tclock.t = 0.0;
    }
    let area = ui.available_rect_before_wrap().shrink(4.0);
    ui.allocate_rect(area, Sense::hover());
    let pal = Palette::of(ui);
    let b = st.bounce();
    let two_cols = area.width() > 660.0;
    let left = if two_cols {
        Rect::from_min_max(
            area.min,
            pos2(area.left() + area.width() * 0.57, area.bottom()),
        )
    } else {
        area
    };

    // stacked frames sharing the z axis
    let top = left.top() + SCHEMATIC_H;
    let avail = left.bottom() - top;
    // short windows drop the current plot
    let with_current = st.show.current && avail > 330.0;
    let (hv, hi) = if with_current {
        (0.25, 0.21)
    } else {
        (0.34, 0.0)
    };
    let row = |a: f32, b: f32, pad: f32| {
        Rect::from_min_max(
            pos2(left.left() + SIDE, top + a * avail + LEGEND_H),
            pos2(left.right() - SIDE, top + b * avail - pad),
        )
    };
    let fv = row(0.0, hv, 24.0);
    let fi = row(hv, hv + hi, 24.0);
    let fb = row(hv + hi, 1.0, 38.0);

    // upper plots drag probe; diagram, time
    let upper = Rect::from_min_max(fv.min, pos2(fv.right(), fb.top() - 8.0));
    let r = ui.interact(
        upper,
        ui.scope_id().with("probe_drag"),
        Sense::click_and_drag(),
    );
    if r.dragged() || r.clicked() {
        if let Some(p) = r.interact_pointer_pos() {
            st.probe = (((p.x - fv.left()) / fv.width()) as f64).clamp(0.0, 1.0);
        }
    }
    let r = ui.interact(fb, ui.scope_id().with("time_drag"), Sense::click_and_drag());
    if r.dragged() || r.clicked() {
        if let Some(p) = r.interact_pointer_pos() {
            let u = ((p.y - fb.top()) / fb.height()) as f64;
            st.tclock.t = (u * st.t_max).clamp(0.0, st.t_max);
            st.tclock.playing = false;
        }
    }
    let t = st.tclock.t.min(st.t_max);
    let probe = st.probe;

    let strip = Rect::from_min_max(left.min, pos2(left.right(), left.top() + SCHEMATIC_H));
    let probe_px = fv.left() + fv.width() * probe as f32;
    schematic::draw(
        ui.painter(),
        &pal,
        strip,
        fv.left(),
        fv.right(),
        // the sketch has no room for powers of ten
        &fmt::automatic(|| ends(st, &b)),
        Some(probe_px),
    );

    let n = 600;
    let ss: Vec<f64> = (0..=n).map(|k| k as f64 / n as f64).collect();
    let v_range = range(&b, st.t_max, st.show.parts, false);
    let i_range = range(&b, st.t_max, st.show.parts, true);
    let (i_div, i_prefix) = fmt::si_scale(i_range.0.abs().max(i_range.1.abs()));
    let i_range = (i_range.0 / i_div, i_range.1 / i_div);
    let is_step = b.source == Source::Step;

    // voltage along the line
    {
        let plot = Plot::new(ui, fv, (0.0, 1.0), v_range);
        plot.background();
        plot.x_axis("", tick_label);
        plot.y_axis("voltage along the line  [V]");
        plot.zero_line();
        let mut legend = vec![Legend::solid("total", pal.e)];
        if is_step && b.v_final().is_finite() {
            plot.hline_dashed(b.v_final(), Stroke::new(1.0, pal.weak));
            legend.push(Legend::dashed("final", pal.weak));
        }
        if st.show.parts {
            plot.dashed(
                ss.iter().map(|&s| (s, b.v_fwd(s, t))),
                Stroke::new(1.4, pal.fwd),
            );
            plot.dashed(
                ss.iter().map(|&s| (s, b.v_bwd(s, t))),
                Stroke::new(1.4, pal.bwd),
            );
            legend.push(Legend::dashed("forward", pal.fwd));
            legend.push(Legend::dashed("backward", pal.bwd));
        }
        plot.line(ss.iter().map(|&s| (s, b.v(s, t))), Stroke::new(2.0, pal.e));
        plot.vline(probe, Stroke::new(1.3, pal.mark));
        plot.dot(probe, b.v(probe, t), 4.0, pal.mark);
        plot.border();
        plot.legend_above(&legend);
    }

    // current along the line
    if with_current {
        let plot = Plot::new(ui, fi, (0.0, 1.0), i_range);
        plot.background();
        plot.x_axis("", tick_label);
        plot.y_axis(&format!("current toward the load   [{i_prefix}A]"));
        plot.zero_line();
        if is_step {
            plot.hline_dashed(b.i_final() / i_div, Stroke::new(1.0, pal.weak));
        }
        if st.show.parts {
            plot.dashed(
                ss.iter().map(|&s| (s, b.v_fwd(s, t) / b.z0 / i_div)),
                Stroke::new(1.4, pal.fwd),
            );
            plot.dashed(
                ss.iter().map(|&s| (s, -b.v_bwd(s, t) / b.z0 / i_div)),
                Stroke::new(1.4, pal.bwd),
            );
        }
        plot.line(
            ss.iter().map(|&s| (s, b.i(s, t) / i_div)),
            Stroke::new(2.0, pal.h),
        );
        plot.vline(probe, Stroke::new(1.3, pal.mark));
        plot.dot(probe, b.i(probe, t) / i_div, 4.0, pal.mark);
        plot.border();
    }

    diagram(ui, st, &b, fb, t);

    if two_cols {
        let right = Rect::from_min_max(pos2(left.right(), area.top()), area.max);
        let half = right.center().y;
        let frame = |y0: f32, y1: f32| {
            Rect::from_min_max(
                pos2(right.left() + 50.0, y0 + LEGEND_H + 4.0),
                pos2(right.right() - 10.0, y1 - 38.0),
            )
        };
        let m = 900;
        let ts: Vec<f64> = (0..=m).map(|k| st.t_max * k as f64 / m as f64).collect();
        let traces = |plot: &Plot, f: &dyn Fn(f64, f64) -> f64, color| {
            plot.line(ts.iter().map(|&x| (x, f(0.0, x))), Stroke::new(2.0, color));
            plot.dashed(ts.iter().map(|&x| (x, f(1.0, x))), Stroke::new(2.0, color));
            plot.line(
                ts.iter().map(|&x| (x, f(probe, x))),
                Stroke::new(1.3, pal.mark),
            );
            plot.vline(t, Stroke::new(1.3, pal.ink));
        };
        let legend = |color| {
            [
                Legend::solid("generator end", color),
                Legend::dashed("load end", color),
                Legend::solid("probe", pal.mark),
            ]
        };

        let plot = Plot::new(ui, frame(right.top(), half), (0.0, st.t_max), v_range);
        plot.background();
        plot.x_axis("time  t / T", tick_label);
        plot.y_axis("voltage against time   [V]");
        plot.zero_line();
        if is_step && b.v_final().is_finite() {
            plot.hline_dashed(b.v_final(), Stroke::new(1.0, pal.weak));
        }
        traces(&plot, &|s, x| b.v(s, x), pal.e);
        plot.border();
        plot.legend_above(&legend(pal.e));

        let plot = Plot::new(ui, frame(half, right.bottom()), (0.0, st.t_max), i_range);
        plot.background();
        plot.x_axis("time  t / T", tick_label);
        plot.y_axis(&format!("current against time   [{i_prefix}A]"));
        plot.zero_line();
        if is_step {
            plot.hline_dashed(b.i_final() / i_div, Stroke::new(1.0, pal.weak));
        }
        traces(&plot, &|s, x| b.i(s, x) / i_div, pal.h);
        plot.border();
        plot.legend_above(&legend(pal.h));
    }
}

/// The bounce (lattice) diagram.
fn diagram(ui: &Ui, st: &LineState, b: &Bounce, frame: Rect, t: f64) {
    let plot = Plot::new(ui, frame, (0.0, 1.0), (st.t_max, 0.0));
    let pal = plot.pal;
    plot.background();
    plot.x_axis("position  z / ℓ      (0 generator, 1 load)", |v, step| {
        tick_label(v, step)
    });
    plot.y_axis("");
    let px_per_delay = frame.height() / st.t_max as f32;
    let width = match b.source {
        Source::Pulse { width } => Some(width),
        Source::Step => None,
    };
    for leg in b.legs(st.t_max) {
        let (a, z) = if leg.forward { (0.0, 1.0) } else { (1.0, 0.0) };
        let color = if leg.forward { pal.fwd } else { pal.bwd };
        let t0 = leg.t_start;
        if let Some(w) = width {
            // the pulse occupies a band
            plot.fill_between(
                &[0.0, 1.0],
                &[t0 + a, t0 + z],
                &[t0 + a + w, t0 + z + w],
                Palette::fade(color, 0.16),
            );
        }
        plot.line(
            [(a, t0), (z, t0 + 1.0)],
            Stroke::new(1.5, Palette::fade(color, 0.40)),
        );
        let done = (t - t0).clamp(0.0, 1.0);
        if done > 0.0 {
            plot.line(
                [(a, t0), (a + (z - a) * done, t0 + done)],
                Stroke::new(2.4, color),
            );
        }
        if px_per_delay >= 18.0 && leg.amp.abs() > 1e-4 * b.vg.abs() {
            // sits on the line itself
            plot.boxed_text(
                plot.pos(0.5, t0 + 0.5),
                Align2::CENTER_CENTER,
                &fmt::signed_on_scale(leg.amp, volts(b), 3, "V"),
                pal.ink,
            );
        }
    }
    // voltage at each end between bounces
    if width.is_none() && px_per_delay >= 14.0 {
        let mut k = 0.0;
        while 2.0 * k + 1.0 < st.t_max {
            let tm = 2.0 * k + 1.0;
            plot.boxed_text(
                plot.pos(0.0, tm) + vec2(5.0, 0.0),
                Align2::LEFT_CENTER,
                &fmt::on_scale(b.v(0.0, tm), volts(b), 3, "V"),
                pal.weak,
            );
            let tm = 2.0 * k + 2.0;
            if tm < st.t_max {
                plot.boxed_text(
                    plot.pos(1.0, tm) + vec2(-5.0, 0.0),
                    Align2::RIGHT_CENTER,
                    &fmt::on_scale(b.v(1.0, tm), volts(b), 3, "V"),
                    pal.weak,
                );
            }
            k += 1.0;
        }
    }
    plot.vline_dashed(st.probe, Stroke::new(1.0, pal.mark));
    plot.hline(t, Stroke::new(1.6, pal.ink));
    // left of the wave labels
    plot.boxed_text(
        plot.pos(0.29, t) + vec2(0.0, 3.0),
        Align2::CENTER_TOP,
        &format!("t = {} T", fmt::fixed(t, 2)),
        pal.ink,
    );
    plot.border();
    // reflection coefficients above the two ends
    let p = plot.painter();
    let font = egui::FontId::proportional(11.5);
    p.text(
        pos2(frame.left(), frame.top() - 3.0),
        Align2::LEFT_BOTTOM,
        format!("Γg = {}", fmt::fixed(b.gamma_g(), 3)),
        font.clone(),
        pal.ink,
    );
    p.text(
        pos2(frame.right(), frame.top() - 3.0),
        Align2::RIGHT_BOTTOM,
        format!("ΓL = {}", fmt::fixed(b.gamma_l(), 3)),
        font.clone(),
        pal.ink,
    );
    p.text(
        pos2(frame.left() - 30.0, frame.center().y),
        Align2::RIGHT_CENTER,
        "t / T",
        font,
        pal.ink,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every drawn value fits, little waste.
    #[test]
    fn range_covers_the_curves() {
        for (rg, rl) in [(25.0, 100.0), (50.0, 0.0), (0.0, 1e9), (450.0, 5.0)] {
            for source in [Source::Step, Source::Pulse { width: 0.07 }] {
                let b = Bounce {
                    z0: 50.0,
                    rg,
                    rl,
                    vg: 1.0,
                    source,
                };
                for current in [false, true] {
                    let (lo, hi) = range(&b, 8.0, false, current);
                    let (mut a, mut z) = (0.0f64, 0.0f64);
                    for i in 0..=1600 {
                        for k in 0..=40 {
                            let (s, t) = (k as f64 / 40.0, i as f64 / 200.0);
                            let v = if current { b.i(s, t) } else { b.v(s, t) };
                            assert!(lo <= v && v <= hi, "{v} outside {lo}…{hi}");
                            (a, z) = (a.min(v), z.max(v));
                        }
                    }
                    if source == Source::Step {
                        assert!(hi - lo < 1.3 * (z - a), "{lo}…{hi} for {a}…{z}");
                    }
                }
            }
        }
    }
}
