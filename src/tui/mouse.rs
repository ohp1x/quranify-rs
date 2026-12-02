//! Peta klik TUI: daerah yang digambar tiap bingkai, plus uji hit.

use ratatui::layout::Rect;

/// Daftar yang bisa diklik/digulir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListId {
    Quranify,
    Qari,
    Surah,
    PlayerQueue,
    Catalog,
    Queue,
    Settings,
}

/// Sasaran klik setelah koordinat diubah menjadi aksi.
#[derive(Debug, Clone, PartialEq)]
pub enum HitKind {
    Logo,
    Tab(usize),
    Back,
    Crumb(usize),
    Search,
    FilterGroup,
    FilterCountry,
    FilterRiwayah,
    Favorite,
    CatalogType(usize),
    /// Baris data (sudah dihitung offset + header + bingkai).
    TableRow {
        list: ListId,
        index: usize,
    },
    /// Area tabel (judul/bingkai/kosong) — gulir masih berlaku.
    Table(ListId),
    TextPane,
    MiniPrev,
    MiniPlay,
    MiniNext,
    MiniStop,
    MiniRepeat,
    MiniContinuous,
    MiniVolDown,
    MiniVolUp,
    /// `ratio` 0.0–1.0 di sepanjang bilah.
    Progress {
        ratio: f64,
    },
}

