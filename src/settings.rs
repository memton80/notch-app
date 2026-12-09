//! Réglages dans le registre de l'utilisateur (HKCU), sans fichier de configuration.

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};
use windows::core::{PCWSTR, w};

use crate::util::wide;

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("Notch");
const APP_KEY: PCWSTR = w!("Software\\Notch");
const THEME_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");

fn get_dword(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    (r == ERROR_SUCCESS).then_some(value)
}

fn set_dword(key: PCWSTR, name: PCWSTR, value: u32) {
    unsafe {
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            REG_DWORD.0,
            Some(&value as *const u32 as *const _),
            size_of::<u32>() as u32,
        );
    }
}

/// Affiche le petit onglet avec l'heure quand rien ne se passe.
pub fn show_idle() -> bool {
    get_dword(APP_KEY, w!("ShowIdle")).is_none_or(|v| v != 0)
}

pub fn set_show_idle(on: bool) {
    set_dword(APP_KEY, w!("ShowIdle"), on as u32);
}

/// Thème clair de Windows pour les éléments du système (barre des tâches, menus).
pub fn system_light() -> bool {
    get_dword(THEME_KEY, w!("SystemUsesLightTheme")).is_some_and(|v| v != 0)
}

/// Lancement à l'ouverture de session.
pub fn autostart() -> bool {
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, RRF_RT_REG_SZ, None, None, None) };
    r == ERROR_SUCCESS
}

pub fn set_autostart(on: bool) {
    unsafe {
        if on {
            let Ok(exe) = std::env::current_exe() else { return };
            let cmd = wide(&format!("\"{}\"", exe.display()));
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                RUN_VALUE,
                REG_SZ.0,
                Some(cmd.as_ptr() as *const _),
                (cmd.len() * 2) as u32,
            );
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE);
        }
    }
}

/// Si le lancement automatique est actif, met à jour le chemin (l'exe a pu être déplacé).
pub fn refresh_autostart() {
    if autostart() {
        set_autostart(true);
    }
}
