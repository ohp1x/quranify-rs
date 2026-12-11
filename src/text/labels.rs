//! UI language (i18n): English (default) or Indonesian.
//!
//! Interface messages live in the bundled TOML files under `data/locales/`.
//! `--lang` > `QURANIFY_LANG` > `settings.toml` (`ui_lang`) > English.

use std::collections::BTreeMap;
use std::sync::LazyLock;

/// Environment variable that selects the UI language.
pub const LANG_ENV: &str = "QURANIFY_LANG";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    Id,
    #[default]
    En,
}

/// Where the active UI language came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LangSource {
    Flag,
    Env,
    Settings,
    Default,
}

impl Lang {
    /// All supported languages, in Settings cycle order.
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Id];

    /// Strict parse of a language code or name; `None` if unknown.
    pub fn from_code(s: &str) -> Option<Lang> {
        match s.trim().to_lowercase().replace('_', "-").as_str() {
            "en" | "eng" | "english" | "en-us" | "en-gb" => Some(Lang::En),
            "id" | "ind" | "indonesian" | "indonesia" | "bahasa" | "id-id" => Some(Lang::Id),
            _ => None,
        }
    }

    /// Lenient parse: unknown or empty values fall back to English.
    pub fn parse(s: &str) -> Lang {
        Lang::from_code(s).unwrap_or_default()
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Id => "id",
            Lang::En => "en",
        }
    }

    /// Native display name (shown in Settings).
    pub fn native_name(self) -> &'static str {
        t("locale.native_name", self)
    }

    /// Next language in the Settings cycle.
    pub fn next(self) -> Lang {
        let i = Lang::ALL.iter().position(|l| *l == self).unwrap_or(0);
        Lang::ALL[(i + 1) % Lang::ALL.len()]
    }
}

/// Resolve the UI language: `flag` > `env` > `settings` > English.
/// Unknown values at one level are skipped (the next level is tried).
pub fn resolve(flag: Option<&str>, env: Option<&str>, settings: &str) -> (Lang, LangSource) {
    if let Some(l) = flag.and_then(Lang::from_code) {
        return (l, LangSource::Flag);
    }
    if let Some(l) = env.and_then(Lang::from_code) {
        return (l, LangSource::Env);
    }
    if let Some(l) = Lang::from_code(settings) {
        return (l, LangSource::Settings);
    }
    (Lang::default(), LangSource::Default)
}

/// [`resolve`] with `QURANIFY_LANG` read from the process environment.
pub fn resolve_from_env(flag: Option<&str>, settings: &str) -> (Lang, LangSource) {
    let env = std::env::var(LANG_ENV).ok();
    resolve(flag, env.as_deref(), settings)
}

type Messages = BTreeMap<String, BTreeMap<String, String>>;

static ENGLISH: LazyLock<Messages> = LazyLock::new(|| {
    toml::from_str(include_str!("../../data/locales/en.toml")).expect("valid English locale")
});
static INDONESIAN: LazyLock<Messages> = LazyLock::new(|| {
    toml::from_str(include_str!("../../data/locales/id.toml")).expect("valid Indonesian locale")
});

fn catalog(lang: Lang) -> &'static Messages {
    match lang {
        Lang::En => &ENGLISH,
        Lang::Id => &INDONESIAN,
    }
}

/// Look up a section-qualified message key. Missing translations use English.
pub fn t(key: &str, lang: Lang) -> &'static str {
    let Some((section, name)) = key.split_once('.') else {
        return "?";
    };
    let lookup = |lang| catalog(lang).get(section)?.get(name).map(String::as_str);
    lookup(lang).or_else(|| lookup(Lang::En)).unwrap_or("?")
}

