//! Status aplikasi TUI: seksi, panel, lapisan, pemutaran, unduhan, pengaturan.
//!
//! Penanganan tombol/tetikus ada di `input.rs`, palet perintah di `palette.rs`.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;

use super::mouse::{Hits, ListId};
use super::qf::{Browse, Ctx, RowAction, View};
use crate::download::{dedup_jobs, plan_moshaf_jobs, run_jobs, Counts, Progress};
use crate::http::{client, DlStatus};
use crate::labels::{t, Lang};
use crate::library::{library_path, Library};
use crate::mapping::preferred_moshaf;
use crate::mp3quran::{self, reciter_hits, Mp3Catalog};
use crate::names::shuffle;
use crate::paths::Settings;
use crate::player::engine::{Engine, PlayState, PlaybackStatus};
use crate::player::playlist::Controller;
use crate::player::sources::{resolve_track, Track};
use crate::quranify::{self, catalog, ResStatus, StreamResolution};
use crate::rtl::{self, MarkerStyle, RtlMode, RtlOptions, RtlOverrides, Script};
use crate::textcache::{self, Verse};

/// Seksi utama + layar "Sedang diputar" (lapisan penuh).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Reciter,
    Surah,
    Koleksi,
    Pustaka,
    Settings,
    NowPlaying,
    Reading,
}

impl Tab {
    /// Seksi yang tampil di bilah atas / navigasi bawah (1–6, F1–F6).
    pub const SECTIONS: [Tab; 6] = [
        Tab::Home,
        Tab::Reciter,
        Tab::Surah,
        Tab::Koleksi,
        Tab::Pustaka,
        Tab::Settings,
    ];
    pub fn label(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Tab::Home, Lang::Id) => "Beranda",
            (Tab::Home, Lang::En) => "Home",
            (Tab::Reciter, _) => "Reciter",
            (Tab::Surah, _) => "Surah",
            (Tab::Koleksi, Lang::Id) => "Koleksi",
            (Tab::Koleksi, Lang::En) => "Collections",
            (Tab::Pustaka, Lang::Id) => "Pustaka",
            (Tab::Pustaka, Lang::En) => "Library",
            (Tab::Settings, Lang::Id) => "Setelan",
            (Tab::Settings, Lang::En) => "Settings",
            (Tab::Reading, Lang::Id) => "Baca",
            (Tab::Reading, Lang::En) => "Read",
            (Tab::NowPlaying, Lang::Id) => "Sedang diputar",
            (Tab::NowPlaying, Lang::En) => "Now playing",
        }
    }
    pub fn short(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Tab::Home, Lang::Id) => "Bnd",
            (Tab::Home, Lang::En) => "Home",
            (Tab::Reciter, _) => "Rec",
            (Tab::Surah, _) => "Sur",
            (Tab::Koleksi, Lang::Id) => "Kol",
            (Tab::Koleksi, Lang::En) => "Col",
            (Tab::Pustaka, Lang::Id) => "Pus",
            (Tab::Pustaka, Lang::En) => "Lib",
            (Tab::Settings, _) => "Set",
            (Tab::NowPlaying, _) => "♪",
            (Tab::Reading, _) => self.label(lang),
        }
    }
    pub fn is_reader(self) -> bool {
        matches!(self, Self::Reading | Self::NowPlaying)
    }

    pub fn index(self) -> usize {
        Tab::SECTIONS.iter().position(|x| *x == self).unwrap_or(6)
    }
}

/// Fokus panel di seksi master–detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    List,
    Detail,
}

/// Lapisan di atas seksi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    None,
    Drawer,
    Palette,
    Help,
    /// Setelan › Tema: pemilih dengan pratinjau langsung.
    ThemePicker,
    Ambient,
}

/// Sub-tab seksi Koleksi.
pub const KOL_SUBTABS: [&str; 5] = ["koleksi", "grup", "cerita", "mp3quran", "katalog"];
pub const KOL_KOLEKSI: usize = 0;
pub const KOL_GRUP: usize = 1;
pub const KOL_CERITA: usize = 2;
pub const KOL_MP3: usize = 3;
pub const KOL_KATALOG: usize = 4;

/// Sub-tab seksi Pustaka.
pub const PUS_SUBTABS: [&str; 3] = ["pustaka", "antrean", "unduhan"];
pub const PUS_LIBRARY: usize = 0;
pub const PUS_QUEUE: usize = 1;
pub const PUS_DOWNLOADS: usize = 2;

/// Model jelajah per panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BrowseId {
    Home,
    RecList,
    RecDetail,
    SurList,
    SurDetail,
    ColList,
    ColDetail,
    GrpList,
    GrpDetail,
    Stories,
    Library,
}

impl BrowseId {
    pub const ALL: [BrowseId; 11] = [
        BrowseId::Home,
        BrowseId::RecList,
        BrowseId::RecDetail,
        BrowseId::SurList,
        BrowseId::SurDetail,
        BrowseId::ColList,
        BrowseId::ColDetail,
        BrowseId::GrpList,
        BrowseId::GrpDetail,
        BrowseId::Stories,
        BrowseId::Library,
    ];
    fn idx(self) -> usize {
        BrowseId::ALL.iter().position(|b| *b == self).unwrap_or(0)
    }
    pub fn list(self) -> ListId {
        match self {
            BrowseId::Home => ListId::Home,
            BrowseId::RecList => ListId::RecList,
            BrowseId::RecDetail => ListId::RecDetail,
            BrowseId::SurList => ListId::SurList,
            BrowseId::SurDetail => ListId::SurDetail,
            BrowseId::ColList => ListId::ColList,
            BrowseId::ColDetail => ListId::ColDetail,
            BrowseId::GrpList => ListId::GrpList,
            BrowseId::GrpDetail => ListId::GrpDetail,
            BrowseId::Stories => ListId::Stories,
            BrowseId::Library => ListId::Library,
        }
    }
    pub fn from_list(l: ListId) -> Option<BrowseId> {
        BrowseId::ALL.iter().copied().find(|b| b.list() == l)
    }
    fn initial_view(self) -> View {
        match self {
            BrowseId::Home => View::Home,
            BrowseId::RecList => View::Reciters,
            BrowseId::RecDetail => View::Reciter(92),
            BrowseId::SurList => View::Surahs,
            BrowseId::SurDetail => View::Surah(1),
            BrowseId::ColList => View::Collections,
            BrowseId::ColDetail => View::Collection(String::new()),
            BrowseId::GrpList => View::Groups,
            BrowseId::GrpDetail => View::Group(String::new()),
            BrowseId::Stories => View::Stories,
            BrowseId::Library => View::Favorites,
        }
    }
}

#[derive(Clone, Copy)]
enum ReciterSelection {
    All,
    FromSurah(u32),
    Track(usize),
    SingleSurah(u32),
}

/// Cara menambahkan hasil resolusi ke antrean.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Enqueue {
    /// Ganti antrean dan putar.
    #[default]
    Replace,
    /// Putar pilihan sambil mempertahankan antrean yang sudah disiapkan.
    PlayNow,
    /// Tambahkan satu trek (yang dipilih) ke akhir antrean.
    One,
    /// Tambahkan semua trek ke akhir antrean.
    All,
}

/// Mode pemutaran berulang (`r` memutar: Beruntun → Ulang 1 → Mati).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatMode {
    Continuous,
    RepeatOne,
    Off,
}

pub enum AppMsg {
    Mp3Loaded(Result<Mp3Catalog, String>),
    Verses(u32, Result<Vec<Verse>, String>),
    Resolved {
        res: StreamResolution,
        start: usize,
        shuffle: bool,
        recent: Option<(String, serde_json::Value, String, Option<u32>)>,
        enqueue: Enqueue,
    },
    Dl(Progress),
    DlDone(Counts),
}

