//! Array factor against ψ; pattern against θ.

use egui::{pos2, Align2, Rect, Stroke, Ui};
use lab_ui::plot::tick_label;
use lab_ui::{fmt, Palette, Plot};
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

use crate::state::{AntennaState, Scale, Solved, Which};

/// Plot ordinate of a normalized field.
fn ordinate(scale: Scale, v: f64, floor_db: f64) -> f64 {
    match scale {
        Scale::Field => v,
        Scale::Power => v * v,
        Scale::Db => (20.0 * v.max(1e-12).log10()).max(floor_db),
    }
}

/// Y range with room for labels.
fn y_range(scale: Scale, floor_db: f64) -> (f64, f64) {
    match scale {
        Scale::Db => (floor_db, -0.16 * floor_db),
        _ => (0.0, 1.16),
    }
}

/// |AF(ψ)| with the visible region shaded.
pub fn draw(ui: &Ui, st: &AntennaState, sol: &Solved, outer: Rect) {
    let arr = sol.ant.array;
    let (lo, hi) = arr.visible();
    // x in units of π
    let x0 = (lo / PI).min(-2.0) - 0.3;
    let x1 = (hi / PI).max(2.0) + 0.3;
    let (y0, y1) = y_range(st.scale, st.floor_db);
    let plot = Plot::new(ui, Plot::inner(outer), (x0, x1), (y0, y1));
    let pal = plot.pal;
    plot.background();
    plot.shade(lo / PI, hi / PI, Palette::fade(pal.fwd, 0.13));
    plot.x_axis("ψ = kd·cos γ + α   [π rad]", tick_label);
    let unit = match st.scale {
        Scale::Field => "|AF(ψ)|",
        Scale::Power => "|AF(ψ)|²",
        Scale::Db => "|AF(ψ)|, dB",
    };
    plot.y_axis(&format!("{unit}   ·   shaded: visible region α ± kd"));

    // full-height lobes at ψ = 2πm
    let m0 = (x0 / 2.0).ceil() as i32;
    let m1 = (x1 / 2.0).floor() as i32;
    let gap = plot.x_px(2.0) - plot.x_px(0.0);
    let inside = |m: i32| {
        let x = 2.0 * m as f64;
        x >= lo / PI - 1e-9 && x <= hi / PI + 1e-9
    };
    // the beam being steered
    let main = st.steered_lobe().map(|l| l.0);
    for m in m0..=m1 {
        let x = 2.0 * m as f64;
        let (color, width) = match (inside(m), main == Some(m)) {
            (true, true) => (pal.fwd, 1.4),
            // extra full-height beam: grating lobe
            (true, false) => (pal.h, 1.4),
            _ => (pal.weak, 1.0),
        };
        plot.vline_dashed(x, Stroke::new(width, color));
        if gap > 46.0 || m == 0 {
            let text = match m {
                0 => "ψ = 0".to_owned(),
                1 => "2π".to_owned(),
                -1 => "−2π".to_owned(),
                m => format!("{}π", fmt::fixed(2.0 * m as f64, 0)),
            };
            plot.boxed_text(
                pos2(plot.x_px(x), plot.frame.top() + 22.0),
                Align2::CENTER_TOP,
                &text,
                color,
            );
        }
    }

    // the curve
    let lobes = (x1 - x0) / 2.0 * arr.n as f64;
    let n = ((lobes * 24.0) as usize).clamp(600, 8000);
    let pts = (0..=n).map(|k| {
        let x = x0 + (x1 - x0) * k as f64 / n as f64;
        (x, ordinate(st.scale, arr.af_mag(x * PI), st.floor_db))
    });
    plot.line(pts, Stroke::new(1.8, pal.e));

    // edges of the visible region
    let edge = Stroke::new(1.2, pal.fwd);
    plot.vline(lo / PI, edge);
    plot.vline(hi / PI, edge);
    let y = plot.frame.bottom() - 5.0;
    let width = plot.x_px(hi / PI) - plot.x_px(lo / PI);
    // narrow region: labels go outside it
    let (left, right, pad) = if width > 124.0 {
        (Align2::LEFT_BOTTOM, Align2::RIGHT_BOTTOM, 4.0)
    } else {
        (Align2::RIGHT_BOTTOM, Align2::LEFT_BOTTOM, -5.0)
    };
    plot.boxed_text(pos2(plot.x_px(lo / PI) + pad, y), left, "γ = 180°", pal.fwd);
    plot.boxed_text(pos2(plot.x_px(hi / PI) - pad, y), right, "γ = 0°", pal.fwd);
    if width > 190.0 {
        plot.boxed_text(
            pos2(plot.x_px(arr.phase / PI), y),
            Align2::CENTER_BOTTOM,
            "γ = 90°",
            pal.fwd,
        );
    }

    // where the active cursor looks
    let psi = sol.ant.psi(st.cursor(st.active)) / PI;
    plot.vline(psi, Stroke::new(1.3, pal.mark));
    plot.dot(
        psi,
        ordinate(st.scale, arr.af_mag(psi * PI), st.floor_db),
        3.5,
        pal.mark,
    );
    plot.border();
}

