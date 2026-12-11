//! Render TUI screens (TestBackend) to PNG for the docs.
//!
//! cargo run --locked --example screenshot -- target/screenshots/
//! → home.png, reciter.png, now-playing.png, palette.png (140 columns),
//!   narrow-reciter.png, narrow-now-playing.png, narrow-surah-listen.png (64 columns),
//!   player-bar-140.png, player-bar-100.png, player-bar-64.png, player-bar-40.png
//!   (player bar only), player-bar-compact.png (5-row card, height 20),
//!   player-bar-states.png (bar states, 140 columns),
//!   theme-<id>.png (Home per theme), theme-picker.png (Settings › Theme),
//!   themes-contact-sheet.png (6 themes, 2×3, half scale)
//!
//! Fonts: QURANIFY_FONT_MONO, QURANIFY_FONT_ARABIC (defaults: DejaVu Sans Mono +
//! Noto Sans Arabic).

use std::path::{Path, PathBuf};

use ab_glyph::{point, Font, FontVec, PxScale, ScaleFont};
use image::{Rgb, RgbImage};
use quranify::catalog::QfCatalog;
use quranify::paths::Settings;
use quranify::player::engine::{PlayState, PlaybackStatus};
use quranify::providers::quranify::resolve_reciter_offline;
use quranify::text::cache::Verse;
use quranify::text::rtl::RtlOverrides;
use quranify::tui::app::{App, Focus, Overlay, Tab};
use quranify::tui::layout::chrome;
use quranify::tui::render::draw;
use quranify::tui::theme::{self, Tok};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use ratatui::Terminal;

#[path = "../tests/fixtures/fatihah.rs"]
mod fatihah;

const CW: u32 = 10;
const CH: u32 = 20;

struct Fonts {
    mono: FontVec,
    bold: Option<FontVec>,
    sans: Option<FontVec>,
    arabic: Option<FontVec>,
}

fn load(path: &str) -> Option<FontVec> {
    std::fs::read(path)
        .ok()
        .and_then(|b| FontVec::try_from_vec(b).ok())
}

fn rgb(c: Color, fg: bool) -> Rgb<u8> {
    match c {
        Color::Reset => {
            if fg {
                Rgb([0xd8, 0xdc, 0xe2])
            } else {
                Rgb([0x12, 0x16, 0x1c])
            }
        }
        Color::Black => Rgb([0x10, 0x10, 0x10]),
        Color::White => Rgb([0xf5, 0xf5, 0xf5]),
        Color::Gray => Rgb([0xa0, 0xa0, 0xa0]),
        Color::DarkGray => Rgb([0x60, 0x60, 0x60]),
        Color::Red => Rgb([0xe0, 0x50, 0x50]),
        Color::Green => Rgb([0x50, 0xc0, 0x70]),
        Color::Yellow => Rgb([0xe0, 0xc0, 0x50]),
        Color::Blue => Rgb([0x50, 0x80, 0xe0]),
        Color::Cyan => Rgb([0x50, 0xc0, 0xd0]),
        Color::Magenta => Rgb([0xc0, 0x60, 0xc0]),
        Color::Rgb(r, g, b) => Rgb([r, g, b]),
        _ => Rgb([0xc0, 0xc0, 0xc0]),
    }
}

fn is_arabic(c: char) -> bool {
    matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF)
}

fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED | 0x0610..=0x061A | 0x08D3..=0x08FF)
}

fn blend(img: &mut RgbImage, x: i32, y: i32, fg: Rgb<u8>, a: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let p = img.get_pixel_mut(x as u32, y as u32);
    for i in 0..3 {
        p.0[i] = (p.0[i] as f32 * (1.0 - a) + fg.0[i] as f32 * a).round() as u8;
    }
}

