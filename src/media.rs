//! Kontrol media sistem operasi dan tombol media terminal.
//!
//! - **OS** (lewat [`souvlaki`]): macOS `MPNowPlayingInfoCenter` /
//!   `MPRemoteCommandCenter` (Now Playing di Pusat Kontrol, tombol media,
//!   AirPods), Linux MPRIS (D-Bus, zbus murni Rust), Windows SMTC.
//! - **Terminal**: `KeyCode::Media(..)` dari protokol papan ketik kitty
//!   (Ghostty, kitty, WezTerm, foot) dipetakan ke perintah yang sama.
//!
//! Semua jalur gagal dengan lunak: bila platform tidak tersedia (tanpa D-Bus
//! sesi, tanpa HWND, dsb.) statusnya [`MediaStatus::Unavailable`] dan TUI
//! berjalan seperti biasa. Hanya metadata (judul, qari, posisi) yang
//! diterbitkan — tidak ada URL media, sampul, atau berkas yang disimpan.

use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::MediaKeyCode;
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};

/// Langkah maju/mundur (detik) untuk tombol tanpa jumlah tertentu.
pub const SEEK_STEP: f64 = 10.0;
/// Langkah volume (persen) untuk tombol volume terminal.
pub const VOL_STEP: i32 = 5;

/// Perintah pemutar dari kontrol media (OS atau terminal).
#[derive(Debug, Clone, PartialEq)]
pub enum MediaCmd {
    Play,
    Pause,
    Toggle,
    Next,
    Prev,
    Stop,
    /// Loncat relatif (detik, negatif = mundur).
    SeekBy(f64),
    /// Loncat ke posisi mutlak (detik).
    SetPosition(f64),
    /// Volume mutlak 0–100.
    SetVolume(u8),
    /// Ubah volume relatif (persen).
    VolumeBy(i32),
    ToggleMute,
}

/// Peristiwa OS → perintah. `Raise`, `Quit`, `OpenUri`, dan acak diabaikan.
pub fn from_os_event(e: &MediaControlEvent) -> Option<MediaCmd> {
    let signed = |d: SeekDirection, secs: f64| match d {
        SeekDirection::Forward => secs,
        SeekDirection::Backward => -secs,
    };
    Some(match e {
        MediaControlEvent::Play => MediaCmd::Play,
        MediaControlEvent::Pause => MediaCmd::Pause,
        MediaControlEvent::Toggle => MediaCmd::Toggle,
        MediaControlEvent::Next => MediaCmd::Next,
        MediaControlEvent::Previous => MediaCmd::Prev,
        MediaControlEvent::Stop => MediaCmd::Stop,
        MediaControlEvent::Seek(d) => MediaCmd::SeekBy(signed(*d, SEEK_STEP)),
        MediaControlEvent::SeekBy(d, by) => {
            let s = by.as_secs_f64();
            if !s.is_finite() || s <= 0.0 {
                return None;
            }
            MediaCmd::SeekBy(signed(*d, s))
        }
        MediaControlEvent::SetPosition(MediaPosition(p)) => MediaCmd::SetPosition(p.as_secs_f64()),
        MediaControlEvent::SetVolume(v) => {
            if !v.is_finite() {
                return None;
            }
            MediaCmd::SetVolume((v.clamp(0.0, 1.0) * 100.0).round() as u8)
        }
        _ => return None,
    })
}

/// Tombol media terminal (protokol kitty) → perintah.
pub fn from_media_key(k: MediaKeyCode) -> Option<MediaCmd> {
    Some(match k {
        MediaKeyCode::Play => MediaCmd::Play,
        MediaKeyCode::Pause => MediaCmd::Pause,
        MediaKeyCode::PlayPause => MediaCmd::Toggle,
        MediaKeyCode::Stop => MediaCmd::Stop,
        MediaKeyCode::TrackNext => MediaCmd::Next,
        MediaKeyCode::TrackPrevious => MediaCmd::Prev,
        MediaKeyCode::FastForward => MediaCmd::SeekBy(SEEK_STEP),
        MediaKeyCode::Rewind => MediaCmd::SeekBy(-SEEK_STEP),
        MediaKeyCode::RaiseVolume => MediaCmd::VolumeBy(VOL_STEP),
        MediaKeyCode::LowerVolume => MediaCmd::VolumeBy(-VOL_STEP),
        MediaKeyCode::MuteVolume => MediaCmd::ToggleMute,
        MediaKeyCode::Reverse | MediaKeyCode::Record => return None,
    })
}