/// Daerah mentah yang dicatat saat merender (urutan belakang → depan).
#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    Logo,
    Tab(usize),
    Back,
    Crumb(usize),
    Search,
    FilterGroup,
    FilterCountry,
    FilterRiwayah,
    Favorite,
    CatalogType(usize),
    Table {
        list: ListId,
        offset: usize,
        has_header: bool,
        rows: usize,
        /// Indeks baris judul seksi (tidak bisa dibuka).
        skip: Vec<usize>,
    },
    TextPane,
    MiniPrev,
    MiniPlay,
    MiniNext,
    MiniStop,
    MiniRepeat,
    MiniContinuous,
    MiniVolDown,
    MiniVolUp,
    Progress,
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

    pub fn progress_rect(&self) -> Option<Rect> {
        self.regions
            .iter()
            .rev()
            .find(|r| matches!(r.hit, Hit::Progress))
            .map(|r| r.rect)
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

/// Baris data pada tabel berbingkai (bingkai 1 sel, judul opsional 1 sel).
pub fn table_row_index(area: Rect, offset: usize, has_header: bool, rows: usize, y: u16) -> Option<usize> {
    if area.width < 3 || area.height < 3 {
        return None;
    }
    let inner_y = area.y.saturating_add(1);
    let inner_h = area.height.saturating_sub(2);
    let inner_bottom = inner_y.saturating_add(inner_h);
    if y < inner_y || y >= inner_bottom {
        return None;
    }
    let mut rel = y.saturating_sub(inner_y);
    if has_header {
        if rel == 0 {
            return None;
        }
        rel -= 1;
    }
    let index = offset.saturating_add(rel as usize);
    (index < rows).then_some(index)
}

fn kind_at(region: &Region, x: u16, y: u16) -> Option<HitKind> {
    if !contains(region.rect, x, y) {
        return None;
    }
    Some(match region.hit {
        Hit::Logo => HitKind::Logo,
        Hit::Tab(i) => HitKind::Tab(i),
        Hit::Back => HitKind::Back,
        Hit::Crumb(i) => HitKind::Crumb(i),
        Hit::Search => HitKind::Search,
        Hit::FilterGroup => HitKind::FilterGroup,
        Hit::FilterCountry => HitKind::FilterCountry,
        Hit::FilterRiwayah => HitKind::FilterRiwayah,
        Hit::Favorite => HitKind::Favorite,
        Hit::CatalogType(i) => HitKind::CatalogType(i),
        Hit::Table {
            list,
            offset,
            has_header,
            rows,
            ref skip,
        } => match table_row_index(region.rect, offset, has_header, rows, y) {
            Some(index) if !skip.contains(&index) => HitKind::TableRow { list, index },
            Some(_) | None => HitKind::Table(list),
        },
        Hit::TextPane => HitKind::TextPane,
        Hit::MiniPrev => HitKind::MiniPrev,
        Hit::MiniPlay => HitKind::MiniPlay,
        Hit::MiniNext => HitKind::MiniNext,
        Hit::MiniStop => HitKind::MiniStop,
        Hit::MiniRepeat => HitKind::MiniRepeat,
        Hit::MiniContinuous => HitKind::MiniContinuous,
        Hit::MiniVolDown => HitKind::MiniVolDown,
        Hit::MiniVolUp => HitKind::MiniVolUp,
        Hit::Progress => HitKind::Progress {
            ratio: progress_ratio(region.rect, x),
        },
    })
}

/// Label tombol mini-pemutar (ASCII, aman di semua font terminal).
pub const BTN_PREV: &str = "[<]";
pub const BTN_PLAY: &str = "[>]";
pub const BTN_PAUSE: &str = "[||]";
pub const BTN_NEXT: &str = "[>]";
pub const BTN_STOP: &str = "[#]";
pub const BTN_REPEAT: &str = "[R]";
pub const BTN_CONT: &str = "[C]";
pub const BTN_VOLDN: &str = "[-]";
pub const BTN_VOLUP: &str = "[+]";

/// `[>]` dipakai play dan next; next ditampilkan `[>>]`.
pub const BTN_NEXT_L: &str = "[>>]";
pub const BTN_PREV_L: &str = "[<<]";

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
        h.push(r(0, 0, 10, 1), Hit::Tab(0));
        h.push(r(10, 0, 10, 1), Hit::Tab(1));
        h.push(r(8, 0, 6, 1), Hit::Search); // menimpa sebagian tab
        assert_eq!(h.at(3, 0), Some(HitKind::Tab(0)));
        assert_eq!(h.at(12, 0), Some(HitKind::Search));
        assert_eq!(h.at(16, 0), Some(HitKind::Tab(1)));
        assert_eq!(h.at(0, 2), None);
        assert!(h.at(9, 0) == Some(HitKind::Search) || h.at(9, 0) == Some(HitKind::Tab(0)));
    }

    #[test]
    fn table_row_accounts_for_border_header_and_offset() {
        // area y=5..15 (tinggi 10): bingkai atas 5, judul 6, data mulai 7
        let area = r(0, 5, 40, 10);
        assert_eq!(table_row_index(area, 3, true, 20, 6), None); // judul
        assert_eq!(table_row_index(area, 3, true, 20, 5), None); // bingkai
        assert_eq!(table_row_index(area, 3, true, 20, 7), Some(3));
        assert_eq!(table_row_index(area, 3, true, 20, 8), Some(4));
        // inner tinggi 8, judul 1, data tampak 7 → indeks terakhir offset+6=9
        assert_eq!(table_row_index(area, 3, true, 20, 13), Some(9));
        assert_eq!(table_row_index(area, 3, true, 20, 14), None); // bingkai bawah
        assert_eq!(table_row_index(area, 3, true, 5, 9), None); // di luar rows
        let mut h = Hits::new();
        h.push(
            area,
            Hit::Table {
                list: ListId::Qari,
                offset: 3,
                has_header: true,
                rows: 20,
                skip: vec![],
            },
        );
        assert_eq!(
            h.at(2, 7),
            Some(HitKind::TableRow {
                list: ListId::Qari,
                index: 3
            })
        );
        assert_eq!(h.at(2, 6), Some(HitKind::Table(ListId::Qari)));
    }

    #[test]
    fn progress_ratio_ends() {
        let mut h = Hits::new();
        h.push(r(10, 20, 11, 1), Hit::Progress);
        assert_eq!(h.at(10, 20), Some(HitKind::Progress { ratio: 0.0 }));
        assert_eq!(h.at(20, 20), Some(HitKind::Progress { ratio: 1.0 }));
        assert_eq!(h.at(15, 20), Some(HitKind::Progress { ratio: 0.5 }));
        assert_eq!(h.at(15, 21), None);
    }
}
