// Palettes @generated from quranify-design/themes/proto/themes.json (QUR-4); edit the
// palettes there. Ids and names were renamed to English in QUR-7 (old ids are
// migrated by `crate::paths::migrate_theme_id`).

use ratatui::style::Color;

use super::theme::{sw, Kind, Theme, Tok};

fn madinah_night() -> Theme {
    Theme::builtin(
        "madinah-night",
        "Madinah Night",
        Kind::Dark,
        (
            "Malam hijau tua dengan aksen zamrud dan emas.",
            "Deep green night with emerald and gold.",
        ),
        &[
            (Tok::Bg0, sw(0x0e1411, 233, None)),
            (Tok::Bg1, sw(0x131b17, 234, None)),
            (Tok::Bg2, sw(0x1a2420, 235, None)),
            (Tok::Bg3, sw(0x223029, 236, None)),
            (Tok::Sel, sw(0x1d4a3a, 22, Some(Color::Green))),
            (Tok::Border, sw(0x2a3832, 238, Some(Color::DarkGray))),
            (Tok::Text, sw(0xe8eee9, 255, Some(Color::Reset))),
            (Tok::Text2, sw(0xaab7b0, 145, Some(Color::Gray))),
            (Tok::Dim, sw(0x7f8f87, 244, Some(Color::DarkGray))),
            (Tok::Acc, sw(0x2ec48b, 42, Some(Color::Green))),
            (Tok::AccSoft, sw(0x16372c, 236, None)),
            (Tok::Gold, sw(0xe8c06a, 179, Some(Color::Yellow))),
            (Tok::GoldSoft, sw(0x2a2515, 237, None)),
            (Tok::Info, sw(0x6cb6ff, 75, Some(Color::Cyan))),
            (Tok::Warn, sw(0xf0b34a, 215, Some(Color::Yellow))),
            (Tok::Danger, sw(0xf0716b, 203, Some(Color::Red))),
            (Tok::Prem, sw(0xc792ea, 176, Some(Color::Magenta))),
            (Tok::OnAcc, sw(0x06150f, 232, Some(Color::Black))),
            (Tok::DangerOn, sw(0x1a0806, 232, Some(Color::Black))),
            (Tok::BarBorder, sw(0x7a9086, 102, Some(Color::Gray))),
            (Tok::BarShadow, sw(0x080c0a, 232, None)),
            (Tok::PillHover, sw(0x3d5348, 239, None)),
            (Tok::PillPressed, sw(0x121a17, 234, None)),
            (Tok::ProgressTrack, sw(0x3a4a43, 238, None)),
            (Tok::BadgeStreamBg, sw(0x1a2830, 236, None)),
        ],
    )
}

fn dawn() -> Theme {
    Theme::builtin(
        "dawn",
        "Dawn",
        Kind::Light,
        (
            "Kertas putih hangat, tinta hijau tua — untuk siang/terminal terang.",
            "Warm white paper, deep green ink — for daytime/light terminals.",
        ),
        &[
            (Tok::Bg0, sw(0xf7f5ef, 231, None)),
            (Tok::Bg1, sw(0xefece3, 255, None)),
            (Tok::Bg2, sw(0xe8e4d8, 254, None)),
            (Tok::Bg3, sw(0xdcd7c8, 253, None)),
            (Tok::Sel, sw(0xcfe6da, 194, Some(Color::Green))),
            (Tok::Border, sw(0xcfc9b8, 251, Some(Color::DarkGray))),
            (Tok::Text, sw(0x1b2621, 234, Some(Color::Reset))),
            (Tok::Text2, sw(0x45544c, 239, Some(Color::DarkGray))),
            (Tok::Dim, sw(0x56645d, 59, Some(Color::DarkGray))),
            (Tok::Acc, sw(0x1d7350, 29, Some(Color::Green))),
            (Tok::AccSoft, sw(0xd6ebe0, 194, None)),
            (Tok::Gold, sw(0x7f5a0f, 94, Some(Color::Yellow))),
            (Tok::GoldSoft, sw(0xf1e6c8, 224, None)),
            (Tok::Info, sw(0x1f5aa0, 25, Some(Color::Blue))),
            (Tok::Warn, sw(0x8a5200, 94, Some(Color::Yellow))),
            (Tok::Danger, sw(0xb0261e, 124, Some(Color::Red))),
            (Tok::Prem, sw(0x74399a, 96, Some(Color::Magenta))),
            (Tok::OnAcc, sw(0xffffff, 231, Some(Color::White))),
            (Tok::DangerOn, sw(0xffffff, 231, Some(Color::White))),
            (Tok::BarBorder, sw(0x77827a, 244, Some(Color::DarkGray))),
            (Tok::BarShadow, sw(0xd9d4c5, 252, None)),
            (Tok::PillHover, sw(0xcdc7b5, 251, None)),
            (Tok::PillPressed, sw(0xebe7dc, 254, None)),
            (Tok::ProgressTrack, sw(0xcbc5b3, 250, None)),
            (Tok::BadgeStreamBg, sw(0xdce6f1, 254, None)),
        ],
    )
}