/// Keadaan putar untuk OS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayKind {
    Playing,
    Paused,
    Stopped,
}

/// Yang diterbitkan ke OS (tanpa URL media).
#[derive(Debug, Clone, PartialEq)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: Option<f64>,
    pub position: Option<f64>,
    pub state: PlayKind,
    /// 0–100 (MPRIS saja).
    pub volume: Option<u8>,
}

impl NowPlaying {
    /// Tanpa trek: kartu "Quranify" berhenti.
    pub fn idle() -> Self {
        Self {
            title: "Quranify".into(),
            artist: String::new(),
            album: String::new(),
            duration: None,
            position: None,
            state: PlayKind::Stopped,
            volume: None,
        }
    }

    pub fn playback(&self) -> MediaPlayback {
        let progress = self
            .position
            .filter(|p| p.is_finite())
            .map(|p| MediaPosition(Duration::from_secs_f64(p.max(0.0))));
        match self.state {
            PlayKind::Playing => MediaPlayback::Playing { progress },
            PlayKind::Paused => MediaPlayback::Paused { progress },
            PlayKind::Stopped => MediaPlayback::Stopped,
        }
    }

    pub fn metadata(&self) -> MediaMetadata<'_> {
        fn opt(s: &str) -> Option<&str> {
            (!s.is_empty()).then_some(s)
        }
        MediaMetadata {
            title: opt(&self.title),
            artist: opt(&self.artist),
            album: opt(&self.album),
            cover_url: None,
            duration: self
                .duration
                .filter(|d| d.is_finite() && *d > 0.0)
                .map(Duration::from_secs_f64),
        }
    }
}

/// Terbitan terakhir (untuk menghindari pembaruan berlebihan).
#[derive(Debug, Clone)]
pub struct Published {
    pub np: NowPlaying,
    pub at: Instant,
}

/// Bagian yang perlu diterbitkan ulang.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Plan {
    pub metadata: bool,
    pub playback: bool,
    pub volume: bool,
}

/// Selisih posisi (detik) yang memicu terbit ulang (loncat/seek).
const DRIFT: f64 = 2.0;
/// Terbit ulang posisi berkala saat memutar.
const REFRESH: Duration = Duration::from_secs(10);

/// Tentukan apa yang perlu dikirim ke OS dibanding terbitan terakhir.
pub fn plan(prev: Option<&Published>, cur: &NowPlaying, now: Instant) -> Plan {
    let Some(p) = prev else {
        return Plan {
            metadata: true,
            playback: true,
            volume: cur.volume.is_some(),
        };
    };
    let old = &p.np;
    let dur_changed = match (old.duration, cur.duration) {
        (Some(a), Some(b)) => (a - b).abs() > 0.5,
        (None, None) => false,
        _ => true,
    };
    let metadata =
        old.title != cur.title || old.artist != cur.artist || old.album != cur.album || dur_changed;
    let elapsed = now.saturating_duration_since(p.at);
    let drift = match (old.position, cur.position) {
        (Some(a), Some(b)) => {
            let expect = if old.state == PlayKind::Playing {
                a + elapsed.as_secs_f64()
            } else {
                a
            };
            (b - expect).abs() > DRIFT
        }
        (None, None) => false,
        _ => true,
    };
    let playback =
        metadata || old.state != cur.state || drift || (cur.state == PlayKind::Playing && elapsed >= REFRESH);
    Plan {
        metadata,
        playback,
        volume: cur.volume.is_some() && cur.volume != old.volume,
    }
}

/// Status kontrol media OS untuk ditampilkan di Setelan/bantuan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaStatus {
    /// Dimatikan pengguna (setelan, `--no-media-controls`, env).
    Off,
    /// Aktif dengan backend ini.
    Active(&'static str),
    /// Diminta tetapi tidak tersedia (alasan singkat).
    Unavailable(String),
}