fn draw_char(img: &mut RgbImage, fonts: &Fonts, c: char, cx: u32, cy: u32, fg: Rgb<u8>, bold: bool) {
    if c == ' ' {
        return;
    }
    let arabic = is_arabic(c);
    let mut cands: Vec<&FontVec> = Vec::new();
    if arabic {
        cands.extend(fonts.arabic.as_ref());
    }
    if bold {
        cands.extend(fonts.bold.as_ref());
    }
    cands.push(&fonts.mono);
    cands.extend(fonts.sans.as_ref());
    cands.extend(fonts.arabic.as_ref());
    let Some(font) = cands.into_iter().find(|f| f.glyph_id(c).0 != 0) else {
        return;
    };
    let gid = font.glyph_id(c);
    let ar_font = fonts.arabic.as_ref().is_some_and(|a| std::ptr::eq(a, font));
    let (sy, base) = if ar_font {
        (CH as f32 * 1.35, CH as f32 * 0.66)
    } else {
        (CH as f32 * 0.85, CH as f32 * 0.78)
    };
    let mut scale = PxScale { x: sy, y: sy };
    let adv = font.as_scaled(scale).h_advance(gid);
    if ar_font && adv > 0.5 && !is_mark(c) {
        // Glyph width = cell width so joined letters connect.
        scale.x = sy * (CW as f32 + 0.6) / adv;
    }
    let adv = font.as_scaled(scale).h_advance(gid);
    let glyph = gid.with_scale_and_position(scale, point(0.0, base));
    let Some(og) = font.outline_glyph(glyph) else {
        return;
    };
    let b = og.px_bounds();
    let dx = if is_mark(c) || adv < 0.5 || (!ar_font && adv > CW as f32 + 1.0) {
        // center on the glyph box
        (CW as f32 - b.width()) / 2.0 - b.min.x
    } else if ar_font {
        -0.3
    } else {
        (CW as f32 - adv) / 2.0
    };
    og.draw(|gx, gy, cov| {
        blend(
            img,
            cx as i32 + (b.min.x + dx).round() as i32 + gx as i32,
            cy as i32 + b.min.y.round() as i32 + gy as i32,
            fg,
            cov.min(1.0),
        )
    });
}

fn render(buf: &Buffer, fonts: &Fonts, path: &Path) {
    let img = to_image(buf, fonts);
    img.save(path).expect("save png");
    println!("{}", path.display());
}

fn to_image(buf: &Buffer, fonts: &Fonts) -> RgbImage {
    let w = buf.area.width as u32;
    let h = buf.area.height as u32;
    let mut img = RgbImage::new(w * CW, h * CH);
    for y in 0..h {
        for x in 0..w {
            let cell = &buf[(x as u16, y as u16)];
            let mut fg = rgb(cell.fg, true);
            let mut bg = rgb(cell.bg, false);
            if cell.modifier.contains(Modifier::REVERSED) {
                std::mem::swap(&mut fg, &mut bg);
            }
            for py in 0..CH {
                for px in 0..CW {
                    img.put_pixel(x * CW + px, y * CH + py, bg);
                }
            }
            let bold = cell.modifier.contains(Modifier::BOLD);
            for c in cell.symbol().chars() {
                draw_char(&mut img, fonts, c, x * CW, y * CH, fg, bold);
            }
            if cell.modifier.contains(Modifier::UNDERLINED) {
                for px in 0..CW {
                    img.put_pixel(x * CW + px, y * CH + CH - 2, fg);
                }
            }
        }
    }
    img
}

fn snap(app: &mut App, w: u16, h: u16) -> Buffer {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| draw(f, app)).unwrap();
    term.backend().buffer().clone()
}

/// Sample status: playing 0:21 of 0:55 via mpv (no real audio).
fn fake_status(state: PlayState) -> PlaybackStatus {
    let mut s = PlaybackStatus::idle(70);
    s.state = state;
    s.position = Some(21.0);
    s.duration = Some(55.0);
    s.backend = Some("mpv".into());
    s
}

/// Crop the player bar rows (+1 context row above) from a full screen.
fn bar_crop(buf: &Buffer, w: u16, h: u16) -> Buffer {
    let c = chrome(w, h);
    let y0 = (c.top_h + c.body_h(h)).saturating_sub(1);
    stack(&[(buf, y0, c.player_h + 1)], w)
}

/// Stack row slices (buf, y0, height) with one spacer row between them.
fn stack(parts: &[(&Buffer, u16, u16)], w: u16) -> Buffer {
    let total: u16 = parts.iter().map(|p| p.2).sum::<u16>() + parts.len() as u16 - 1;
    let mut out = Buffer::empty(Rect::new(0, 0, w, total));
    let bg = ratatui::style::Style::default().bg(theme::color(Tok::Bg0).unwrap_or(Color::Reset));
    out.set_style(out.area, bg);
    let mut oy = 0;
    for (buf, y0, n) in parts {
        for dy in 0..*n {
            for x in 0..w {
                out[(x, oy + dy)] = buf[(x, y0 + dy)].clone();
            }
        }
        oy += n + 1;
    }
    out
}

