//! Journal dans %LOCALAPPDATA%\Notch\notch.log, remis à zéro à chaque lancement.

use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static FILE: Mutex<Option<File>> = Mutex::new(None);
static START: OnceLock<Instant> = OnceLock::new();

pub fn dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Notch"))
}

pub fn init() {
    START.get_or_init(Instant::now);
    let Some(d) = dir() else { return };
    let _ = fs::create_dir_all(&d);
    if let Ok(f) = File::create(d.join("notch.log"))
        && let Ok(mut g) = FILE.lock()
    {
        *g = Some(f);
    }
}

pub fn write(msg: &str) {
    let t = START.get().map_or(0.0, |s| s.elapsed().as_secs_f64());
    if let Ok(mut g) = FILE.lock()
        && let Some(f) = g.as_mut()
    {
        let _ = writeln!(f, "[{t:9.3}] {msg}");
    }
    #[cfg(debug_assertions)]
    eprintln!("[{t:9.3}] {msg}");
}

#[macro_export]
macro_rules! log {
    ($($t:tt)*) => { $crate::log::write(&format!($($t)*)) };
}
