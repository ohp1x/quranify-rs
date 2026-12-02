//! Status aplikasi TUI dan penanganan tombol.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use serde_json::json;

use super::layout;
use super::mouse::{HitKind, Hits, ListId, DOUBLE_CLICK_MS};
use super::qf::{Browse, Ctx, RowAction, View};
use crate::download::{dedup_jobs, plan_moshaf_jobs, run_jobs, Counts, Progress};
use crate::http::{client, DlStatus};
use crate::labels::{t, Lang};
use crate::library::{library_path, Library};
use crate::mapping::preferred_moshaf;
use crate::mp3quran::{self, reciter_hits, Mp3Catalog};
use crate::names::{parse_surah_spec, shuffle};
use crate::paths::Settings;
use crate::player::engine::{Engine, PlayState, PlaybackStatus};
use crate::player::playlist::Controller;
use crate::player::sources::{resolve_track, Track};
use crate::quranify::{self, catalog, ResStatus, StreamResolution};
use crate::rtl::{self, MarkerStyle, RtlOptions, RtlOverrides, Script};
use crate::textcache::{self, Verse};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Quranify,
    Qari,
    Surah,
    Player,
    Catalog,
    Text,
    Queue,
    Settings,
}

impl Tab {
    pub const ALL: [Tab; 8] = [
        Tab::Quranify,
        Tab::Qari,
        Tab::Surah,
        Tab::Player,
        Tab::Catalog,
        Tab::Text,
        Tab::Queue,
        Tab::Settings,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Tab::Quranify => "tab_quranify",
            Tab::Qari => "tab_qari",
            Tab::Surah => "tab_surah",
            Tab::Player => "tab_player",
            Tab::Catalog => "tab_catalog",
            Tab::Text => "tab_text",
            Tab::Queue => "tab_queue",
            Tab::Settings => "tab_settings",
        }
    }
    pub fn index(self) -> usize {
        Tab::ALL.iter().position(|x| *x == self).unwrap_or(0)
    }
}

pub enum AppMsg {
    Mp3Loaded(Result<Mp3Catalog, String>),
    Verses(u32, Result<Vec<Verse>, String>),
    Resolved {
        res: StreamResolution,
        start: usize,
        shuffle: bool,
        recent: Option<(String, serde_json::Value, String, Option<u32>)>,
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

pub struct TextState {
    pub surah: u32,
    pub scroll: u16,
    pub loading: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputTarget {
    QfSearch,
    QariSearch,
    SurahSpec,
    Setting(usize),
}

pub struct Input {
    pub target: InputTarget,
    pub buffer: String,
    pub prompt: String,
}

pub const SETTING_KEYS: [&str; 10] = [
    "out_dir",
    "workers",
    "min_free_gb",
    "lang",
    "rtl_shaping",
    "arabic_script",
    "show_harakat",
    "ayah_marker",
    "ui_lang",
    "mouse",
];

pub struct App {
    pub tab: Tab,
    pub lang: Lang,
    pub settings: Settings,
    pub overrides: RtlOverrides,
    pub rtl: RtlOptions,
    pub browse: Browse,
    pub library: Library,
    pub library_path: PathBuf,
    pub mp3: Option<Arc<Mp3Catalog>>,
    pub mp3_status: String,
    pub qari: QariState,
    pub surah: SurahState,
    pub text: TextState,
    pub catalog_type: usize,
    pub catalog_sel: usize,
    pub queue: DlQueue,
    pub settings_sel: usize,
    pub input: Option<Input>,
    pub message: String,
    pub player: Option<Controller>,
    pub status: Option<PlaybackStatus>,
    pub player_sel: usize,
    pub verses: Option<(u32, Vec<Verse>)>,
    pub ao: Option<String>,
    pub quit: bool,
    pub rt: Option<tokio::runtime::Handle>,
    pub tx: Sender<AppMsg>,
    pub rx: Receiver<AppMsg>,
    pub hits: Hits,
    /// Tetikus aktif (setelah CLI/lingkungan/pengaturan).
    pub mouse: bool,
    last_status: Instant,
    last_click: Option<(ListId, usize, Instant)>,
    drag_progress: bool,
}

pub const CATALOG_TYPES: [&str; 6] = [
    "reciters",
    "collections",
    "reciter-collections",
    "stories",
    "surahs",
    "languages",
];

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
        let lang = Lang::parse(&settings.ui_lang);
        let mouse = settings.mouse;
        let mut app = App {
            tab: Tab::Quranify,
            lang,
            settings,
            overrides,
            rtl,
            browse: Browse::new(),
            library,
            library_path,
            mp3: None,
            mp3_status: String::new(),
            qari: QariState::default(),
            surah: SurahState::default(),
            text: TextState {
                surah: 1,
                scroll: 0,
                loading: false,
                error: None,
            },
            catalog_type: 0,
            catalog_sel: 0,
            queue: DlQueue::default(),
            settings_sel: 0,
            input: None,
            message: String::new(),
            player: None,
            status: None,
            player_sel: 0,
            verses: None,
            ao: None,
            quit: false,
            rt,
            tx,
            rx,
            hits: Hits::new(),
            mouse,
            last_status: Instant::now() - Duration::from_secs(5),
            last_click: None,
            drag_progress: false,
        };
        app.refresh_browse(false);
        app
    }

    pub fn ctx(&self) -> Ctx<'_> {
        Ctx {
            cat: catalog(),
            lib: &self.library,
            lang: self.lang,
            rtl: self.rtl,
        }
    }

    fn refresh_browse(&mut self, keep: bool) {
        let ctx = Ctx {
            cat: catalog(),
            lib: &self.library,
            lang: self.lang,
            rtl: self.rtl,
        };
        if keep {
            let sel = self.browse.selected;
            self.browse.rebuild(&ctx);
            self.browse.selected = sel.min(self.browse.rows.len().saturating_sub(1));
        } else {
            let v = self.browse.view.clone();
            self.browse.open(v, &ctx, false);
        }
    }

