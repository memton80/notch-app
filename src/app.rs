//! Fenêtre, boucle de messages et logique d'affichage de la pastille.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_NODEFAULT};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, HICON, HWND_TOPMOST, IDC_ARROW,
    KillTimer, LoadCursorW, MA_NOACTIVATE, MSG, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW,
    SPI_GETCLIENTAREAANIMATION, SW_HIDE, SW_SHOWNOACTIVATE, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetTimer, SetWindowPos, ShowWindow, SystemParametersInfoW, TranslateMessage,
    WM_CONTEXTMENU, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_DWMCOLORIZATIONCOLORCHANGED, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_THEMECHANGED, WM_TIMER,
    WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{BOOL, Error, PCSTR, PCWSTR, Result, w};

use crate::anim::{self, Tween};
use crate::gfx::Gfx;
use crate::island::{self, Button, MediaView, Scene, View, WIN_H, WIN_W};
use crate::media::{self, Cover, Snapshot};
use crate::notify::{self, Access, Notif};
use crate::theme::{self, Theme};
use crate::tray::{self, Item};
use crate::util::{
    Hwnd, WM_APP_AUDIO_DEVICE, WM_APP_COVER, WM_APP_MEDIA, WM_APP_NOTIF, WM_APP_NOTIF_ACCESS, WM_APP_TRAY,
    WM_APP_VOLUME, unbox, wide,
};
use crate::volume::Audio;
use crate::{log, settings};

/// Envoyé par TrackMouseEvent quand la souris quitte la pastille.
const WM_MOUSELEAVE: u32 = 0x02A3;

const T_TICK: usize = 1;
const T_FRAME: usize = 2;
const T_COLLAPSE: usize = 3;

/// Combien de temps chaque activité passagère reste affichée.
const VOLUME_SHOWN: Duration = Duration::from_millis(1600);
const NOTIF_SHOWN: Duration = Duration::from_secs(6);
const DONE_SHOWN: Duration = Duration::from_secs(30);
/// Musique en pause : la pastille la garde encore ce temps-là.
const PAUSE_KEPT: Duration = Duration::from_secs(30);

const CMD_TIMER: u32 = 1000;
const CMD_TIMER_STOP: u32 = 2000;
const CMD_AUTOSTART: u32 = 2001;
const CMD_SHOW_IDLE: u32 = 2002;
const CMD_NOTIF_SETTINGS: u32 = 2003;
const CMD_OPEN_LOG: u32 = 2004;
const CMD_QUIT: u32 = 2099;
const TIMER_PRESETS: [u32; 8] = [1, 3, 5, 10, 15, 25, 45, 60];

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _instance_lock = CreateMutexW(None, true, w!("Local\\Notch.Pastille"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            log!("déjà lancé, on s'arrête");
            return Ok(());
        }
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        allow_dark_menus();
        settings::refresh_autostart();

        let module = GetModuleHandleW(None)?;
        let class = w!("NotchPastille");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: module.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class,
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 {
            return Err(Error::from_thread());
        }
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            w!("Notch"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(module.into()),
            None,
        )?;

        let app = App::new(hwnd)?;
        APP.with(|cell| *cell.borrow_mut() = Some(app));
        with_app(App::start);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.with(|cell| drop(cell.borrow_mut().take()));
    }
    Ok(())
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

