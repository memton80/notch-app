//! Les activités de la pastille : tailles, mise en page et dessin, style Fluent natif.
//!
//! Mesures reprises de la maquette « Fluent natif » : la pastille pend du bord
//! de l'écran, coins du bas à 8 px, texte sur l'échelle Windows (12 / 14 px).

use windows::core::Result;

use crate::gfx::{Align, Font, Gfx, R};
use crate::imaging::Image;
use crate::notify::Notif;
use crate::theme::{C, Theme};
use crate::util::clock;

/// Taille de la fenêtre (DIP) : assez grande pour la plus grande activité et son ombre.
pub const WIN_W: f32 = 420.0;
pub const WIN_H: f32 = 196.0;
/// Rayon des coins du bas, celui des fenêtres de Windows 11.
const RADIUS: f32 = 8.0;

const GLYPH_PLAY: &str = "\u{E768}";
const GLYPH_PAUSE: &str = "\u{E769}";
const GLYPH_PREV: &str = "\u{E892}";
const GLYPH_NEXT: &str = "\u{E893}";
const GLYPH_MUTE: &str = "\u{E74F}";
const GLYPH_VOL: [&str; 4] = ["\u{E992}", "\u{E993}", "\u{E994}", "\u{E995}"];
const GLYPH_MUSIC: &str = "\u{E8D6}";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Rien à montrer et l'heure au repos est masquée.
    Hidden,
    Repos,
    Musique,
    Lecteur,
    Notif,
    Volume,
    Minuteur,
    Termine,
}

impl View {
    pub fn size(self) -> (f32, f32) {
        match self {
            View::Hidden => (0.0, 0.0),
            View::Repos => (88.0, 28.0),
            View::Musique => (264.0, 36.0),
            View::Lecteur => (360.0, 164.0),
            View::Notif => (364.0, 76.0),
            View::Volume => (288.0, 44.0),
            View::Minuteur => (208.0, 36.0),
            View::Termine => (248.0, 36.0),
        }
    }

    /// Le contenu bouge en continu (égaliseur).
    pub fn has_eq(self) -> bool {
        matches!(self, View::Musique | View::Lecteur)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Prev,
    Play,
    Next,
}

pub struct MediaView<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub playing: bool,
    pub pos: f64,
    pub dur: f64,
    pub cover: Option<&'a Image>,
}

/// Tout ce qu'il faut pour dessiner une image.
pub struct Scene<'a> {
    pub clock: String,
    pub media: Option<MediaView<'a>>,
    pub volume: (f32, bool),
    /// Temps restant et durée totale du minuteur, en secondes.
    pub timer: Option<(f64, f64)>,
    pub notif: Option<&'a Notif>,
    pub hover: Option<Button>,
    /// Secondes écoulées, pour l'égaliseur ; `None` si les animations sont coupées.
    pub t: Option<f32>,
}

/// Contour de la pastille de taille `size` : centré, collé au bord du haut.
pub fn shape(size: (f32, f32)) -> R {
    R::new((WIN_W - size.0) / 2.0, 0.0, size.0, size.1)
}

/// Boutons du lecteur ouvert.
pub fn buttons() -> [(Button, R); 3] {
    let b = shape(View::Lecteur.size());
    let x0 = b.x + (b.w - 128.0) / 2.0;
    let y = b.y + 112.0;
    [
        (Button::Prev, R::new(x0, y, 40.0, 36.0)),
        (Button::Play, R::new(x0 + 44.0, y, 40.0, 36.0)),
        (Button::Next, R::new(x0 + 88.0, y, 40.0, 36.0)),
    ]
}

/// Dessine la pastille : fond à la taille animée `size`, contenu de `view`
/// posé à sa taille finale et dévoilé avec l'opacité `reveal` (0 à 1).
pub fn draw(g: &mut Gfx, th: &Theme, view: View, size: (f32, f32), reveal: f32, scene: &Scene) -> Result<()> {
    let (w, h) = size;
    if w < 1.0 || h < 1.0 {
        return Ok(());
    }
    let x = (WIN_W - w) / 2.0;
    let bg = if view == View::Termine { th.accent } else { th.bg };

    // Ombre courte, comme celle des menus volants de Windows.
    for i in 1..=6 {
        let f = i as f32;
        g.fill_rrect(
            R::new(x - f, -RADIUS, w + 2.0 * f, h + RADIUS + f * 1.4),
            RADIUS + f,
            th.shadow.alpha(1.0 - f / 7.0),
        );
    }
    // Le haut dépasse de l'écran : seuls les coins du bas sont arrondis.
    let outline = R::new(x, -RADIUS, w, h + RADIUS);
    g.fill_rrect(outline, RADIUS, bg);
    g.stroke_rrect(
        R::new(x + 0.5, -RADIUS, w - 1.0, h + RADIUS - 0.5),
        RADIUS - 0.5,
        th.edge,
        1.0,
    );

    if reveal <= 0.01 {
        return Ok(());
    }
    g.push_clip(outline, RADIUS, reveal)?;
    g.scale_around(WIN_W / 2.0, 0.0, 0.94 + 0.06 * reveal);
    let r = content(g, th, view, shape(view.size()), scene);
    g.reset_transform();
    g.pop_clip();
    r
}

