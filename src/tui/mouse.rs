//! Peta klik TUI: daerah yang digambar tiap bingkai, plus uji hit.
//!
//! Daerah dicatat saat merender (urutan belakang → depan); [`Hits::at`]
//! mengembalikan daerah teratas di bawah penunjuk, sehingga lapisan
//! (laci antrean, palet, bantuan) otomatis menutupi isi di bawahnya.

use ratatui::layout::Rect;

use std::collections::HashMap;

/// Daftar yang bisa diklik/digulir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListId {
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
    Qari,
    QariSurah,
    Catalog,
    Library,
    PlayQueue,
    Downloads,
    Settings,
    Reading,
    Drawer,
    Palette,
    /// Daftar tema di pemilih Setelan › Tema.
    Themes,
}

/// Tombol aksi di header/panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    ReadSurah,
    ListenSurah,
    PlaySelectedQari,
    QueueSelectedQari,
    PlayAll,
    Shuffle,
    AddAll,
    Favorite,
    Back,
    Continue,
    Download,
    Follow,
    CloseOverlay,
    ToggleArabic,
    ToggleId,
    ToggleEn,
    ModeContinuous,
    ModeRepeatOne,
    ModeOff,
    ClearQueue,
    /// "Lihat semua ›" di beranda: indeks seksi beranda.
    SeeAll(usize),
    Search,
}

/// Tombol kontrol pemutar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ctrl {
    Prev,
    Play,
    Next,
    Stop,
    Shuffle,
    Repeat,
    VolDown,
    VolUp,
    Queue,
    Open,
    /// Bisu/suarakan (M).
    Mute,
    /// Kecepatan putar berikutnya (V, hanya mpv).
    Speed,
    /// Timer tidur berikutnya (T).
    Sleep,
    Ambient,
    AmbientPick(usize),
    AmbientVolume(i32),
    /// Coba lagi setelah galat.
    Retry,
}

/// Daerah mentah yang dicatat saat merender.
#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    Brand,
    /// Seksi utama (0..6).
    Section(usize),
    NowPlaying,
    Palette,
    Lang,
    SubTab(usize),
    /// Chip filter reciter: 0 semua, 1 grup, 2 negara, 3 riwayat.
    Filter(usize),
    Riwayat(usize),
    Action(Act),
    /// Tabel; baris dihitung dari offset/judul/bingkai/tinggi baris.
    Table {
        list: ListId,
        offset: usize,
        header_rows: u16,
        border: bool,
        row_h: u16,
        rows: usize,
        /// Indeks baris judul seksi (tidak bisa dibuka).
        skip: Vec<usize>,
    },
    /// Satu baris/kartu langsung.
    Row {
        list: ListId,
        index: usize,
    },
    /// Daerah gulir tanpa baris (panel teks, dll.).
    Area(ListId),
    Ctrl(Ctrl),
    Progress,
    /// Segmen volume: `max` segmen sepanjang rect.
    Volume {
        max: u16,
    },
    QueueRemove(usize),
    QueueUp(usize),
    QueueDown(usize),
    /// Menyerap klik di luar isi lapisan (menutup lapisan).
    Absorb,
}

/// Sasaran klik setelah koordinat diubah menjadi aksi.
#[derive(Debug, Clone, PartialEq)]
pub enum HitKind {
    Brand,
    Section(usize),
    NowPlaying,
    Palette,
    Lang,
    SubTab(usize),
    Filter(usize),
    Riwayat(usize),
    Action(Act),
    Row {
        list: ListId,
        index: usize,
    },
    Area(ListId),
    Ctrl(Ctrl),
    /// `ratio` 0.0–1.0 di sepanjang bilah.
    Progress {
        ratio: f64,
    },
    /// Tingkat 0..=max.
    Volume {
        level: u16,
        max: u16,
    },
    QueueRemove(usize),
    QueueUp(usize),
    QueueDown(usize),
    Absorb,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub rect: Rect,
    pub hit: Hit,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hits {
    pub regions: Vec<Region>,
    /// Posisi gulir (viewport) per daftar. Bertahan antarbingkai: `ui::draw`
    /// membawanya ke `Hits` baru, roda tetikus mengubahnya, seleksi tidak.
    pub views: HashMap<ListId, View>,
}

/// Viewport satu daftar: baris teratas yang tampak, terpisah dari seleksi.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct View {
    pub offset: usize,
    /// Seleksi/panjang/tinggi saat bingkai terakhir; bila berubah (tombol,
    /// klik, filter, ukuran) viewport digeser seperlunya agar seleksi tampak.
    sel: Option<usize>,
    len: usize,
    visible: usize,
}

