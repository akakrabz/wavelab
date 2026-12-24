//! Render style every view shares.
//!
//! Background, sun, shadows, ink, named looks.
//! Lives in the egui context for a session.

mod looks;
pub mod panel;
mod sun;

pub use looks::{Look, Scheme};
pub use sun::Sun;

use egui::{Color32, Context, CornerRadius, Id, Mesh, Painter, Rect, Shape};

use crate::theme::{mix, Palette};

/// What lies behind plots and scenes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Background {
    /// The theme's own colours.
    #[default]
    Theme,
    Flat(Color32),
    /// Top, bottom.
    Gradient(Color32, Color32),
}

impl Background {
    pub const WHITE: Self = Self::Flat(Color32::WHITE);

    /// `theme`, `white`, one or two `#RRGGBB`.
    ///
    /// The `#` may be left out.
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.eq_ignore_ascii_case("theme") {
            return Some(Self::Theme);
        }
        match s.split_once(',') {
            Some((a, b)) => Some(Self::Gradient(colour(a)?, colour(b)?)),
            None => Some(Self::Flat(colour(s)?)),
        }
    }

    /// One colour for plots and maps.
    pub fn mean(self) -> Option<Color32> {
        match self {
            Self::Theme => None,
            Self::Flat(c) => Some(c),
            Self::Gradient(a, b) => Some(mix(a, b, 0.5)),
        }
    }
}

/// `white`, `black` or `RRGGBB`.
fn colour(s: &str) -> Option<Color32> {
    let s = s.trim();
    match s.to_lowercase().as_str() {
        "white" => return Some(Color32::WHITE),
        "black" => return Some(Color32::BLACK),
        _ => {}
    }
    let hex = s.strip_prefix('#').unwrap_or(s);
    // from_str_radix would take a sign
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(hex, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// Brightness as the eye weighs it, 0…1.
pub fn luma(c: Color32) -> f32 {
    (0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32) / 255.0
}

/// How everything is lit and drawn.
///
/// The default changes nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderStyle {
    /// Named look this started from.
    pub look: Look,
    pub back: Background,
    pub sun: Sun,
    /// Darkness of cast shadows, 0…1.
    pub shadow: f32,
    /// Far things fade out, 0…1.
    pub fog: f32,
    /// Outline width in points; 0 none.
    pub edges: f32,
    /// Height rings on curved surfaces.
    pub rings: bool,
    /// Grid on the ground plane.
    pub floor: bool,
    /// Surfaces: −1 solid, 0 usual, 1 rims.
    pub glass: f32,
    /// No captions or mouse hints.
    pub quiet: bool,
    /// Only the central view; from the start.
    pub bare: bool,
    /// Map pixels per usual pixel.
    pub detail: f32,
}

impl Default for RenderStyle {
    fn default() -> Self {
        Self {
            look: Look::Default,
            back: Background::Theme,
            sun: Sun::default(),
            shadow: 0.0,
            fog: 0.0,
            edges: 0.0,
            rings: false,
            floor: false,
            glass: 0.0,
            quiet: false,
            bare: false,
            detail: 1.0,
        }
    }
}

impl RenderStyle {
    fn id() -> Id {
        Id::unique("lab_render_style")
    }

    /// Style in use; default if none.
    pub fn of(ctx: &Context) -> Self {
        ctx.data(|d| d.get_temp(Self::id())).unwrap_or_default()
    }

    /// Use this style from now on.
    pub fn store(self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(Self::id(), self));
    }

    /// Change to a named look.
    ///
    /// Output settings stay.
    pub fn wear(&mut self, look: Look) {
        *self = Self {
            quiet: self.quiet,
            bare: self.bare,
            detail: self.detail,
            ..look.style()
        };
    }

    /// A fixed sun casts shadows.
    pub fn casts(&self) -> bool {
        self.shadow > 0.0 && !self.sun.follow
    }

    /// Number for the light's direction.
    ///
    /// Key for shadows cast once.
    pub fn sun_key(&self) -> u64 {
        let k = |x: f32| x.to_bits() as u64;
        k(self.sun.azimuth) << 32 ^ k(self.sun.elevation) ^ k(self.shadow).rotate_left(17)
    }

    /// Colours leave the theme.
    pub fn restyled(&self) -> bool {
        self.back != Background::Theme || self.look.scheme() != Scheme::Theme
    }

    /// Colours for this style and theme.
    ///
    /// Dark or light follows the background.
    pub fn palette(&self, dark: bool) -> Palette {
        let mean = self.back.mean();
        let dark = mean.map_or(dark, |c| luma(c) < 0.5);
        let mut p = Palette::new(dark);
        self.look.scheme().recolour(&mut p);
        if let Some(bg) = mean {
            let (grid, frame, weak) = if dark {
                (0.13, 0.4, 0.66)
            } else {
                (0.11, 0.59, 0.66)
            };
            p.bg = bg;
            p.grid = mix(bg, p.ink, grid);
            p.frame = mix(bg, p.ink, frame);
            p.weak = mix(bg, p.ink, weak);
        }
        p.look = *self;
        p
    }
}

