//! Ready-made circuits.

use crate::state::{LineState, LoadKind, Mode};

/// A scenario to load in one click.
pub struct Preset {
    pub title: &'static str,
    pub about: &'static str,
    pub apply: fn(&mut LineState),
}

fn steady(st: &mut LineState, kind: LoadKind, len_wl: f64) {
    st.mode = Mode::Steady;
    st.z0 = 50.0;
    st.vg = 1.0;
    st.rg = 50.0;
    st.xg = 0.0;
    st.loss_db = 0.0;
    st.load_kind = kind;
    st.len_wl = len_wl;
    st.clock.t = 0.0;
}

fn transient(st: &mut LineState, rg: f64, rl: Option<f64>, t_max: f64) {
    st.mode = Mode::Transient;
    st.z0 = 50.0;
    st.vg = 1.0;
    st.pulse = false;
    st.t_rg = rg;
    st.t_open = rl.is_none();
    st.t_rl = rl.unwrap_or(st.t_rl);
    st.t_max = t_max;
    st.tclock.t = 0.0;
    st.tclock.playing = true;
}

pub const PRESETS: &[Preset] = &[
    Preset {
        title: "100 + j50 Ω on a 50 Ω line",
        about: "Partial standing wave: SWR 2.62, first V max 0.037 λ from the load.",
        apply: |s| {
            steady(s, LoadKind::Custom, 1.25);
            s.rl = 100.0;
            s.xl = 50.0;
        },
    },
    Preset {
        title: "Matched load",
        about: "Only a forward wave: flat envelope, Z = Z₀ everywhere.",
        apply: |s| steady(s, LoadKind::Matched, 1.25),
    },
    Preset {
        title: "Short circuit",
        about: "Pure standing wave: V nulls every λ/2 from the load, Z = jZ₀ tan βd.",
        apply: |s| steady(s, LoadKind::Short, 1.25),
    },
    Preset {
        title: "Open circuit",
        about: "Pure standing wave with a V maximum at the load.",
        apply: |s| steady(s, LoadKind::Open, 1.25),
    },
    Preset {
        title: "Quarter-wave transformer",
        about: "A 100 Ω, λ/4 line turns 200 Ω into 50 Ω: all available power delivered.",
        apply: |s| {
            steady(s, LoadKind::Custom, 0.25);
            s.z0 = 100.0;
            s.rl = 200.0;
            s.xl = 0.0;
        },
    },
    Preset {
        title: "Lossy line, shorted",
        about: "6 dB of loss: the reflection fades toward the generator.",
        apply: |s| {
            steady(s, LoadKind::Short, 2.25);
            s.loss_db = 6.0;
            s.show.parts = true;
        },
    },
    Preset {
        title: "Step into a mismatched line",
        about: "Rg 25 Ω, Z₀ 50 Ω, R_L 100 Ω: bounces settle to Vg·R_L/(Rg+R_L).",
        apply: |s| transient(s, 25.0, Some(100.0), 8.0),
    },
    Preset {
        title: "Matched source, open end",
        about: "Half of Vg travels out, doubles at the open end, then all is still.",
        apply: |s| transient(s, 50.0, None, 6.0),
    },
    Preset {
        title: "Pulse on a shorted line",
        about: "The pulse returns inverted and is absorbed by the matched source.",
        apply: |s| {
            transient(s, 50.0, Some(0.0), 6.0);
            s.pulse = true;
            s.width = 0.4;
        },
    },
    Preset {
        title: "Open line through a large Rg",
        about: "Rg 450 Ω: the line charges in steps, like an RC circuit.",
        apply: |s| transient(s, 450.0, None, 20.0),
    },
    Preset {
        title: "Open line from a small Rg",
        about: "Rg 10 Ω: overshoot and ringing around Vg.",
        apply: |s| transient(s, 10.0, None, 20.0),
    },
    Preset {
        title: "Matched load, any source",
        about: "No reflection: one wave, final value at once.",
        apply: |s| transient(s, 25.0, Some(50.0), 4.0),
    },
];
