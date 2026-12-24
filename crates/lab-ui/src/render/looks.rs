//! Named looks and their colour schemes.

use egui::Color32;

use super::{luma, Background, RenderStyle, Sun};
use crate::theme::{mix, Palette};

/// Ready-made render styles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// The lab as it always was.
    #[default]
    Default,
    Paper,
    Studio,
    Golden,
    Noon,
    Blueprint,
    Phosphor,
    Xray,
}

/// Which colours a look draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    /// Theme colours, dark or light.
    Theme,
    Blueprint,
    Phosphor,
    Xray,
}

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

impl Look {
    pub const ALL: [Look; 8] = [
        Look::Default,
        Look::Paper,
        Look::Studio,
        Look::Golden,
        Look::Noon,
        Look::Blueprint,
        Look::Phosphor,
        Look::Xray,
    ];

    /// Name for `--look`.
    pub fn name(self) -> &'static str {
        match self {
            Look::Default => "default",
            Look::Paper => "paper",
            Look::Studio => "studio",
            Look::Golden => "golden",
            Look::Noon => "noon",
            Look::Blueprint => "blueprint",
            Look::Phosphor => "phosphor",
            Look::Xray => "xray",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Look::Default => "Theme colours, lamp beside the camera",
            Look::Paper => "White page, soft light, for documents",
            Look::Studio => "Grey sweep, key light, glossy",
            Look::Golden => "Sun 14° up: long shadows, red light",
            Look::Noon => "Sun 78° up: hard, short shadows",
            Look::Blueprint => "White ink on blue, height rings",
            Look::Phosphor => "P31 scope tube in the dark",
            Look::Xray => "Rims only, everything see-through",
        }
    }

    /// Parse a `--look` name.
    pub fn from_name(s: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|l| l.name().eq_ignore_ascii_case(s.trim()))
    }

    pub fn scheme(self) -> Scheme {
        match self {
            Look::Blueprint => Scheme::Blueprint,
            Look::Phosphor => Scheme::Phosphor,
            Look::Xray => Scheme::Xray,
            _ => Scheme::Theme,
        }
    }

    pub fn style(self) -> RenderStyle {
        let base = RenderStyle {
            look: self,
            ..RenderStyle::default()
        };
        let world = Sun {
            follow: false,
            ..Sun::default()
        };
        match self {
            Look::Default => base,
            Look::Paper => RenderStyle {
                back: Background::WHITE,
                sun: Sun {
                    azimuth: -112.0,
                    elevation: 52.0,
                    ambient: 0.42,
                    specular: 0.8,
                    gloss: 18.0,
                    ..world
                },
                shadow: 0.3,
                edges: 0.7,
                floor: true,
                glass: -0.2,
                ..base
            },
            Look::Studio => RenderStyle {
                back: Background::Gradient(rgb(0xF6F7F9), rgb(0xAEB6C2)),
                sun: Sun {
                    azimuth: -125.0,
                    elevation: 42.0,
                    power: 1.1,
                    ambient: 0.3,
                    specular: 1.7,
                    gloss: 46.0,
                    rim: 0.35,
                    ..world
                },
                shadow: 0.5,
                glass: -0.4,
                ..base
            },
            Look::Golden => RenderStyle {
                back: Background::Gradient(rgb(0xFFF4E2), rgb(0xEDB27C)),
                sun: Sun {
                    azimuth: -150.0,
                    elevation: 14.0,
                    power: 1.5,
                    ambient: 0.28,
                    specular: 1.6,
                    gloss: 20.0,
                    rim: 0.3,
                    haze: 1.4,
                    ..world
                },
                shadow: 0.6,
                fog: 0.2,
                floor: true,
                glass: -0.45,
                ..base
            },
            Look::Noon => RenderStyle {
                back: Background::Gradient(rgb(0xD3E7F8), rgb(0xFDFEFF)),
                sun: Sun {
                    azimuth: -100.0,
                    elevation: 78.0,
                    power: 1.25,
                    ambient: 0.22,
                    specular: 1.2,
                    gloss: 60.0,
                    haze: 1.0,
                    ..world
                },
                shadow: 0.6,
                floor: true,
                glass: -0.4,
                ..base
            },
            Look::Blueprint => RenderStyle {
                back: Background::Flat(rgb(0x14407E)),
                sun: Sun {
                    ambient: 0.62,
                    specular: 0.2,
                    ..world
                },
                shadow: 0.25,
                edges: 1.4,
                rings: true,
                floor: true,
                glass: 0.55,
                ..base
            },
            Look::Phosphor => RenderStyle {
                back: Background::Flat(rgb(0x030A05)),
                sun: Sun {
                    ambient: 0.35,
                    specular: 0.9,
                    rim: 0.4,
                    ..world
                },
                fog: 0.45,
                edges: 1.2,
                rings: true,
                floor: true,
                glass: 0.45,
                ..base
            },
            Look::Xray => RenderStyle {
                back: Background::Gradient(rgb(0x18222E), rgb(0x05080C)),
                sun: Sun {
                    ambient: 0.75,
                    power: 0.5,
                    specular: 0.35,
                    rim: 0.6,
                    ..world
                },
                edges: 0.7,
                glass: 0.92,
                ..base
            },
        }
    }
}