/// Pattern against θ for one element.
pub fn pattern(ui: &Ui, st: &AntennaState, sol: &Solved, outer: Rect) {
    let (y0, y1) = y_range(st.scale, st.floor_db);
    let plot = Plot::new(ui, Plot::inner(outer), (0.0, 180.0), (y0, y1));
    let pal = plot.pal;
    plot.background();
    plot.x_axis("θ from the z axis  [degrees]", tick_label);
    let unit = match st.scale {
        Scale::Field => "|F(θ)| / max",
        Scale::Power => "|F(θ)|² / max",
        Scale::Db => "|F(θ)| / max, dB",
    };
    plot.y_axis(unit);
    let peak = sol.rad.peak;
    let rep = &sol.elev;
    let m = rep.values.len();
    // first half turn is θ = 0…180°
    let pts = (0..=m / 2).map(|k| {
        let v = rep.values[k % m] / peak;
        (
            360.0 * k as f64 / m as f64,
            ordinate(st.scale, v, st.floor_db),
        )
    });
    plot.line(pts, Stroke::new(1.8, pal.e));
    if st.show.marks && rep.half_power.is_some() {
        let half = ordinate(st.scale, FRAC_1_SQRT_2, st.floor_db);
        plot.hline_dashed(half, Stroke::new(1.0, pal.fwd));
        plot.boxed_text(
            pos2(plot.frame.right() - 6.0, plot.y_px(half) - 3.0),
            Align2::RIGHT_BOTTOM,
            "half power",
            pal.fwd,
        );
        if let Some((lo, hi)) = rep.half_power {
            for a in [lo, hi] {
                let d = a.rem_euclid(TAU).to_degrees();
                if d <= 180.0 {
                    plot.vline_dashed(d, Stroke::new(1.0, pal.fwd));
                    plot.dot(d, half, 3.0, pal.fwd);
                }
            }
        }
    }
    // elevation cursor, folded to 0…180°
    let t = st.cursor_el.rem_euclid(360.0);
    let theta = if t > 180.0 { 360.0 - t } else { t };
    let v = sol.level(st.cursor(Which::Elevation));
    plot.vline(theta, Stroke::new(1.3, pal.mark));
    plot.dot(theta, ordinate(st.scale, v, st.floor_db), 3.5, pal.mark);
    plot.border();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinates() {
        assert_eq!(ordinate(Scale::Field, 0.5, -30.0), 0.5);
        assert_eq!(ordinate(Scale::Power, 0.5, -30.0), 0.25);
        assert!((ordinate(Scale::Db, 0.1, -30.0) + 20.0).abs() < 1e-12);
        assert_eq!(ordinate(Scale::Db, 0.0, -30.0), -30.0);
        assert_eq!(y_range(Scale::Db, -40.0).0, -40.0);
    }
}