impl MediaStatus {
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Active(_))
    }

    pub fn label(&self, indonesian: bool) -> String {
        match (self, indonesian) {
            (Self::Off, true) => "mati".into(),
            (Self::Off, false) => "off".into(),
            (Self::Active(b), true) => format!("aktif · {b}"),
            (Self::Active(b), false) => format!("active · {b}"),
            (Self::Unavailable(r), true) => format!("tidak tersedia ({r})"),
            (Self::Unavailable(r), false) => format!("unavailable ({r})"),
        }
    }
}

/// Nama backend OS.
pub const BACKEND: &str = if cfg!(target_os = "macos") {
    "Now Playing"
} else if cfg!(target_os = "windows") {
    "SMTC"
} else {
    "MPRIS"
};

/// Jembatan ke kontrol media OS. Semua metode aman dipanggil walau mati.
pub struct Bridge {
    controls: Option<MediaControls>,
    rx: Option<Receiver<MediaCmd>>,
    last: Option<Published>,
    status: MediaStatus,
    #[allow(dead_code)]
    platform: Option<platform::State>,
}

impl Bridge {
    pub fn off() -> Self {
        Self {
            controls: None,
            rx: None,
            last: None,
            status: MediaStatus::Off,
            platform: None,
        }
    }

    /// Daftarkan ke OS. Tidak pernah panik; kegagalan → `Unavailable`.
    /// Harus dipanggil dari utas utama (macOS/Windows).
    pub fn start() -> Self {
        let mut b = Self::off();
        match b.try_start() {
            Ok(()) => b.status = MediaStatus::Active(BACKEND),
            Err(e) => {
                b.controls = None;
                b.rx = None;
                b.status = MediaStatus::Unavailable(e);
            }
        }
        b
    }

    fn try_start(&mut self) -> Result<(), String> {
        platform::precheck()?;
        let st = platform::init()?;
        let dbus_name = format!("quranify.instance{}", std::process::id());
        let config = PlatformConfig {
            display_name: "Quranify",
            dbus_name: &dbus_name,
            hwnd: platform::hwnd(&st),
        };
        self.platform = Some(st);
        let mut c = MediaControls::new(config).map_err(|e| e.to_string())?;
        let (tx, rx) = mpsc::channel();
        c.attach(move |e| {
            if let Some(cmd) = from_os_event(&e) {
                let _ = tx.send(cmd);
            }
        })
        .map_err(|e| e.to_string())?;
        self.controls = Some(c);
        self.rx = Some(rx);
        Ok(())
    }

    pub fn status(&self) -> &MediaStatus {
        &self.status
    }

    /// Ambil perintah yang tertunda dari OS.
    pub fn drain(&mut self) -> Vec<MediaCmd> {
        let Some(rx) = &self.rx else {
            return Vec::new();
        };
        rx.try_iter().collect()
    }

    /// Jalankan loop pesan platform (macOS: NSApplication/CFRunLoop; Windows: pesan
    /// jendela tersembunyi). Murah; panggil tiap iterasi loop TUI di utas utama.
    pub fn pump(&mut self) {
        if let Some(st) = &self.platform {
            platform::pump(st);
        }
    }