fn content(g: &mut Gfx, th: &Theme, view: View, b: R, s: &Scene) -> Result<()> {
    match view {
        View::Hidden => Ok(()),
        View::Repos => g.text(&s.clock, Font::Caption, b, Align::Center, th.text),
        View::Musique => musique(g, th, b, s),
        View::Lecteur => lecteur(g, th, b, s),
        View::Notif => notif(g, th, b, s),
        View::Volume => volume(g, th, b, s),
        View::Minuteur => minuteur(g, th, b, s),
        View::Termine => termine(g, th, b),
    }
}

fn cover(g: &mut Gfx, th: &Theme, img: Option<&Image>, r: R) -> Result<()> {
    match img {
        Some(img) => g.image(img, r, 4.0),
        None => {
            g.fill_rrect(r, 4.0, th.fill);
            g.text(GLYPH_MUSIC, Font::Icon, r, Align::Center, th.dim)
        }
    }
}

/// Égaliseur : quatre barres qui montent et descendent à des rythmes différents.
fn eq(g: &Gfx, x: f32, cy: f32, t: Option<f32>, playing: bool, c: C) {
    const PERIOD: [f32; 4] = [0.9, 0.7, 1.1, 0.8];
    const PHASE: [f32; 4] = [0.0, 0.3, 0.5, 0.2];
    for i in 0..4 {
        let v = match t {
            Some(t) if playing => 0.25 + 0.75 * (0.5 - 0.5 * (std::f32::consts::PI * (t + PHASE[i]) / PERIOD[i]).cos()),
            _ => 0.35,
        };
        let bh = 16.0 * v;
        g.fill_rrect(R::new(x + i as f32 * 5.0, cy - bh / 2.0, 3.0, bh), 1.5, c);
    }
}

fn musique(g: &mut Gfx, th: &Theme, b: R, s: &Scene) -> Result<()> {
    let Some(m) = &s.media else { return Ok(()) };
    cover(g, th, m.cover, R::new(b.x + 6.0, b.y + 6.0, 24.0, 24.0))?;
    let title = if m.title.is_empty() { m.artist } else { m.title };
    g.text(
        title,
        Font::Body,
        R::new(b.x + 40.0, b.y, b.w - 40.0 - 14.0 - 18.0 - 10.0, b.h),
        Align::Start,
        th.text,
    )?;
    eq(g, b.x + b.w - 14.0 - 18.0, b.y + b.h / 2.0, s.t, m.playing, th.accent);
    Ok(())
}

fn lecteur(g: &mut Gfx, th: &Theme, b: R, s: &Scene) -> Result<()> {
    let Some(m) = &s.media else { return Ok(()) };
    cover(g, th, m.cover, R::new(b.x + 16.0, b.y + 16.0, 56.0, 56.0))?;
    let tx = b.x + 86.0;
    let tw = b.w - 86.0 - 16.0 - 18.0 - 14.0;
    g.text(
        m.title,
        Font::Strong,
        R::new(tx, b.y + 24.0, tw, 20.0),
        Align::Start,
        th.text,
    )?;
    g.text(
        m.artist,
        Font::Caption,
        R::new(tx, b.y + 44.0, tw, 16.0),
        Align::Start,
        th.dim,
    )?;
    eq(g, b.x + b.w - 16.0 - 18.0, b.y + 28.0, s.t, m.playing, th.accent);

    // Barre de lecture, cachée si la durée est inconnue (direct, radio).
    if m.dur > 0.0 {
        let y = b.y + 84.0;
        g.text(
            &clock(m.pos),
            Font::Caption,
            R::new(b.x + 16.0, y, 40.0, 16.0),
            Align::Start,
            th.dim,
        )?;
        g.text(
            &format!("-{}", clock(m.dur - m.pos)),
            Font::Caption,
            R::new(b.x + b.w - 56.0, y, 40.0, 16.0),
            Align::End,
            th.dim,
        )?;
        let track = R::new(b.x + 64.0, y + 6.5, b.w - 128.0, 3.0);
        g.fill_rrect(track, 1.5, th.track);
        let frac = (m.pos / m.dur).clamp(0.0, 1.0) as f32;
        if frac > 0.0 {
            g.fill_rrect(
                R::new(track.x, track.y, (track.w * frac).max(3.0), track.h),
                1.5,
                th.accent,
            );
        }
    }

    for (button, r) in buttons() {
        let glyph = match button {
            Button::Prev => GLYPH_PREV,
            Button::Play if m.playing => GLYPH_PAUSE,
            Button::Play => GLYPH_PLAY,
            Button::Next => GLYPH_NEXT,
        };
        let hovered = s.hover == Some(button);
        let ink = if button == Button::Play {
            g.fill_rrect(r, 4.0, if hovered { th.accent.alpha(0.9) } else { th.accent });
            th.on_accent
        } else {
            if hovered {
                g.fill_rrect(r, 4.0, th.fill);
            }
            th.text
        };
        g.text(glyph, Font::Icon, r, Align::Center, ink)?;
    }
    Ok(())
}