/// Baris yang ditempati butir terpilih pada halaman virtual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub top: usize,
    /// Eksklusif.
    pub bottom: usize,
    /// Baris judul seksi butir ini (ikut ditampilkan saat menggulir ke atas bila muat).
    pub head: Option<usize>,
}

/// Baris per takik roda tetikus.
pub const WHEEL_ROWS: isize = 3;

impl Hits {
    pub fn new() -> Self {
        Self::default()
    }

    /// `Hits` baru untuk bingkai berikutnya; posisi gulir dibawa.
    pub fn next_frame(&mut self) -> Self {
        Self {
            regions: Vec::new(),
            views: std::mem::take(&mut self.views),
        }
    }

    /// Offset viewport `list` untuk bingkai ini (`len` baris, `visible` tampak).
    ///
    /// Viewport disimpan per daftar. Hanya bila seleksi, panjang, atau tinggi
    /// berubah sejak bingkai lalu, ia digeser **seperlunya** agar seleksi tampak
    /// (bukan dipaku ke baris bawah). Gulir roda tidak mengubah seleksi, jadi
    /// viewport hasil roda dipertahankan.
    pub fn view_offset(&mut self, list: ListId, sel: usize, len: usize, visible: usize) -> usize {
        let span = (sel < len).then_some(Span {
            top: sel,
            bottom: sel + 1,
            head: None,
        });
        self.view_offset_span(list, sel, span, len, visible)
    }

    /// Seperti [`Hits::view_offset`], untuk halaman berbaris virtual (Beranda):
    /// `span` = baris yang ditempati butir terpilih `sel`, `len` = tinggi halaman.
    pub fn view_offset_span(
        &mut self,
        list: ListId,
        sel: usize,
        span: Option<Span>,
        len: usize,
        visible: usize,
    ) -> usize {
        let v = self.views.entry(list).or_default();
        let max = len.saturating_sub(visible);
        let mut off = v.offset;
        if let Some(sp) =
            span.filter(|_| (v.sel != Some(sel) || v.len != len || v.visible != visible) && visible > 0)
        {
            if sp.top < off {
                off = sp.top;
                // ke atas: sertakan judul seksi bila muat bersama butirnya
                if let Some(h) = sp.head.filter(|h| *h <= sp.top && sp.bottom - h <= visible) {
                    off = h;
                }
            } else if sp.bottom > off + visible {
                off = sp.bottom.saturating_sub(visible).min(sp.top);
            }
        }
        off = off.min(max);
        *v = View {
            offset: off,
            sel: Some(sel),
            len,
            visible,
        };
        off
    }

    /// Gulir viewport `list` sebanyak `delta` baris (dibatasi). `false` bila
    /// daftar belum pernah digambar atau tidak bergerak.
    pub fn scroll_view(&mut self, list: ListId, delta: isize) -> bool {
        let Some(v) = self.views.get_mut(&list) else {
            return false;
        };
        let max = v.len.saturating_sub(v.visible);
        let off = (v.offset as isize + delta).clamp(0, max as isize) as usize;
        let moved = off != v.offset;
        v.offset = off;
        moved
    }

    /// Viewport terakhir `list` (untuk tes/diagnosa).
    pub fn view(&self, list: ListId) -> Option<View> {
        self.views.get(&list).copied()
    }

