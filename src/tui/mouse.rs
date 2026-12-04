//! Peta klik TUI: daerah yang digambar tiap bingkai, plus uji hit.
//!
//! Daerah dicatat saat merender (urutan belakang → depan); [`Hits::at`]
//! mengembalikan daerah teratas di bawah penunjuk, sehingga lapisan
//! (laci antrean, palet, bantuan) otomatis menutupi isi di bawahnya.

use ratatui::layout::Rect;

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
}

impl Hits {
    pub fn new() -> Self {
        Self { regions: Vec::new() }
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
}