fn charcoal() -> Theme {
    Theme::builtin(
        "charcoal",
        "Charcoal",
        Kind::Dark,
        (
            "Grafit netral tanpa rona, aksen teal redup.",
            "Neutral graphite, muted teal accent.",
        ),
        &[
            (Tok::Bg0, sw(0x141516, 233, None)),
            (Tok::Bg1, sw(0x1a1b1d, 234, None)),
            (Tok::Bg2, sw(0x212326, 235, None)),
            (Tok::Bg3, sw(0x2a2d31, 236, None)),
            (Tok::Sel, sw(0x2f3d48, 238, Some(Color::Green))),
            (Tok::Border, sw(0x34373c, 237, Some(Color::DarkGray))),
            (Tok::Text, sw(0xe6e6e6, 254, Some(Color::Reset))),
            (Tok::Text2, sw(0xb0b3b8, 249, Some(Color::Gray))),
            (Tok::Dim, sw(0x868b92, 245, Some(Color::DarkGray))),
            (Tok::Acc, sw(0x5fb3a1, 73, Some(Color::Cyan))),
            (Tok::AccSoft, sw(0x1e3430, 236, None)),
            (Tok::Gold, sw(0xd9b66f, 179, Some(Color::Yellow))),
            (Tok::GoldSoft, sw(0x2c281d, 235, None)),
            (Tok::Info, sw(0x7fa9e0, 110, Some(Color::Cyan))),
            (Tok::Warn, sw(0xe5a95a, 179, Some(Color::Yellow))),
            (Tok::Danger, sw(0xe57373, 167, Some(Color::Red))),
            (Tok::Prem, sw(0xb99be0, 140, Some(Color::Magenta))),
            (Tok::OnAcc, sw(0x0b1413, 233, Some(Color::Black))),
            (Tok::DangerOn, sw(0x1a0a0a, 233, Some(Color::Black))),
            (Tok::BarBorder, sw(0x737880, 243, Some(Color::Gray))),
            (Tok::BarShadow, sw(0x0a0b0c, 232, None)),
            (Tok::PillHover, sw(0x3b3f45, 238, None)),
            (Tok::PillPressed, sw(0x18191b, 234, None)),
            (Tok::ProgressTrack, sw(0x3b3e43, 237, None)),
            (Tok::BadgeStreamBg, sw(0x1f2833, 235, None)),
        ],
    )
}

fn mushaf() -> Theme {
    Theme::builtin(
        "mushaf",
        "Mushaf",
        Kind::Light,
        (
            "Kertas mushaf sepia, tinta coklat, hijau & merah iluminasi.",
            "Sepia mushaf paper, brown ink, illuminated green & red.",
        ),
        &[
            (Tok::Bg0, sw(0xf3e9d2, 230, None)),
            (Tok::Bg1, sw(0xede2c7, 224, None)),
            (Tok::Bg2, sw(0xe6d9b9, 223, None)),
            (Tok::Bg3, sw(0xdccca7, 187, None)),
            (Tok::Sel, sw(0xcfdcbf, 194, Some(Color::Green))),
            (Tok::Border, sw(0xcdbb92, 180, Some(Color::DarkGray))),
            (Tok::Text, sw(0x2b2116, 234, Some(Color::Reset))),
            (Tok::Text2, sw(0x54442f, 238, Some(Color::DarkGray))),
            (Tok::Dim, sw(0x6e5c45, 240, Some(Color::DarkGray))),
            (Tok::Acc, sw(0x2a6449, 29, Some(Color::Green))),
            (Tok::AccSoft, sw(0xd5dfc3, 151, None)),
            (Tok::Gold, sw(0x7e500f, 94, Some(Color::Yellow))),
            (Tok::GoldSoft, sw(0xecd9a8, 223, None)),
            (Tok::Info, sw(0x2a5a86, 24, Some(Color::Blue))),
            (Tok::Warn, sw(0x8c4d00, 94, Some(Color::Yellow))),
            (Tok::Danger, sw(0x9a2a1f, 88, Some(Color::Red))),
            (Tok::Prem, sw(0x6b3a78, 60, Some(Color::Magenta))),
            (Tok::OnAcc, sw(0xfdf8ec, 255, Some(Color::White))),
            (Tok::DangerOn, sw(0xfdf8ec, 255, Some(Color::White))),
            (Tok::BarBorder, sw(0x857350, 95, Some(Color::DarkGray))),
            (Tok::BarShadow, sw(0xd5c59f, 187, None)),
            (Tok::PillHover, sw(0xd1bf94, 180, None)),
            (Tok::PillPressed, sw(0xece1c8, 224, None)),
            (Tok::ProgressTrack, sw(0xcdbb92, 180, None)),
            (Tok::BadgeStreamBg, sw(0xdbe1da, 253, None)),
        ],
    )
}

