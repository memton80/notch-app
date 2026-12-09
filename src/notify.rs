//! Notifications Windows lues avec l'écouteur de notifications.
//!
//! Windows demande l'autorisation une fois (Paramètres > Confidentialité >
//! Notifications). Les applis de bureau ne reçoivent pas l'événement
//! « notification ajoutée » : on relit donc la liste toutes les 1,2 s.

use std::collections::HashSet;
use std::time::Duration;

use windows::Foundation::Size;
use windows::Storage::Streams::IRandomAccessStreamReference;
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus as Status,
};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::core::{Interface, Result};
use windows_time::DateTime;

use crate::imaging::{self, Image};
use crate::log;
use crate::util::{Hwnd, WM_APP_NOTIF, WM_APP_NOTIF_ACCESS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Unknown = 0,
    Allowed = 1,
    Denied = 2,
    Unsupported = 3,
}

impl Access {
    pub fn from_usize(v: usize) -> Self {
        match v {
            1 => Access::Allowed,
            2 => Access::Denied,
            3 => Access::Unsupported,
            _ => Access::Unknown,
        }
    }
}

pub struct Notif {
    pub app: String,
    pub title: String,
    pub body: String,
    pub logo: Option<Image>,
}

pub fn spawn(hwnd: Hwnd) {
    let spawned = std::thread::Builder::new().name("notifications".into()).spawn(move || {
        if let Err(e) = run(hwnd) {
            log!("notifications : arrêt ({e:?})");
        }
    });
    if let Err(e) = spawned {
        log!("notifications : fil non lancé ({e})");
    }
}

fn run(hwnd: Hwnd) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let listener = match UserNotificationListener::Current() {
        Ok(l) => l,
        Err(e) => {
            log!("notifications : non disponibles ({e:?})");
            hwnd.post(WM_APP_NOTIF_ACCESS, Access::Unsupported as usize, 0);
            return Ok(());
        }
    };

    if listener.GetAccessStatus()? == Status::Unspecified {
        match listener.RequestAccessAsync().and_then(|op| op.join()) {
            Ok(s) => log!("notifications : demande d'accès, réponse {s:?}"),
            Err(e) => log!("notifications : demande d'accès impossible ({e:?})"),
        }
    }

    let mut reported = Access::Unknown;
    let mut seen: HashSet<u32> = HashSet::new();
    let mut primed = false;
    let mut errors = 0u32;

    loop {
        let access = match listener.GetAccessStatus() {
            Ok(Status::Allowed) => Access::Allowed,
            Ok(_) => Access::Denied,
            Err(_) => Access::Unsupported,
        };
        if access != reported {
            reported = access;
            log!("notifications : accès {access:?}");
            hwnd.post(WM_APP_NOTIF_ACCESS, access as usize, 0);
        }
        if access != Access::Allowed {
            primed = false;
            std::thread::sleep(Duration::from_secs(5));
            continue;
        }

        match listener
            .GetNotificationsAsync(NotificationKinds::Toast)
            .and_then(|op| op.join())
        {
            Ok(list) => {
                errors = 0;
                let mut now = HashSet::new();
                for i in 0..list.Size().unwrap_or(0) {
                    let Ok(n) = list.GetAt(i) else { continue };
                    let Ok(id) = n.Id() else { continue };
                    now.insert(id);
                    // Au premier passage on note l'existant sans l'afficher.
                    if primed
                        && !seen.contains(&id)
                        && is_recent(&n)
                        && let Some(notif) = extract(&n)
                    {
                        hwnd.post_box(WM_APP_NOTIF, notif);
                    }
                }
                seen = now;
                primed = true;
            }
            Err(e) => {
                errors += 1;
                if errors == 1 || errors % 50 == 0 {
                    log!("notifications : lecture impossible ({e:?})");
                }
            }
        }
        std::thread::sleep(Duration::from_millis(1200));
    }
}

/// Ignore les notifications anciennes qui réapparaissent (centre de notifications rechargé).
fn is_recent(n: &UserNotification) -> bool {
    let Ok(created) = n.CreationTime() else { return true };
    let age = (DateTime::now().universal_time - created.universal_time) as f64 / 10_000_000.0;
    age < 30.0
}

fn extract(n: &UserNotification) -> Option<Notif> {
    let display = n.AppInfo().and_then(|a| a.DisplayInfo()).ok();
    let app = display
        .as_ref()
        .and_then(|d| d.DisplayName().ok())
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();

    let texts = (|| -> Result<Vec<String>> {
        let binding = n
            .Notification()?
            .Visual()?
            .GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
        let elements = binding.GetTextElements()?;
        let mut v = Vec::new();
        for i in 0..elements.Size()? {
            let t = elements.GetAt(i)?.Text()?.to_string_lossy();
            if !t.trim().is_empty() {
                v.push(t.trim().to_string());
            }
        }
        Ok(v)
    })()
    .unwrap_or_default();

    let title = texts.first().cloned().unwrap_or_else(|| app.clone());
    let body = texts.iter().skip(1).cloned().collect::<Vec<_>>().join(" ");
    if title.is_empty() && body.is_empty() {
        return None;
    }
    let logo = display
        .and_then(|d| {
            d.GetLogo(Size {
                Width: 64.0,
                Height: 64.0,
            })
            .ok()
        })
        .and_then(|r| r.cast::<IRandomAccessStreamReference>().ok())
        .and_then(|r| imaging::decode(&r, 64).ok());
    Some(Notif { app, title, body, logo })
}
