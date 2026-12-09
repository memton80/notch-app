//! Petits outils partagés : messages entre fils d'exécution et chaînes UTF-16.

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

/// Nouvelle fiche musique (`Box<media::Snapshot>` dans lParam).
pub const WM_APP_MEDIA: u32 = WM_APP + 1;
/// Nouvelle pochette (`Box<media::Cover>` dans lParam).
pub const WM_APP_COVER: u32 = WM_APP + 2;
/// Volume changé : wParam = niveau × 1000, lParam = 1 si muet.
pub const WM_APP_VOLUME: u32 = WM_APP + 3;
/// La sortie audio par défaut a changé.
pub const WM_APP_AUDIO_DEVICE: u32 = WM_APP + 4;
/// Nouvelle notification (`Box<notify::Notif>` dans lParam).
pub const WM_APP_NOTIF: u32 = WM_APP + 5;
/// État de l'accès aux notifications : wParam = `notify::Access`.
pub const WM_APP_NOTIF_ACCESS: u32 = WM_APP + 6;
/// Clic sur l'icône de la zone de notification.
pub const WM_APP_TRAY: u32 = WM_APP + 7;

/// Poignée de fenêtre transportable d'un fil à l'autre.
#[derive(Clone, Copy, Debug)]
pub struct Hwnd(isize);

impl Hwnd {
    pub fn new(h: HWND) -> Self {
        Self(h.0 as isize)
    }

    pub fn get(self) -> HWND {
        HWND(self.0 as *mut core::ffi::c_void)
    }

    pub fn post(self, msg: u32, w: usize, l: isize) {
        unsafe {
            let _ = PostMessageW(Some(self.get()), msg, WPARAM(w), LPARAM(l));
        }
    }

    /// Envoie une valeur à la fenêtre ; elle la récupère avec [`unbox`].
    pub fn post_box<T>(self, msg: u32, value: T) {
        let p = Box::into_raw(Box::new(value));
        let sent = unsafe { PostMessageW(Some(self.get()), msg, WPARAM(0), LPARAM(p as isize)) };
        if sent.is_err() {
            drop(unsafe { Box::from_raw(p) });
        }
    }
}

/// Récupère une valeur envoyée par [`Hwnd::post_box`].
///
/// # Safety
/// `l` doit venir d'un `post_box::<T>` pour ce même message, et n'être lu qu'une fois.
pub unsafe fn unbox<T>(l: LPARAM) -> Box<T> {
    unsafe { Box::from_raw(l.0 as *mut T) }
}

/// Chaîne terminée par zéro pour les API Win32.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Durée en « m:ss », ou « h:mm:ss » au-delà d'une heure.
pub fn clock(secs: f64) -> String {
    let s = secs.max(0.0).round() as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::clock;

    #[test]
    fn clock_formats() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(82.0), "1:22");
        assert_eq!(clock(3725.0), "1:02:05");
        assert_eq!(clock(-4.0), "0:00");
    }
}