fn high_contrast() -> Theme {
    Theme::builtin(
        "high-contrast",
        "High Contrast",
        Kind::Dark,
        (
            "Hitam pekat, teks putih, aksen terang — semua teks ≥ 7:1.",
            "Pure black, white text, bright accents — all text ≥ 7:1.",
        ),
        &[
            (Tok::Bg0, sw(0x000000, 16, None)),
            (Tok::Bg1, sw(0x000000, 16, None)),
            (Tok::Bg2, sw(0x0b0b0b, 232, None)),
            (Tok::Bg3, sw(0x1c1c1c, 234, None)),
            (Tok::Sel, sw(0x0b3d91, 24, Some(Color::Green))),
            (Tok::Border, sw(0x8a8a8a, 245, Some(Color::Gray))),
            (Tok::Text, sw(0xffffff, 231, Some(Color::Reset))),
            (Tok::Text2, sw(0xe6e6e6, 254, Some(Color::Reset))),
            (Tok::Dim, sw(0xc4c4c4, 251, Some(Color::Gray))),
            (Tok::Acc, sw(0x22e58a, 42, Some(Color::LightGreen))),
            (Tok::AccSoft, sw(0x00331f, 234, None)),
            (Tok::Gold, sw(0xffd54a, 221, Some(Color::LightYellow))),
            (Tok::GoldSoft, sw(0x332a00, 234, None)),
            (Tok::Info, sw(0x6fd0ff, 81, Some(Color::LightCyan))),
            (Tok::Warn, sw(0xffb020, 214, Some(Color::LightYellow))),
            (Tok::Danger, sw(0xff7a7a, 210, Some(Color::LightRed))),
            (Tok::Prem, sw(0xe6a8ff, 183, Some(Color::LightMagenta))),
            (Tok::OnAcc, sw(0x000000, 16, Some(Color::Black))),
            (Tok::DangerOn, sw(0x000000, 16, Some(Color::Black))),
            (Tok::BarBorder, sw(0xffffff, 231, Some(Color::White))),
            (Tok::BarShadow, sw(0x000000, 16, None)),
            (Tok::PillHover, sw(0x3a3a3a, 237, None)),
            (Tok::PillPressed, sw(0x000000, 16, None)),
            (Tok::ProgressTrack, sw(0x5c5c5c, 59, None)),
            (Tok::BadgeStreamBg, sw(0x002033, 234, None)),
        ],
    )
}

fn night_sea() -> Theme {
    Theme::builtin(
        "night-sea",
        "Night Sea",
        Kind::Dark,
        (
            "Biru malam yang tenang, aksen biru langit dan pasir.",
            "Calm night blue with sky-blue and sand accents.",
        ),
        &[
            (Tok::Bg0, sw(0x0d1320, 233, None)),
            (Tok::Bg1, sw(0x121a2a, 234, None)),
            (Tok::Bg2, sw(0x182235, 235, None)),
            (Tok::Bg3, sw(0x1f2b42, 236, None)),
            (Tok::Sel, sw(0x23406b, 24, Some(Color::Green))),
            (Tok::Border, sw(0x2a3650, 237, Some(Color::DarkGray))),
            (Tok::Text, sw(0xe6ecf5, 255, Some(Color::Reset))),
            (Tok::Text2, sw(0xa9b6cc, 146, Some(Color::Gray))),
            (Tok::Dim, sw(0x7f8ca3, 103, Some(Color::DarkGray))),
            (Tok::Acc, sw(0x5aa9e6, 74, Some(Color::Cyan))),
            (Tok::AccSoft, sw(0x16304a, 236, None)),
            (Tok::Gold, sw(0xe3c27a, 180, Some(Color::Yellow))),
            (Tok::GoldSoft, sw(0x2b2618, 235, None)),
            (Tok::Info, sw(0x7fd1c7, 116, Some(Color::LightBlue))),
            (Tok::Warn, sw(0xf0b35a, 215, Some(Color::Yellow))),
            (Tok::Danger, sw(0xf07878, 210, Some(Color::Red))),
            (Tok::Prem, sw(0xc3a0f0, 147, Some(Color::Magenta))),
            (Tok::OnAcc, sw(0x06101c, 233, Some(Color::Black))),
            (Tok::DangerOn, sw(0x1a0808, 233, Some(Color::Black))),
            (Tok::BarBorder, sw(0x7387a6, 67, Some(Color::Gray))),
            (Tok::BarShadow, sw(0x070b13, 232, None)),
            (Tok::PillHover, sw(0x34456a, 239, None)),
            (Tok::PillPressed, sw(0x101827, 234, None)),
            (Tok::ProgressTrack, sw(0x33425e, 238, None)),
            (Tok::BadgeStreamBg, sw(0x1a2e3a, 236, None)),
        ],
    )
}

/// The six built-in themes, in Ctrl+T cycle order.
pub fn builtins() -> Vec<Theme> {
    vec![
        madinah_night(),
        dawn(),
        charcoal(),
        mushaf(),
        high_contrast(),
        night_sea(),
    ]
}