    pub fn open_view(&mut self, view: View) {
        let ctx = Ctx {
            cat: catalog(),
            lib: &self.library,
            lang: self.lang,
            rtl: self.rtl,
        };
        self.browse.open(view, &ctx, true);
    }

    // ---------- tugas latar ----------

    pub fn load_mp3(&mut self) {
        let Some(rt) = self.rt.clone() else { return };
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

    fn request_verses(&mut self, surah: u32) {
        if self.verses.as_ref().is_some_and(|(n, _)| *n == surah) {
            return;
        }
        let out = self.settings.out_path();
        if let Some(v) = textcache::load_surah_verses(surah, Some(&out)) {
            self.verses = Some((surah, v));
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

    pub fn set_verses(&mut self, surah: u32, verses: Vec<Verse>) {
        self.verses = Some((surah, verses));
    }

    pub fn drain_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                AppMsg::Mp3Loaded(Ok(cat)) => {
                    self.mp3_status = format!("MP3Quran: {} reciter", cat.reciters.len());
                    self.mp3 = Some(Arc::new(cat));
                }
                AppMsg::Mp3Loaded(Err(e)) => self.mp3_status = format!("MP3Quran gagal: {e}"),
                AppMsg::Verses(n, r) => {
                    self.text.loading = false;
                    match r {
                        Ok(v) => {
                            self.verses = Some((n, v));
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
                } => self.start_resolution(res, start, shuffle, recent),
                AppMsg::Dl(p) => self.on_progress(p),
                AppMsg::DlDone(c) => {
                    self.queue.running = false;
                    self.message = format!(
                        "Unduhan selesai: {} baru, {} sudah ada, {} gagal, {} dihentikan.",
                        c.ok, c.skip, c.fail, c.stopped
                    );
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
            Progress::Log(m) => self.message = m,
        }
    }

    /// Tick berkala: pesan async, status pemutar, EOF → lanjut.
    pub fn tick(&mut self) {
        self.drain_messages();
        if self.last_status.elapsed() < Duration::from_millis(250) {
            return;
        }
        self.last_status = Instant::now();
        let Some(ctrl) = self.player.as_mut() else { return };
        let st = ctrl.engine.status();
        let eof = st.state != PlayState::Stopped && ctrl.engine.is_eof();
        self.status = Some(st);
        if eof {
            match ctrl.on_eof() {
                Ok(Some(tr)) => {
                    self.message = format!("▶ {}", tr.label());
                    self.after_track_change();
                }
                Ok(None) => {}
                Err(e) => self.message = format!("{e:#}"),
            }
        }
    }

    fn after_track_change(&mut self) {
        if let Some(s) = self.player.as_ref().and_then(|c| c.current()).map(|t| t.surah) {
            if (1..=114).contains(&s) {
                self.request_verses(s);
            }
        }
    }

    fn controller(&mut self) -> &mut Controller {
        if self.player.is_none() {
            self.player = Some(Controller::new(Engine::new(None, self.ao.clone(), 70)));
        }
        self.player.as_mut().expect("controller")
    }

    /// Muat daftar putar (tanpa memutar) — dipakai juga oleh tes/screenshot.
    pub fn load_playlist(&mut self, tracks: Vec<Track>, start: usize) {
        let ctrl = self.controller();
        ctrl.load(tracks, start, false, true);
        self.player_sel = start;
        self.after_track_change();
    }

    pub fn play_tracks(&mut self, mut tracks: Vec<Track>, start: usize, shuffled: bool) {
        if tracks.is_empty() {
            self.message = "Tidak ada track untuk diputar.".into();
            return;
        }
        let mut start = start.min(tracks.len() - 1);
        if shuffled {
            shuffle(&mut tracks);
            start = 0;
        }
        self.load_playlist(tracks, start);
        let ctrl = self.controller();
        match ctrl.play_current() {
            Ok(Some(tr)) => self.message = format!("▶ {}", tr.label()),
            Ok(None) => {}
            Err(e) => self.message = format!("{e:#}"),
        }
        self.after_track_change();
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
                if let Some((k, id, title, surah)) = recent {
                    self.library.add_recent(&k, id, &title, surah);
                    let _ = self.library.save_to(&self.library_path);
                }
                self.play_tracks(res.tracks, start, shuffled);
                if let Some(m) = res.message {
                    self.message = m;
                }
            }
            ResStatus::Gated => self.message = crate::qf_pages::GATED_MESSAGE.into(),
            _ => {
                self.message = res
                    .message
                    .unwrap_or_else(|| "Tidak ada aliran yang bisa diputar.".into())
            }
        }
    }

    // ---------- aksi Quranify ----------

    fn play_reciter(&mut self, id: i64, from_surah: Option<u32>, track_idx: Option<usize>, shuffled: bool) {
        let cat = catalog();
        let Some(rec) = cat.reciter(id) else { return };
        let moshafs = super::qf::usable_moshafs(rec);
        let moshaf_id = moshafs
            .get(self.browse.moshaf_idx.min(moshafs.len().saturating_sub(1)))
            .and_then(|m| m.id);
        let res = quranify::resolve_reciter_offline(rec, None, moshaf_id, cat);
        let recent = Some(("reciter".to_string(), json!(rec.id), rec.name.clone(), from_surah));
        if res.ok() || self.rt.is_none() {
            let start = match (from_surah, track_idx) {
                (_, Some(i)) => i,
                (Some(n), None) => res.tracks.iter().position(|t| t.surah == n).unwrap_or(0),
                _ => 0,
            };
            self.start_resolution(res, start, shuffled, recent);
            return;
        }
        // Lazy: halaman publik (dibatasi & di-cache), tidak pernah /api/.
        self.message = t("loading", self.lang).into();
        let tx = self.tx.clone();
        let query = rec.id.to_string();
        if let Some(rt) = self.rt.clone() {
            rt.spawn(async move {
                let res = quranify::resolve_reciter_surahs(&client(), &query, None, moshaf_id).await;
                let start = from_surah
                    .and_then(|n| res.tracks.iter().position(|t| t.surah == n))
                    .unwrap_or(0);
                let _ = tx.send(AppMsg::Resolved {
                    res,
                    start,
                    shuffle: shuffled,
                    recent,
                });
            });
        }
    }

    fn play_collection(&mut self, slug: &str, idx: usize, shuffled: bool) {
        let cat = catalog();
        let Some(col) = cat.collection(slug) else { return };
        // indeks baris → indeks track yang bisa diputar
        let playable_before = col.tracks[..idx.min(col.tracks.len())]
            .iter()
            .filter(|t| t.audio_url.as_deref().is_some_and(|u| !u.is_empty()))
            .count();
        let (tracks, gated) = quranify::collection_tracks_offline(col, cat);
        if tracks.is_empty() {
            self.message = if gated > 0 {
                crate::qf_pages::GATED_MESSAGE.into()
            } else {
                "Koleksi tidak punya track publik.".into()
            };
            return;
        }
        self.library
            .add_recent("collection", json!(col.slug), &col.title, None);
        let _ = self.library.save_to(&self.library_path);
        self.play_tracks(tracks, playable_before, shuffled);
    }

    fn play_story(&mut self, id: i64) {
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

    fn play_surah_all_reciters(&mut self, surah: u32, start_reciter: i64) {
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
            self.play_reciter(start_reciter, Some(surah), None, false);
            return;
        }
        if let Some(r) = cat.reciter(start_reciter) {
            self.library
                .add_recent("reciter", json!(r.id), &r.name, Some(surah));
            let _ = self.library.save_to(&self.library_path);
        }
        self.play_tracks(tracks, start, false);
    }

    pub fn activate_qf(&mut self, play: bool) {
        match self.browse.current_action() {
            RowAction::None => {}
            RowAction::Goto(v) => self.open_view(v),
            RowAction::OpenReciter(id) => self.open_view(View::Reciter(id)),
            RowAction::OpenSurah(n) => self.open_view(View::Surah(n)),
            RowAction::OpenCollection(s) => {
                if play {
                    self.play_collection(&s, 0, false)
                } else {
                    self.open_view(View::Collection(s))
                }
            }
            RowAction::OpenGroup(s) => self.open_view(View::Group(s)),
            RowAction::PlayReciterSurah(id, n) => {
                if matches!(self.browse.view, View::Surah(_)) {
                    self.play_surah_all_reciters(n, id)
                } else {
                    self.play_reciter(id, Some(n), None, false)
                }
            }
            RowAction::PlayReciterTrack(id, i) => self.play_reciter(id, None, Some(i), false),
            RowAction::PlayCollection(s, i) => self.play_collection(&s, i, false),
            RowAction::PlayStory(id) => self.play_story(id),
        }
    }

    fn play_all_qf(&mut self, shuffled: bool) {
        match self.browse.view.clone() {
            View::Reciter(id) => self.play_reciter(id, None, None, shuffled),
            View::Collection(s) => self.play_collection(&s, 0, shuffled),
            View::Surah(n) => {
                if let RowAction::PlayReciterSurah(id, _) = self
                    .browse
                    .rows
                    .first()
                    .map(|r| r.action.clone())
                    .unwrap_or(RowAction::None)
                {
                    self.play_surah_all_reciters(n, id);
                    if shuffled {
                        if let Some(c) = self.player.as_mut() {
                            shuffle(&mut c.playlist.tracks);
                            let _ = c.play_index(0);
                        }
                    }
                }
            }
            _ => match self.browse.current_action() {
                RowAction::OpenReciter(id) => self.play_reciter(id, None, None, shuffled),
                RowAction::OpenCollection(s) => self.play_collection(&s, 0, shuffled),
                _ => self.activate_qf(true),
            },
        }
    }

    fn toggle_favorite(&mut self) {
        let target = self.browse.favorite_target(&self.ctx());
        let Some((kind, id, title)) = target else { return };
        let now = self.library.toggle_favorite(&kind, id, &title);
        let _ = self.library.save_to(&self.library_path);
        self.message = format!(
            "{}: {title}",
            if now {
                t("favorite", self.lang)
            } else {
                t("unfavorite", self.lang)
            }
        );
        self.refresh_browse(true);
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

    fn play_mp3(&mut self, surahs: Vec<u32>, start: usize) {
        let (Some(rec), Some(m)) = (self.surah_reciter().cloned(), self.surah_moshaf().cloned()) else {
            self.message = "Pilih qari dulu di tab Qari (Enter).".into();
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
                    self.message = format!("{e:#}");
                    return;
                }
            }
        }
        self.play_tracks(tracks, start, false);
    }

    fn download_jobs(&mut self, picks: Vec<(i64, Option<Vec<u32>>)>) {
        let Some(cat) = self.mp3.clone() else {
            self.message = "Katalog MP3Quran belum dimuat.".into();
            return;
        };
        if self.queue.running {
            self.message = "Unduhan masih berjalan (x untuk berhenti).".into();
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
                Err(e) => self.message = format!("{e:#}"),
            }
        }
        let jobs = dedup_jobs(jobs);
        if jobs.is_empty() {
            self.message = "Tidak ada berkas untuk diunduh.".into();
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
        self.message = format!(
            "Mengunduh {} berkas ke {}",
            jobs.len(),
            out.join("audio").display()
        );
        self.tab = Tab::Queue;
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

    // ---------- pengaturan ----------

    pub fn setting_value(&self, i: usize) -> String {
        let s = &self.settings;
        match SETTING_KEYS[i] {
            "out_dir" => s.out_dir.clone(),
            "workers" => s.workers.to_string(),
            "min_free_gb" => format!("{}", s.min_free_gb),
            "lang" => s.lang.clone(),
            "rtl_shaping" => on_off(s.rtl_shaping),
            "arabic_script" => s.arabic_script.clone(),
            "show_harakat" => on_off(s.show_harakat),
            "ayah_marker" => s.ayah_marker.clone(),
            "mouse" => on_off(self.mouse),
            _ => s.ui_lang.clone(),
        }
    }

    fn apply_settings(&mut self) {
        self.rtl = RtlOptions::from_process_env(&self.overrides, &self.settings);
        rtl::set_current(self.rtl);
        self.lang = Lang::parse(&self.settings.ui_lang);
        if let Err(e) = self
            .settings
            .save_to(&self.library_path.with_file_name("settings.json"))
        {
            self.message = format!("Gagal menyimpan pengaturan: {e}");
        } else {
            self.message = "Pengaturan disimpan.".into();
        }
        self.verses = None;
        textcache::clear_memory_cache();
        self.refresh_browse(true);
        self.after_track_change();
    }

    fn activate_setting(&mut self) {
        let i = self.settings_sel;
        if SETTING_KEYS[i] == "mouse" {
            self.mouse = !self.mouse;
            self.settings.mouse = self.mouse;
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
            "rtl_shaping" => s.rtl_shaping = !s.rtl_shaping,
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

    // ---------- tombol ----------

    fn submit_input(&mut self, input: Input) {
        match input.target {
            InputTarget::QfSearch => {}
            InputTarget::QariSearch => {}
            InputTarget::SurahSpec => match parse_surah_spec(&input.buffer) {
                Ok(v) => {
                    self.surah.marked = v.into_iter().collect();
                    self.message = format!("{} surah {}", self.surah.marked.len(), t("selected", self.lang));
                }
                Err(e) => self.message = e,
            },
            InputTarget::Setting(i) => {
                match SETTING_KEYS[i] {
                    "out_dir" => {
                        if !input.buffer.trim().is_empty() {
                            self.settings.out_dir = input.buffer.trim().into();
                        }
                    }
                    _ => {
                        if let Ok(v) = input.buffer.trim().parse::<f64>() {
                            self.settings.min_free_gb = v.max(0.0);
                        }
                    }
                }
                self.apply_settings();
            }
        }
    }

    fn input_changed(&mut self) {
        let Some(inp) = self.input.as_ref() else { return };
        match inp.target {
            InputTarget::QfSearch => {
                self.browse.query = inp.buffer.clone();
                let ctx = Ctx {
                    cat: catalog(),
                    lib: &self.library,
                    lang: self.lang,
                    rtl: self.rtl,
                };
                self.browse.rebuild(&ctx);
                self.browse.select_first_actionable();
            }
            InputTarget::QariSearch => {
                self.qari.query = inp.buffer.clone();
                self.qari.selected = 0;
            }
            _ => {}
        }
    }

    pub fn on_key(&mut self, k: KeyEvent) {
        if k.modifiers.contains(KeyModifiers::CONTROL) && matches!(k.code, KeyCode::Char('c')) {
            self.quit = true;
            return;
        }
        if let Some(mut inp) = self.input.take() {
            match k.code {
                KeyCode::Esc => {
                    if inp.target == InputTarget::QfSearch {
                        self.browse.query.clear();
                        self.refresh_browse(true);
                    }
                    if inp.target == InputTarget::QariSearch {
                        self.qari.query.clear();
                    }
                }
                KeyCode::Enter => self.submit_input(inp),
                KeyCode::Backspace => {
                    inp.buffer.pop();
                    self.input = Some(inp);
                    self.input_changed();
                }
                KeyCode::Char(c) => {
                    inp.buffer.push(c);
                    self.input = Some(inp);
                    self.input_changed();
                }
                _ => self.input = Some(inp),
            }
            return;
        }
        // tab
        match k.code {
            KeyCode::Tab => {
                self.tab = Tab::ALL[(self.tab.index() + 1) % Tab::ALL.len()];
                self.on_tab_enter();
                return;
            }
            KeyCode::BackTab => {
                self.tab = Tab::ALL[(self.tab.index() + Tab::ALL.len() - 1) % Tab::ALL.len()];
                self.on_tab_enter();
                return;
            }
            KeyCode::F(n) if (1..=8).contains(&n) => {
                self.tab = Tab::ALL[n as usize - 1];
                self.on_tab_enter();
                return;
            }
            KeyCode::Char('?') => {
                self.message = layout::full_help(self.tab, self.lang);
                return;
            }
            _ => {}
        }
        if self.tab_key(k) {
            return;
        }
        self.player_key(k);
    }

    fn on_tab_enter(&mut self) {
        match self.tab {
            Tab::Text => {
                let s = self.text.surah;
                self.request_verses(s);
            }
            Tab::Player => self.after_track_change(),
            _ => {}
        }
    }

    /// Tombol pemutar global. True jika ditangani.
    pub fn player_key(&mut self, k: KeyEvent) -> bool {
        match k.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char(' ') => {
                if let Some(c) = self.player.as_mut() {
                    c.engine.toggle_pause();
                }
            }
            KeyCode::Char('n') => {
                if let Some(c) = self.player.as_mut() {
                    if let Err(e) = c.next() {
                        self.message = format!("{e:#}");
                    }
                }
                self.after_track_change();
            }
            KeyCode::Char('b') => {
                if let Some(c) = self.player.as_mut() {
                    if let Err(e) = c.prev() {
                        self.message = format!("{e:#}");
                    }
                }
                self.after_track_change();
            }
            KeyCode::Left => {
                if let Some(c) = self.player.as_mut() {
                    c.engine.seek(-10.0);
                }
            }
            KeyCode::Right => {
                if let Some(c) = self.player.as_mut() {
                    c.engine.seek(10.0);
                }
            }
            KeyCode::Char('+') | KeyCode::Char('=') => {
                if let Some(c) = self.player.as_mut() {
                    c.engine.adjust_volume(5);
                }
            }
            KeyCode::Char('-') => {
                if let Some(c) = self.player.as_mut() {
                    c.engine.adjust_volume(-5);
                }
            }
            KeyCode::Char('s') => {
                if let Some(c) = self.player.as_mut() {
                    c.engine.stop();
                }
            }
            KeyCode::Char('r') => {
                if let Some(c) = self.player.as_mut() {
                    let on = c.toggle_repeat();
                    self.message = format!("Ulangi surah: {}", on_off(on));
                }
            }
            KeyCode::Char('c') => {
                if let Some(c) = self.player.as_mut() {
                    let on = c.toggle_continuous();
                    self.message = format!("Beruntun: {}", on_off(on));
                }
            }
            _ => return false,
        }
        self.last_status = Instant::now() - Duration::from_secs(1);
        true
    }

    fn list_nav(code: KeyCode, sel: &mut usize, len: usize) -> bool {
        let page = 10usize;
        match code {
            KeyCode::Up | KeyCode::Char('k') => *sel = sel.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => *sel = (*sel + 1).min(len.saturating_sub(1)),
            KeyCode::PageUp => *sel = sel.saturating_sub(page),
            KeyCode::PageDown => *sel = (*sel + page).min(len.saturating_sub(1)),
            KeyCode::Home => *sel = 0,
            KeyCode::End => *sel = len.saturating_sub(1),
            _ => return false,
        }
        true
    }

    /// Tombol khusus tab. True jika ditangani.
    fn tab_key(&mut self, k: KeyEvent) -> bool {
        match self.tab {
            Tab::Quranify => self.qf_key(k),
            Tab::Qari => {
                let len = self.qari_list().len();
                if Self::list_nav(k.code, &mut self.qari.selected, len) {
                    return true;
                }
                let sel = self.qari_list().get(self.qari.selected).map(|r| r.id);
                match k.code {
                    KeyCode::Char('/') => {
                        self.input = Some(Input {
                            target: InputTarget::QariSearch,
                            buffer: self.qari.query.clone(),
                            prompt: t("search", self.lang).into(),
                        })
                    }
                    KeyCode::Char('l') => {
                        self.qari.complete_only = !self.qari.complete_only;
                        self.qari.selected = 0;
                    }
                    KeyCode::Char(' ') | KeyCode::Char('m') => {
                        if let Some(id) = sel {
                            if !self.qari.marked.remove(&id) {
                                self.qari.marked.insert(id);
                            }
                        }
                    }
                    KeyCode::Enter => {
                        if let Some(id) = sel {
                            self.surah.reciter = Some(id);
                            self.surah.moshaf_idx = 0;
                            self.tab = Tab::Surah;
                        }
                    }
                    KeyCode::Char('d') => {
                        let mut ids: Vec<i64> = self.qari.marked.iter().copied().collect();
                        if ids.is_empty() {
                            ids.extend(sel);
                        }
                        let picks = ids.into_iter().map(|i| (i, None)).collect();
                        self.download_jobs(picks);
                    }
                    KeyCode::Esc => self.qari.marked.clear(),
                    _ => return false,
                }
                true
            }
            Tab::Surah => {
                if Self::list_nav(k.code, &mut self.surah.selected, 114) {
                    return true;
                }
                let n = self.surah.selected as u32 + 1;
                match k.code {
                    KeyCode::Char(' ') => {
                        if !self.surah.marked.remove(&n) {
                            self.surah.marked.insert(n);
                        }
                    }
                    KeyCode::Char('e') => {
                        self.input = Some(Input {
                            target: InputTarget::SurahSpec,
                            buffer: String::new(),
                            prompt: "Surah (mis. 1,36,67-114)".into(),
                        })
                    }
                    KeyCode::Char('m') => {
                        let count = self.surah_reciter().map(|r| r.moshafs.len()).unwrap_or(1).max(1);
                        self.surah.moshaf_idx = (self.surah.moshaf_idx + 1) % count;
                    }
                    KeyCode::Enter | KeyCode::Char('p') => {
                        let mut list: Vec<u32> = if self.surah.marked.is_empty() {
                            (n..=114).collect()
                        } else {
                            self.surah.marked.iter().copied().collect()
                        };
                        list.retain(|s| self.surah_moshaf().is_some_and(|m| m.surah_list.contains(s)));
                        let start = list.iter().position(|s| *s == n).unwrap_or(0);
                        self.play_mp3(list, start);
                    }
                    KeyCode::Char('t') => {
                        self.text.surah = n;
                        self.text.scroll = 0;
                        self.tab = Tab::Text;
                        self.request_verses(n);
                    }
                    KeyCode::Char('d') => {
                        let Some(id) = self.surah.reciter else {
                            self.message = "Pilih qari dulu di tab Qari (Enter).".into();
                            return true;
                        };
                        let list: Vec<u32> = if self.surah.marked.is_empty() {
                            vec![n]
                        } else {
                            self.surah.marked.iter().copied().collect()
                        };
                        self.download_jobs(vec![(id, Some(list))]);
                    }
                    KeyCode::Esc => self.surah.marked.clear(),
                    _ => return false,
                }
                true
            }
            Tab::Player => {
                let len = self.player.as_ref().map(|c| c.playlist.tracks.len()).unwrap_or(0);
                if Self::list_nav(k.code, &mut self.player_sel, len) {
                    return true;
                }
                if k.code == KeyCode::Enter {
                    if let Some(c) = self.player.as_mut() {
                        if let Err(e) = c.play_index(self.player_sel) {
                            self.message = format!("{e:#}");
                        }
                    }
                    self.after_track_change();
                    return true;
                }
                false
            }
            Tab::Catalog => {
                let len = super::ui::catalog_rows(self).len();
                if Self::list_nav(k.code, &mut self.catalog_sel, len) {
                    return true;
                }
                match k.code {
                    KeyCode::Char(']') => {
                        self.catalog_type = (self.catalog_type + 1) % CATALOG_TYPES.len();
                        self.catalog_sel = 0;
                    }
                    KeyCode::Char('[') => {
                        self.catalog_type =
                            (self.catalog_type + CATALOG_TYPES.len() - 1) % CATALOG_TYPES.len();
                        self.catalog_sel = 0;
                    }
                    KeyCode::Enter => {
                        let cat = catalog();
                        let view = match CATALOG_TYPES[self.catalog_type] {
                            "reciters" => cat.reciters.get(self.catalog_sel).map(|r| View::Reciter(r.id)),
                            "collections" => cat
                                .surah_collections
                                .get(self.catalog_sel)
                                .map(|c| View::Collection(c.slug.clone())),
                            "reciter-collections" => cat
                                .reciter_collections
                                .get(self.catalog_sel)
                                .map(|g| View::Group(g.slug.clone())),
                            "stories" => Some(View::Stories),
                            "surahs" => cat.surahs.get(self.catalog_sel).map(|s| View::Surah(s.id)),
                            _ => None,
                        };
                        if let Some(v) = view {
                            self.open_view(v);
                            self.tab = Tab::Quranify;
                        }
                    }
                    _ => return false,
                }
                true
            }
            Tab::Text => match k.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    self.text.scroll = self.text.scroll.saturating_sub(1);
                    true
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    self.text.scroll = self.text.scroll.saturating_add(1);
                    true
                }
                KeyCode::PageUp => {
                    self.text.scroll = self.text.scroll.saturating_sub(15);
                    true
                }
                KeyCode::PageDown => {
                    self.text.scroll = self.text.scroll.saturating_add(15);
                    true
                }
                KeyCode::Char(']') | KeyCode::Char('.') => {
                    self.text.surah = if self.text.surah >= 114 {
                        1
                    } else {
                        self.text.surah + 1
                    };
                    self.text.scroll = 0;
                    let s = self.text.surah;
                    self.request_verses(s);
                    true
                }
                KeyCode::Char('[') | KeyCode::Char(',') => {
                    self.text.surah = if self.text.surah <= 1 {
                        114
                    } else {
                        self.text.surah - 1
                    };
                    self.text.scroll = 0;
                    let s = self.text.surah;
                    self.request_verses(s);
                    true
                }
                _ => false,
            },
            Tab::Queue => {
                let len = self.queue.items.len();
                if Self::list_nav(k.code, &mut self.queue.selected, len) {
                    return true;
                }
                if k.code == KeyCode::Char('x') {
                    if let Some(s) = &self.queue.stop {
                        s.store(true, Ordering::Relaxed);
                        self.message = "Menghentikan unduhan… (.part disimpan untuk dilanjutkan)".into();
                    }
                    return true;
                }
                false
            }
            Tab::Settings => {
                if Self::list_nav(k.code, &mut self.settings_sel, SETTING_KEYS.len()) {
                    return true;
                }
                if k.code == KeyCode::Enter {
                    self.activate_setting();
                    return true;
                }
                false
            }
        }
    }

    fn qf_key(&mut self, k: KeyEvent) -> bool {
        match k.code {
            KeyCode::Up | KeyCode::Char('k') => self.browse.move_sel(-1),
            KeyCode::Down | KeyCode::Char('j') => self.browse.move_sel(1),
            KeyCode::PageUp => self.browse.move_sel(-10),
            KeyCode::PageDown => self.browse.move_sel(10),
            KeyCode::Home => {
                self.browse.selected = 0;
                self.browse.move_sel(0);
            }
            KeyCode::End => {
                self.browse.selected = self.browse.rows.len().saturating_sub(1);
                self.browse.move_sel(0);
            }
            KeyCode::Enter => self.activate_qf(false),
            KeyCode::Char('p') => self.activate_qf(true),
            KeyCode::Char('a') => self.play_all_qf(false),
            KeyCode::Char('x') => self.play_all_qf(true),
            KeyCode::Char('f') => self.toggle_favorite(),
            KeyCode::Esc | KeyCode::Backspace => {
                let mut b = std::mem::take(&mut self.browse);
                b.back(&self.ctx());
                self.browse = b;
            }
            KeyCode::Char('/') => {
                if !matches!(
                    self.browse.view,
                    View::Reciters | View::Surahs | View::Collections | View::Surah(_)
                ) {
                    self.open_view(View::Reciters);
                }
                self.input = Some(Input {
                    target: InputTarget::QfSearch,
                    buffer: self.browse.query.clone(),
                    prompt: t("search", self.lang).into(),
                });
            }
            KeyCode::Char('H') => {
                self.browse.stack.clear();
                self.browse.query.clear();
                let mut b = std::mem::take(&mut self.browse);
                b.open(View::Home, &self.ctx(), false);
                self.browse = b;
            }
            KeyCode::Char('R') => self.open_view(View::Reciters),
            KeyCode::Char('S') => self.open_view(View::Surahs),
            KeyCode::Char('C') => self.open_view(View::Collections),
            KeyCode::Char('T') => self.open_view(View::Stories),
            KeyCode::Char('G') => self.open_view(View::Groups),
            KeyCode::Char('F') => self.open_view(View::Favorites),
            KeyCode::Char('g') | KeyCode::Char('o') | KeyCode::Char('w') => {
                let kind = match k.code {
                    KeyCode::Char('g') => "group",
                    KeyCode::Char('o') => "country",
                    _ => "riwayah",
                };
                let mut b = std::mem::take(&mut self.browse);
                b.cycle_filter(kind, &self.ctx());
                self.browse = b;
            }
            KeyCode::Char('m') => {
                if let View::Reciter(id) = self.browse.view {
                    let n = catalog()
                        .reciter(id)
                        .map(|r| super::qf::usable_moshafs(r).len())
                        .unwrap_or(1)
                        .max(1);
                    self.browse.moshaf_idx = (self.browse.moshaf_idx + 1) % n;
                    self.refresh_browse(true);
                }
            }
            KeyCode::Char('L') => {
                self.settings.ui_lang = if self.lang == Lang::Id {
                    "en".into()
                } else {
                    "id".into()
                };
                self.apply_settings();
            }
            _ => return false,
        }
        true
    }

    pub fn mouse_enabled(&self) -> bool {
        self.mouse
    }

    /// Klik / gulir / seret tetikus (abaikan jika tetikus mati atau Shift ditekan).
    pub fn on_mouse(&mut self, ev: MouseEvent) {
        if !self.mouse || ev.modifiers.contains(KeyModifiers::SHIFT) {
            return;
        }
        let (x, y) = (ev.column, ev.row);
        match ev.kind {
            MouseEventKind::Down(MouseButton::Left) => self.mouse_down(x, y),
            MouseEventKind::Drag(MouseButton::Left) => {
                if self.drag_progress {
                    self.seek_at(x);
                }
            }
            MouseEventKind::Moved if self.drag_progress => self.seek_at(x),
            MouseEventKind::Up(_) => self.drag_progress = false,
            MouseEventKind::ScrollDown => self.mouse_scroll(x, y, true),
            MouseEventKind::ScrollUp => self.mouse_scroll(x, y, false),
            _ => {}
        }
    }

    fn seek_at(&mut self, x: u16) {
        if let Some(ratio) = self.hits.progress_ratio_at(x) {
            if let Some(c) = self.player.as_mut() {
                if let Some(d) = c.engine.status().duration {
                    c.engine.seek_absolute(d * ratio);
                    self.last_status = Instant::now() - Duration::from_secs(1);
                }
            }
        }
    }

    fn mouse_down(&mut self, x: u16, y: u16) {
        let Some(kind) = self.hits.at(x, y) else {
            self.drag_progress = false;
            return;
        };
        if matches!(kind, HitKind::Progress { .. }) {
            self.drag_progress = true;
            self.seek_at(x);
            return;
        }
        self.drag_progress = false;
        match kind {
            HitKind::Logo => {
                self.tab = Tab::Quranify;
                self.browse.stack.clear();
                self.browse.query.clear();
                self.open_view(View::Home);
                // open_view pushes; for Home we want a clean stack
                self.browse.stack.clear();
            }
            HitKind::Tab(i) => {
                if let Some(tab) = Tab::ALL.get(i).copied() {
                    self.tab = tab;
                    self.on_tab_enter();
                }
            }
            HitKind::CatalogType(i) if i < CATALOG_TYPES.len() => {
                self.catalog_type = i;
                self.catalog_sel = 0;
                self.tab = Tab::Catalog;
            }
            HitKind::Back => {
                let mut b = std::mem::take(&mut self.browse);
                b.back(&self.ctx());
                self.browse = b;
            }
            HitKind::Crumb(i) => self.click_crumb(i),
            HitKind::Search => self.focus_search(),
            HitKind::FilterGroup => self.click_filter("group"),
            HitKind::FilterCountry => self.click_filter("country"),
            HitKind::FilterRiwayah => self.click_filter("riwayah"),
            HitKind::Favorite => self.toggle_favorite(),
            HitKind::TableRow { list, index } => self.click_row(list, index),
            HitKind::Table(_) | HitKind::TextPane => {}
            HitKind::MiniPrev => {
                self.player_key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::NONE));
            }
            HitKind::MiniPlay => {
                self.player_key(KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE));
            }
            HitKind::MiniNext => {
                self.player_key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE));
            }
            HitKind::MiniStop => {
                self.player_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
            }
            HitKind::MiniRepeat => {
                self.player_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));
            }
            HitKind::MiniContinuous => {
                self.player_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE));
            }
            HitKind::MiniVolDown => {
                self.player_key(KeyEvent::new(KeyCode::Char('-'), KeyModifiers::NONE));
            }
            HitKind::MiniVolUp => {
                self.player_key(KeyEvent::new(KeyCode::Char('+'), KeyModifiers::NONE));
            }
            HitKind::Progress { .. } | HitKind::CatalogType(_) => {}
        }
    }

    fn click_crumb(&mut self, i: usize) {
        self.tab = Tab::Quranify;
        if i == 0 {
            self.browse.stack.clear();
            self.browse.query.clear();
            let mut b = std::mem::take(&mut self.browse);
            b.open(View::Home, &self.ctx(), false);
            self.browse = b;
            return;
        }
        let mut b = std::mem::take(&mut self.browse);
        b.back(&self.ctx());
        self.browse = b;
    }

    fn click_filter(&mut self, kind: &str) {
        self.tab = Tab::Quranify;
        let mut b = std::mem::take(&mut self.browse);
        b.cycle_filter(kind, &self.ctx());
        self.browse = b;
    }

    fn focus_search(&mut self) {
        match self.tab {
            Tab::Qari => {
                self.input = Some(Input {
                    target: InputTarget::QariSearch,
                    buffer: self.qari.query.clone(),
                    prompt: t("search", self.lang).into(),
                });
            }
            _ => {
                self.tab = Tab::Quranify;
                if !matches!(
                    self.browse.view,
                    View::Reciters | View::Surahs | View::Collections | View::Surah(_)
                ) {
                    self.open_view(View::Reciters);
                }
                self.input = Some(Input {
                    target: InputTarget::QfSearch,
                    buffer: self.browse.query.clone(),
                    prompt: t("search", self.lang).into(),
                });
            }
        }
    }

    fn click_row(&mut self, list: ListId, index: usize) {
        let already = self.row_selected(list, index);
        let again = self
            .last_click
            .as_ref()
            .is_some_and(|(l, i, t)| *l == list && *i == index && t.elapsed().as_millis() <= DOUBLE_CLICK_MS);
        self.select_row(list, index);
        if already || again || list == ListId::Settings {
            self.activate_row(list);
            self.last_click = None;
        } else {
            self.last_click = Some((list, index, Instant::now()));
        }
    }

    fn row_selected(&self, list: ListId, index: usize) -> bool {
        match list {
            ListId::Quranify => self.browse.selected == index,
            ListId::Qari => self.qari.selected == index,
            ListId::Surah => self.surah.selected == index,
            ListId::PlayerQueue => self.player_sel == index,
            ListId::Catalog => self.catalog_sel == index,
            ListId::Queue => self.queue.selected == index,
            ListId::Settings => self.settings_sel == index,
        }
    }

    fn select_row(&mut self, list: ListId, index: usize) {
        match list {
            ListId::Quranify if index < self.browse.rows.len() => self.browse.selected = index,
            ListId::Qari if index < self.qari_list().len() => self.qari.selected = index,
            ListId::Surah if index < 114 => self.surah.selected = index,
            ListId::PlayerQueue => {
                let n = self.player.as_ref().map(|c| c.playlist.tracks.len()).unwrap_or(0);
                if index < n {
                    self.player_sel = index;
                }
            }
            ListId::Catalog if index < super::ui::catalog_rows(self).len() => self.catalog_sel = index,
            ListId::Queue if index < self.queue.items.len() => self.queue.selected = index,
            ListId::Settings if index < SETTING_KEYS.len() => self.settings_sel = index,
            _ => {}
        }
    }

    fn activate_row(&mut self, list: ListId) {
        match list {
            ListId::Quranify => self.activate_qf(false),
            ListId::Qari | ListId::Surah | ListId::PlayerQueue | ListId::Catalog => {
                self.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
            }
            ListId::Settings => self.activate_setting(),
            ListId::Queue => {}
        }
    }

    fn mouse_scroll(&mut self, x: u16, y: u16, down: bool) {
        match self.hits.at(x, y) {
            Some(HitKind::TextPane) => {
                if down {
                    self.text.scroll = self.text.scroll.saturating_add(1);
                } else {
                    self.text.scroll = self.text.scroll.saturating_sub(1);
                }
            }
            Some(HitKind::Table(list) | HitKind::TableRow { list, .. }) => {
                self.scroll_list(list, down);
            }
            _ => {
                if self.tab == Tab::Text || self.tab == Tab::Player {
                    if down {
                        self.text.scroll = self.text.scroll.saturating_add(1);
                    } else {
                        self.text.scroll = self.text.scroll.saturating_sub(1);
                    }
                } else {
                    let list = match self.tab {
                        Tab::Quranify => ListId::Quranify,
                        Tab::Qari => ListId::Qari,
                        Tab::Surah => ListId::Surah,
                        Tab::Catalog => ListId::Catalog,
                        Tab::Queue => ListId::Queue,
                        Tab::Settings => ListId::Settings,
                        _ => return,
                    };
                    self.scroll_list(list, down);
                }
            }
        }
    }

    fn scroll_list(&mut self, list: ListId, down: bool) {
        let delta: i64 = if down { 1 } else { -1 };
        match list {
            ListId::Quranify => self.browse.move_sel(delta),
            ListId::Qari => {
                let len = self.qari_list().len();
                Self::list_nav(
                    if down { KeyCode::Down } else { KeyCode::Up },
                    &mut self.qari.selected,
                    len,
                );
            }
            ListId::Surah => {
                Self::list_nav(
                    if down { KeyCode::Down } else { KeyCode::Up },
                    &mut self.surah.selected,
                    114,
                );
            }
            ListId::PlayerQueue => {
                let len = self.player.as_ref().map(|c| c.playlist.tracks.len()).unwrap_or(0);
                Self::list_nav(
                    if down { KeyCode::Down } else { KeyCode::Up },
                    &mut self.player_sel,
                    len,
                );
            }
            ListId::Catalog => {
                let len = super::ui::catalog_rows(self).len();
                Self::list_nav(
                    if down { KeyCode::Down } else { KeyCode::Up },
                    &mut self.catalog_sel,
                    len,
                );
            }
            ListId::Queue => {
                let len = self.queue.items.len();
                Self::list_nav(
                    if down { KeyCode::Down } else { KeyCode::Up },
                    &mut self.queue.selected,
                    len,
                );
            }
            ListId::Settings => {
                Self::list_nav(
                    if down { KeyCode::Down } else { KeyCode::Up },
                    &mut self.settings_sel,
                    SETTING_KEYS.len(),
                );
            }
        }
    }

    pub fn close(&mut self) {
        if let Some(s) = &self.queue.stop {
            s.store(true, Ordering::Relaxed);
        }
        if let Some(c) = self.player.as_mut() {
            c.engine.close();
        }
    }
}

fn on_off(b: bool) -> String {
    if b { "aktif" } else { "mati" }.into()
}

impl App {
    /// Pustaka default di direktori konfigurasi.
    pub fn default_library_path() -> PathBuf {
        library_path()
    }
}