#[derive(Debug, Clone)]
pub struct QueueItem {
    pub name: String,
    pub status: String,
    pub bytes: u64,
    pub expected: Option<u64>,
}

#[derive(Default)]
pub struct DlQueue {
    pub items: Vec<QueueItem>,
    pub running: bool,
    pub stop: Option<Arc<AtomicBool>>,
    pub counts: Option<Counts>,
    pub selected: usize,
}

#[derive(Default)]
pub struct QariState {
    pub query: String,
    pub complete_only: bool,
    pub marked: BTreeSet<i64>,
    pub selected: usize,
}

#[derive(Default)]
pub struct SurahState {
    pub reciter: Option<i64>,
    pub moshaf_idx: usize,
    pub marked: BTreeSet<u32>,
    pub selected: usize,
}

/// Panel bacaan (Sedang diputar).
pub struct TextState {
    /// Surah yang dibaca (mengikuti trek aktif; `{` `}` mengganti).
    pub surah: u32,
    /// Gulir dalam baris.
    pub scroll: u16,
    pub loading: bool,
    pub error: Option<String>,
    /// Ikuti ayat aktif (perkiraan).
    pub follow: bool,
    pub show_arabic: bool,
    pub show_id: bool,
    pub show_en: bool,
    /// Ayat yang dipilih manual (`[` `]`), indeks 0-based.
    pub cursor: Option<usize>,
    /// Gulir yang benar-benar dipakai bingkai terakhir (untuk j/k setelah mengikuti).
    pub view_scroll: std::cell::Cell<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputTarget {
    /// Filter daftar pada panel jelajah.
    Filter(BrowseId),
    QariSearch,
    SurahSpec,
    AmbientFile,
    Setting(usize),
}

pub struct Input {
    pub target: InputTarget,
    pub buffer: String,
    pub prompt: String,
}

/// Status palet perintah (Ctrl+P).
#[derive(Default)]
pub struct PaletteState {
    pub query: String,
    pub selected: usize,
}

pub const SETTING_KEYS: [&str; 13] = [
    "ui_lang",
    "theme",
    "theme_auto",
    "mouse",
    "media_controls",
    "rtl_mode",
    "arabic_script",
    "show_harakat",
    "ayah_marker",
    "lang",
    "out_dir",
    "workers",
    "min_free_gb",
];

pub const CATALOG_TYPES: [&str; 6] = [
    "reciters",
    "collections",
    "reciter-collections",
    "stories",
    "surahs",
    "languages",
];

pub struct App {
    pub tab: Tab,
    /// Seksi sebelum membuka "Sedang diputar".
    pub prev_tab: Tab,
    pub focus: [Focus; 6],
    pub kol_sub: usize,
    pub pus_sub: usize,
    pub overlay: Overlay,
    pub palette: PaletteState,
    pub help_scroll: u16,
    pub(super) ambient_sel: usize,
    pub lang: Lang,
    pub settings: Settings,
    pub overrides: RtlOverrides,
    pub rtl: RtlOptions,
    pub browses: Vec<Browse>,
    pub library: Library,
    pub library_path: PathBuf,
    pub mp3: Option<Arc<Mp3Catalog>>,
    pub mp3_status: String,
    mp3_loading: bool,
    pub qari: QariState,
    pub surah: SurahState,
    pub text: TextState,
    pub catalog_type: usize,
    pub catalog_sel: usize,
    pub queue: DlQueue,
    pub settings_sel: usize,
    pub input: Option<Input>,
    pub message: String,
    pub message_at: Instant,
    pub player: Option<Controller>,
    pub status: Option<PlaybackStatus>,
    /// Pilihan di antrean putar (Pustaka › Antrean dan laci).
    pub play_sel: usize,
    pub verses: HashMap<u32, Vec<Verse>>,
    pub ao: Option<String>,
    pub quit: bool,
    pub rt: Option<tokio::runtime::Handle>,
    pub tx: Sender<AppMsg>,
    pub rx: Receiver<AppMsg>,
    pub hits: Hits,
    /// Tetikus aktif (setelah CLI/lingkungan/pengaturan).
    pub mouse: bool,
    /// Kontrol media OS diinginkan (setelan/CLI/lingkungan); loop TUI menyalakan
    /// atau mematikan jembatan sesuai nilai ini.
    pub media_controls: bool,
    /// Status kontrol media OS terakhir (untuk Setelan/bantuan).
    pub media_status: crate::media::MediaStatus,
    /// Protokol papan ketik kitty aktif (tombol media dari terminal).
    pub kb_media: bool,
    /// Katalog tema (bawaan + kustom).
    pub themes: super::theme_file::Catalog,
    /// Id tema aktif.
    pub theme_id: String,
    /// Asal pilihan tema saat start (untuk catatan saat menyimpan).
    pub theme_source: super::theme_file::Source,
    /// Pemilih tema yang sedang terbuka.
    pub theme_pick: Option<super::theme_app::ThemePick>,
    /// Kolom kartu beranda pada bingkai terakhir (navigasi ↑↓ grid).
    pub home_cols: usize,
    /// Ukuran terminal pada bingkai terakhir.
    pub size: (u16, u16),
    pub(super) last_status: Instant,
    pub(super) last_click: Option<(ListId, usize, Instant)>,
    pub(super) drag_progress: bool,
    pub(super) enqueue: Enqueue,
    /// Pesan terakhir yang sudah diberi waktu tampil (lihat `tick`).
    pub(super) last_msg_seen: String,
    /// Posisi penunjuk terakhir (hover pil bilah pemutar).
    pub hover: Option<(u16, u16)>,
    /// Posisi tombol tetikus yang sedang ditekan (keadaan "tekan").
    pub pressed: Option<(u16, u16)>,
    /// Timer tidur: jeda otomatis pada saat ini.
    pub sleep_until: Option<Instant>,
}

fn ctx_of<'a>(lib: &'a Library, lang: Lang, rtl: RtlOptions) -> Ctx<'a> {
    Ctx {
        cat: catalog(),
        lib,
        lang,
        rtl,
    }
}

impl App {
    pub fn new(
        settings: Settings,
        overrides: RtlOverrides,
        library_path: PathBuf,
        rt: Option<tokio::runtime::Handle>,
    ) -> App {
        let (tx, rx) = channel();
        let rtl = RtlOptions::from_process_env(&overrides, &settings);
        rtl::set_current(rtl);
        let library = Library::load_from(&library_path);
        let themes = super::theme_file::Catalog::load(&library_path.with_file_name("themes"));
        let lang = Lang::parse(&settings.ui_lang);
        let mouse = settings.mouse;
        let settings_media = settings.media_controls;
        let mut app = App {
            tab: Tab::Home,
            prev_tab: Tab::Home,
            focus: [Focus::List; 6],
            kol_sub: 0,
            pus_sub: 0,
            overlay: Overlay::None,
            palette: PaletteState::default(),
            help_scroll: 0,
            ambient_sel: 0,
            lang,
            settings,
            overrides,
            rtl,
            browses: BrowseId::ALL.iter().map(|_| Browse::new()).collect(),
            library,
            library_path,
            mp3: None,
            mp3_status: String::new(),
            mp3_loading: false,
            qari: QariState::default(),
            surah: SurahState::default(),
            text: TextState {
                surah: 1,
                scroll: 0,
                loading: false,
                error: None,
                follow: true,
                show_arabic: true,
                show_id: true,
                show_en: false,
                cursor: None,
                view_scroll: std::cell::Cell::new(0),
            },
            catalog_type: 0,
            catalog_sel: 0,
            queue: DlQueue::default(),
            settings_sel: 0,
            input: None,
            message: String::new(),
            message_at: Instant::now(),
            player: None,
            status: None,
            play_sel: 0,
            verses: HashMap::new(),
            ao: None,
            quit: false,
            rt,
            tx,
            rx,
            hits: Hits::new(),
            mouse,
            media_controls: settings_media,
            media_status: crate::media::MediaStatus::Off,
            kb_media: false,
            themes,
            theme_id: super::theme::current().id.clone(),
            theme_source: super::theme_file::Source::Default,
            theme_pick: None,
            home_cols: 4,
            size: (140, 42),
            last_status: Instant::now() - Duration::from_secs(5),
            last_click: None,
            drag_progress: false,
            enqueue: Enqueue::Replace,
            last_msg_seen: String::new(),
            hover: None,
            pressed: None,
            sleep_until: None,
        };
        for id in BrowseId::ALL {
            let v = id.initial_view();
            app.open_in(id, v, false);
        }
        app.sync_details();
        app
    }