    /// Terbitkan metadata/keadaan bila berubah.
    pub fn publish(&mut self, np: &NowPlaying) {
        let Some(c) = self.controls.as_mut() else {
            return;
        };
        let now = Instant::now();
        let p = plan(self.last.as_ref(), np, now);
        if p == Plan::default() {
            return;
        }
        let pool = platform::pool_push();
        let mut res: Result<(), String> = Ok(());
        if p.metadata {
            res = c.set_metadata(np.metadata()).map_err(|e| e.to_string());
        }
        if res.is_ok() && p.playback {
            res = c.set_playback(np.playback()).map_err(|e| e.to_string());
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        if res.is_ok() && p.volume {
            if let Some(v) = np.volume {
                res = c.set_volume(v as f64 / 100.0).map_err(|e| e.to_string());
            }
        }
        platform::pool_pop(pool);
        match res {
            Ok(()) => {
                self.last = Some(Published {
                    np: np.clone(),
                    at: now,
                })
            }
            Err(e) => {
                // Layanan mati (mis. utas MPRIS gagal tersambung): matikan dengan tenang.
                self.controls = None;
                self.rx = None;
                self.status = MediaStatus::Unavailable(e);
            }
        }
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        let pool = platform::pool_push();
        if let Some(mut c) = self.controls.take() {
            let _ = c.set_playback(MediaPlayback::Stopped);
            let _ = c.detach();
        }
        platform::pool_pop(pool);
    }
}

/// Alamat D-Bus sesi tampak bisa dipakai? `unix:path=` harus menunjuk berkas yang
/// ada; jenis lain (abstract, tcp, …) dianggap bisa.
#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
fn bus_address_usable(addr: &str) -> bool {
    let addr = addr.trim();
    if addr.is_empty() {
        return false;
    }
    addr.split(';').any(|one| {
        let Some(rest) = one.strip_prefix("unix:") else {
            return !one.is_empty();
        };
        match rest.split(',').find_map(|kv| kv.strip_prefix("path=")) {
            Some(p) => std::path::Path::new(p).exists(),
            None => true,
        }
    })
}

// ---------- Linux/BSD: MPRIS ----------

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use std::ffi::c_void;

    pub struct State;

    /// Tanpa bus sesi, utas zbus souvlaki akan panik; periksa dulu.
    pub fn precheck() -> Result<(), String> {
        let addr = std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default();
        let socket = std::env::var_os("XDG_RUNTIME_DIR")
            .map(|d| std::path::Path::new(&d).join("bus").exists())
            .unwrap_or(false);
        if super::bus_address_usable(&addr) || (addr.is_empty() && socket) {
            Ok(())
        } else {
            Err("D-Bus sesi tidak ada".into())
        }
    }

    pub fn init() -> Result<State, String> {
        Ok(State)
    }

    pub fn hwnd(_: &State) -> Option<*mut c_void> {
        None
    }

    pub fn pump(_: &State) {}

    pub fn pool_push() -> *mut c_void {
        std::ptr::null_mut()
    }

    pub fn pool_pop(_: *mut c_void) {}
}

// ---------- macOS: NSApplication + run loop di utas utama ----------

#[cfg(target_os = "macos")]
mod platform {
    //! `MPRemoteCommandCenter` mengirim perintah lewat antrean utama (main
    //! queue), jadi proses terminal perlu (1) `NSApplication` yang sudah
    //! `finishLaunching` dan (2) run loop utas utama yang dijalankan. Kita tidak
    //! punya loop AppKit, jadi tiap iterasi loop TUI memompa event NSApp dan
    //! `CFRunLoopRunInMode(…, 0, true)` tanpa memblokir. Kebijakan aktivasi
    //! `Accessory`: tanpa ikon Dock dan tanpa merebut fokus terminal
    //! (`QURANIFY_MEDIA_MACOS_POLICY=regular` untuk uji coba).
    use std::ffi::{c_char, c_void, CStr};