enum Out {
    Done,
    Menu,
    Default,
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        _ => {}
    }
    // Le menu ouvre sa propre boucle de messages : on le montre hors de l'emprunt de `App`.
    match with_app(|app| app.on_message(msg, wp, lp)) {
        Some(Out::Done) => LRESULT(0),
        Some(Out::Menu) => {
            show_menu(hwnd);
            LRESULT(0)
        }
        Some(Out::Default) | None => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

fn show_menu(hwnd: HWND) {
    let Some(items) = with_app(|app| app.menu_items()) else {
        return;
    };
    let cmd = tray::popup(hwnd, &items);
    if cmd != 0 {
        with_app(|app| app.command(cmd));
    }
}

/// Menus sombres quand Windows est en mode sombre (fonction non documentée d'uxtheme,
/// utilisée par l'Explorateur ; sans effet si elle n'existe pas).
fn allow_dark_menus() {
    unsafe {
        let Ok(ux) = LoadLibraryW(w!("uxtheme.dll")) else {
            return;
        };
        if let Some(f) = GetProcAddress(ux, PCSTR(135 as *const u8)) {
            let set_preferred_app_mode: extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            set_preferred_app_mode(1);
        }
        if let Some(f) = GetProcAddress(ux, PCSTR(136 as *const u8)) {
            let flush_menu_themes: extern "system" fn() = std::mem::transmute(f);
            flush_menu_themes();
        }
    }
}

fn animations_enabled() -> bool {
    let mut on = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut on as *mut BOOL as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    on.as_bool()
}

fn fullscreen_app() -> bool {
    unsafe { SHQueryUserNotificationState() }
        .map(|s| s == QUNS_BUSY || s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE)
        .unwrap_or(false)
}

fn local_clock() -> (String, u16) {
    let t = unsafe { GetLocalTime() };
    (format!("{:02}:{:02}", t.wHour, t.wMinute), t.wHour * 60 + t.wMinute)
}

fn open(target: &str) {
    let target = wide(target);
    unsafe {
        ShellExecuteW(None, w!("open"), PCWSTR(target.as_ptr()), None, None, SW_SHOWNORMAL);
    }
}

struct App {
    hwnd: HWND,
    gfx: Gfx,
    theme: Theme,
    animations: bool,
    origin: (i32, i32),
    started: Instant,

    view: View,
    size: (f32, f32),
    tween: Option<Tween>,
    revealed_at: Instant,
    frame_ms: u32,

    media: Snapshot,
    media_at: Instant,
    paused_since: Option<Instant>,
    cover: Option<Cover>,
    media_tx: Sender<media::Cmd>,
    expanded: bool,

    audio: Option<Audio>,
    volume: (f32, bool),
    volume_until: Option<Instant>,

    notifs: VecDeque<Notif>,
    notif_until: Option<Instant>,
    notif_access: Access,

    timer: Option<(Instant, Duration)>,
    timer_done: Option<Instant>,

    hover: Option<Button>,
    inside: bool,
    hidden: bool,
    show_idle: bool,
    minute: u16,
    last_slow: Instant,
    icon: HICON,
    taskbar_created: u32,
}

impl App {
    fn new(hwnd: HWND) -> Result<Self> {
        let h = Hwnd::new(hwnd);
        let audio = Audio::new(h).map_err(|e| log!("volume : indisponible ({e:?})")).ok();
        let volume = audio.as_ref().and_then(Audio::get).unwrap_or((0.0, false));
        let media_tx = media::spawn(h);
        notify::spawn(h);
        let now = Instant::now();
        Ok(Self {
            hwnd,
            gfx: Gfx::new()?,
            theme: theme::load(),
            animations: animations_enabled(),
            origin: (0, 0),
            started: now,
            view: View::Hidden,
            size: (0.0, 0.0),
            tween: None,
            revealed_at: now,
            frame_ms: 0,
            media: Snapshot::default(),
            media_at: now,
            paused_since: None,
            cover: None,
            media_tx,
            expanded: false,
            audio,
            volume,
            volume_until: None,
            notifs: VecDeque::new(),
            notif_until: None,
            notif_access: Access::Unknown,
            timer: None,
            timer_done: None,
            hover: None,
            inside: false,
            hidden: false,
            show_idle: settings::show_idle(),
            minute: u16::MAX,
            last_slow: now,
            icon: tray::icon(),
            taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
        })
    }

    fn start(&mut self) {
        self.place();
        tray::add(self.hwnd, self.icon);
        unsafe {
            SetTimer(Some(self.hwnd), T_TICK, 250, None);
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
        self.update(true);
        log!("pastille prête");
    }

    /// Centre la fenêtre en haut de l'écran principal, à sa résolution.
    fn place(&mut self) {
        unsafe {
            let monitor = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let _ = GetMonitorInfoW(monitor, &mut info);
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            if let Err(e) = self.gfx.resize(WIN_W, WIN_H, dx) {
                log!("surface de dessin impossible ({e:?})");
            }
            let (pw, ph) = self.gfx.px_size();
            let m = info.rcMonitor;
            self.origin = (m.left + (m.right - m.left - pw) / 2, m.top);
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                self.origin.0,
                self.origin.1,
                pw,
                ph,
                SWP_NOACTIVATE,
            );
        }
    }

    fn media_visible(&self, now: Instant) -> bool {
        self.media.has && (self.media.playing || self.paused_since.is_none_or(|p| now.duration_since(p) < PAUSE_KEPT))
    }

    /// Ce que la pastille doit montrer maintenant, par ordre de priorité.
    fn wanted_view(&self, now: Instant) -> View {
        if self.timer_done.is_some() {
            View::Termine
        } else if self.notif_until.is_some() && !self.notifs.is_empty() {
            View::Notif
        } else if self.volume_until.is_some() {
            View::Volume
        } else if self.expanded && self.media_visible(now) {
            View::Lecteur
        } else if self.timer.is_some() {
            View::Minuteur
        } else if self.media_visible(now) {
            View::Musique
        } else if self.show_idle {
            View::Repos
        } else {
            View::Hidden
        }
    }

    /// Recalcule l'activité ; redessine si elle change ou si `redraw`.
    fn update(&mut self, redraw: bool) {
        let now = Instant::now();
        if self.expanded && !self.media_visible(now) {
            self.expanded = false;
        }
        let view = self.wanted_view(now);
        if view != self.view {
            let dur = if self.animations { anim::MORPH } else { Duration::ZERO };
            self.tween = Some(Tween::new(self.size, view.size(), now, dur));
            self.revealed_at = now;
            self.view = view;
            self.hover = None;
            self.render();
        } else if redraw {
            self.render();
        }
    }

    fn reveal(&self, now: Instant) -> f32 {
        if !self.animations {
            return 1.0;
        }
        let t = now.saturating_duration_since(self.revealed_at).as_secs_f32();
        anim::ease_out(((t - 0.12) / 0.32).clamp(0.0, 1.0))
    }

    fn media_position(&self, now: Instant) -> f64 {
        let mut pos = self.media.pos;
        if self.media.playing {
            pos += now.saturating_duration_since(self.media_at).as_secs_f64();
        }
        if self.media.dur > 0.0 {
            pos.min(self.media.dur)
        } else {
            pos
        }
    }

    fn render(&mut self) {
        if self.hidden {
            self.set_frames(0);
            return;
        }
        let now = Instant::now();
        let (size, done) = match &self.tween {
            Some(t) => t.at(now),
            None => (self.view.size(), true),
        };
        self.size = size;
        if done {
            self.tween = None;
        }
        let reveal = self.reveal(now);

        let pos = self.media_position(now);
        let cover = self
            .cover
            .as_ref()
            .filter(|c| c.key == self.media.key)
            .and_then(|c| c.img.as_ref());
        let scene = Scene {
            clock: local_clock().0,
            media: self.media.has.then(|| MediaView {
                title: &self.media.title,
                artist: &self.media.artist,
                playing: self.media.playing,
                pos,
                dur: self.media.dur,
                cover,
            }),
            volume: self.volume,
            timer: self
                .timer
                .map(|(end, total)| (end.saturating_duration_since(now).as_secs_f64(), total.as_secs_f64())),
            notif: self.notifs.front(),
            hover: self.hover,
            t: self.animations.then(|| now.duration_since(self.started).as_secs_f32()),
        };

        let drawn = self.gfx.begin().and_then(|_| {
            let r = island::draw(&mut self.gfx, &self.theme, self.view, size, reveal, &scene);
            let end = self.gfx.end();
            r.and(end)
        });
        match drawn {
            Ok(()) => {
                if let Err(e) = self.gfx.present(self.hwnd, self.origin.0, self.origin.1) {
                    log!("affichage impossible ({e:?})");
                }
            }
            Err(e) => log!("dessin impossible ({e:?})"),
        }

        let moving = self.tween.is_some() || reveal < 1.0;
        let eq = self.animations && self.view.has_eq() && self.media.playing;
        self.set_frames(if moving {
            16
        } else if eq {
            50
        } else {
            0
        });
    }

    /// Images en continu tant qu'il y a du mouvement ; `ms` = 0 pour arrêter.
    fn set_frames(&mut self, ms: u32) {
        if ms == self.frame_ms {
            return;
        }
        self.frame_ms = ms;
        unsafe {
            if ms == 0 {
                let _ = KillTimer(Some(self.hwnd), T_FRAME);
            } else {
                SetTimer(Some(self.hwnd), T_FRAME, ms, None);
            }
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        if let Some((end, total)) = self.timer
            && now >= end
        {
            log!("minuteur de {} min terminé", total.as_secs() / 60);
            self.timer = None;
            self.timer_done = Some(now);
            unsafe {
                // Son « Rappel » de Windows, sinon le son par défaut.
                let flags = SND_ALIAS | SND_ASYNC | SND_NODEFAULT;
                if !PlaySoundW(w!("Notification.Reminder"), None, flags).as_bool() {
                    let _ = PlaySoundW(w!("SystemAsterisk"), None, flags);
                }
            }
        }
        if self.timer_done.is_some_and(|d| now.duration_since(d) > DONE_SHOWN) {
            self.timer_done = None;
        }
        if self.volume_until.is_some_and(|u| now >= u) {
            self.volume_until = None;
        }
        // La notification survolée reste affichée.
        if self.notif_until.is_some_and(|u| now >= u) && !self.inside {
            self.next_notif(now);
        }

        if now.duration_since(self.last_slow) >= Duration::from_secs(2) {
            self.last_slow = now;
            self.check_fullscreen();
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }

        let (_, minute) = local_clock();
        let minute_changed = minute != self.minute;
        self.minute = minute;
        let live = matches!(self.view, View::Minuteur | View::Lecteur);
        self.update(live || (minute_changed && self.view == View::Repos));
    }

    fn next_notif(&mut self, now: Instant) {
        self.notifs.pop_front();
        self.notif_until = (!self.notifs.is_empty()).then(|| now + NOTIF_SHOWN);
    }

    fn check_fullscreen(&mut self) {
        let busy = fullscreen_app();
        if busy == self.hidden {
            return;
        }
        self.hidden = busy;
        unsafe {
            let _ = ShowWindow(self.hwnd, if busy { SW_HIDE } else { SW_SHOWNOACTIVATE });
        }
        if !busy {
            self.render();
        }
    }

    fn dip(&self, lp: LPARAM) -> (f32, f32) {
        let x = (lp.0 & 0xffff) as i16 as f32;
        let y = ((lp.0 >> 16) & 0xffff) as i16 as f32;
        let s = self.gfx.scale();
        (x / s, y / s)
    }

    fn button_at(&self, x: f32, y: f32) -> Option<Button> {
        if self.view != View::Lecteur || self.tween.is_some() {
            return None;
        }
        island::buttons()
            .into_iter()
            .find(|(_, r)| r.contains(x, y))
            .map(|(b, _)| b)
    }

    fn click(&mut self, x: f32, y: f32) -> Out {
        if !island::shape(self.size).contains(x, y) {
            return Out::Done;
        }
        match self.view {
            View::Musique => self.expanded = true,
            View::Lecteur => match self.button_at(x, y) {
                Some(Button::Play) => {
                    let _ = self.media_tx.send(media::Cmd::Toggle);
                    // Réponse immédiate ; le lecteur confirmera.
                    self.media.pos = self.media_position(Instant::now());
                    self.media_at = Instant::now();
                    self.media.playing = !self.media.playing;
                    self.paused_since = (!self.media.playing).then(Instant::now);
                    self.render();
                }
                Some(Button::Next) => {
                    let _ = self.media_tx.send(media::Cmd::Next);
                }
                Some(Button::Prev) => {
                    let _ = self.media_tx.send(media::Cmd::Prev);
                }
                None => self.expanded = false,
            },
            View::Notif => self.next_notif(Instant::now()),
            View::Termine => self.timer_done = None,
            View::Repos | View::Minuteur => return Out::Menu,
            View::Volume | View::Hidden => {}
        }
        self.update(false);
        Out::Done
    }

    fn on_message(&mut self, msg: u32, wp: WPARAM, lp: LPARAM) -> Out {
        match msg {
            WM_TIMER => match wp.0 {
                T_TICK => self.tick(),
                T_FRAME => self.render(),
                T_COLLAPSE => {
                    unsafe {
                        let _ = KillTimer(Some(self.hwnd), T_COLLAPSE);
                    }
                    if !self.inside && self.expanded {
                        self.expanded = false;
                        self.update(false);
                    }
                }
                _ => return Out::Default,
            },
            WM_MOUSEMOVE => {
                if !self.inside {
                    self.inside = true;
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe {
                        let _ = TrackMouseEvent(&mut tme);
                        let _ = KillTimer(Some(self.hwnd), T_COLLAPSE);
                    }
                }
                let (x, y) = self.dip(lp);
                let hover = self.button_at(x, y);
                if hover != self.hover {
                    self.hover = hover;
                    self.render();
                }
            }
            WM_MOUSELEAVE => {
                self.inside = false;
                if self.hover.take().is_some() {
                    self.render();
                }
                if self.expanded {
                    unsafe { SetTimer(Some(self.hwnd), T_COLLAPSE, 700, None) };
                }
            }
            WM_LBUTTONUP => {
                let (x, y) = self.dip(lp);
                return self.click(x, y);
            }
            WM_RBUTTONUP => return Out::Menu,
            WM_MOUSEWHEEL => {
                // La molette sur la pastille règle le volume, 2 % par cran.
                let delta = ((wp.0 >> 16) & 0xffff) as i16 as f32 / 120.0;
                if let Some(audio) = &self.audio
                    && let Some((level, _)) = audio.get()
                {
                    audio.set(level + delta * 0.02);
                }
            }
            WM_APP_MEDIA => {
                let snap = *unsafe { unbox::<Snapshot>(lp) };
                let now = Instant::now();
                if snap.playing {
                    self.paused_since = None;
                } else if self.media.playing || self.paused_since.is_none() || snap.key != self.media.key {
                    self.paused_since = Some(now);
                }
                let changed = snap.key != self.media.key || snap.playing != self.media.playing;
                self.media = snap;
                self.media_at = now;
                self.update(changed || self.view == View::Lecteur);
            }
            WM_APP_COVER => {
                self.cover = Some(*unsafe { unbox::<Cover>(lp) });
                self.update(matches!(self.view, View::Musique | View::Lecteur));
            }
            WM_APP_VOLUME => {
                let level = wp.0 as f32 / 1000.0;
                let muted = lp.0 != 0;
                if (level - self.volume.0).abs() > 0.001 || muted != self.volume.1 {
                    self.volume = (level, muted);
                    self.volume_until = Some(Instant::now() + VOLUME_SHOWN);
                    self.update(true);
                }
            }
            WM_APP_AUDIO_DEVICE => {
                if let Some(audio) = &mut self.audio {
                    audio.rebind();
                    if let Some(v) = audio.get() {
                        self.volume = v;
                    }
                }
            }
            WM_APP_NOTIF => {
                let n = *unsafe { unbox::<Notif>(lp) };
                log!("notification de {}", if n.app.is_empty() { "?" } else { &n.app });
                if self.notifs.len() >= 5 {
                    self.notifs.pop_back();
                }
                self.notifs.push_back(n);
                if self.notif_until.is_none() {
                    self.notif_until = Some(Instant::now() + NOTIF_SHOWN);
                }
                self.update(false);
            }
            WM_APP_NOTIF_ACCESS => self.notif_access = Access::from_usize(wp.0),
            WM_APP_TRAY => {
                let event = (lp.0 & 0xffff) as u32;
                if matches!(event, WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU) {
                    return Out::Menu;
                }
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED | WM_DWMCOLORIZATIONCOLORCHANGED => {
                self.theme = theme::load();
                self.animations = animations_enabled();
                self.render();
                return Out::Default;
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                self.place();
                self.render();
            }
            m if m == self.taskbar_created && m != 0 => tray::add(self.hwnd, self.icon),
            _ => return Out::Default,
        }
        Out::Done
    }

    fn menu_items(&self) -> Vec<Item> {
        let mut timer: Vec<Item> = TIMER_PRESETS
            .iter()
            .map(|m| Item::action(CMD_TIMER + m, &format!("{m} min")))
            .collect();
        timer.push(Item::Separator);
        timer.push(if self.timer.is_some() {
            Item::action(CMD_TIMER_STOP, "Arrêter le minuteur")
        } else {
            Item::disabled(CMD_TIMER_STOP, "Arrêter le minuteur")
        });

        let mut items = vec![
            Item::Sub {
                label: "Minuteur".into(),
                items: timer,
            },
            Item::Separator,
            Item::check(CMD_SHOW_IDLE, "Afficher l'heure au repos", self.show_idle),
            Item::check(CMD_AUTOSTART, "Lancer au démarrage de Windows", settings::autostart()),
        ];
        match self.notif_access {
            Access::Allowed => {}
            Access::Unsupported => items.push(Item::disabled(0, "Notifications non prises en charge")),
            _ => items.push(Item::action(CMD_NOTIF_SETTINGS, "Autoriser l'accès aux notifications…")),
        }
        items.push(Item::action(CMD_OPEN_LOG, "Ouvrir le dossier du journal"));
        items.push(Item::Separator);
        items.push(Item::action(CMD_QUIT, "Quitter Notch"));
        items
    }

    fn command(&mut self, id: u32) {
        match id {
            CMD_QUIT => {
                log!("arrêt demandé");
                tray::remove(self.hwnd);
                unsafe {
                    let _ = DestroyWindow(self.hwnd);
                }
                return;
            }
            CMD_TIMER_STOP => {
                self.timer = None;
                self.timer_done = None;
            }
            CMD_SHOW_IDLE => {
                self.show_idle = !self.show_idle;
                settings::set_show_idle(self.show_idle);
            }
            CMD_AUTOSTART => settings::set_autostart(!settings::autostart()),
            CMD_NOTIF_SETTINGS => open("ms-settings:privacy-notifications"),
            CMD_OPEN_LOG => {
                if let Some(dir) = crate::log::dir() {
                    open(&dir.to_string_lossy());
                }
            }
            id if id > CMD_TIMER && id <= CMD_TIMER + 60 => {
                let total = Duration::from_secs(u64::from(id - CMD_TIMER) * 60);
                self.timer = Some((Instant::now() + total, total));
                self.timer_done = None;
                log!("minuteur lancé : {} min", id - CMD_TIMER);
            }
            _ => return,
        }
        self.update(true);
    }
}

impl Drop for App {
    fn drop(&mut self) {
        tray::remove(self.hwnd);
    }
}
