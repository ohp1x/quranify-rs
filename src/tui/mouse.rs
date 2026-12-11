//! TUI click map: regions drawn each frame, plus hit testing.
//!
//! Regions are recorded while rendering (back → front order); [`Hits::at`]
//! returns the topmost region under the pointer, so layers
//! (queue drawer, palette, help) automatically cover the content below.

use ratatui::layout::Rect;

use std::collections::HashMap;

/// Clickable/scrollable lists.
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
    /// Theme list in the Settings › Theme picker.
    Themes,
}

/// Action buttons in headers/panes.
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
    /// "See all ›" on Home: Home section index.
    SeeAll(usize),
    Search,
}

/// Player control buttons.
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
    /// Mute/unmute (M).
    Mute,
    /// Next playback speed (V, mpv only).
    Speed,
    /// Next sleep timer (T).
    Sleep,
    Ambient,
    AmbientPick(usize),
    AmbientVolume(i32),
    /// Retry after an error.
    Retry,
}

/// Raw region recorded while rendering.
#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    Brand,
    /// Main section (0..6).
    Section(usize),
    NowPlaying,
    Palette,
    Lang,
    SubTab(usize),
    /// Reciter filter chip: 0 all, 1 group, 2 country, 3 riwayah.
    Filter(usize),
    Riwayat(usize),
    Action(Act),
    /// Table; rows are computed from offset/header/border/row height.
    Table {
        list: ListId,
        offset: usize,
        header_rows: u16,
        border: bool,
        row_h: u16,
        rows: usize,
        /// Section heading row indices (cannot be opened).
        skip: Vec<usize>,
    },
    /// One row/card directly.
    Row {
        list: ListId,
        index: usize,
    },
    /// Scroll region without rows (text panes, etc.).
    Area(ListId),
    Ctrl(Ctrl),
    Progress,
    /// Volume segments: `max` segments along the rect.
    Volume {
        max: u16,
    },
    QueueRemove(usize),
    QueueUp(usize),
    QueueDown(usize),
    /// Absorbs clicks outside a layer's content (closes the layer).
    Absorb,
}

/// Click target after coordinates are turned into an action.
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
    /// `ratio` 0.0–1.0 along the bar.
    Progress {
        ratio: f64,
    },
    /// Level 0..=max.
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
    /// Scroll position (viewport) per list. Survives between frames: `render::draw`
    /// carries it into the new `Hits`, the mouse wheel changes it, the selection does not.
    pub views: HashMap<ListId, View>,
}

/// Viewport of one list: the top visible row, separate from the selection.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct View {
    pub offset: usize,
    /// Selection/length/height at the last frame; when they change (keys,
    /// clicks, filters, size) the viewport shifts only as needed to keep the selection visible.
    sel: Option<usize>,
    len: usize,
    visible: usize,
}

/// Rows occupied by the selected item on a virtual page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub top: usize,
    /// Eksklusif.
    pub bottom: usize,
    /// Section heading row of this item (also shown when scrolling up if it fits).
    pub head: Option<usize>,
}

/// Rows per mouse-wheel notch.
pub const WHEEL_ROWS: isize = 3;

impl Hits {
    pub fn new() -> Self {
        Self::default()
    }

    /// New `Hits` for the next frame; scroll positions are carried over.
    pub fn next_frame(&mut self) -> Self {
        Self {
            regions: Vec::new(),
            views: std::mem::take(&mut self.views),
        }
    }

    /// Viewport offset of `list` for this frame (`len` rows, `visible` shown).
    ///
    /// The viewport is stored per list. Only when the selection, length, or height
    /// changed since the last frame is it shifted **as needed** to keep the selection visible
    /// (not pinned to the bottom row). Wheel scrolling does not change the selection, so
    /// a wheel-scrolled viewport is kept.
    pub fn view_offset(&mut self, list: ListId, sel: usize, len: usize, visible: usize) -> usize {
        let span = (sel < len).then_some(Span {
            top: sel,
            bottom: sel + 1,
            head: None,
        });
        self.view_offset_span(list, sel, span, len, visible)
    }

    /// Like [`Hits::view_offset`], for pages with virtual rows (Home):
    /// `span` = rows occupied by the selected item `sel`, `len` = page height.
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
                // scrolling up: include the section heading if it fits along with the item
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