    type Id = *mut c_void;
    type Sel = *mut c_void;

    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> Id;
        fn sel_registerName(name: *const c_char) -> Sel;
        fn objc_msgSend();
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(pool: *mut c_void);
    }

    #[link(name = "AppKit", kind = "framework")]
    extern "C" {}

    #[link(name = "Foundation", kind = "framework")]
    extern "C" {
        static NSDefaultRunLoopMode: Id;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFRunLoopDefaultMode: *const c_void;
        fn CFRunLoopRunInMode(mode: *const c_void, seconds: f64, return_after: u8) -> i32;
    }

    pub struct State {
        app: Id,
    }

    fn msg_ptr() -> *const () {
        objc_msgSend as *const ()
    }

    unsafe fn send0(obj: Id, sel: Sel) -> Id {
        let f = std::mem::transmute::<*const (), unsafe extern "C" fn(Id, Sel) -> Id>(msg_ptr());
        f(obj, sel)
    }

    unsafe fn send_void(obj: Id, sel: Sel) {
        let f = std::mem::transmute::<*const (), unsafe extern "C" fn(Id, Sel)>(msg_ptr());
        f(obj, sel)
    }

    unsafe fn send_id(obj: Id, sel: Sel, arg: Id) {
        let f = std::mem::transmute::<*const (), unsafe extern "C" fn(Id, Sel, Id)>(msg_ptr());
        f(obj, sel, arg)
    }

    unsafe fn class(name: &CStr) -> Id {
        objc_getClass(name.as_ptr())
    }

    unsafe fn sel(name: &CStr) -> Sel {
        sel_registerName(name.as_ptr())
    }

    pub fn precheck() -> Result<(), String> {
        Ok(())
    }

    pub fn init() -> Result<State, String> {
        unsafe {
            let pool = objc_autoreleasePoolPush();
            let cls = class(c"NSApplication");
            if cls.is_null() {
                objc_autoreleasePoolPop(pool);
                return Err("AppKit tidak tersedia".into());
            }
            let app = send0(cls, sel(c"sharedApplication"));
            if app.is_null() {
                objc_autoreleasePoolPop(pool);
                return Err("NSApplication gagal".into());
            }
            // NSApplicationActivationPolicyRegular = 0, Accessory = 1
            let regular = std::env::var("QURANIFY_MEDIA_MACOS_POLICY")
                .map(|v| v.eq_ignore_ascii_case("regular"))
                .unwrap_or(false);
            let policy: isize = if regular { 0 } else { 1 };
            let set_policy =
                std::mem::transmute::<*const (), unsafe extern "C" fn(Id, Sel, isize) -> i8>(msg_ptr());
            set_policy(app, sel(c"setActivationPolicy:"), policy);
            send_void(app, sel(c"finishLaunching"));
            objc_autoreleasePoolPop(pool);
            Ok(State { app })
        }
    }

    pub fn hwnd(_: &State) -> Option<*mut c_void> {
        None
    }

    /// Kosongkan antrean event NSApp tanpa menunggu, lalu putar run loop sekali.
    pub fn pump(st: &State) {
        unsafe {
            let pool = objc_autoreleasePoolPush();
            let past = send0(class(c"NSDate"), sel(c"distantPast"));
            let next = std::mem::transmute::<*const (), unsafe extern "C" fn(Id, Sel, u64, Id, Id, i8) -> Id>(
                msg_ptr(),
            );
            let next_sel = sel(c"nextEventMatchingMask:untilDate:inMode:dequeue:");
            let send_sel = sel(c"sendEvent:");
            for _ in 0..64 {
                let ev = next(st.app, next_sel, u64::MAX, past, NSDefaultRunLoopMode, 1);
                if ev.is_null() {
                    break;
                }
                send_id(st.app, send_sel, ev);
            }
            CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.0, 1);
            objc_autoreleasePoolPop(pool);
        }
    }

    pub fn pool_push() -> *mut c_void {
        unsafe { objc_autoreleasePoolPush() }
    }

    pub fn pool_pop(p: *mut c_void) {
        unsafe { objc_autoreleasePoolPop(p) }
    }
}

// ---------- Windows: SMTC butuh HWND → jendela tersembunyi ----------

#[cfg(target_os = "windows")]
mod platform {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, PeekMessageW, RegisterClassW,
        TranslateMessage, CW_USEDEFAULT, MSG, PM_REMOVE, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    };

    pub struct State {
        hwnd: HWND,
    }

    impl Drop for State {
        fn drop(&mut self) {
            unsafe {
                DestroyWindow(self.hwnd);
            }
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn precheck() -> Result<(), String> {
        Ok(())
    }

    /// Jendela tak terlihat (tidak pernah `ShowWindow`) sebagai pemilik SMTC.
    pub fn init() -> Result<State, String> {
        unsafe {
            // WinRT (SMTC) butuh COM di utas ini; hasil S_FALSE/RPC_E_CHANGED_MODE tidak masalah.
            let _ = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
            let hinst = GetModuleHandleW(null());
            let class = wide("QuranifyMediaControls");
            let title = wide("Quranify");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: hinst,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            // 0 = sudah terdaftar (mis. setelan dinyalakan ulang) — tetap coba buat jendela.
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                null_mut(),
                null_mut(),
                hinst,
                null(),
            );
            if hwnd.is_null() {
                Err("HWND gagal dibuat".into())
            } else {
                Ok(State { hwnd })
            }
        }
    }

    pub fn hwnd(st: &State) -> Option<*mut c_void> {
        Some(st.hwnd)
    }

    pub fn pump(_: &State) {
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            let mut n = 0;
            while n < 64 && PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
                n += 1;
            }
        }
    }

    pub fn pool_push() -> *mut c_void {
        null_mut()
    }

    pub fn pool_pop(_: *mut c_void) {}
}

