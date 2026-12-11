//! Theme inspection commands.

use super::ThemesArgs;
use crate::paths::Settings;

pub(super) fn cmd_themes(a: ThemesArgs, flag: Option<&str>, settings: &Settings) -> i32 {
    use crate::tui::theme::Tok;
    use crate::tui::theme_file::{self, Catalog};
    let dir = crate::paths::config_dir().join("themes");
    let cat = Catalog::load(&dir);
    let env = std::env::var("QURANIFY_THEME")
        .ok()
        .filter(|s| !s.trim().is_empty());
    let r = theme_file::resolve(flag, env.as_deref(), settings, None, &cat);
    if let Some(name) = a.name {
        let r1 = theme_file::resolve(Some(&name), None, settings, None, &cat);
        if r1.source != theme_file::Source::Flag {
            eprintln!("Theme \"{name}\" not found. Try: quranify themes");
            return 1;
        }
        let t = &r1.theme;
        println!("{} ({}) · {}", t.name, t.id, t.kind.label(false));
        println!("{}", t.describe(false));
        if let Some(p) = &t.path {
            println!("file: {}", p.display());
        }
        if let Some(b) = &t.extends {
            println!("extends: {b}");
        }
        let base = t.extends.as_deref().and_then(|b| cat.find(b));
        if base.is_some() {
            println!("(* = differs from the base theme)");
        }
        for tok in Tok::ALL {
            let s = t.get(*tok);
            let changed = base.is_some_and(|b| b.get(*tok) != s);
            let mark = if changed { "*" } else { " " };
            println!(
                "  {mark} {:<22} {}  256:{:<3} 16:{}",
                tok.key(),
                s.hex(),
                s.idx,
                s.ansi.map(|c| format!("{c:?}")).unwrap_or_else(|| "-".into())
            );
        }
        let mut extra: Vec<&String> = cat.warnings_for(t);
        for x in &r1.warnings {
            if !cat.warnings.contains(x) && !extra.contains(&x) {
                extra.push(x);
            }
        }
        for x in extra {
            println!("⚠ {x}");
        }
        return 0;
    }
    println!("Themes (Ctrl+T in the TUI to switch; * = active):");
    for t in &cat.themes {
        let on = if t.id == r.theme.id { "*" } else { " " };
        let src = if t.is_custom() { "custom" } else { "built-in" };
        println!(
            "  {on} {:<16} {:<18} {} {:<6} {src}",
            t.id,
            t.name,
            t.kind.icon(),
            t.kind.label(false)
        );
    }
    println!();
    println!("Custom theme folder: {}", dir.display());
    println!("Precedence: --theme > QURANIFY_THEME > settings.toml > madinah-night");
    for x in &r.warnings {
        println!("⚠ {x}");
    }
    0
}
