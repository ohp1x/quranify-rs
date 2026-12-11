//! Display metadata shared by the reader and player bar.

use crate::player::sources::Origin;
use crate::text::labels::{self, t as translate, Lang};
use crate::text::rtl;
use crate::tui::app::App;

fn origin_label(o: Origin, lang: Lang) -> &'static str {
    match o {
        Origin::Local => translate("player.local_badge", lang),
        Origin::Quranify => translate("player.quranify_stream", lang),
        Origin::Stream => translate("player.mp3_stream", lang),
    }
}

/// (title, shaped Arabic name, meta) of the active track.
pub(in crate::tui) fn track_title(app: &App) -> Option<(String, String, String)> {
    let tr_ = app.current_track()?;
    let title = if tr_.surah > 0 {
        let name = if tr_.surah_name.is_empty() {
            labels::format(
                "reading.surah_number",
                app.lang,
                &[("surah", &tr_.surah.to_string())],
            )
        } else {
            tr_.surah_name.clone()
        };
        format!("{} {name}", tr_.surah)
    } else {
        tr_.surah_name.clone()
    };
    let ar = if tr_.surah_name_ar.is_empty() {
        app.catalog()
            .surah(tr_.surah)
            .map(|s| rtl::shape_arabic(&s.name_arabic, app.rtl))
            .unwrap_or_default()
    } else {
        rtl::shape_arabic(&tr_.surah_name_ar, app.rtl)
    };
    let mut meta = vec![tr_.reciter_name.clone()];
    let riw = if !tr_.riwayah.is_empty() {
        tr_.riwayah.clone()
    } else {
        tr_.moshaf_name.clone()
    };
    if !riw.is_empty() {
        meta.push(riw);
    }
    meta.push(origin_label(tr_.origin, app.lang).into());
    Some((title, ar, meta.join(" · ")))
}