// ---------- platform lain: tidak didukung ----------

#[cfg(not(any(unix, target_os = "windows")))]
mod platform {
    use std::ffi::c_void;

    pub struct State;

    pub fn precheck() -> Result<(), String> {
        Err("platform tidak didukung".into())
    }

    pub fn init() -> Result<State, String> {
        Err("platform tidak didukung".into())
    }

    pub fn hwnd(_: &State) -> Option<*mut c_void> {
        None
    }

    pub fn pump(_: &State) {}

    pub fn pool_push() -> *mut c_void {
        std::ptr::null_mut()
    }

    pub fn pool_pop(_: *mut c_void) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_events_map_to_commands() {
        use MediaControlEvent as E;
        assert_eq!(from_os_event(&E::Play), Some(MediaCmd::Play));
        assert_eq!(from_os_event(&E::Pause), Some(MediaCmd::Pause));
        assert_eq!(from_os_event(&E::Toggle), Some(MediaCmd::Toggle));
        assert_eq!(from_os_event(&E::Next), Some(MediaCmd::Next));
        assert_eq!(from_os_event(&E::Previous), Some(MediaCmd::Prev));
        assert_eq!(from_os_event(&E::Stop), Some(MediaCmd::Stop));
        assert_eq!(
            from_os_event(&E::Seek(SeekDirection::Backward)),
            Some(MediaCmd::SeekBy(-SEEK_STEP))
        );
        assert_eq!(
            from_os_event(&E::SeekBy(SeekDirection::Forward, Duration::from_secs(15))),
            Some(MediaCmd::SeekBy(15.0))
        );
        assert_eq!(
            from_os_event(&E::SetPosition(MediaPosition(Duration::from_millis(42_500)))),
            Some(MediaCmd::SetPosition(42.5))
        );
        assert_eq!(from_os_event(&E::SetVolume(0.734)), Some(MediaCmd::SetVolume(73)));
        assert_eq!(from_os_event(&E::SetVolume(3.0)), Some(MediaCmd::SetVolume(100)));
        assert_eq!(from_os_event(&E::SetVolume(f64::NAN)), None);
        assert_eq!(from_os_event(&E::Raise), None);
        assert_eq!(from_os_event(&E::Quit), None);
        assert_eq!(from_os_event(&E::OpenUri("https://x".into())), None);
    }

    #[test]
    fn terminal_media_keys_map_to_commands() {
        use MediaKeyCode as K;
        assert_eq!(from_media_key(K::PlayPause), Some(MediaCmd::Toggle));
        assert_eq!(from_media_key(K::Play), Some(MediaCmd::Play));
        assert_eq!(from_media_key(K::Pause), Some(MediaCmd::Pause));
        assert_eq!(from_media_key(K::Stop), Some(MediaCmd::Stop));
        assert_eq!(from_media_key(K::TrackNext), Some(MediaCmd::Next));
        assert_eq!(from_media_key(K::TrackPrevious), Some(MediaCmd::Prev));
        assert_eq!(from_media_key(K::FastForward), Some(MediaCmd::SeekBy(10.0)));
        assert_eq!(from_media_key(K::Rewind), Some(MediaCmd::SeekBy(-10.0)));
        assert_eq!(from_media_key(K::RaiseVolume), Some(MediaCmd::VolumeBy(5)));
        assert_eq!(from_media_key(K::LowerVolume), Some(MediaCmd::VolumeBy(-5)));
        assert_eq!(from_media_key(K::MuteVolume), Some(MediaCmd::ToggleMute));
        assert_eq!(from_media_key(K::Record), None);
        assert_eq!(from_media_key(K::Reverse), None);
    }