    pub fn ctx(&self) -> Ctx<'_> {
        ctx_of(&self.library, self.lang, self.rtl)
    }

    pub fn b(&self, id: BrowseId) -> &Browse {
        &self.browses[id.idx()]
    }

    pub fn b_mut(&mut self, id: BrowseId) -> &mut Browse {
        &mut self.browses[id.idx()]
    }

    /// Buka tampilan di panel `id` (tanpa riwayat jika `push` false).
    pub fn open_in(&mut self, id: BrowseId, view: View, push: bool) {
        let ctx = ctx_of(&self.library, self.lang, self.rtl);
        self.browses[id.idx()].open(view, &ctx, push);
    }

    pub fn rebuild(&mut self, id: BrowseId) {
        let ctx = ctx_of(&self.library, self.lang, self.rtl);
        let b = &mut self.browses[id.idx()];
        let sel = b.selected;
        b.rebuild(&ctx);
        b.selected = sel.min(b.rows.len().saturating_sub(1));
        if b.rows.get(b.selected).is_some_and(|r| r.section) {
            b.move_sel(1);
        }
    }

    fn refresh_all(&mut self) {
        for id in BrowseId::ALL {
            self.rebuild(id);
        }
    }

    /// Kompatibilitas: buka tampilan Quranify di seksi yang sesuai.
    pub fn open_view(&mut self, view: View) {
        match view {
            View::Home => self.set_tab(Tab::Home),
            View::Reciters => {
                self.set_tab(Tab::Reciter);
                self.focus[1] = Focus::List;
            }
            View::Reciter(id) => self.show_reciter(id),
            View::Surahs => {
                self.set_tab(Tab::Surah);
                self.focus[2] = Focus::List;
            }
            View::Surah(n) => self.show_surah(n),
            View::Collections => self.show_kol(KOL_KOLEKSI),
            View::Collection(s) => self.show_collection(&s),
            View::Groups => self.show_kol(KOL_GRUP),
            View::Group(s) => self.show_group(&s),
            View::Stories => self.show_kol(KOL_CERITA),
            View::Favorites => {
                self.set_tab(Tab::Pustaka);
                self.pus_sub = PUS_LIBRARY;
            }
        }
    }

    pub fn flash(&mut self, msg: impl Into<String>) {
        self.message = msg.into();
        self.message_at = Instant::now();
    }

    /// Pesan sementara masih tampil (±8 detik).
    pub fn toast(&self) -> Option<&str> {
        (!self.message.is_empty() && self.message_at.elapsed() < Duration::from_secs(8))
            .then_some(self.message.as_str())
    }

    // ---------- seksi & panel ----------

    pub fn set_tab(&mut self, tab: Tab) {
        if tab.is_reader() {
            if !self.tab.is_reader() {
                self.prev_tab = self.tab;
            }
            self.tab = tab;
            self.text.follow = tab == Tab::NowPlaying;
            if tab == Tab::NowPlaying {
                if let Some(n) = self
                    .current_track()
                    .map(|track| track.surah)
                    .filter(|n| (1..=114).contains(n))
                {
                    if n != self.text.surah {
                        self.text.surah = n;
                        self.text.scroll = 0;
                        self.text.cursor = None;
                    }
                }
            }
            let s = self.text.surah;
            self.request_verses(s);
            return;
        }
        self.tab = tab;
        if tab == Tab::Koleksi && self.kol_sub == KOL_MP3 {
            self.ensure_mp3();
        }
        if tab == Tab::Surah {
            let n = self.sur_selected();
            self.request_verses(n);
        }
    }

    pub fn close_now_playing(&mut self) {
        if self.tab.is_reader() {
            self.tab = self.prev_tab;
        }
    }

    pub fn cur_focus(&self) -> Focus {
        self.focus.get(self.tab.index()).copied().unwrap_or(Focus::List)
    }

    pub fn set_focus(&mut self, f: Focus) {
        let i = self.tab.index();
        if i < 6 {
            self.focus[i] = f;
        }
    }

    pub fn show_kol(&mut self, sub: usize) {
        self.set_tab(Tab::Koleksi);
        self.kol_sub = sub.min(KOL_SUBTABS.len() - 1);
        if self.kol_sub == KOL_MP3 {
            self.ensure_mp3();
        }
    }

    /// Panel jelajah yang menerima tombol daftar saat ini.
    pub fn active_browse(&self) -> Option<BrowseId> {
        let detail = self.cur_focus() == Focus::Detail;
        match self.tab {
            Tab::Home => Some(BrowseId::Home),
            Tab::Reciter => Some(if detail {
                BrowseId::RecDetail
            } else {
                BrowseId::RecList
            }),
            Tab::Surah => Some(if detail {
                BrowseId::SurDetail
            } else {
                BrowseId::SurList
            }),
            Tab::Koleksi => match self.kol_sub {
                KOL_KOLEKSI => Some(if detail {
                    BrowseId::ColDetail
                } else {
                    BrowseId::ColList
                }),
                KOL_GRUP => Some(if detail {
                    BrowseId::GrpDetail
                } else {
                    BrowseId::GrpList
                }),
                KOL_CERITA => Some(BrowseId::Stories),
                _ => None,
            },
            Tab::Pustaka if self.pus_sub == PUS_LIBRARY => Some(BrowseId::Library),
            _ => None,
        }
    }

    pub fn rec_selected(&self) -> Option<i64> {
        match self.b(BrowseId::RecDetail).view {
            View::Reciter(id) => Some(id),
            _ => None,
        }
    }

    pub fn sur_selected(&self) -> u32 {
        match self.b(BrowseId::SurDetail).view {
            View::Surah(n) => n,
            _ => 1,
        }
    }

    /// Detail mengikuti pilihan daftar (master–detail).
    pub fn sync_details(&mut self) {
        let pairs = [
            (BrowseId::RecList, BrowseId::RecDetail),
            (BrowseId::SurList, BrowseId::SurDetail),
            (BrowseId::ColList, BrowseId::ColDetail),
            (BrowseId::GrpList, BrowseId::GrpDetail),
        ];
        for (list, detail) in pairs {
            let want = match self.b(list).current_action() {
                RowAction::OpenReciter(id) => Some(View::Reciter(id)),
                RowAction::OpenSurah(n) => Some(View::Surah(n)),
                RowAction::OpenCollection(s) => Some(View::Collection(s)),
                RowAction::OpenGroup(s) => Some(View::Group(s)),
                _ => None,
            };
            if let Some(v) = want {
                if self.b(detail).view != v {
                    let n = if let View::Surah(n) = v { Some(n) } else { None };
                    self.open_in(detail, v, false);
                    if let (Some(n), true) = (n, self.tab == Tab::Surah) {
                        self.request_verses(n);
                    }
                }
            }
        }
    }

    fn select_in_list(&mut self, list: BrowseId, action: &RowAction) {
        let find = |b: &Browse| b.rows.iter().position(|r| &r.action == action);
        if find(self.b(list)).is_none() {
            let b = self.b_mut(list);
            b.query.clear();
            b.filters = Default::default();
            self.rebuild(list);
        }
        if let Some(i) = find(self.b(list)) {
            self.b_mut(list).selected = i;
        }
    }

    pub fn show_reciter(&mut self, id: i64) {
        self.set_tab(Tab::Reciter);
        self.select_in_list(BrowseId::RecList, &RowAction::OpenReciter(id));
        if self.rec_selected() != Some(id) {
            self.open_in(BrowseId::RecDetail, View::Reciter(id), false);
        }
        self.focus[1] = Focus::Detail;
    }

    pub fn show_surah(&mut self, n: u32) {
        self.set_tab(Tab::Surah);
        self.select_in_list(BrowseId::SurList, &RowAction::OpenSurah(n));
        if self.sur_selected() != n {
            self.open_in(BrowseId::SurDetail, View::Surah(n), false);
        }
        self.focus[2] = Focus::Detail;
        self.request_verses(n);
    }

    pub fn show_collection(&mut self, slug: &str) {
        self.show_kol(KOL_KOLEKSI);
        self.select_in_list(BrowseId::ColList, &RowAction::OpenCollection(slug.into()));
        self.open_in(BrowseId::ColDetail, View::Collection(slug.into()), false);
        self.focus[3] = Focus::Detail;
    }

    pub fn show_group(&mut self, slug: &str) {
        self.show_kol(KOL_GRUP);
        self.select_in_list(BrowseId::GrpList, &RowAction::OpenGroup(slug.into()));
        self.open_in(BrowseId::GrpDetail, View::Group(slug.into()), false);
        self.focus[3] = Focus::Detail;
    }

    /// Jalankan aksi baris dari panel `from`.
    pub fn run_action(&mut self, from: BrowseId, action: RowAction, play: bool) {
        match action {
            RowAction::None => {}
            RowAction::Goto(v) => self.open_view(v),
            RowAction::OpenReciter(id) => {
                if play {
                    let m = self.moshaf_for(id);
                    self.play_reciter(id, ReciterSelection::All, false, m);
                } else {
                    self.show_reciter(id)
                }
            }
            RowAction::OpenSurah(n) => {
                if play {
                    let first = catalog()
                        .reciters
                        .iter()
                        .find(|r| r.playable() && r.has_surah(n))
                        .map(|r| r.id);
                    if let Some(id) = first {
                        self.play_surah_all_reciters(n, id);
                    }
                } else {
                    self.show_surah(n)
                }
            }
            RowAction::OpenCollection(s) => {
                if play {
                    self.play_collection(&s, 0, false)
                } else {
                    self.show_collection(&s)
                }
            }
            RowAction::OpenGroup(s) => self.show_group(&s),
            RowAction::PlayReciterSurah(id, n) => {
                let selection = if from == BrowseId::SurDetail {
                    ReciterSelection::SingleSurah(n)
                } else {
                    ReciterSelection::FromSurah(n)
                };
                let previous = self.enqueue;
                if from == BrowseId::SurDetail && previous == Enqueue::Replace {
                    self.enqueue = Enqueue::PlayNow;
                }
                self.play_reciter(id, selection, false, self.moshaf_for(id));
                self.enqueue = previous;
            }
            RowAction::PlayReciterTrack(id, i) => {
                let m = self.moshaf_for(id);
                self.play_reciter(id, ReciterSelection::Track(i), false, m)
            }
            RowAction::PlayCollection(s, i) => self.play_collection(&s, i, false),
            RowAction::PlayStory(id) => self.play_story(id),
        }
    }

    /// Enter/klik (`play` false) atau `p` (play true) pada baris terpilih panel aktif.
    pub fn activate_browse(&mut self, id: BrowseId, play: bool) {
        let action = self.b(id).current_action();
        self.run_action(id, action, play);
    }

    /// `P` putar semua / `s` acak di panel jelajah.
    pub fn play_all(&mut self, id: BrowseId, shuffled: bool) {
        let view = self.b(id).view.clone();
        match view {
            View::Reciter(rid) => {
                let m = self.moshaf_for(rid);
                self.play_reciter(rid, ReciterSelection::All, shuffled, m)
            }
            View::Collection(s) if !s.is_empty() => self.play_collection(&s, 0, shuffled),
            View::Surah(n) => {
                if let Some(RowAction::PlayReciterSurah(rid, _)) = self
                    .b(id)
                    .rows
                    .iter()
                    .find(|r| !r.section)
                    .map(|r| r.action.clone())
                {
                    self.play_surah_all_reciters(n, rid);
                    if shuffled {
                        self.shuffle_queue();
                    }
                }
            }
            _ => match self.b(id).current_action() {
                RowAction::OpenReciter(rid) => {
                    let m = self.moshaf_for(rid);
                    self.play_reciter(rid, ReciterSelection::All, shuffled, m)
                }
                RowAction::OpenCollection(s) => self.play_collection(&s, 0, shuffled),
                RowAction::OpenSurah(n) => self.run_action(id, RowAction::OpenSurah(n), true),
                other => self.run_action(id, other, true),
            },
        }
    }

    /// `a` tambah baris ke antrean / `A` tambah semua.
    pub fn add_to_queue(&mut self, id: BrowseId, all: bool) {
        self.enqueue = if all { Enqueue::All } else { Enqueue::One };
        if all {
            self.play_all(id, false);
        } else {
            let action = self.b(id).current_action();
            let action = match action {
                RowAction::OpenReciter(_) | RowAction::OpenCollection(_) | RowAction::OpenSurah(_) => {
                    self.enqueue = Enqueue::All;
                    action
                }
                a => a,
            };
            self.run_action(id, action, true);
        }
        self.enqueue = Enqueue::Replace;
    }

    pub fn toggle_favorite_in(&mut self, id: BrowseId) {
        let target = self.b(id).favorite_target(&self.ctx());
        let Some((kind, fid, title)) = target else { return };
        let now = self.library.toggle_favorite(&kind, fid, &title);
        let _ = self.library.save_to(&self.library_path);
        self.flash(format!(
            "{}: {title}",
            if now {
                t("favorite", self.lang)
            } else {
                t("unfavorite", self.lang)
            }
        ));
        self.refresh_all();
    }

    /// Indeks riwayat yang dipilih untuk reciter `id` di panel detail.
    pub fn moshaf_for(&self, id: i64) -> usize {
        let b = self.b(BrowseId::RecDetail);
        if b.view == View::Reciter(id) {
            b.moshaf_idx
        } else {
            0
        }
    }

    pub fn set_moshaf(&mut self, idx: usize) {
        let Some(id) = self.rec_selected() else { return };
        let n = catalog()
            .reciter(id)
            .map(|r| super::qf::usable_moshafs(r).len())
            .unwrap_or(1)
            .max(1);
        self.b_mut(BrowseId::RecDetail).moshaf_idx = idx % n;
        self.rebuild(BrowseId::RecDetail);
    }

    pub fn cycle_moshaf(&mut self) {
        let cur = self.b(BrowseId::RecDetail).moshaf_idx;
        self.set_moshaf(cur + 1);
    }

    /// Chip filter reciter: 0 = semua, 1 grup, 2 negara, 3 riwayat.
    pub fn click_filter(&mut self, i: usize) {
        let ctx = ctx_of(&self.library, self.lang, self.rtl);
        let b = &mut self.browses[BrowseId::RecList.idx()];
        match i {
            0 => {
                b.filters = Default::default();
                b.query.clear();
                b.rebuild(&ctx);
                b.select_first_actionable();
            }
            1 => b.cycle_filter("group", &ctx),
            2 => b.cycle_filter("country", &ctx),
            _ => b.cycle_filter("riwayah", &ctx),
        }
        self.sync_details();
    }

    // ---------- tugas latar ----------

    pub fn ensure_mp3(&mut self) {
        if self.mp3.is_none() && !self.mp3_loading {
            self.load_mp3();
        }
    }

    pub fn load_mp3(&mut self) {
        let Some(rt) = self.rt.clone() else { return };
        self.mp3_loading = true;
        self.mp3_status = t("loading", self.lang).into();
        let tx = self.tx.clone();
        let lang = self.settings.lang.clone();
        rt.spawn(async move {
            let r = mp3quran::load_catalog(&client(), &lang)
                .await
                .map_err(|e| format!("{e:#}"));
            let _ = tx.send(AppMsg::Mp3Loaded(r));
        });
    }

    pub fn request_verses(&mut self, surah: u32) {
        if !(1..=114).contains(&surah) || self.verses.contains_key(&surah) {
            return;
        }
        let out = self.settings.out_path();
        if let Some(v) = textcache::load_surah_verses(surah, Some(&out)) {
            self.verses.insert(surah, v);
            self.text.error = None;
            return;
        }
        let Some(rt) = self.rt.clone() else { return };
        if self.text.loading {
            return;
        }
        self.text.loading = true;
        let tx = self.tx.clone();
        rt.spawn(async move {
            let r = textcache::fetch_and_cache(&client(), surah)
                .await
                .map_err(|e| format!("{e:#}"));
            let _ = tx.send(AppMsg::Verses(surah, r));
        });
    }

    /// Pasang teks ayat (dipakai tes/tangkapan layar).
    pub fn set_verses(&mut self, surah: u32, verses: Vec<Verse>) {
        self.verses.insert(surah, verses);
    }

    pub fn verses_for(&self, surah: u32) -> Option<&Vec<Verse>> {
        self.verses.get(&surah)
    }

    pub fn drain_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                AppMsg::Mp3Loaded(Ok(cat)) => {
                    self.mp3_loading = false;
                    self.mp3_status = format!("MP3Quran: {} reciter", cat.reciters.len());
                    self.mp3 = Some(Arc::new(cat));
                }
                AppMsg::Mp3Loaded(Err(e)) => {
                    self.mp3_loading = false;
                    self.mp3_status = format!("MP3Quran gagal: {e}")
                }
                AppMsg::Verses(n, r) => {
                    self.text.loading = false;
                    match r {
                        Ok(v) => {
                            self.verses.insert(n, v);
                            self.text.error = None;
                        }
                        Err(e) => self.text.error = Some(e),
                    }
                }
                AppMsg::Resolved {
                    res,
                    start,
                    shuffle,
                    recent,
                    enqueue,
                } => {
                    let prev = self.enqueue;
                    self.enqueue = enqueue;
                    self.start_resolution(res, start, shuffle, recent);
                    self.enqueue = prev;
                }
                AppMsg::Dl(p) => self.on_progress(p),
                AppMsg::DlDone(c) => {
                    self.queue.running = false;
                    self.flash(format!(
                        "Unduhan selesai: {} baru, {} sudah ada, {} gagal, {} dihentikan.",
                        c.ok, c.skip, c.fail, c.stopped
                    ));
                    self.queue.counts = Some(c);
                }
            }
        }
    }

    fn on_progress(&mut self, p: Progress) {
        match p {
            Progress::Bytes {
                index,
                delta,
                expected,
            } => {
                if let Some(it) = self.queue.items.get_mut(index) {
                    it.bytes += delta;
                    if expected.is_some() {
                        it.expected = expected;
                    }
                }
            }
            Progress::Started { index } => {
                if let Some(it) = self.queue.items.get_mut(index) {
                    it.status = "mengunduh".into();
                }
            }
            Progress::Done {
                index, status, error, ..
            } => {
                if let Some(it) = self.queue.items.get_mut(index) {
                    it.status = match (&status, error) {
                        (DlStatus::Fail, Some(e)) => format!("gagal: {e}"),
                        _ => status.label().into(),
                    };
                }
            }
            Progress::Log(m) => self.flash(m),
        }
    }

    /// Tick berkala: pesan async, status pemutar, EOF → lanjut.
    pub fn tick(&mut self) {
        self.drain_messages();
        if self.message != self.last_msg_seen {
            // pesan yang diset langsung (tanpa flash) tetap mendapat waktu tampil
            self.last_msg_seen = self.message.clone();
            self.message_at = Instant::now();
        }
        if self.last_status.elapsed() < Duration::from_millis(250) {
            return;
        }
        self.last_status = Instant::now();
        if self.sleep_until.is_some_and(|t| Instant::now() >= t) {
            self.sleep_until = None;
            if let Some(c) = self.player.as_mut() {
                c.engine.pause();
            }
            self.flash("Timer tidur: pemutaran dijeda");
        }
        let Some(ctrl) = self.player.as_mut() else { return };
        let st = ctrl.engine.status();
        let eof = st.state != PlayState::Stopped && ctrl.engine.is_eof();
        let ambient_error = ctrl.engine.take_ambient_error();
        self.status = Some(st);
        if eof {
            match ctrl.on_eof() {
                Ok(Some(tr)) => {
                    self.flash(format!("▶ {}", tr.label()));
                    self.after_track_change();
                }
                Ok(None) => {}
                Err(e) => self.flash(format!("{e:#}")),
            }
        }
        if let Some(error) = ambient_error {
            self.flash(format!("{} — {error}", self.ambient_title()));
        }
    }

    pub(super) fn after_track_change(&mut self) {
        if let Some(c) = self.player.as_ref() {
            self.play_sel = c.playlist.index;
        }
        if self.tab == Tab::Reading {
            return;
        }
        if let Some(s) = self.current_track().map(|t| t.surah) {
            if (1..=114).contains(&s) {
                if self.text.surah != s {
                    self.text.surah = s;
                    self.text.scroll = 0;
                    self.text.cursor = None;
                }
                self.request_verses(s);
            }
        }
    }

    /// Sisa menit timer tidur (dibulatkan ke atas), jika aktif.
    pub fn sleep_remaining_mins(&self) -> Option<u64> {
        let t = self.sleep_until?;
        let left = t.saturating_duration_since(Instant::now()).as_secs();
        Some(left.div_ceil(60).max(1))
    }

    /// Timer tidur: mati → 15 → 30 → 60 menit → mati.
    pub fn cycle_sleep(&mut self) {
        let next = match self.sleep_remaining_mins() {
            None => Some(15),
            Some(m) if m <= 15 => Some(30),
            Some(m) if m <= 30 => Some(60),
            _ => None,
        };
        self.sleep_until = next.map(|m| Instant::now() + Duration::from_secs(m * 60));
        self.flash(match next {
            Some(m) => format!("Timer tidur: jeda dalam {m} menit"),
            None => "Timer tidur mati".into(),
        });
    }

    /// Kecepatan: 1.0 → 1.25 → 1.5 → 0.75 → 1.0 (hanya mpv).
    pub fn cycle_speed(&mut self) {
        let Some(c) = self.player.as_mut() else { return };
        if !c.engine.supports_speed() {
            self.flash("Kecepatan butuh mpv");
            return;
        }
        let s = c.engine.speed;
        let next = if s < 0.9 {
            1.0
        } else if s < 1.1 {
            1.25
        } else if s < 1.4 {
            1.5
        } else {
            0.75
        };
        c.engine.set_speed(next);
        self.flash(format!("Kecepatan {next}×"));
    }

    pub fn toggle_mute(&mut self) {
        let c = self.controller();
        c.engine.toggle_mute();
        let m = c.engine.muted;
        if let Some(st) = self.status.as_mut() {
            st.muted = m;
        }
        self.flash(if m { "Bisu" } else { "Suara aktif" });
    }

    /// Coba lagi setelah galat: deteksi ulang backend lalu putar trek saat ini.
    pub fn retry(&mut self) {
        let Some(c) = self.player.as_mut() else { return };
        c.engine.reset_error();
        let i = c.playlist.index;
        if self.queue_len() > 0 {
            self.play_queue_index(i);
        }
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.player.as_ref().and_then(|c| c.current())
    }

    pub fn queue_len(&self) -> usize {
        self.player.as_ref().map(|c| c.playlist.tracks.len()).unwrap_or(0)
    }

    pub fn repeat_mode(&self) -> RepeatMode {
        match self.player.as_ref() {
            Some(c) if c.playlist.repeat_surah => RepeatMode::RepeatOne,
            Some(c) if !c.playlist.continuous => RepeatMode::Off,
            _ => RepeatMode::Continuous,
        }
    }

    pub fn set_repeat_mode(&mut self, m: RepeatMode) {
        let c = self.controller();
        c.playlist.repeat_surah = m == RepeatMode::RepeatOne;
        c.playlist.continuous = m != RepeatMode::Off;
        let label = match m {
            RepeatMode::Continuous => "Beruntun",
            RepeatMode::RepeatOne => "Ulang 1 surah",
            RepeatMode::Off => "Ulang mati",
        };
        self.flash(format!("Mode: {label}"));
    }

    pub fn cycle_repeat(&mut self) {
        let next = match self.repeat_mode() {
            RepeatMode::Continuous => RepeatMode::RepeatOne,
            RepeatMode::RepeatOne => RepeatMode::Off,
            RepeatMode::Off => RepeatMode::Continuous,
        };
        self.set_repeat_mode(next);
    }

    pub fn shuffle_queue(&mut self) {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(7);
        if let Some(c) = self.player.as_mut() {
            c.playlist.shuffle_upcoming(seed);
            self.flash("Antrean berikutnya diacak");
        }
    }

    pub(super) fn controller(&mut self) -> &mut Controller {
        if self.player.is_none() {
            self.player = Some(Controller::new(Engine::new(None, self.ao.clone(), 70)));
        }
        self.player.as_mut().expect("controller")
    }

    /// Muat daftar putar (tanpa memutar) — dipakai juga oleh tes/screenshot.
    pub fn load_playlist(&mut self, tracks: Vec<Track>, start: usize) {
        let ctrl = self.controller();
        ctrl.load(tracks, start, false, true);
        self.play_sel = start;
        self.after_track_change();
    }

    pub fn play_tracks(&mut self, mut tracks: Vec<Track>, start: usize, shuffled: bool) {
        if tracks.is_empty() {
            self.flash("Tidak ada track untuk diputar.");
            return;
        }
        let mut start = start.min(tracks.len() - 1);
        if self.enqueue == Enqueue::PlayNow && self.queue_len() > 0 {
            let track = tracks.swap_remove(start);
            let controller = self.controller();
            let playlist = &mut controller.playlist;
            let mut index = playlist.index;
            if playlist.current() != Some(&track) {
                // Trek siap yang belum diputar tetap menjadi urutan berikutnya.
                if matches!(
                    controller.engine.status().state,
                    PlayState::Playing | PlayState::Paused
                ) {
                    index += 1;
                }
                playlist.tracks.insert(index, track);
            }
            self.play_queue_index(index);
            return;
        }
        if matches!(self.enqueue, Enqueue::One | Enqueue::All) {
            let add: Vec<Track> = if self.enqueue == Enqueue::One {
                vec![tracks.swap_remove(start)]
            } else {
                tracks
            };
            let label = add.first().map(|t| t.label()).unwrap_or_default();
            let n = add.len();
            if self.queue_len() == 0 {
                self.load_playlist(add, 0);
            } else {
                self.controller().playlist.append(add);
            }
            self.flash(if n == 1 {
                format!("+ Antrean: {label}")
            } else {
                format!("+ {n} trek ke antrean")
            });
            return;
        }
        if shuffled {
            shuffle(&mut tracks);
            start = 0;
        }
        self.load_playlist(tracks, start);
        let ctrl = self.controller();
        match ctrl.play_current() {
            Ok(Some(tr)) => self.flash(format!("▶ {}", tr.label())),
            Ok(None) => {}
            Err(e) => self.flash(format!("{e:#}")),
        }
        self.last_status = Instant::now() - Duration::from_secs(1);
        self.after_track_change();
    }

    pub fn play_queue_index(&mut self, i: usize) {
        if let Some(c) = self.player.as_mut() {
            if let Err(e) = c.play_index(i) {
                self.flash(format!("{e:#}"));
            }
        }
        self.after_track_change();
    }

    pub fn queue_remove(&mut self, i: usize) {
        let Some(c) = self.player.as_mut() else { return };
        let was_current = c.playlist.remove(i);
        if was_current {
            c.engine.stop();
        }
        let len = c.playlist.tracks.len();
        self.play_sel = self.play_sel.min(len.saturating_sub(1));
        self.flash("Dihapus dari antrean");
    }

    pub fn queue_move(&mut self, i: usize, delta: i32) {
        let Some(c) = self.player.as_mut() else { return };
        if let Some(j) = c.playlist.move_item(i, delta) {
            self.play_sel = j;
        }
    }

    pub fn queue_clear_upcoming(&mut self) {
        if let Some(c) = self.player.as_mut() {
            let keep = c.playlist.index + 1;
            c.playlist.tracks.truncate(keep.min(c.playlist.tracks.len()));
            self.flash("Antrean berikutnya dikosongkan");
        }
    }

    fn start_resolution(
        &mut self,
        res: StreamResolution,
        start: usize,
        shuffled: bool,
        recent: Option<(String, serde_json::Value, String, Option<u32>)>,
    ) {
        match res.status {
            ResStatus::Ok => {
                if let Some((k, id, title, surah)) =
                    recent.filter(|_| matches!(self.enqueue, Enqueue::Replace | Enqueue::PlayNow))
                {
                    self.library.add_recent(&k, id, &title, surah);
                    let _ = self.library.save_to(&self.library_path);
                    self.rebuild(BrowseId::Home);
                    self.rebuild(BrowseId::Library);
                }
                self.play_tracks(res.tracks, start, shuffled);
                if let Some(m) = res.message {
                    self.flash(m);
                }
            }
            ResStatus::Gated => self.flash(crate::qf_pages::GATED_MESSAGE),
            _ => self.flash(
                res.message
                    .unwrap_or_else(|| "Tidak ada aliran yang bisa diputar.".into()),
            ),
        }
    }

    // ---------- aksi Quranify ----------

    fn play_reciter(&mut self, id: i64, selection: ReciterSelection, shuffled: bool, moshaf_idx: usize) {
        let cat = catalog();
        let Some(rec) = cat.reciter(id) else { return };
        let moshafs = super::qf::usable_moshafs(rec);
        let preferred = moshafs.get(moshaf_idx).copied();
        let moshaf = match selection {
            ReciterSelection::SingleSurah(n) => preferred
                .into_iter()
                .chain(moshafs.iter().copied())
                .find(|m| !m.server.is_empty() && m.surah_list.iter().any(|s| s.surah_number == n)),
            _ => preferred,
        };
        let moshaf_id = moshaf.and_then(|m| m.id);
        let single = match selection {
            ReciterSelection::SingleSurah(n) => Some([n]),
            _ => None,
        };
        let from_surah = match selection {
            ReciterSelection::SingleSurah(n) | ReciterSelection::FromSurah(n) => Some(n),
            _ => None,
        };
        let prepare = move |res: &mut StreamResolution| match selection {
            ReciterSelection::SingleSurah(_) => {
                res.tracks.truncate(1);
                0
            }
            ReciterSelection::FromSurah(n) => res.tracks.iter().position(|t| t.surah == n).unwrap_or(0),
            ReciterSelection::Track(i) => i,
            ReciterSelection::All => 0,
        };
        let mut res =
            quranify::resolve_reciter_offline(rec, single.as_ref().map(|s| s.as_slice()), moshaf_id, cat);
        let recent = Some(("reciter".to_string(), json!(rec.id), rec.name.clone(), from_surah));
        if res.ok() || self.rt.is_none() {
            let start = prepare(&mut res);
            self.start_resolution(res, start, shuffled, recent);
            return;
        }
        // Lazy: halaman publik (dibatasi & di-cache), tidak pernah /api/.
        self.flash(t("loading", self.lang));
        let tx = self.tx.clone();
        let query = rec.id.to_string();
        let enqueue = self.enqueue;
        if let Some(rt) = self.rt.clone() {
            rt.spawn(async move {
                let mut res = quranify::resolve_reciter_surahs(
                    &client(),
                    &query,
                    single.as_ref().map(|s| s.as_slice()),
                    moshaf_id,
                )
                .await;
                let start = prepare(&mut res);
                let _ = tx.send(AppMsg::Resolved {
                    res,
                    start,
                    shuffle: shuffled,
                    recent,
                    enqueue,
                });
            });
        }
    }

    pub(super) fn play_collection(&mut self, slug: &str, idx: usize, shuffled: bool) {
        let cat = catalog();
        let Some(col) = cat.collection(slug) else { return };
        // indeks baris → indeks track yang bisa diputar
        let playable_before = col.tracks[..idx.min(col.tracks.len())]
            .iter()
            .filter(|t| t.audio_url.as_deref().is_some_and(|u| !u.is_empty()))
            .count();
        let (tracks, gated) = quranify::collection_tracks_offline(col, cat);
        if tracks.is_empty() {
            self.flash(if gated > 0 {
                crate::qf_pages::GATED_MESSAGE
            } else {
                "Koleksi tidak punya track publik."
            });
            return;
        }
        self.library
            .add_recent("collection", json!(col.slug), &col.title, None);
        let _ = self.library.save_to(&self.library_path);
        self.rebuild(BrowseId::Home);
        self.play_tracks(tracks, playable_before, shuffled);
    }

    pub(super) fn play_story(&mut self, id: i64) {
        let cat = catalog();
        let Some(story) = cat.audio_stories.iter().find(|s| s.id == id) else {
            return;
        };
        let res = quranify::resolve_story_offline(story, "en");
        if res.ok() {
            self.library
                .add_recent("story", json!(story.id), &story.title, None);
            let _ = self.library.save_to(&self.library_path);
        }
        self.start_resolution(res, 0, false, None);
    }

    pub(super) fn play_surah_all_reciters(&mut self, surah: u32, start_reciter: i64) {
        let cat = catalog();
        let mut tracks = Vec::new();
        let mut start = 0;
        for r in cat.reciters.iter().filter(|r| r.playable() && r.has_surah(surah)) {
            let res = quranify::resolve_reciter_offline(r, Some(&[surah]), None, cat);
            if let Some(tr) = res.tracks.into_iter().next() {
                if r.id == start_reciter {
                    start = tracks.len();
                }
                tracks.push(tr);
            }
        }
        if tracks.is_empty() {
            self.play_reciter(start_reciter, ReciterSelection::SingleSurah(surah), false, 0);
            return;
        }
        if let Some(r) = cat.reciter(start_reciter) {
            self.library
                .add_recent("reciter", json!(r.id), &r.name, Some(surah));
            let _ = self.library.save_to(&self.library_path);
            self.rebuild(BrowseId::Home);
        }
        self.play_tracks(tracks, start, false);
    }

    /// "Lanjutkan": item terakhir di riwayat.
    pub fn continue_last(&mut self) {
        let Some(f) = self.library.recent.first().cloned() else {
            self.flash("Belum ada riwayat putar.");
            return;
        };
        let action = match (f.kind.as_str(), f.surah) {
            ("reciter", Some(s)) => {
                f.id.as_i64()
                    .map(|id| RowAction::PlayReciterSurah(id, s))
                    .unwrap_or(RowAction::None)
            }
            ("reciter", None) => {
                f.id.as_i64()
                    .map(RowAction::OpenReciter)
                    .unwrap_or(RowAction::None)
            }
            ("collection", _) => {
                f.id.as_str()
                    .map(|s| RowAction::PlayCollection(s.into(), 0))
                    .unwrap_or(RowAction::None)
            }
            ("story", _) => f.id.as_i64().map(RowAction::PlayStory).unwrap_or(RowAction::None),
            _ => RowAction::None,
        };
        self.run_action(BrowseId::Home, action, true);
    }

    // ---------- MP3Quran ----------

    pub fn qari_list(&self) -> Vec<&crate::mp3quran::Mp3Reciter> {
        let Some(cat) = self.mp3.as_deref() else {
            return vec![];
        };
        let mut v = reciter_hits(cat, &self.qari.query);
        if self.qari.complete_only {
            v.retain(|r| r.has_complete());
        }
        v
    }

    pub fn surah_reciter(&self) -> Option<&crate::mp3quran::Mp3Reciter> {
        let id = self.surah.reciter?;
        self.mp3.as_deref()?.reciters.iter().find(|r| r.id == id)
    }

    pub fn surah_moshaf(&self) -> Option<&crate::mp3quran::Moshaf> {
        let r = self.surah_reciter()?;
        if r.moshafs.is_empty() {
            return None;
        }
        if self.surah.moshaf_idx == 0 {
            if let Some(m) = preferred_moshaf(r) {
                return Some(m);
            }
        }
        r.moshafs.get(self.surah.moshaf_idx.min(r.moshafs.len() - 1))
    }

    pub(super) fn play_mp3(&mut self, surahs: Vec<u32>, start: usize) {
        let (Some(rec), Some(m)) = (self.surah_reciter().cloned(), self.surah_moshaf().cloned()) else {
            self.flash("Pilih qari MP3Quran dulu (Enter).");
            return;
        };
        let cat = catalog();
        let local = self.settings.out_path();
        let mut tracks = Vec::new();
        for s in surahs.iter().filter(|s| m.surah_list.contains(s)) {
            let (tr, ar) = cat.surah_names(*s);
            match resolve_track(&rec, &m, *s, Some(&local), &tr, &ar) {
                Ok(t) => tracks.push(t),
                Err(e) => {
                    self.flash(format!("{e:#}"));
                    return;
                }
            }
        }
        self.play_tracks(tracks, start, false);
    }

    pub(super) fn download_jobs(&mut self, picks: Vec<(i64, Option<Vec<u32>>)>) {
        let Some(cat) = self.mp3.clone() else {
            self.flash("Katalog MP3Quran belum dimuat.");
            return;
        };
        if self.queue.running {
            self.flash("Unduhan masih berjalan (x untuk berhenti).");
            return;
        }
        let out = self.settings.out_path();
        let mut jobs = Vec::new();
        for (rid, surahs) in picks {
            let Some(rec) = cat.reciters.iter().find(|r| r.id == rid) else {
                continue;
            };
            let m = if self.surah.reciter == Some(rid) {
                self.surah_moshaf().cloned()
            } else {
                preferred_moshaf(rec).cloned()
            };
            let Some(m) = m else { continue };
            let list: Vec<u32> = match surahs {
                Some(v) => v.into_iter().filter(|s| m.surah_list.contains(s)).collect(),
                None => m.surah_list.clone(),
            };
            match plan_moshaf_jobs(rec, &m, &list, &out) {
                Ok(j) => jobs.extend(j),
                Err(e) => self.flash(format!("{e:#}")),
            }
        }
        let jobs = dedup_jobs(jobs);
        if jobs.is_empty() {
            self.flash("Tidak ada berkas untuk diunduh.");
            return;
        }
        self.queue.items = jobs
            .iter()
            .map(|j| QueueItem {
                name: j.display(),
                status: "antre".into(),
                bytes: 0,
                expected: None,
            })
            .collect();
        self.queue.counts = None;
        self.queue.running = true;
        let stop = Arc::new(AtomicBool::new(false));
        self.queue.stop = Some(stop.clone());
        self.flash(format!(
            "Mengunduh {} berkas ke {}",
            jobs.len(),
            out.join("audio").display()
        ));
        self.set_tab(Tab::Pustaka);
        self.pus_sub = PUS_DOWNLOADS;
        let Some(rt) = self.rt.clone() else { return };
        let tx = self.tx.clone();
        let workers = self.settings.workers as usize;
        let min_free = Some(self.settings.min_free_gb);
        rt.spawn(async move {
            let (ptx, mut prx) = tokio::sync::mpsc::unbounded_channel();
            let task = tokio::spawn(run_jobs(client(), jobs, workers, min_free, stop, ptx));
            while let Some(p) = prx.recv().await {
                let _ = tx.send(AppMsg::Dl(p));
            }
            let c = task.await.unwrap_or_default();
            let _ = tx.send(AppMsg::DlDone(c));
        });
    }

    pub fn stop_downloads(&mut self) {
        if let Some(s) = &self.queue.stop {
            s.store(true, Ordering::Relaxed);
            self.flash("Menghentikan unduhan… (.part disimpan untuk dilanjutkan)");
        }
    }

    // ---------- pengaturan ----------

    pub fn rtl_mode(&self) -> RtlMode {
        RtlMode::from_settings(&self.settings)
    }

    pub fn setting_value(&self, i: usize) -> String {
        let s = &self.settings;
        match SETTING_KEYS[i] {
            "out_dir" => s.out_dir.clone(),
            "workers" => s.workers.to_string(),
            "min_free_gb" => format!("{}", s.min_free_gb),
            "lang" => s.lang.clone(),
            "rtl_mode" => self.rtl_mode().as_str().into(),
            "arabic_script" => s.arabic_script.clone(),
            "show_harakat" => on_off(s.show_harakat),
            "ayah_marker" => s.ayah_marker.clone(),
            "mouse" => on_off(self.mouse),
            "theme" => {
                let t = super::theme::current();
                format!("{} {}", t.name, t.kind.icon())
            }
            "theme_auto" => on_off(s.theme_auto),
            "media_controls" => {
                if self.media_controls {
                    self.media_status.label(self.lang == Lang::Id)
                } else {
                    on_off(false)
                }
            }
            _ => s.ui_lang.clone(),
        }
    }

    pub(super) fn apply_settings(&mut self) {
        self.rtl = RtlOptions::from_process_env(&self.overrides, &self.settings);
        rtl::set_current(self.rtl);
        self.lang = Lang::parse(&self.settings.ui_lang);
        if let Err(e) = self
            .settings
            .save_to(&self.library_path.with_file_name("settings.json"))
        {
            self.flash(format!("Gagal menyimpan pengaturan: {e}"));
        } else {
            self.flash(match self.lang {
                Lang::Id => "Setelan disimpan.",
                Lang::En => "Settings saved.",
            });
        }
        textcache::clear_memory_cache();
        self.refresh_all();
        self.after_track_change();
    }

    pub fn toggle_lang(&mut self) {
        self.settings.ui_lang = if self.lang == Lang::Id {
            "en".into()
        } else {
            "id".into()
        };
        self.apply_settings();
    }

    pub(super) fn activate_setting(&mut self) {
        let i = self.settings_sel.min(SETTING_KEYS.len() - 1);
        if SETTING_KEYS[i] == "mouse" {
            self.mouse = !self.mouse;
            self.settings.mouse = self.mouse;
            self.apply_settings();
            return;
        }
        if SETTING_KEYS[i] == "theme" {
            self.open_theme_picker();
            return;
        }
        if SETTING_KEYS[i] == "theme_auto" {
            self.settings.theme_auto = !self.settings.theme_auto;
            let path = self.library_path.with_file_name("settings.json");
            let _ = self.settings.save_to(&path);
            self.flash(match (self.lang, self.settings.theme_auto) {
                (Lang::Id, true) => "Ikuti terang/gelap terminal: aktif (berlaku saat start berikutnya)",
                (Lang::Id, false) => "Ikuti terang/gelap terminal: mati",
                (_, true) => "Follow terminal light/dark: on (applies on next start)",
                (_, false) => "Follow terminal light/dark: off",
            });
            return;
        }
        if SETTING_KEYS[i] == "media_controls" {
            self.media_controls = !self.media_controls;
            self.settings.media_controls = self.media_controls;
            self.apply_settings();
            return;
        }
        let s = &mut self.settings;
        match SETTING_KEYS[i] {
            "out_dir" | "min_free_gb" => {
                self.input = Some(Input {
                    target: InputTarget::Setting(i),
                    buffer: self.setting_value(i),
                    prompt: SETTING_KEYS[i].into(),
                });
                return;
            }
            "workers" => s.workers = if s.workers >= 16 { 1 } else { s.workers + 1 },
            "lang" => {
                s.lang = if s.lang == "eng" {
                    "ar".into()
                } else {
                    "eng".into()
                }
            }
            "rtl_mode" => {
                let next = RtlMode::from_settings(s).next();
                s.rtl_mode = next.as_str().into();
                s.rtl_shaping = next != RtlMode::Off;
            }
            "arabic_script" => {
                s.arabic_script = Script::parse(&s.arabic_script)
                    .unwrap_or(Script::Simple)
                    .next()
                    .as_str()
                    .into()
            }
            "show_harakat" => s.show_harakat = !s.show_harakat,
            "ayah_marker" => {
                s.ayah_marker = match MarkerStyle::parse(&s.ayah_marker) {
                    MarkerStyle::Paren => "ornament".into(),
                    _ => "paren".into(),
                }
            }
            _ => {
                s.ui_lang = if s.ui_lang == "en" {
                    "id".into()
                } else {
                    "en".into()
                }
            }
        }
        self.apply_settings();
    }

    pub fn close(&mut self) {
        if let Some(s) = &self.queue.stop {
            s.store(true, Ordering::Relaxed);
        }
        if let Some(c) = self.player.as_mut() {
            c.engine.close();
        }
    }

    /// Pustaka default di direktori konfigurasi.
    pub fn default_library_path() -> PathBuf {
        library_path()
    }
}

