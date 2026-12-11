//! Built-in palettes embedded from data/themes in cycle order.

use anyhow::{anyhow, ensure, Context, Result};
use toml::{Table, Value};

use crate::text::labels::{t, Lang};

use super::theme::{Kind, Theme, Tok, DEFAULT_THEME};
use super::theme_file::parse_swatch;

const RESOURCES: &[(&str, &str)] = &[
    (
        DEFAULT_THEME,
        include_str!("../../data/themes/madinah-night.toml"),
    ),
    ("dawn", include_str!("../../data/themes/dawn.toml")),
    ("charcoal", include_str!("../../data/themes/charcoal.toml")),
    ("mushaf", include_str!("../../data/themes/mushaf.toml")),
    (
        "high-contrast",
        include_str!("../../data/themes/high-contrast.toml"),
    ),
    ("night-sea", include_str!("../../data/themes/night-sea.toml")),
];

pub(super) fn builtins() -> Vec<Theme> {
    RESOURCES
        .iter()
        .map(|(id, text)| {
            load(id, text).unwrap_or_else(|error| panic!("Invalid built-in theme {id}: {error:#}"))
        })
        .collect()
}

fn load(id: &str, text: &str) -> Result<Theme> {
    let theme = text.parse::<Table>()?;
    let meta = table(&theme, "meta")?;
    let name = meta
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.trim().is_empty())
        .context("Missing theme name")?;
    let kind = meta
        .get("kind")
        .and_then(Value::as_str)
        .and_then(Kind::parse)
        .context("Invalid theme kind")?;
    let colors = table(&theme, "colors")?;
    let mut tokens = Vec::with_capacity(colors.len());
    for (key, value) in colors {
        let token = Tok::from_key(key).ok_or_else(|| anyhow!("Unknown token {key}"))?;
        ensure!(
            token.key() == key,
            "Use the canonical key {} for {key}",
            token.key()
        );
        let swatch =
            parse_swatch(value, |_| None, None).map_err(|error| anyhow!("Invalid color {key}: {error}"))?;
        tokens.push((token, swatch));
    }
    for token in Tok::ALL.iter().filter(|token| token.derived_from().is_none()) {
        ensure!(colors.contains_key(token.key()), "Missing color {}", token.key());
    }
    let description_key = format!("theme.description_{}", id.replace('-', "_"));
    Ok(Theme::builtin(
        id,
        name,
        kind,
        (t(&description_key, Lang::Id), t(&description_key, Lang::En)),
        &tokens,
    ))
}

fn table<'a>(theme: &'a Table, section: &str) -> Result<&'a Table> {
    theme
        .get(section)
        .and_then(Value::as_table)
        .ok_or_else(|| anyhow!("Missing [{section}] section"))
}
