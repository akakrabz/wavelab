//! Side-panel controls and readouts.

use egui::{RichText, Slider, SliderClamping, Ui};
use lab_ui::widgets::{si_slider, table};
use lab_ui::{fmt, Palette};
use rf_core::{
    hertzian_resistance, spacing_limit, ArrayAxis, CutReport, Direction, Element, Symmetry, Taper,
};
use std::f64::consts::{FRAC_PI_2, PI};

use crate::cuts::{angle_text, deg, direction_text, flat};
use crate::state::{db_text, AntennaState, ElementKind, Plane, Scale, Solved, View, Which};

/// Slider that leaves its value alone.
///
/// egui's default rounds it on every draw,
/// which would move a steered beam.
fn slider<T: egui::emath::Numeric>(v: &mut T, range: std::ops::RangeInclusive<T>) -> Slider<'_> {
    Slider::new(v, range).clamping(SliderClamping::Edits)
}

/// View buttons for the top bar.
pub fn mode(ui: &mut Ui, st: &mut AntennaState) {
    ui.selectable_value(&mut st.view, View::Cuts, "Cuts")
        .on_hover_text("Polar cuts of the pattern");
    ui.selectable_value(&mut st.view, View::Solid, "3-D")
        .on_hover_text("The pattern as a surface; drag to rotate");
    ui.selectable_value(&mut st.view, View::Wave, "Wave")
        .on_hover_text("Animated waves leaving the elements");
}

/// Element type, length and frequency.
pub fn element(ui: &mut Ui, st: &mut AntennaState) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut st.kind, ElementKind::Isotropic, "Isotropic")
            .on_hover_text("Equal in all directions; shows the array factor alone");
        ui.selectable_value(&mut st.kind, ElementKind::Hertzian, "Hertzian")
            .on_hover_text("Short dipole along z: sin θ");
        ui.selectable_value(&mut st.kind, ElementKind::Dipole, "Dipole")
            .on_hover_text("Thin centre-fed dipole along z, sinusoidal current");
    });
    let wl = st.wavelength();
    match st.kind {
        ElementKind::Dipole => {
            ui.horizontal(|ui| {
                ui.label("L");
                ui.add(
                    slider(&mut st.len_wl, 0.05..=3.0)
                        .fixed_decimals(2)
                        .suffix(" λ"),
                );
            });
            ui.label(RichText::new(format!("= {}", fmt::metres(st.len_wl * wl))).weak());
        }
        ElementKind::Hertzian => {
            ui.horizontal(|ui| {
                ui.label("ℓ");
                ui.add(
                    slider(&mut st.short_wl, 0.005..=0.1)
                        .logarithmic(true)
                        .fixed_decimals(3)
                        .suffix(" λ"),
                );
            })
            .response
            .on_hover_text("Changes only the radiation resistance");
        }
        ElementKind::Isotropic => {
            ui.label(RichText::new("An idealisation: no real antenna is isotropic.").weak());
        }
    }
    ui.horizontal(|ui| {
        ui.label("f");
        si_slider(ui, &mut st.freq_hz, 1e6..=1e11, "Hz");
    })
    .response
    .on_hover_text("Only sets λ and the sizes in metres");
    ui.label(RichText::new(format!("λ = {}", fmt::metres(wl))).weak());
}