    /// Daftar di bawah `(x, y)` untuk roda tetikus: daerah daftar teratas di
    /// titik itu. Tombol di dalam baris (mis. hapus antrean) dilewati; lapisan
    /// penyerap (`Absorb`, di luar overlay) menghentikan pencarian.
    pub fn list_at(&self, x: u16, y: u16) -> Option<ListId> {
        for r in self.regions.iter().rev() {
            if !contains(r.rect, x, y) {
                continue;
            }
            match r.hit {
                Hit::Table { list, .. } | Hit::Row { list, .. } | Hit::Area(list) => return Some(list),
                Hit::Absorb => return None,
                _ => {}
            }
        }
        None
    }

    pub fn clear(&mut self) {
        self.regions.clear();
    }

    pub fn push(&mut self, rect: Rect, hit: Hit) {
        if rect.width > 0 && rect.height > 0 {
            self.regions.push(Region { rect, hit });
        }
    }

    /// Daerah paling atas di `(x, y)`, atau `None`.
    pub fn at(&self, x: u16, y: u16) -> Option<HitKind> {
        self.regions.iter().rev().find_map(|r| kind_at(r, x, y))
    }

    /// Rect pertama (teratas) untuk sasaran ini.
    pub fn rect_of(&self, hit: &Hit) -> Option<Rect> {
        self.regions.iter().rev().find(|r| &r.hit == hit).map(|r| r.rect)
    }

    /// Rect baris/kartu `Row{list,index}`, atau baris yang terlihat di tabel `list`.
    pub fn row_rect(&self, list: ListId, index: usize) -> Option<Rect> {
        if let Some(r) = self.rect_of(&Hit::Row { list, index }) {
            return Some(r);
        }
        self.regions.iter().rev().find_map(|r| match &r.hit {
            Hit::Table {
                list: l,
                offset,
                header_rows,
                border,
                row_h,
                rows,
                ..
            } if *l == list && index < *rows && index >= *offset => {
                let b = u16::from(*border);
                let rel = u16::try_from(index - offset).ok()?.checked_mul((*row_h).max(1))?;
                let y = r.rect.y.checked_add(b + header_rows + rel)?;
                let bottom = r.rect.bottom().saturating_sub(b);
                (y < bottom).then(|| {
                    Rect::new(
                        r.rect.x + b,
                        y,
                        r.rect.width.saturating_sub(2 * b),
                        (*row_h).max(1).min(bottom - y),
                    )
                })
            }
            _ => None,
        })
    }

    pub fn progress_rect(&self) -> Option<Rect> {
        self.rect_of(&Hit::Progress)
    }

    pub fn progress_ratio_at(&self, x: u16) -> Option<f64> {
        Some(progress_ratio(self.progress_rect()?, x))
    }
}

fn contains(rect: Rect, x: u16, y: u16) -> bool {
    x >= rect.x
        && y >= rect.y
        && x < rect.x.saturating_add(rect.width)
        && y < rect.y.saturating_add(rect.height)
}

fn progress_ratio(rect: Rect, x: u16) -> f64 {
    if rect.width <= 1 {
        return 0.0;
    }
    let dx = x.saturating_sub(rect.x) as f64;
    (dx / (rect.width.saturating_sub(1) as f64)).clamp(0.0, 1.0)
}

/// Baris data pada tabel: bingkai opsional 1 sel, `header_rows` baris judul,
/// tiap baris `row_h` sel tinggi.
pub fn table_row_index(
    area: Rect,
    offset: usize,
    header_rows: u16,
    border: bool,
    row_h: u16,
    rows: usize,
    y: u16,
) -> Option<usize> {
    let b = u16::from(border);
    if area.height <= 2 * b || area.width <= 2 * b {
        return None;
    }
    let inner_y = area.y.saturating_add(b);
    let inner_bottom = area.y.saturating_add(area.height).saturating_sub(b);
    if y < inner_y || y >= inner_bottom {
        return None;
    }
    let rel = y - inner_y;
    if rel < header_rows {
        return None;
    }
    let index = offset.saturating_add(((rel - header_rows) / row_h.max(1)) as usize);
    (index < rows).then_some(index)
}