fn main() {
    let output = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target/screenshots"));
    std::fs::create_dir_all(&output).expect("create screenshot directory");
    let mono = std::env::var("QURANIFY_FONT_MONO")
        .unwrap_or_else(|_| "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf".into());
    let arabic = std::env::var("QURANIFY_FONT_ARABIC")
        .unwrap_or_else(|_| "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf".into());
    let fonts = Fonts {
        mono: load(&mono).expect("load the monospace font from QURANIFY_FONT_MONO"),
        bold: load(&mono.replace("Mono.ttf", "Mono-Bold.ttf")),
        sans: load(&mono.replace("Mono.ttf", ".ttf")),
        arabic: load(&arabic),
    };
    let tmp = tempfile::tempdir().expect("create a temporary library");
    let catalog: QfCatalog =
        serde_json::from_str(include_str!("../tests/fixtures/quranify.json")).expect("valid preview catalog");
    let mut app = App::with_catalog(
        Settings::default(),
        RtlOverrides::default(),
        tmp.path().join("library.json"),
        None,
        catalog,
    );
    let (w, h) = (140u16, 42u16);
    let shot = |app: &mut App, w: u16, h: u16, name: &str| {
        render(&snap(app, w, h), &fonts, &output.join(format!("{name}.png")));
    };

    let catalog = app.catalog();
    let reciter = catalog.reciter(92).expect("preview reciter");
    let resolution = resolve_reciter_offline(reciter, Some(&[1, 2, 36, 67, 108]), None, catalog);
    app.load_playlist(resolution.tracks, 0);
    let verses = fatihah::FATIHAH
        .iter()
        .enumerate()
        .map(|(index, text)| Verse {
            surah: 1,
            ayah: index as u32 + 1,
            arabic: (*text).into(),
            ..Verse::default()
        })
        .collect();
    app.set_verses(1, verses);
    app.text.show_id = false;
    app.text.show_en = false;
    app.status = Some(fake_status(PlayState::Playing));

    shot(&mut app, w, h, "home");
    app.show_surah(1);
    shot(&mut app, w, h, "surah-listen");

    app.set_tab(Tab::Reciter);
    app.show_reciter(92);
    shot(&mut app, w, h, "reciter");

    app.set_tab(Tab::NowPlaying);
    app.text.cursor = Some(1);
    shot(&mut app, w, h, "now-playing");

    app.set_tab(Tab::Surah);
    app.open_palette("yas");
    shot(&mut app, w, h, "palette");
    app.overlay = quranify::tui::app::Overlay::None;

    let (nw, nh) = (64u16, 30u16);
    app.set_tab(Tab::Reciter);
    app.set_focus(Focus::List);
    shot(&mut app, nw, nh, "narrow-reciter");
    app.set_tab(Tab::NowPlaying);
    shot(&mut app, nw, nh, "narrow-now-playing");
    app.show_surah(1);
    shot(&mut app, nw, nh, "narrow-surah-listen");

    // player bar only, four widths
    app.set_tab(Tab::Home);
    for (bw, bh) in [(140u16, 42u16), (100, 30), (64, 30), (40, 24)] {
        let full = snap(&mut app, bw, bh);
        render(
            &bar_crop(&full, bw, bh),
            &fonts,
            &output.join(format!("player-bar-{bw}.png")),
        );
    }

    // compact 5-row card (height 16–23)
    let compact: Vec<(Buffer, u16, u16)> = [(140u16, 20u16), (64, 20)]
        .iter()
        .map(|(cw, ch)| {
            let b = snap(&mut app, *cw, *ch);
            let c = chrome(*cw, *ch);
            (b, (c.top_h + c.body_h(*ch)).saturating_sub(1), c.player_h + 1)
        })
        .collect();
    let mut cbuf = Buffer::empty(Rect::new(0, 0, 140, compact.iter().map(|p| p.2).sum::<u16>() + 1));
    cbuf.set_style(
        cbuf.area,
        ratatui::style::Style::default().bg(Color::Rgb(0x0e, 0x14, 0x11)),
    );
    let mut oy = 0;
    for (b, y0, n) in &compact {
        for dy in 0..*n {
            for x in 0..b.area.width {
                cbuf[(x, oy + dy)] = b[(x, y0 + dy)].clone();
            }
        }
        oy += n + 1;
    }
    render(&cbuf, &fonts, &output.join("player-bar-compact.png"));

    // bar states at 140 columns
    let c = chrome(w, h);
    let y0 = c.top_h + c.body_h(h);
    let mut shots = Vec::new();
    let mut paused = fake_status(PlayState::Paused);
    paused.position = Some(34.0);
    let mut loading = fake_status(PlayState::Playing);
    loading.position = None;
    loading.duration = None;
    let mut err = fake_status(PlayState::Error);
    err.position = None;
    err.duration = None;
    err.error = Some(
        "Stream failed to load (HTTP 403)\nThe stream session expired; try again to request it again.".into(),
    );
    let mut muted = fake_status(PlayState::Playing);
    muted.muted = true;
    muted.speed = 1.25;
    for st in [fake_status(PlayState::Playing), paused, loading, err, muted] {
        app.status = Some(st);
        shots.push(snap(&mut app, w, h));
    }
    app.sleep_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(30 * 60 - 5));
    app.status = Some(fake_status(PlayState::Playing));
    shots.push(snap(&mut app, w, h));
    app.sleep_until = None;
    let mut idle = App::new(
        Settings::default(),
        RtlOverrides::default(),
        tmp.path().join("library-idle.json"),
        None,
    );
    let idle = snap(&mut idle, w, h);
    let mut parts: Vec<(&Buffer, u16, u16)> = shots.iter().map(|b| (b, y0, c.player_h)).collect();
    parts.push((&idle, y0 + c.player_h - 1, 1));
    render(&stack(&parts, w), &fonts, &output.join("player-bar-states.png"));

    // --- themes: Home per theme + 2×3 contact sheet + picker ---
    app.set_tab(Tab::Home);
    app.overlay = Overlay::None;
    app.status = Some(fake_status(PlayState::Playing));
    let ids: Vec<String> = theme::builtins().iter().map(|t| t.id.clone()).collect();
    let mut tiles = Vec::new();
    for id in &ids {
        let t = theme::builtin(id).unwrap().clone();
        let label = format!(" {} {}  ·  {} ", t.kind.icon(), t.name, t.describe(false));
        app.use_theme(t);
        let screen = snap(&mut app, w, h);
        render(&screen, &fonts, &output.join(format!("theme-{id}.png")));
        let mut head = Buffer::empty(Rect::new(0, 0, w, 1));
        head.set_style(head.area, theme::on(Tok::OnAcc, Tok::Acc));
        head.set_string(
            1,
            0,
            &label,
            theme::on(Tok::OnAcc, Tok::Acc).add_modifier(Modifier::BOLD),
        );
        let tile = stack(&[(&head, 0, 1), (&screen, 0, h)], w);
        let img = to_image(&tile, &fonts);
        let (iw, ih) = (img.width() / 2, img.height() / 2);
        tiles.push(image::imageops::resize(
            &img,
            iw,
            ih,
            image::imageops::FilterType::Triangle,
        ));
    }
    let (tw, th) = (tiles[0].width(), tiles[0].height());
    let gap = 12;
    let mut sheet = RgbImage::from_pixel(tw * 2 + gap * 3, th * 3 + gap * 4, Rgb([0x20, 0x24, 0x22]));
    for (i, t) in tiles.iter().enumerate() {
        let (cx, cy) = ((i % 2) as u32, (i / 2) as u32);
        image::imageops::overlay(
            &mut sheet,
            t,
            (gap + cx * (tw + gap)) as i64,
            (gap + cy * (th + gap)) as i64,
        );
    }
    let path = output.join("themes-contact-sheet.png");
    sheet.save(&path).expect("save png");
    println!("{}", path.display());
    app.use_theme(theme::default_theme().clone());
    app.set_tab(Tab::Settings);
    app.settings_sel = 1;
    app.open_theme_picker();
    app.picker_move(1);
    shot(&mut app, w, h, "theme-picker");
    app.picker_cancel();
}