    fn np(state: PlayKind, pos: f64) -> NowPlaying {
        NowPlaying {
            title: "1 · Al-Fatihah · الفاتحة".into(),
            artist: "Yasser Al-Dosari".into(),
            album: "Hafs".into(),
            duration: Some(55.0),
            position: Some(pos),
            state,
            volume: Some(70),
        }
    }

    #[test]
    fn metadata_and_playback_conversion() {
        let n = np(PlayKind::Playing, 21.0);
        let m = n.metadata();
        assert_eq!(m.title, Some("1 · Al-Fatihah · الفاتحة"));
        assert_eq!(m.artist, Some("Yasser Al-Dosari"));
        assert_eq!(m.album, Some("Hafs"));
        assert_eq!(m.duration, Some(Duration::from_secs(55)));
        assert_eq!(m.cover_url, None, "tanpa URL/sampul");
        assert_eq!(
            n.playback(),
            MediaPlayback::Playing {
                progress: Some(MediaPosition(Duration::from_secs(21)))
            }
        );
        assert_eq!(
            np(PlayKind::Paused, 3.0).playback(),
            MediaPlayback::Paused {
                progress: Some(MediaPosition(Duration::from_secs(3)))
            }
        );
        let idle = NowPlaying::idle();
        assert_eq!(idle.playback(), MediaPlayback::Stopped);
        assert_eq!(idle.metadata().artist, None);
        assert_eq!(idle.metadata().duration, None);
    }

    #[test]
    fn plan_only_republishes_on_change() {
        let t0 = Instant::now();
        let first = plan(None, &np(PlayKind::Playing, 10.0), t0);
        assert!(first.metadata && first.playback && first.volume);
        let prev = Published {
            np: np(PlayKind::Playing, 10.0),
            at: t0,
        };
        // posisi berjalan sesuai waktu: tidak ada yang dikirim
        let p = plan(
            Some(&prev),
            &np(PlayKind::Playing, 13.0),
            t0 + Duration::from_secs(3),
        );
        assert_eq!(p, Plan::default());
        // seek/loncat
        let p = plan(
            Some(&prev),
            &np(PlayKind::Playing, 40.0),
            t0 + Duration::from_secs(3),
        );
        assert!(p.playback && !p.metadata);
        // jeda
        let p = plan(
            Some(&prev),
            &np(PlayKind::Paused, 10.5),
            t0 + Duration::from_millis(500),
        );
        assert!(p.playback && !p.metadata);
        // ganti trek
        let mut other = np(PlayKind::Playing, 0.0);
        other.title = "2 · Al-Baqarah · البقرة".into();
        let p = plan(Some(&prev), &other, t0 + Duration::from_secs(1));
        assert!(p.metadata && p.playback);
        // volume
        let mut v = np(PlayKind::Playing, 11.0);
        v.volume = Some(40);
        let p = plan(Some(&prev), &v, t0 + Duration::from_secs(1));
        assert!(p.volume && !p.playback);
        // segarkan berkala saat memutar
        let p = plan(Some(&prev), &np(PlayKind::Playing, 20.0), t0 + REFRESH);
        assert!(p.playback);
    }

    #[test]
    fn bus_address_check() {
        assert!(!bus_address_usable(""));
        assert!(!bus_address_usable("unix:path=/nonexistent/quranify/bus"));
        assert!(bus_address_usable("unix:abstract=/tmp/dbus-x,guid=1"));
        assert!(bus_address_usable("tcp:host=localhost,port=1"));
        let d = std::env::temp_dir();
        assert!(bus_address_usable(&format!("unix:path={}", d.display())));
    }

    #[test]
    fn status_labels() {
        assert_eq!(MediaStatus::Off.label(true), "mati");
        assert_eq!(MediaStatus::Active("MPRIS").label(true), "aktif · MPRIS");
        assert!(MediaStatus::Unavailable("D-Bus sesi tidak ada".into())
            .label(true)
            .starts_with("tidak tersedia"));
        assert!(!Bridge::off().status().is_active());
    }
}
