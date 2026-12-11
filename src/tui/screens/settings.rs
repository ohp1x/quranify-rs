use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::text::labels::{self, t as translate, Lang};
use crate::text::rtl::{self, RtlMode};
use crate::tui::app::{App, SETTING_KEYS};
use crate::tui::layout::pad_to;
use crate::tui::mouse::{Hit, Hits, ListId};
use crate::tui::theme::{self, icon, Icon, Tok};
use crate::tui::widgets::primitives::{put, tint};

fn setting_label(key: &str, lang: Lang) -> (&'static str, &'static str) {
    match key {
        "ui_lang" => (
            translate("settings.ui_lang", lang),
            translate("settings.language_options", lang),
        ),
        "theme" => (
            translate("theme.title", lang),
            translate("settings.theme_picker_hint", lang),
        ),
        "theme_auto" => (
            translate("theme.follow_terminal", lang),
            translate("settings.theme_auto_hint", lang),
        ),
        "mouse" => (
            translate("settings.mouse", lang),
            translate("settings.mouse_hint", lang),
        ),
        "media_controls" => (
            translate("settings.media_controls", lang),
            translate("settings.media_controls_hint", lang),
        ),
        "rtl_mode" => (translate("settings.rtl_mode", lang), ""),
        "arabic_script" => (
            translate("settings.arabic_script", lang),
            translate("settings.script_options", lang),
        ),
        "show_harakat" => (translate("settings.show_harakat", lang), ""),
        "ayah_marker" => (
            translate("settings.ayah_marker", lang),
            translate("settings.marker_options", lang),
        ),
        "lang" => (translate("settings.reciter_language", lang), "eng / ar"),
        "out_dir" => (translate("settings.download_folder", lang), "MP3Quran / Tanzil"),
        "workers" => (translate("settings.workers", lang), "1–16"),
        _ => (translate("settings.min_free_space", lang), ""),
    }
}

fn rtl_mode_label(app: &App) -> String {
    let lang = app.lang;
    let mode = app.rtl_mode();
    let (native, why) = rtl::terminal_native_bidi(&|k| std::env::var(k).ok());
    match mode {
        RtlMode::Shape => translate("settings.rtl_shape", lang).to_string(),
        RtlMode::Off => translate("settings.rtl_off", lang).to_string(),
        RtlMode::Auto => {
            let key = if native {
                "settings.rtl_native"
            } else {
                "settings.rtl_shaped"
            };
            labels::format(
                "settings.rtl_auto_explanation",
                lang,
                &[("reason", why), ("mode", translate(key, lang))],
            )
        }
    }
}

pub(in crate::tui) fn draw_settings(buf: &mut Buffer, app: &App, area: Rect, hits: &mut Hits) {
    let lang = app.lang;
    let groups: [(&str, std::ops::Range<usize>); 3] = [
        (translate("settings.display_group", lang), 0..5),
        (translate("settings.arabic_group", lang), 5..9),
        (translate("settings.downloads_group", lang), 9..SETTING_KEYS.len()),
    ];
    // virtual rows: (Some(i) setting | None heading, text)
    let mut lines: Vec<(Option<usize>, String)> = Vec::new();
    for (title, range) in groups.iter() {
        if !lines.is_empty() {
            lines.push((None, String::new()));
        }
        lines.push((None, title.to_string()));
        for i in range.clone() {
            lines.push((Some(i), String::new()));
        }
    }
    lines.push((None, String::new()));
    lines.push((
        None,
        labels::format(
            "settings.colors_hint",
            lang,
            &[("profile", theme::profile().label(lang == Lang::Id))],
        ),
    ));
    let x0 = area.x + 2;
    let w = area.width.saturating_sub(4);
    let lw = (w / 3).clamp(14, 26);
    let visible = area.height as usize;
    let sel_line = lines
        .iter()
        .position(|(i, _)| *i == Some(app.settings_sel))
        .unwrap_or(0);
    let offset = hits.view_offset(ListId::Settings, sel_line, lines.len(), visible);
    hits.push(area, Hit::Area(ListId::Settings));
    for (k, (idx, text)) in lines.iter().enumerate().skip(offset).take(visible) {
        let y = area.y + (k - offset) as u16;
        match idx {
            None if text.is_empty() => {}
            None if k + 1 == lines.len() => {
                put(buf, x0, y, text, theme::fg(Tok::Dim), w);
            }
            None => {
                put(buf, x0, y, text, theme::bold(Tok::Gold), w);
            }
            Some(i) => {
                let i = *i;
                let line = Rect::new(area.x, y, area.width, 1);
                let sel = i == app.settings_sel;
                if sel {
                    tint(buf, line, theme::selected());
                    put(buf, area.x, y, icon(Icon::Bar), theme::fg(Tok::Acc), 1);
                }
                let key = SETTING_KEYS[i];
                let (label, desc) = setting_label(key, lang);
                let lst = if sel {
                    theme::bold(Tok::Text)
                } else {
                    theme::fg(Tok::Text)
                };
                put(buf, x0, y, &pad_to(label, lw as usize), lst, lw);
                let value = if key == "rtl_mode" {
                    rtl_mode_label(app)
                } else {
                    app.setting_value(i)
                };
                let vw = put(
                    buf,
                    x0 + lw + 1,
                    y,
                    &value,
                    theme::fg(Tok::Acc),
                    w.saturating_sub(lw + 1),
                );
                let dx = x0 + lw + 3 + vw;
                if !desc.is_empty() && dx + 8 < x0 + w {
                    put(buf, dx, y, desc, theme::fg(Tok::Dim), (x0 + w).saturating_sub(dx));
                }
                hits.push(
                    line,
                    Hit::Row {
                        list: ListId::Settings,
                        index: i,
                    },
                );
            }
        }
    }
}