impl Scheme {
    /// Low to high; none: the theme's.
    pub fn ramp(self) -> Option<&'static [[u8; 3]; 5]> {
        const BLUE: [[u8; 3]; 5] = [
            [44, 98, 168],
            [80, 142, 208],
            [130, 186, 236],
            [188, 222, 250],
            [255, 255, 255],
        ];
        const GREEN: [[u8; 3]; 5] = [
            [8, 52, 24],
            [12, 106, 46],
            [30, 170, 74],
            [96, 228, 116],
            [214, 255, 204],
        ];
        const FILM: [[u8; 3]; 5] = [
            [38, 54, 74],
            [70, 94, 122],
            [118, 146, 174],
            [180, 202, 222],
            [246, 251, 255],
        ];
        match self {
            Scheme::Theme => None,
            Scheme::Blueprint => Some(&BLUE),
            Scheme::Phosphor => Some(&GREEN),
            Scheme::Xray => Some(&FILM),
        }
    }

    /// Replace the theme's series colours.
    pub fn recolour(self, p: &mut Palette) {
        let (ink, e, h, mark) = match self {
            Scheme::Theme => return,
            // pencil yellow against pale blue
            Scheme::Blueprint => (0xF2F7FF, 0x86D0FF, 0xFFD27A, 0xFFE98A),
            // P31 green against amber
            Scheme::Phosphor => (0xB4FFBE, 0xF0A020, 0x55F07A, 0xE8FFD8),
            Scheme::Xray => (0xE6EEF6, 0x5FA8E0, 0xFFF1DC, 0xFFD98C),
        };
        (p.ink, p.e, p.h, p.mark) = (rgb(ink), rgb(e), rgb(h), rgb(mark));
        p.fwd = p.level(0.8);
        p.bwd = mix(p.e, p.h, 0.5);
        p.reference = p.level(0.35);
    }
}

impl Palette {
    /// A thing's own colour, in this scheme.
    ///
    /// For solids; data keeps its colours.
    pub fn tint(&self, c: Color32) -> Color32 {
        if self.look.look.scheme() == Scheme::Theme {
            c
        } else {
            self.level(luma(c).powf(0.8))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for l in Look::ALL {
            assert_eq!(Look::from_name(l.name()), Some(l));
            assert_eq!(l.style().look, l);
            assert!(!l.about().is_empty());
        }
        assert_eq!(Look::from_name(" Paper "), Some(Look::Paper));
        assert_eq!(Look::from_name("sepia"), None);
        assert_eq!(Look::Default.style(), RenderStyle::default());
    }

    #[test]
    fn every_look_reads() {
        for l in Look::ALL {
            for theme in [true, false] {
                let p = l.style().palette(theme);
                let far = |a: Color32, b: Color32| (luma(a) - luma(b)).abs();
                assert!(far(p.ink, p.bg) > 0.55, "{l:?} ink");
                assert!(far(p.weak, p.bg) > 0.3, "{l:?} weak");
                // both signs stand off zero, apart
                let d = |a: Color32, b: Color32| {
                    let f = |x: u8, y: u8| (x as i32 - y as i32).abs();
                    f(a.r(), b.r()) + f(a.g(), b.g()) + f(a.b(), b.b())
                };
                assert!(d(p.e, p.bg) > 90 && d(p.h, p.bg) > 90, "{l:?} zero");
                assert!(d(p.e, p.h) > 90, "{l:?} signs");
                let up: Vec<f32> = (0..5).map(|i| luma(p.level(i as f32 / 4.0))).collect();
                let rise = up.windows(2).all(|w| w[1] > w[0]);
                let fall = up.windows(2).all(|w| w[1] < w[0]);
                assert!(rise || fall, "{l:?} levels");
            }
        }
    }
}
