//! Musique : contrôles multimédias de Windows (GSMTC).
//!
//! Marche avec tout lecteur que Windows affiche dans son panneau multimédia
//! (Spotify, navigateurs, lecteur Windows…). Un fil dédié fait les appels
//! bloquants et envoie des fiches à la fenêtre.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::core::Result;
use windows_time::DateTime;

use crate::imaging::{self, Image};
use crate::log;
use crate::util::{Hwnd, WM_APP_COVER, WM_APP_MEDIA};

pub enum Cmd {
    /// Relire la fiche ; `props` : le titre ou la pochette ont pu changer.
    Refresh {
        props: bool,
    },
    /// Le lecteur au premier plan a changé.
    Session,
    Toggle,
    Next,
    Prev,
}

/// Ce que la pastille affiche du morceau en cours.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub has: bool,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Position en secondes au moment de la fiche.
    pub pos: f64,
    /// Durée en secondes (0 si inconnue, par exemple un direct).
    pub dur: f64,
    /// Clé du morceau : relie une pochette à sa fiche.
    pub key: u64,
}

pub struct Cover {
    pub key: u64,
    pub img: Option<Image>,
}

pub fn spawn(hwnd: Hwnd) -> Sender<Cmd> {
    let (tx, rx) = mpsc::channel();
    let events = tx.clone();
    let spawned = std::thread::Builder::new().name("musique".into()).spawn(move || {
        if let Err(e) = run(hwnd, events, rx) {
            log!("musique : arrêt ({e:?})");
        }
    });
    if let Err(e) = spawned {
        log!("musique : fil non lancé ({e})");
    }
    tx
}

struct Bound {
    session: Session,
    tokens: [i64; 3],
}

impl Bound {
    fn unbind(self) {
        let s = &self.session;
        let _ = s.RemoveMediaPropertiesChanged(self.tokens[0]);
        let _ = s.RemovePlaybackInfoChanged(self.tokens[1]);
        let _ = s.RemoveTimelinePropertiesChanged(self.tokens[2]);
    }
}

fn run(hwnd: Hwnd, tx: Sender<Cmd>, rx: Receiver<Cmd>) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let manager = Manager::RequestAsync()?.join()?;
    let t = tx.clone();
    manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
        let _ = t.send(Cmd::Session);
        Ok(())
    }))?;
    log!("musique : prêt");

    let mut bound: Option<Bound> = None;
    let mut rebind = true;
    let mut props = true;
    let mut last_key = 0u64;

    loop {
        // Regroupe les événements arrivés en rafale.
        let mut first = match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(cmd) => Some(cmd),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let mut actions = Vec::new();
        while let Some(cmd) = first.take().or_else(|| rx.try_recv().ok()) {
            match cmd {
                Cmd::Refresh { props: p } => props |= p,
                Cmd::Session => {
                    rebind = true;
                    props = true;
                }
                other => actions.push(other),
            }
        }

        if rebind {
            rebind = false;
            if let Some(b) = bound.take() {
                b.unbind();
            }
            bound = manager.GetCurrentSession().ok().and_then(|s| bind(s, &tx).ok());
        }

        if let Some(b) = &bound {
            for a in actions {
                let r = match a {
                    Cmd::Toggle => b.session.TryTogglePlayPauseAsync().and_then(|op| op.join()),
                    Cmd::Next => b.session.TrySkipNextAsync().and_then(|op| op.join()),
                    Cmd::Prev => b.session.TrySkipPreviousAsync().and_then(|op| op.join()),
                    _ => Ok(true),
                };
                if let Err(e) = r {
                    log!("musique : commande refusée ({e:?})");
                }
            }
        }

        let snap = match &bound {
            Some(b) => snapshot(&b.session).unwrap_or_else(|e| {
                log!("musique : lecture impossible ({e:?})");
                Snapshot::default()
            }),
            None => Snapshot::default(),
        };

        // Nouvelle pochette quand le morceau change, ou quand le lecteur l'envoie en retard.
        if let Some(b) = &bound
            && snap.has
            && (props || snap.key != last_key)
        {
            last_key = snap.key;
            let img = b
                .session
                .TryGetMediaPropertiesAsync()
                .and_then(|op| op.join())
                .and_then(|p| p.Thumbnail())
                .and_then(|t| imaging::decode(&t, 112))
                .ok();
            hwnd.post_box(WM_APP_COVER, Cover { key: snap.key, img });
        }
        props = false;
        hwnd.post_box(WM_APP_MEDIA, snap);
    }

    if let Some(b) = bound.take() {
        b.unbind();
    }
    Ok(())
}

fn bind(session: Session, tx: &Sender<Cmd>) -> Result<Bound> {
    let (a, b, c) = (tx.clone(), tx.clone(), tx.clone());
    let t0 = session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
        let _ = a.send(Cmd::Refresh { props: true });
        Ok(())
    }))?;
    let t1 = session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
        let _ = b.send(Cmd::Refresh { props: false });
        Ok(())
    }))?;
    let t2 = session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
        let _ = c.send(Cmd::Refresh { props: false });
        Ok(())
    }))?;
    if let Ok(id) = session.SourceAppUserModelId() {
        log!("musique : lecteur {}", id.to_string_lossy());
    }
    Ok(Bound {
        session,
        tokens: [t0, t1, t2],
    })
}

fn snapshot(s: &Session) -> Result<Snapshot> {
    let props = s.TryGetMediaPropertiesAsync()?.join()?;
    let title = props.Title()?.to_string_lossy();
    let artist = props.Artist()?.to_string_lossy();
    let playing = s.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing;

    let tl = s.GetTimelineProperties()?;
    let ticks = |v: i64| v as f64 / 10_000_000.0;
    let start = ticks(tl.StartTime()?.duration);
    let dur = (ticks(tl.EndTime()?.duration) - start).max(0.0);
    let mut pos = ticks(tl.Position()?.duration) - start;
    if playing {
        // La position date de la dernière mise à jour du lecteur : on avance d'autant.
        let since = ticks(DateTime::now().universal_time - tl.LastUpdatedTime()?.universal_time);
        if (0.0..3600.0).contains(&since) {
            pos += since;
        }
    }
    if dur > 0.0 {
        pos = pos.clamp(0.0, dur);
    }

    let app = s
        .SourceAppUserModelId()
        .map(|h| h.to_string_lossy())
        .unwrap_or_default();
    let mut hasher = DefaultHasher::new();
    (&app, &title, &artist).hash(&mut hasher);

    Ok(Snapshot {
        has: !title.is_empty() || !artist.is_empty(),
        title,
        artist,
        playing,
        pos: pos.max(0.0),
        dur,
        key: hasher.finish(),
    })
}