fn kind_at(region: &Region, x: u16, y: u16) -> Option<HitKind> {
    if !contains(region.rect, x, y) {
        return None;
    }
    Some(match region.hit {
        Hit::Brand => HitKind::Brand,
        Hit::Section(i) => HitKind::Section(i),
        Hit::NowPlaying => HitKind::NowPlaying,
        Hit::Palette => HitKind::Palette,
        Hit::Lang => HitKind::Lang,
        Hit::SubTab(i) => HitKind::SubTab(i),
        Hit::Filter(i) => HitKind::Filter(i),
        Hit::Riwayat(i) => HitKind::Riwayat(i),
        Hit::Action(a) => HitKind::Action(a),
        Hit::Table {
            list,
            offset,
            header_rows,
            border,
            row_h,
            rows,
            ref skip,
        } => match table_row_index(region.rect, offset, header_rows, border, row_h, rows, y) {
            Some(index) if !skip.contains(&index) => HitKind::Row { list, index },
            _ => HitKind::Area(list),
        },
        Hit::Row { list, index } => HitKind::Row { list, index },
        Hit::Area(l) => HitKind::Area(l),
        Hit::Ctrl(c) => HitKind::Ctrl(c),
        Hit::Progress => HitKind::Progress {
            ratio: progress_ratio(region.rect, x),
        },
        Hit::Volume { max } => {
            let w = region.rect.width.max(1);
            let rel = x.saturating_sub(region.rect.x) + 1;
            let level = ((rel as u32 * max as u32).div_ceil(w as u32)) as u16;
            HitKind::Volume {
                level: level.min(max),
                max,
            }
        }
        Hit::QueueRemove(i) => HitKind::QueueRemove(i),
        Hit::QueueUp(i) => HitKind::QueueUp(i),
        Hit::QueueDown(i) => HitKind::QueueDown(i),
        Hit::Absorb => HitKind::Absorb,
    })
}