/// Number, spacing, phase, axis, taper.
pub fn array(ui: &mut Ui, st: &mut AntennaState) {
    ui.horizontal(|ui| {
        ui.label("N");
        ui.add(slider(&mut st.n, 1..=32));
    })
    .response
    .on_hover_text("Number of elements");
    if st.n <= 1 {
        ui.label(RichText::new("One element: raise N to build an array.").weak());
        return;
    }
    let before = (st.phase_deg, st.spacing_wl);
    ui.horizontal(|ui| {
        ui.label("d");
        ui.add(
            slider(&mut st.spacing_wl, 0.05..=2.0)
                .fixed_decimals(2)
                .suffix(" λ"),
        );
    })
    .response
    .on_hover_text("Spacing between neighbours");
    ui.horizontal(|ui| {
        ui.label("α");
        ui.add(
            slider(&mut st.phase_deg, -180.0..=180.0)
                .fixed_decimals(0)
                .suffix("°"),
        );
    })
    .response
    .on_hover_text("Phase step from one element to the next");
    if (st.phase_deg, st.spacing_wl) != before {
        st.sync_steer();
    }
    ui.horizontal(|ui| {
        ui.label("steer γ₀");
        let r = ui.add(
            slider(&mut st.steer_deg, 0.0..=180.0)
                .fixed_decimals(0)
                .suffix("°"),
        );
        if r.changed() {
            st.apply_steer();
        }
    })
    .response
    .on_hover_text("Beam angle from the array axis: sets α = −kd·cos γ₀, wrapped to ±180°");
    ui.horizontal(|ui| {
        if ui.button("Broadside").clicked() {
            st.steer_deg = 90.0;
            st.apply_steer();
        }
        if ui.button("End-fire").clicked() {
            st.steer_deg = 0.0;
            st.apply_steer();
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Axis");
        ui.selectable_value(&mut st.axis, ArrayAxis::X, "Side by side (x)")
            .on_hover_text("Elements along x, dipoles parallel to z");
        ui.selectable_value(&mut st.axis, ArrayAxis::Z, "Collinear (z)")
            .on_hover_text("Elements along z, end to end");
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Taper");
        ui.selectable_value(&mut st.taper, Taper::Uniform, "Uniform");
        ui.selectable_value(&mut st.taper, Taper::Binomial, "Binomial")
            .on_hover_text("Amplitudes from Pascal's triangle");
    });
}

/// Scale and which views to show.
pub fn display(ui: &mut Ui, st: &mut AntennaState) {
    ui.horizontal(|ui| {
        ui.label("Scale");
        ui.selectable_value(&mut st.scale, Scale::Field, "Field");
        ui.selectable_value(&mut st.scale, Scale::Power, "Power");
        ui.selectable_value(&mut st.scale, Scale::Db, "dB");
    });
    if st.scale == Scale::Db {
        ui.horizontal(|ui| {
            ui.label("floor");
            ui.add(
                slider(&mut st.floor_db, -60.0..=-10.0)
                    .step_by(5.0)
                    .fixed_decimals(0)
                    .suffix(" dB"),
            );
        });
    }
    let lone = st.n <= 1;
    if !lone && st.axis == ArrayAxis::X {
        ui.horizontal(|ui| {
            ui.label("cut φ");
            ui.add(
                slider(&mut st.cut_phi_deg, 0.0..=180.0)
                    .step_by(5.0)
                    .fixed_decimals(0)
                    .suffix("°"),
            );
        })
        .response
        .on_hover_text("Plane of the elevation cut");
    }
    ui.checkbox(&mut st.show.marks, "Beam, half-power and null marks");
    let plot = if lone {
        "Pattern against θ"
    } else {
        "Array factor against ψ"
    };
    ui.checkbox(&mut st.show.factor, plot);
    ui.checkbox(&mut st.show.sketch, "Sketch of the antenna");
    if st.view != View::Cuts {
        ui.checkbox(&mut st.show.side_cuts, "Cuts beside the view");
    }
    if st.view == View::Wave {
        ui.separator();
        if !lone && st.axis == ArrayAxis::X {
            ui.horizontal(|ui| {
                ui.label("Plane");
                ui.selectable_value(&mut st.plane, Plane::Xy, "x–y")
                    .on_hover_text("Across the dipoles: the array factor alone");
                ui.selectable_value(&mut st.plane, Plane::Xz, "x–z")
                    .on_hover_text("Contains the dipoles: their nulls show");
            });
        }
        ui.checkbox(&mut st.show.compensate, "Multiply by r")
            .on_hover_text("Undo the 1/r decay so the beams stay visible");
    }
}

/// Up to four angles, then an ellipsis.
fn list(mut degs: Vec<f64>) -> String {
    degs.sort_by(f64::total_cmp);
    degs.dedup_by(|a, b| (*a - *b).abs() < 0.05);
    let mut parts: Vec<String> = degs
        .iter()
        .take(4)
        .map(|d| format!("{}°", fmt::fixed(*d, 1)))
        .collect();
    if degs.len() > 4 {
        parts.push("…".into());
    }
    parts.join(", ")
}

/// Where the main beam points, in words.
pub fn beam_text(sol: &Solved) -> String {
    let ant = &sol.ant;
    let beam = sol.rad.beam;
    let top = sol.rad.peak * (1.0 - 1e-6);
    let same = |d: &Direction| ant.pattern(*d) >= top;
    let lobes: Vec<f64> = if ant.array.n > 1 {
        ant.array.lobes().iter().map(|l| l.1).collect()
    } else {
        Vec::new()
    };
    match ant.symmetry() {
        Symmetry::Sphere => "every direction".into(),
        Symmetry::AboutZ => {
            let mut all = vec![beam.theta, PI - beam.theta];
            all.extend(lobes.iter().map(|c| c.acos()));
            all.retain(|t| same(&Direction::new(*t, 0.0)));
            format!(
                "θ = {},  all φ",
                list(all.iter().map(|t| t.to_degrees()).collect())
            )
        }
        Symmetry::AboutX => {
            let mut all = vec![ant.cos_gamma(beam).clamp(-1.0, 1.0).acos()];
            all.extend(lobes.iter().map(|c| c.acos()));
            all.retain(|g| same(&Direction::new(FRAC_PI_2, *g)));
            format!(
                "γ = {} from x,  a cone",
                list(all.iter().map(|g| g.to_degrees()).collect())
            )
        }
        Symmetry::None => {
            // mirror images and the other lobes
            let mut all = Vec::new();
            for theta in [beam.theta, PI - beam.theta] {
                all.push(Direction::new(theta, beam.phi));
                all.push(Direction::new(theta, -beam.phi));
                for c in &lobes {
                    let x = c / theta.sin();
                    if x.abs() <= 1.0 {
                        all.push(Direction::new(theta, x.acos()));
                    }
                }
            }
            all.retain(same);
            let thetas = list(all.iter().map(|d| d.theta.to_degrees()).collect());
            // fold φ onto 0…180°
            let fold = |p: f64| {
                let p = p.to_degrees().rem_euclid(360.0);
                if p > 180.0 {
                    360.0 - p
                } else {
                    p
                }
            };
            let phis: Vec<f64> = all.iter().map(|d| fold(d.phi)).collect();
            let both = phis.iter().any(|p| *p > 0.05 && *p < 179.95);
            let sign = if both { "±" } else { "" };
            format!("θ = {},  φ = {sign}{}", thetas, list(phis))
        }
    }
}

/// Directivity, area and beam direction.
pub fn pattern_readout(ui: &mut Ui, st: &mut AntennaState) {
    let sol = st.solved();
    let wl = st.wavelength();
    let d = sol.rad.directivity();
    let area = sol.rad.area_wl2();
    let rows = vec![
        (
            "directivity D",
            format!("{}  ({} dBi)", fmt::sig(d, 4), fmt::fixed(sol.rad.dbi(), 2)),
        ),
        ("A_e = λ²D/4π", format!("{} λ²", fmt::sig(area, 4))),
        ("", format!("= {}", fmt::area(area * wl * wl))),
        ("main beam", beam_text(&sol)),
    ];
    table(ui, "antenna_pattern", &rows);
    ui.label(
        RichText::new("Ideal currents: no loss, no mutual coupling, so gain = D.")
            .small()
            .weak(),
    );
}

fn nulls_text(st: &AntennaState, sol: &Solved, which: Which, rep: &CutReport) -> String {
    let (cut, _) = sol.cut(which);
    match rep.nulls.len() {
        0 => "none".into(),
        n if n > 4 => format!("{n} in this cut"),
        _ => {
            let parts: Vec<String> = rep
                .nulls
                .iter()
                .map(|t| {
                    let d = cut.direction(*t);
                    match which {
                        Which::Elevation => {
                            let far = (d.phi - st.cut_phi_deg.to_radians()).abs() > 1.0
                                && d.theta.sin() > 1e-4;
                            format!("{}{}", deg(d.theta), if far { " far" } else { "" })
                        }
                        Which::Azimuth => deg(d.phi),
                    }
                })
                .collect();
            parts.join(", ")
        }
    }
}

/// Peak, beamwidth, side lobe, nulls.
pub fn cut_readout(ui: &mut Ui, st: &mut AntennaState, which: Which) {
    let sol = st.solved();
    let (cut, rep) = sol.cut(which);
    if rep.peak <= 1e-7 * sol.rad.peak {
        ui.label(RichText::new("The whole cut is a null.").weak());
        return;
    }
    let below = rep.peak / sol.rad.peak;
    let mut peak = angle_text(&cut, rep.peak_angle);
    if flat(rep) {
        peak = "the same all round".into();
    }
    if below < 1.0 - 1e-6 {
        peak += &format!("  ({})", db_text(below));
    }
    let hpbw = match rep.hpbw() {
        Some(w) => format!("{}°", fmt::fixed(w.to_degrees(), 1)),
        None => "none: never 3 dB down".into(),
    };
    let side = match rep.side_lobe {
        Some(s) => format!(
            "{} at {}",
            db_text(s.level),
            angle_text(&cut, s.angle).replace(", far side", " far")
        ),
        None => "none".into(),
    };
    let rows = vec![
        ("peak", peak),
        ("HPBW", hpbw),
        ("first side lobe", side),
        ("nulls", nulls_text(st, &sol, which, rep)),
    ];
    let id = match which {
        Which::Elevation => "antenna_elev",
        Which::Azimuth => "antenna_azim",
    };
    table(ui, id, &rows);
    let far = rep.nulls.len() <= 4 && which == Which::Elevation;
    if far && (rep.side_lobe.is_some() || !rep.nulls.is_empty()) {
        ui.label(
            RichText::new("far = other side of z, at φ + 180°")
                .small()
                .weak(),
        );
    }
}

/// kd, α, visible region, steering.
pub fn array_readout(ui: &mut Ui, st: &mut AntennaState) {
    let pal = Palette::of(ui);
    let arr = st.array();
    let wl = st.wavelength();
    let (lo, hi) = arr.visible();
    let d0 = |x: f64| fmt::fixed(x.to_degrees(), 1);
    let steered = st.steered_lobe();
    let steer = match steered {
        Some((_, c)) => {
            let g = c.acos().to_degrees();
            format!(
                "γ₀ = {}°  ({}° off broadside)",
                fmt::fixed(g, 1),
                fmt::fixed((90.0 - g).abs(), 1)
            )
        }
        None => "no real angle: |α| > kd".into(),
    };
    let lobes = arr.lobes();
    let lobe_text = if lobes.is_empty() {
        "none in the visible region".to_owned()
    } else {
        format!(
            "γ = {}",
            list(lobes.iter().map(|l| l.1.acos().to_degrees()).collect())
        )
    };
    let aperture = (arr.n - 1) as f64 * arr.spacing_wl;
    let rows = vec![
        (
            "kd",
            format!("{}°  ({} rad)", d0(arr.kd()), fmt::sig(arr.kd(), 4)),
        ),
        ("α", format!("{}°", d0(arr.phase))),
        ("visible ψ", format!("{}° … {}°", d0(lo), d0(hi))),
        (
            match steered {
                Some((m, _)) if m != 0 => "cos γ₀ = (2πm − α)/kd",
                _ => "cos γ₀ = −α/kd",
            },
            steer,
        ),
        ("lobes at ψ = 2πm", lobe_text),
        (
            "length (N−1)d",
            format!(
                "{} λ = {}",
                fmt::sig(aperture, 4),
                fmt::metres(aperture * wl)
            ),
        ),
    ];
    table(ui, "antenna_array", &rows);
    if let Some((m, _)) = steered.filter(|l| l.0 != 0) {
        let note = format!("α is wrapped to ±180°, so the steered beam is the lobe m = {m}.");
        ui.label(RichText::new(note.replace('-', "−")).small().weak());
    }
    if arr.has_grating_lobes() {
        let tip = match steered {
            Some((_, c)) => format!(
                "  Keep d < {} λ at this steering angle.",
                fmt::sig(spacing_limit(c), 3)
            ),
            None => String::new(),
        };
        ui.label(
            RichText::new(format!(
                "Grating lobes: {} full-height beams of the array factor are visible.{tip}",
                lobes.len()
            ))
            .small()
            .color(pal.h),
        );
    }
    if let (ElementKind::Dipole, ArrayAxis::Z) = (st.kind, st.axis) {
        if st.len_wl > st.spacing_wl + 1e-9 {
            ui.label(
                RichText::new("Collinear dipoles longer than d would overlap.")
                    .small()
                    .color(pal.h),
            );
        }
    }
}

/// Radiation resistance of one element.
pub fn element_readout(ui: &mut Ui, st: &mut AntennaState) {
    let wl = st.wavelength();
    if st.n > 1 {
        ui.label(
            RichText::new(
                "Radiation resistance is given for a single element only: \
                 in an array it changes with mutual coupling, which is not modelled.",
            )
            .small()
            .weak(),
        );
        return;
    }
    match st.element() {
        Element::Isotropic => {
            ui.label(RichText::new("No current model: no resistance to give.").weak());
        }
        Element::Hertzian => {
            let r = hertzian_resistance(st.short_wl);
            table(
                ui,
                "antenna_element",
                &[
                    ("length ℓ", fmt::metres(st.short_wl * wl)),
                    ("R ≈ 80π²(ℓ/λ)²", fmt::si(r, "Ω")),
                ],
            );
        }
        e @ Element::Dipole { len_wl } => {
            let Some(res) = e.resistance() else { return };
            let feed = match res.at_feed {
                Some(r) => fmt::si(r, "Ω"),
                None => "→ ∞".into(),
            };
            table(
                ui,
                "antenna_element",
                &[
                    ("length L", fmt::metres(len_wl * wl)),
                    ("R at current max", fmt::si(res.at_max, "Ω")),
                    ("R at the feed", feed),
                ],
            );
            let note = if res.at_feed.is_none() {
                "The feed is at a current null: the sinusoidal-current model \
                 gives no finite value there (real thin dipoles: order of kΩ)."
            } else if len_wl < 0.5 {
                "L < λ/2: the sinusoid's maximum is not reached on the wire; \
                 the feed value is the useful one."
            } else {
                "R(feed) = R(max) / sin²(kL/2), each from P = |I|²R/2."
            };
            ui.label(RichText::new(note).small().weak());
        }
    }
}

/// Values under both cursors.
pub fn cursor_readout(ui: &mut Ui, st: &mut AntennaState) {
    let sol = st.solved();
    let mut rows = Vec::new();
    for (which, name) in [(Which::Elevation, "elevation"), (Which::Azimuth, "azimuth")] {
        let d = st.cursor(which);
        let v = sol.level(d);
        let gain = sol.rad.gain(v * sol.rad.peak);
        rows.push((name, direction_text(d)));
        rows.push(("", format!("{}  ({})", fmt::fixed(v, 3), db_text(v))));
        let dbi = if v >= 1e-9 {
            format!("{} dBi", fmt::fixed(10.0 * gain.log10(), 2))
        } else {
            "−∞ dBi".into()
        };
        rows.push(("", format!("D(θ, φ) = {dbi}")));
    }
    table(ui, "antenna_cursor", &rows);
    ui.label(
        RichText::new("Drag on a polar cut to move its cursor.")
            .small()
            .weak(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PRESETS;

    fn beam(i: usize) -> String {
        let mut st = AntennaState::default();
        (PRESETS[i].apply)(&mut st);
        beam_text(&st.solved())
    }

    #[test]
    fn drawing_the_controls_changes_nothing() {
        let ctx = egui::Context::default();
        for d in [0.5, 0.803] {
            let mut st = AntennaState {
                n: 8,
                spacing_wl: d,
                steer_deg: 45.0,
                ..Default::default()
            };
            st.apply_steer();
            let (alpha, len) = (st.phase_deg, st.len_wl);
            for _ in 0..3 {
                let out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    element(ui, &mut st);
                    array(ui, &mut st);
                    display(ui, &mut st);
                });
                out.drop_without_applying_deltas();
            }
            // 0.803 λ must not become 0.80 λ
            assert_eq!((st.phase_deg, st.spacing_wl), (alpha, d));
            assert_eq!((st.steer_deg, st.len_wl), (45.0, len));
        }
    }

    #[test]
    fn beams_in_words() {
        assert_eq!(beam(0), "θ = 90.0°,  all φ");
        assert_eq!(beam(3), "θ = 42.6°, 137.4°,  all φ");
        assert_eq!(beam(4), "γ = 90.0° from x,  a cone");
        assert_eq!(beam(5), "γ = 0.0°, 180.0° from x,  a cone");
        assert_eq!(beam(6), "γ = 0.0° from x,  a cone");
        assert_eq!(beam(7), "θ = 90.0°,  φ = ±90.0°");
        assert_eq!(beam(8), "θ = 90.0°,  φ = ±60.0°");
        assert_eq!(beam(9), "γ = 48.2°, 90.0°, 131.8° from x,  a cone");
        assert_eq!(beam(11), "θ = 90.0°,  all φ");
    }

    #[test]
    fn lists_are_short() {
        assert_eq!(list(vec![3.0, 1.0, 1.01, 2.0]), "1.0°, 2.0°, 3.0°");
        assert_eq!(
            list(vec![1.0, 2.0, 3.0, 4.0, 5.0]),
            "1.0°, 2.0°, 3.0°, 4.0°, …"
        );
    }
}
