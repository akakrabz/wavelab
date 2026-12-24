//! Pattern solver and field scan agree.

use field3d::layers::LayerCtx;
use field3d::{FieldState, PRESETS};
use lab_ui::Palette;

#[test]
fn known_beam_is_the_field_maximum() {
    for (i, p) in PRESETS.iter().enumerate() {
        let mut st = FieldState::default();
        (p.apply)(&mut st);
        st.pose.tilt_deg += 20.0;
        st.pose.azimuth_deg = 35.0;
        st.radiation();
        let (src, g) = st.source();
        let cam = st.camera;
        let ctx: LayerCtx = st.ctx(src.as_ref(), g, Palette::new(true), &cam, false);
        let far = |u: [f64; 3]| {
            let c = ctx.emitter;
            src.scalar([0, 1, 2].map(|k| c[k] + 1e4 * u[k])).norm() * 1e4
        };
        let mut best = 0.0f64;
        for a in 0..180 {
            for b in 0..360 {
                let (th, ph) = ((a as f64).to_radians(), (b as f64).to_radians());
                best = best.max(far([th.sin() * ph.cos(), th.sin() * ph.sin(), th.cos()]));
            }
        }
        let beam = far(ctx.beam.expect("solved above"));
        println!("{i}: scan {best:.5}, solver {beam:.5}, {:?}", ctx.beam);
        assert!(beam > 0.995 * best, "preset {i}: {beam} < {best}");
    }
}