/// Paint what lies behind a 3-D view.
///
/// `own`: the theme's gradient, top and bottom.
pub fn backdrop(painter: &Painter, rect: Rect, pal: &Palette, own: [Color32; 2]) {
    let [top, bottom] = match pal.look.back {
        Background::Theme => own,
        Background::Flat(c) => [c, c],
        Background::Gradient(a, b) => [a, b],
    };
    let mut m = Mesh::default();
    m.colored_vertex(rect.left_top(), top);
    m.colored_vertex(rect.right_top(), top);
    m.colored_vertex(rect.right_bottom(), bottom);
    m.colored_vertex(rect.left_bottom(), bottom);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(m));
}

/// Paint what lies behind a 2-D plot.
///
/// Gradients are already on the page.
pub fn plate(painter: &Painter, rect: Rect, round: impl Into<CornerRadius>, pal: &Palette) {
    if !matches!(pal.look.back, Background::Gradient(..)) {
        painter.rect_filled(rect, round, pal.bg);
    }
}

/// Background of a small picture in a panel.
///
/// The default look keeps the panel's own.
pub fn inset(painter: &Painter, rect: Rect, pal: &Palette) {
    if pal.look.restyled() {
        painter.rect_filled(rect, 3.0, pal.bg);
    }
}

/// Fades far things into the background.
#[derive(Clone, Copy, Debug)]
pub struct Fog {
    amount: f32,
    near: f32,
    far: f32,
    to: Color32,
}

impl Default for Fog {
    fn default() -> Self {
        Self {
            amount: 0.0,
            near: 0.0,
            far: 1.0,
            to: Color32::TRANSPARENT,
        }
    }
}

impl Fog {
    /// Scene of `radius` seen from `distance`.
    pub fn new(pal: &Palette, distance: f32, radius: f32) -> Self {
        Self {
            amount: pal.look.fog.clamp(0.0, 1.0),
            near: distance - 0.6 * radius,
            far: distance + radius,
            to: pal.bg,
        }
    }

    /// Share lost to fog at this depth.
    #[inline]
    pub fn at(&self, z: f32) -> f32 {
        if self.amount <= 0.0 {
            return 0.0;
        }
        let t = ((z - self.near) / (self.far - self.near).max(1e-6)).clamp(0.0, 1.0);
        self.amount * t * t * (3.0 - 2.0 * t)
    }

    /// Premultiplied colour seen through the fog.
    #[inline]
    pub fn over(&self, c: Color32, z: f32) -> Color32 {
        let f = self.at(z);
        if f <= 0.0 {
            return c;
        }
        let a = c.a() as f32 / 255.0;
        let g = |x: u8, y: u8| (x as f32 * (1.0 - f) + y as f32 * f * a + 0.5) as u8;
        Color32::from_rgba_premultiplied(
            g(c.r(), self.to.r()),
            g(c.g(), self.to.g()),
            g(c.b(), self.to.b()),
            c.a(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backgrounds_parse() {
        let c = Color32::from_rgb;
        assert_eq!(Background::parse("White"), Some(Background::WHITE));
        assert_eq!(Background::parse("theme"), Some(Background::Theme));
        assert_eq!(
            Background::parse("#0a1B2c"),
            Some(Background::Flat(c(10, 27, 44)))
        );
        assert_eq!(
            Background::parse("ffffff, 000010"),
            Some(Background::Gradient(c(255, 255, 255), c(0, 0, 16)))
        );
        for bad in ["", "#fff", "+12345", "#12345g", "white,", "blue"] {
            assert_eq!(Background::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn default_is_the_old_palette() {
        for dark in [true, false] {
            assert_eq!(RenderStyle::default().palette(dark), Palette::new(dark));
        }
    }

    #[test]
    fn colour_maps_follow_the_background() {
        let mut s = RenderStyle::default();
        for (bg, dark) in [
            ("white", false),
            ("#102030", true),
            ("#ffffff,#d0d0d0", false),
        ] {
            s.back = Background::parse(bg).unwrap();
            for theme in [true, false] {
                let p = s.palette(theme);
                assert_eq!(p.dark, dark, "{bg}");
                assert_eq!(Some(p.bg), s.back.mean());
                assert_eq!(p.diverging(0.0), p.bg);
                assert!((luma(p.ink) - luma(p.bg)).abs() > 0.6, "{bg}");
            }
        }
    }

    #[test]
    fn looks_keep_the_output_settings() {
        let mut s = RenderStyle {
            quiet: true,
            detail: 3.0,
            ..RenderStyle::default()
        };
        s.wear(Look::Golden);
        assert!(s.quiet && s.detail == 3.0 && s.look == Look::Golden);
        let ctx = Context::default();
        assert_eq!(RenderStyle::of(&ctx), RenderStyle::default());
        s.store(&ctx);
        assert_eq!(RenderStyle::of(&ctx), s);
    }

    #[test]
    fn fog_only_dims_the_far_side() {
        let mut s = RenderStyle {
            back: Background::WHITE,
            ..RenderStyle::default()
        };
        let c = Color32::from_rgb(200, 0, 0);
        assert_eq!(Fog::new(&s.palette(false), 10.0, 2.0).over(c, 99.0), c);
        s.fog = 0.5;
        let f = Fog::new(&s.palette(false), 10.0, 2.0);
        assert_eq!(f.over(c, 1.0), c);
        assert_eq!(f.over(c, 99.0), Color32::from_rgb(228, 128, 128));
        assert_eq!(f.over(Color32::TRANSPARENT, 99.0), Color32::TRANSPARENT);
    }
}
