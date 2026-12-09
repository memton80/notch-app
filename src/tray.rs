//! Icône dans la zone de notification et menu.

use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, GetSystemMetrics, HICON, HMENU, IDI_APPLICATION,
    IMAGE_ICON, LR_DEFAULTCOLOR, LoadIconW, LoadImageW, MENU_ITEM_FLAGS, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR,
    MF_STRING, PostMessageW, SM_CXSMICON, SM_CYSMICON, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, WM_NULL,
};
use windows::core::{PCWSTR, Result};

use crate::util::{WM_APP_TRAY, wide};

pub fn icon() -> HICON {
    unsafe {
        let module = GetModuleHandleW(None).unwrap_or_default();
        let (cx, cy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        // L'icône du .exe a l'identifiant 1 (voir build.rs).
        match LoadImageW(Some(module.into()), PCWSTR(1 as _), IMAGE_ICON, cx, cy, LR_DEFAULTCOLOR) {
            Ok(h) => HICON(h.0),
            Err(_) => LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
        }
    }
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    let tip: Vec<u16> = "Notch".encode_utf16().collect();
    nid.szTip[..tip.len()].copy_from_slice(&tip);
    nid
}

pub fn add(hwnd: HWND, icon: HICON) {
    let mut nid = data(hwnd);
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_APP_TRAY;
    nid.hIcon = icon;
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

pub fn remove(hwnd: HWND) {
    let nid = data(hwnd);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

/// Une ligne de menu.
pub enum Item {
    Action {
        id: u32,
        label: String,
        checked: bool,
        enabled: bool,
    },
    Sub {
        label: String,
        items: Vec<Item>,
    },
    Separator,
}

impl Item {
    pub fn action(id: u32, label: &str) -> Self {
        Item::Action {
            id,
            label: label.into(),
            checked: false,
            enabled: true,
        }
    }

    pub fn check(id: u32, label: &str, checked: bool) -> Self {
        Item::Action {
            id,
            label: label.into(),
            checked,
            enabled: true,
        }
    }

    pub fn disabled(id: u32, label: &str) -> Self {
        Item::Action {
            id,
            label: label.into(),
            checked: false,
            enabled: false,
        }
    }
}

fn build(items: &[Item]) -> Result<HMENU> {
    unsafe {
        let menu = CreatePopupMenu()?;
        for item in items {
            match item {
                Item::Action {
                    id,
                    label,
                    checked,
                    enabled,
                } => {
                    let mut flags: MENU_ITEM_FLAGS = MF_STRING;
                    if *checked {
                        flags |= MF_CHECKED;
                    }
                    if !*enabled {
                        flags |= MF_GRAYED;
                    }
                    let text = wide(label);
                    AppendMenuW(menu, flags, *id as usize, PCWSTR(text.as_ptr()))?;
                }
                Item::Sub { label, items } => {
                    let sub = build(items)?;
                    let text = wide(label);
                    AppendMenuW(menu, MF_POPUP, sub.0 as usize, PCWSTR(text.as_ptr()))?;
                }
                Item::Separator => AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null())?,
            }
        }
        Ok(menu)
    }
}

/// Affiche le menu sous le curseur et rend l'identifiant choisi (0 si rien).
pub fn popup(hwnd: HWND, items: &[Item]) -> u32 {
    let Ok(menu) = build(items) else { return 0 };
    unsafe {
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            pt.x,
            pt.y,
            None,
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        cmd.0 as u32
    }
}
