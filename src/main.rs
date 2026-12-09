//! Notch : une pastille dynamique en haut de l'écran Windows, style « Fluent natif ».
//!
//! Tout est en Rust : fenêtre Win32 superposée, dessin Direct2D, texte DirectWrite,
//! musique via les contrôles multimédias de Windows, volume via l'API audio,
//! notifications via l'écouteur de notifications.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod anim;
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod gfx;
#[cfg(windows)]
mod imaging;
#[cfg(windows)]
mod island;
#[cfg(windows)]
mod log;
#[cfg(windows)]
mod media;
#[cfg(windows)]
mod notify;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod theme;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod util;
#[cfg(windows)]
mod volume;

#[cfg(windows)]
fn main() {
    log::init();
    std::panic::set_hook(Box::new(|info| {
        log::write(&format!("panique : {info}"));
    }));
    log::write(&format!("Notch {} démarre", env!("CARGO_PKG_VERSION")));
    if let Err(e) = app::run() {
        log::write(&format!("arrêt sur erreur : {e:?}"));
    }
    log::write("fin");
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Notch ne fonctionne que sous Windows.");
}