pub(super) fn on_off(b: bool) -> String {
    if b { "aktif" } else { "mati" }.into()
}

/// Perkiraan ayat aktif dari posisi/durasi dan panjang teks Arab tiap ayat.
///
/// Tidak ada data waktu per ayat; bobot = jumlah huruf (+ jeda tetap), plus
/// basmalah di awal surah selain 1 dan 9.
pub fn estimate_ayah(verses: &[Verse], surah: u32, pos: f64, dur: f64) -> Option<usize> {
    if verses.is_empty() || dur <= 0.0 || !pos.is_finite() {
        return None;
    }
    let w = ayah_weights(verses, surah);
    let total: f64 = w.iter().sum::<f64>() + intro_weight(surah);
    let target = (pos / dur).clamp(0.0, 1.0) * total - intro_weight(surah);
    if target < 0.0 {
        return Some(0);
    }
    let mut acc = 0.0;
    for (i, x) in w.iter().enumerate() {
        acc += x;
        if target < acc {
            return Some(i);
        }
    }
    Some(verses.len() - 1)
}

/// Detik mulai perkiraan untuk ayat `idx`.
pub fn ayah_start_secs(verses: &[Verse], surah: u32, idx: usize, dur: f64) -> f64 {
    let w = ayah_weights(verses, surah);
    let total: f64 = w.iter().sum::<f64>() + intro_weight(surah);
    if total <= 0.0 {
        return 0.0;
    }
    let before: f64 = intro_weight(surah) + w.iter().take(idx).sum::<f64>();
    (before / total * dur).max(0.0)
}

fn intro_weight(surah: u32) -> f64 {
    if surah == 1 || surah == 9 {
        0.0
    } else {
        45.0
    }
}

fn ayah_weights(verses: &[Verse], _surah: u32) -> Vec<f64> {
    verses
        .iter()
        .map(|v| {
            v.arabic
                .chars()
                .filter(|c| c.is_alphabetic() && !crate::rtl::is_mark(*c))
                .count() as f64
                + 6.0
        })
        .collect()
}