fn notif(g: &mut Gfx, th: &Theme, b: R, s: &Scene) -> Result<()> {
    let Some(n) = s.notif else { return Ok(()) };
    let tile = R::new(b.x + 16.0, b.y + 22.0, 32.0, 32.0);
    match &n.logo {
        Some(img) => g.image(img, tile, 4.0)?,
        None => {
            g.fill_rrect(tile, 4.0, th.accent);
            let letter: String = n
                .app
                .chars()
                .chain(n.title.chars())
                .take(1)
                .flat_map(char::to_uppercase)
                .collect();
            g.text(&letter, Font::Strong, tile, Align::Center, th.on_accent)?;
        }
    }
    let x = b.x + 60.0;
    let w = b.w - 60.0 - 16.0;
    let app_w = g.measure(&n.app, Font::Caption).min(w * 0.4);
    if app_w > 0.0 {
        g.text(
            &n.app,
            Font::Caption,
            R::new(x + w - app_w, b.y + 12.0, app_w, 20.0),
            Align::End,
            th.dim,
        )?;
    }
    g.text(
        &n.title,
        Font::Strong,
        R::new(x, b.y + 12.0, w - app_w - 8.0, 20.0),
        Align::Start,
        th.text,
    )?;
    if !n.body.is_empty() {
        g.text_wrap(&n.body, Font::Caption, R::new(x, b.y + 33.0, w, 32.0), th.dim)?;
    }
    Ok(())
}

fn volume(g: &mut Gfx, th: &Theme, b: R, s: &Scene) -> Result<()> {
    let (level, muted) = s.volume;
    let glyph = if muted {
        GLYPH_MUTE
    } else if level < 0.01 {
        GLYPH_VOL[0]
    } else if level < 0.34 {
        GLYPH_VOL[1]
    } else if level < 0.67 {
        GLYPH_VOL[2]
    } else {
        GLYPH_VOL[3]
    };
    g.text(
        glyph,
        Font::Icon,
        R::new(b.x + 12.0, b.y, 24.0, b.h),
        Align::Center,
        th.text,
    )?;

    let cy = b.y + b.h / 2.0;
    let track = R::new(b.x + 48.0, cy - 2.0, b.w - 48.0 - 56.0, 4.0);
    g.fill_rrect(track, 2.0, th.track);
    let on = if muted { th.dim } else { th.accent };
    let fx = track.x + track.w * level.clamp(0.0, 1.0);
    if fx > track.x {
        g.fill_rrect(R::new(track.x, track.y, fx - track.x, track.h), 2.0, on);
    }
    // Curseur façon Windows : disque clair, point d'accent au centre.
    g.fill_circle(fx, cy, 10.0, th.thumb);
    g.stroke_circle(fx, cy, 10.0, th.edge, 1.0);
    g.fill_circle(fx, cy, 5.0, on);

    let value = format!("{}", (level * 100.0).round() as i32);
    g.text(
        &value,
        Font::Body,
        R::new(b.x + b.w - 16.0 - 30.0, b.y, 30.0, b.h),
        Align::End,
        if muted { th.dim } else { th.text },
    )
}

fn minuteur(g: &mut Gfx, th: &Theme, b: R, s: &Scene) -> Result<()> {
    let Some((left, total)) = s.timer else { return Ok(()) };
    let (cx, cy) = (b.x + 14.0 + 9.0, b.y + b.h / 2.0);
    g.stroke_circle(cx, cy, 8.0, th.track, 2.6);
    g.arc(cx, cy, 8.0, (left / total.max(1.0)) as f32, th.accent, 2.6)?;
    g.text(
        "Minuteur",
        Font::Body,
        R::new(b.x + 42.0, b.y, 90.0, b.h),
        Align::Start,
        th.dim,
    )?;
    g.text(
        &clock(left.ceil()),
        Font::Strong,
        R::new(b.x + b.w - 14.0 - 70.0, b.y, 70.0, b.h),
        Align::End,
        th.text,
    )
}

fn termine(g: &mut Gfx, th: &Theme, b: R) -> Result<()> {
    let (cx, cy) = (b.x + 14.0 + 9.0, b.y + b.h / 2.0);
    g.stroke_circle(cx, cy, 8.0, th.on_accent, 2.6);
    g.text(
        "Minuteur terminé",
        Font::Strong,
        R::new(b.x + 42.0, b.y, 140.0, b.h),
        Align::Start,
        th.on_accent,
    )?;
    g.text(
        "OK",
        Font::Caption,
        R::new(b.x + b.w - 14.0 - 40.0, b.y, 40.0, b.h),
        Align::End,
        th.on_accent,
    )
}
