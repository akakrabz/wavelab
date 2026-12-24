//! Lays out the views.

use egui::{pos2, Rect, Sense, Ui};

use crate::state::{AntennaState, View, Which};
use crate::{cuts, factor, field, sketch, solid};

/// Space between tiles.
const GAP: f32 = 6.0;

/// Where each view goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// Large view, or the elevation cut.
    pub main: Rect,
    /// Azimuth cut beside the elevation cut.
    pub second: Option<Rect>,
    /// Small cuts beside 3-D and wave.
    pub side: Option<[Rect; 2]>,
    /// Array-factor or pattern plot.
    pub plot: Option<Rect>,
    pub sketch: Option<Rect>,
}

fn split_h(r: Rect, x: f32) -> (Rect, Rect) {
    (
        Rect::from_min_max(r.min, pos2(x - GAP / 2.0, r.bottom())),
        Rect::from_min_max(pos2(x + GAP / 2.0, r.top()), r.max),
    )
}

fn split_v(r: Rect, y: f32) -> (Rect, Rect) {
    (
        Rect::from_min_max(r.min, pos2(r.right(), y - GAP / 2.0)),
        Rect::from_min_max(pos2(r.left(), y + GAP / 2.0), r.max),
    )
}

/// Tiles for a window of this size.
pub fn layout(outer: Rect, view: View, plot: bool, sketch: bool, side_cuts: bool) -> Layout {
    let (w, h) = (outer.width(), outer.height());
    let strip = plot || sketch;
    let strip_h = match view {
        _ if !strip => 0.0,
        // a cut needs its width plus captions
        View::Cuts => (h - GAP - (0.5 * (w - GAP) + 16.0)).clamp(120.0, 0.5 * h),
        _ => (0.3 * h).clamp(120.0, 240.0),
    };
    let mut top_h = if strip { h - strip_h - GAP } else { h };
    // column of small cuts, if any
    let (mut col, mut wide) = (0.0, false);
    if view != View::Cuts && side_cuts {
        let rest = w - top_h - GAP;
        if rest >= 480.0 {
            col = rest.min(840.0);
            wide = true;
        } else if w >= 520.0 {
            col = rest.clamp(210.0, 330.0);
            if strip {
                // the main view is now narrower
                let s = w - col - GAP;
                top_h = top_h.min((s + 30.0).max(0.5 * h)).max(h - GAP - 340.0);
            }
        }
    }
    let mut out = Layout {
        main: outer,
        second: None,
        side: None,
        plot: None,
        sketch: None,
    };
    let mut top = outer;
    if strip {
        let (a, b) = split_v(outer, outer.top() + top_h + GAP / 2.0);
        top = a;
        match (plot, sketch) {
            (true, true) => {
                let sw = (1.3 * b.height()).clamp(170.0, 330.0).min(0.42 * w);
                let (l, r) = split_h(b, b.right() - sw);
                out.plot = Some(l);
                out.sketch = Some(r);
            }
            (true, false) => out.plot = Some(b),
            _ => out.sketch = Some(b),
        }
    }
    out.main = top;
    if view == View::Cuts {
        let (l, r) = split_h(top, top.center().x);
        out.main = l;
        out.second = Some(r);
    } else if col > 0.0 {
        let (l, r) = split_h(top, top.right() - col);
        out.main = l;
        // side by side when wide
        let (a, b) = if wide {
            split_h(r, r.center().x)
        } else {
            split_v(r, r.center().y)
        };
        out.side = Some([a, b]);
    }
    out
}

/// Draw every view of the lab.
pub fn show(ui: &mut Ui, st: &mut AntennaState) {
    if st.view == View::Wave {
        st.clock.tick(ui);
        st.clock.wrap(1000.0);
    }
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    let sol = st.solved();
    let lay = layout(
        rect.shrink(4.0),
        st.view,
        st.show.factor,
        st.show.sketch,
        st.show.side_cuts,
    );
    match st.view {
        View::Cuts => cuts::draw(ui, st, &sol, lay.main, Which::Elevation, false),
        View::Solid => solid::draw(ui, st, &sol, lay.main),
        View::Wave => field::draw(ui, st, &sol, lay.main),
    }
    if let Some(r) = lay.second {
        cuts::draw(ui, st, &sol, r, Which::Azimuth, false);
    }
    if let Some([a, b]) = lay.side {
        let small = a.width().min(a.height()) < 300.0;
        cuts::draw(ui, st, &sol, a, Which::Elevation, small);
        cuts::draw(ui, st, &sol, b, Which::Azimuth, small);
    }
    if let Some(r) = lay.plot {
        if sol.ant.array.n > 1 {
            factor::draw(ui, st, &sol, r);
        } else {
            factor::pattern(ui, st, &sol, r);
        }
    }
    if let Some(r) = lay.sketch {
        // the sketch has no room for powers of ten
        lab_ui::fmt::automatic(|| sketch::draw(ui, st, &sol, r));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    fn tiles(l: &Layout) -> Vec<Rect> {
        let mut v = vec![l.main];
        v.extend(l.second);
        v.extend(l.side.into_iter().flatten());
        v.extend(l.plot);
        v.extend(l.sketch);
        v
    }

    #[test]
    fn tiles_fit_and_do_not_overlap() {
        let sizes = [
            (612.0, 520.0),
            (760.0, 780.0),
            (1350.0, 780.0),
            (420.0, 400.0),
        ];
        for (w, h) in sizes {
            let outer = Rect::from_min_size(pos2(10.0, 20.0), vec2(w, h));
            for view in [View::Cuts, View::Solid, View::Wave] {
                for (plot, sketch, side) in [
                    (true, true, true),
                    (false, true, true),
                    (true, false, false),
                    (false, false, true),
                ] {
                    let l = layout(outer, view, plot, sketch, side);
                    let t = tiles(&l);
                    for (i, a) in t.iter().enumerate() {
                        assert!(outer.expand(0.01).contains_rect(*a), "{view:?} {a:?}");
                        assert!(a.width() > 100.0 && a.height() > 100.0, "{view:?} {a:?}");
                        for b in &t[i + 1..] {
                            assert!(!a.shrink(0.5).intersects(b.shrink(0.5)));
                        }
                    }
                    assert_eq!(l.plot.is_some(), plot);
                    assert_eq!(l.sketch.is_some(), sketch);
                    assert_eq!(l.second.is_some(), view == View::Cuts);
                }
            }
        }
    }
}
