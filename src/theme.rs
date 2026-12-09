//! Couleurs « Fluent natif » : surfaces de Windows 11, accent du système, clair ou sombre.

use windows::UI::ViewManagement::{UIColorType, UISettings};

use crate::settings;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl C {
    pub const fn hex(v: u32) -> C {
        C::rgba(v, 1.0)
    }

    pub const fn rgba(v: u32, a: f32) -> C {
        C {
            r: ((v >> 16) & 0xff) as f32 / 255.0,
            g: ((v >> 8) & 0xff) as f32 / 255.0,
            b: (v & 0xff) as f32 / 255.0,
            a,
        }
    }

    pub fn alpha(self, a: f32) -> C {
        C { a: self.a * a, ..self }
    }

    fn luminance(self) -> f32 {
        let lin = |c: f32| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(self.r) + 0.7152 * lin(self.g) + 0.0722 * lin(self.b)
    }
}

pub struct Theme {
    pub bg: C,
    pub text: C,
    pub dim: C,
    pub edge: C,
    pub accent: C,
    pub on_accent: C,
    pub track: C,
    pub fill: C,
    pub thumb: C,
    pub shadow: C,
}

const BLACK: C = C::hex(0x000000);
const WHITE: C = C::hex(0xffffff);

pub fn load() -> Theme {
    let light = settings::system_light();
    let accent = system_accent(light).unwrap_or(if light { C::hex(0x005fb8) } else { C::hex(0x4cc2ff) });
    // Texte posé sur l'accent : noir ou blanc selon la clarté de l'accent choisi.
    let on_accent = if accent.luminance() > 0.4 { BLACK } else { WHITE };
    if light {
        Theme {
            bg: C::hex(0xf9f9f9),
            text: C::hex(0x1a1a1a),
            dim: C::hex(0x5c5c5c),
            edge: C::rgba(0x000000, 0.07),
            accent,
            on_accent,
            track: C::rgba(0x000000, 0.18),
            fill: C::rgba(0x000000, 0.05),
            thumb: WHITE,
            shadow: C::rgba(0x000000, 0.035),
        }
    } else {
        Theme {
            bg: C::hex(0x2c2c2c),
            text: WHITE,
            dim: C::hex(0xc8c8c8),
            edge: C::rgba(0xffffff, 0.08),
            accent,
            on_accent,
            track: C::rgba(0xffffff, 0.2),
            fill: C::rgba(0xffffff, 0.07),
            thumb: C::hex(0x454545),
            shadow: C::rgba(0x000000, 0.07),
        }
    }
}

/// Accent du système, dans la nuance que WinUI utilise sur ce thème.
fn system_accent(light: bool) -> Option<C> {
    let ui = UISettings::new().ok()?;
    let kind = if light {
        UIColorType::AccentDark1
    } else {
        UIColorType::AccentLight2
    };
    let c = ui.GetColorValue(kind).ok()?;
    Some(C {
        r: c.R as f32 / 255.0,
        g: c.G as f32 / 255.0,
        b: c.B as f32 / 255.0,
        a: 1.0,
    })
}