    /// Scroll the viewport of `list` by `delta` rows (clamped). `false` if
    /// the list has never been drawn or did not move.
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

    /// Last viewport of `list` (for tests/diagnostics).
    pub fn view(&self, list: ListId) -> Option<View> {
        self.views.get(&list).copied()
    }

    /// The list under `(x, y)` for the mouse wheel: the topmost list region at
    /// that point. Buttons inside rows (e.g. queue remove) are skipped; absorbing
    /// layers (`Absorb`, outside an overlay) stop the search.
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

    /// Topmost region at `(x, y)`, or `None`.
    pub fn at(&self, x: u16, y: u16) -> Option<HitKind> {
        self.regions.iter().rev().find_map(|r| kind_at(r, x, y))
    }

    /// First (topmost) rect for this target.
    pub fn rect_of(&self, hit: &Hit) -> Option<Rect> {
        self.regions.iter().rev().find(|r| &r.hit == hit).map(|r| r.rect)
    }

    /// Rect of row/card `Row{list,index}`, or a visible row in table `list`.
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

/// Data rows in a table: an optional 1-cell border, `header_rows` header rows,
/// each row `row_h` cells tall.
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
        h.push(r(8, 0, 6, 1), Hit::Palette); // overlaps part of a tab
        assert_eq!(h.at(3, 0), Some(HitKind::Section(0)));
        assert_eq!(h.at(12, 0), Some(HitKind::Palette));
        assert_eq!(h.at(16, 0), Some(HitKind::Section(1)));
        assert_eq!(h.at(0, 2), None);
        // an absorbing layer covers everything below it
        h.push(r(0, 0, 40, 10), Hit::Absorb);
        assert_eq!(h.at(3, 0), Some(HitKind::Absorb));
    }

    #[test]
    fn table_row_accounts_for_border_header_offset_and_height() {
        // bordered: area y=5..15, border 5, header 6, data starts at 7
        let area = r(0, 5, 40, 10);
        assert_eq!(table_row_index(area, 3, 1, true, 1, 20, 6), None);
        assert_eq!(table_row_index(area, 3, 1, true, 1, 20, 5), None);
        assert_eq!(table_row_index(area, 3, 1, true, 1, 20, 7), Some(3));
        assert_eq!(table_row_index(area, 3, 1, true, 1, 20, 13), Some(9));
        assert_eq!(table_row_index(area, 3, 1, true, 1, 20, 14), None);
        assert_eq!(table_row_index(area, 3, 1, true, 1, 5, 9), None);
        // borderless, 2-cell rows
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
        assert_eq!(h.at(2, 7), Some(HitKind::Area(ListId::Qari))); // section heading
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
        // start: selection at the top
        assert_eq!(h.view_offset(l, 0, 114, 30), 0);
        // End: shift as needed → selection on the bottom row
        assert_eq!(h.view_offset(l, 113, 114, 30), 84);
        // arrow up within the screen: viewport stays
        assert_eq!(h.view_offset(l, 100, 114, 30), 84);
        // wheel: the viewport moves, the selection stays; the next frame keeps it
        assert!(h.scroll_view(l, -3));
        assert_eq!(h.view_offset(l, 100, 114, 30), 81);
        assert!(h.scroll_view(l, -WHEEL_ROWS * 40));
        assert_eq!(
            h.view_offset(l, 100, 114, 30),
            0,
            "clamped at the top; the selection may be off screen"
        );
        assert!(!h.scroll_view(l, -3), "already at the top");
        // a key again: the viewport returns to the selection
        assert_eq!(h.view_offset(l, 99, 114, 30), 70);
        // clamped at the bottom
        h.scroll_view(l, 1000);
        assert_eq!(h.view_offset(l, 99, 114, 30), 84);
        // a filter shortens the list: the offset is clamped
        assert_eq!(h.view_offset(l, 0, 10, 30), 0);
        // per list; lists that were never drawn cannot be scrolled
        assert!(!h.scroll_view(ListId::Qari, 3));
        // carried over to the next frame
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
        assert_eq!(h.list_at(5, 20), None, "player bar");
        h.push(Rect::new(0, 0, 40, 22), Hit::Absorb);
        h.push(Rect::new(10, 5, 20, 10), Hit::Area(ListId::Palette));
        assert_eq!(h.list_at(12, 6), Some(ListId::Palette));
        assert_eq!(h.list_at(2, 2), None, "outside the overlay");
    }
}