pub const DOUBLE_CLICK_MS: u128 = 400;

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: u16, y: u16, w: u16, h: u16) -> Rect {
        Rect {
            x,
            y,
            width: w,
            height: h,
        }
    }

    #[test]
    fn later_region_wins_and_miss_is_none() {
        let mut h = Hits::new();
        h.push(r(0, 0, 10, 1), Hit::Section(0));
        h.push(r(10, 0, 10, 1), Hit::Section(1));
        h.push(r(8, 0, 6, 1), Hit::Palette); // menimpa sebagian tab
        assert_eq!(h.at(3, 0), Some(HitKind::Section(0)));
        assert_eq!(h.at(12, 0), Some(HitKind::Palette));
        assert_eq!(h.at(16, 0), Some(HitKind::Section(1)));
        assert_eq!(h.at(0, 2), None);
        // lapisan penyerap menutup semua di bawahnya
        h.push(r(0, 0, 40, 10), Hit::Absorb);
        assert_eq!(h.at(3, 0), Some(HitKind::Absorb));
    }

    #[test]
    fn table_row_accounts_for_border_header_offset_and_height() {
        // berbingkai: area y=5..15, bingkai 5, judul 6, data mulai 7
        let area = r(0, 5, 40, 10);
        assert_eq!(table_row_index(area, 3, 1, true, 1, 20, 6), None);
        assert_eq!(table_row_index(area, 3, 1, true, 1, 20, 5), None);
        assert_eq!(table_row_index(area, 3, 1, true, 1, 20, 7), Some(3));
        assert_eq!(table_row_index(area, 3, 1, true, 1, 20, 13), Some(9));
        assert_eq!(table_row_index(area, 3, 1, true, 1, 20, 14), None);
        assert_eq!(table_row_index(area, 3, 1, true, 1, 5, 9), None);
        // tanpa bingkai, baris 2 sel
        assert_eq!(table_row_index(area, 0, 0, false, 2, 20, 5), Some(0));
        assert_eq!(table_row_index(area, 0, 0, false, 2, 20, 6), Some(0));
        assert_eq!(table_row_index(area, 0, 0, false, 2, 20, 7), Some(1));
        assert_eq!(table_row_index(area, 4, 1, false, 1, 20, 14), Some(12));
        let mut h = Hits::new();
        h.push(
            area,
            Hit::Table {
                list: ListId::Qari,
                offset: 3,
                header_rows: 1,
                border: false,
                row_h: 1,
                rows: 20,
                skip: vec![4],
            },
        );
        assert_eq!(
            h.at(2, 6),
            Some(HitKind::Row {
                list: ListId::Qari,
                index: 3
            })
        );
        assert_eq!(h.at(2, 7), Some(HitKind::Area(ListId::Qari))); // judul seksi
        assert_eq!(h.at(2, 5), Some(HitKind::Area(ListId::Qari)));
    }

    #[test]
    fn progress_and_volume() {
        let mut h = Hits::new();
        h.push(r(10, 20, 11, 1), Hit::Progress);
        assert_eq!(h.at(10, 20), Some(HitKind::Progress { ratio: 0.0 }));
        assert_eq!(h.at(20, 20), Some(HitKind::Progress { ratio: 1.0 }));
        assert_eq!(h.at(15, 20), Some(HitKind::Progress { ratio: 0.5 }));
        assert_eq!(h.at(15, 21), None);
        h.push(r(0, 0, 5, 1), Hit::Volume { max: 5 });
        assert_eq!(h.at(0, 0), Some(HitKind::Volume { level: 1, max: 5 }));
        assert_eq!(h.at(4, 0), Some(HitKind::Volume { level: 5, max: 5 }));
    }

    #[test]
    fn view_offset_is_sticky_and_wheel_moves_it() {
        let mut h = Hits::new();
        let l = ListId::SurList;
        // awal: seleksi di atas
        assert_eq!(h.view_offset(l, 0, 114, 30), 0);
        // End: geser seperlunya → seleksi di baris bawah
        assert_eq!(h.view_offset(l, 113, 114, 30), 84);
        // panah ke atas di dalam layar: viewport tetap
        assert_eq!(h.view_offset(l, 100, 114, 30), 84);
        // roda: viewport bergerak, seleksi tetap; bingkai berikut mempertahankannya
        assert!(h.scroll_view(l, -3));
        assert_eq!(h.view_offset(l, 100, 114, 30), 81);
        assert!(h.scroll_view(l, -WHEEL_ROWS * 40));
        assert_eq!(
            h.view_offset(l, 100, 114, 30),
            0,
            "dibatasi di puncak; seleksi boleh di luar layar"
        );
        assert!(!h.scroll_view(l, -3), "sudah di puncak");
        // tombol lagi: viewport kembali ke seleksi
        assert_eq!(h.view_offset(l, 99, 114, 30), 70);
        // dibatasi di dasar
        h.scroll_view(l, 1000);
        assert_eq!(h.view_offset(l, 99, 114, 30), 84);
        // filter memendekkan daftar: offset dibatasi
        assert_eq!(h.view_offset(l, 0, 10, 30), 0);
        // per daftar; daftar yang belum digambar tidak bisa digulir
        assert!(!h.scroll_view(ListId::Qari, 3));
        // dibawa ke bingkai berikutnya
        h.scroll_view(l, 0);
        let mut n = h.next_frame();
        assert!(n.regions.is_empty());
        assert_eq!(n.view(l).map(|v| v.offset), Some(0));
        assert_eq!(n.view_offset(l, 0, 10, 30), 0);
    }

    #[test]
    fn list_at_skips_buttons_and_stops_at_absorb() {
        let mut h = Hits::new();
        h.push(Rect::new(0, 0, 40, 20), Hit::Area(ListId::PlayQueue));
        h.push(Rect::new(30, 2, 3, 1), Hit::QueueRemove(0));
        h.push(Rect::new(0, 20, 40, 2), Hit::Ctrl(Ctrl::Next));
        assert_eq!(h.list_at(31, 2), Some(ListId::PlayQueue));
        assert_eq!(h.list_at(5, 20), None, "bilah pemutar");
        h.push(Rect::new(0, 0, 40, 22), Hit::Absorb);
        h.push(Rect::new(10, 5, 20, 10), Hit::Area(ListId::Palette));
        assert_eq!(h.list_at(12, 6), Some(ListId::Palette));
        assert_eq!(h.list_at(2, 2), None, "di luar overlay");
    }
}