/// Substitute named values in a message such as `"Track {number}"`.
/// Substituted values are treated as literal text.
pub fn format(key: &str, lang: Lang, values: &[(&str, &str)]) -> String {
    let mut rest = t(key, lang);
    let mut output = String::with_capacity(rest.len());
    while let Some((prefix, after_open)) = rest.split_once('{') {
        let Some((name, after_close)) = after_open.split_once('}') else {
            break;
        };
        output.push_str(prefix);
        if let Some((_, value)) = values.iter().find(|(key, _)| *key == name) {
            output.push_str(value);
        } else {
            output.push('{');
            output.push_str(name);
            output.push('}');
        }
        rest = after_close;
    }
    output.push_str(rest);
    output
}

/// All messages supplied by the specified locale.
pub fn messages(lang: Lang) -> impl Iterator<Item = &'static str> {
    catalog(lang)
        .values()
        .flat_map(|group| group.values().map(String::as_str))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn default_is_english() {
        assert_eq!(Lang::default(), Lang::En);
        assert_eq!(Lang::parse(""), Lang::En);
        assert_eq!(Lang::parse("klingon"), Lang::En);
        assert_eq!(t("nav.home", Lang::En), "Home");
        assert_eq!(t("nav.home", Lang::Id), "Beranda");
        assert_eq!(t("common.play_all", Lang::Id), "Putar semua");
        assert_eq!(t("missing.missing", Lang::En), "?");
    }

    #[test]
    fn parse_codes() {
        for s in ["en", "EN", "eng", "English", "en_US"] {
            assert_eq!(Lang::from_code(s), Some(Lang::En), "{s}");
        }
        for s in ["id", "ID", "ind", "Indonesian", "bahasa", "id-ID"] {
            assert_eq!(Lang::from_code(s), Some(Lang::Id), "{s}");
        }
        assert_eq!(Lang::from_code("fr"), None);
        assert_eq!(Lang::En.next(), Lang::Id);
        assert_eq!(Lang::Id.next(), Lang::En);
    }

    #[test]
    fn precedence_flag_env_settings_default() {
        assert_eq!(
            resolve(Some("id"), Some("en"), "en"),
            (Lang::Id, LangSource::Flag)
        );
        assert_eq!(resolve(None, Some("id"), "en"), (Lang::Id, LangSource::Env));
        assert_eq!(resolve(None, None, "id"), (Lang::Id, LangSource::Settings));
        assert_eq!(resolve(None, None, ""), (Lang::En, LangSource::Default));
        // invalid values fall through to the next level
        assert_eq!(resolve(Some("xx"), Some("id"), "en"), (Lang::Id, LangSource::Env));
        assert_eq!(resolve(None, Some(""), "id"), (Lang::Id, LangSource::Settings));
        assert_eq!(resolve(None, Some("zz"), "zz"), (Lang::En, LangSource::Default));
    }

    #[test]
    fn both_locales_define_the_same_messages_and_placeholders() {
        fn placeholders(message: &str) -> BTreeSet<&str> {
            message
                .split('{')
                .skip(1)
                .filter_map(|part| part.split_once('}'))
                .map(|(name, _)| name)
                .filter(|name| {
                    !name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                })
                .collect()
        }

        let en = catalog(Lang::En);
        let id = catalog(Lang::Id);
        assert!(en.keys().eq(id.keys()));
        for (section, messages) in en {
            let translated = &id[section];
            assert!(messages.keys().eq(translated.keys()), "{section}");
            for (key, english) in messages {
                let indonesian = &translated[key];
                assert!(!english.trim().is_empty(), "{section}.{key}: missing English");
                assert!(
                    !indonesian.trim().is_empty(),
                    "{section}.{key}: missing Indonesian"
                );
                assert_eq!(placeholders(english), placeholders(indonesian), "{section}.{key}");
            }
        }
    }

    #[test]
    fn template_values_are_inserted_without_interpolation() {
        assert_eq!(
            format("palette.theme_name", Lang::Id, &[("theme", "Dusk {theme}")]),
            "Tema: Dusk {theme}"
        );
    }
}
