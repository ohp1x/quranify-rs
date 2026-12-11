//! Catalog lifecycle and local diagnostics.

use crate::catalog::{CatalogError, CatalogSnapshot, CatalogStatus, CatalogStore};
use crate::paths::{self, Settings};
use crate::player::backends::detect_backend;

pub(super) async fn load(offline: bool) -> Result<CatalogSnapshot, CatalogError> {
    let store = CatalogStore::from_env()?;
    let snapshot = if offline {
        store.load_offline().await?
    } else {
        store.load(false).await?
    };
    if let CatalogStatus::Stale { reason } = &snapshot.status {
        eprintln!("Using cached Quranify metadata: {reason}");
    }
    if let Some(warning) = &snapshot.cache_warning {
        eprintln!("{warning}");
    }
    Ok(snapshot)
}

pub(super) fn status() -> i32 {
    let store = match CatalogStore::from_env() {
        Ok(store) => store,
        Err(error) => {
            eprintln!("Quranify catalog: {error}");
            return 1;
        }
    };
    if !store.is_configured() {
        println!("Quranify catalog: no source configured.");
        println!("Set QURANIFY_CATALOG_FILE or QURANIFY_CATALOG_URL to an authorized catalog feed.");
        return 0;
    }
    let source = if store.is_local() {
        "local file"
    } else {
        "HTTPS feed"
    };
    println!("Source: {source}");
    if let Some(path) = store.cache_path() {
        println!("Cache: {}", path.display());
    }
    match store.cached() {
        Ok(snapshot) => {
            let freshness = if matches!(snapshot.status, CatalogStatus::Cached) {
                "fresh"
            } else {
                "expired"
            };
            println!(
                "Cached: {} reciters ({freshness})",
                snapshot.catalog.reciters.len()
            );
        }
        Err(CatalogError::CacheMiss) => {
            println!("Cache is empty. Load the catalog with `quranify catalog refresh`.")
        }
        Err(error) => {
            eprintln!("Quranify catalog: {error}");
            return 1;
        }
    }
    0
}

pub(super) async fn refresh(offline: bool) -> i32 {
    let result = async {
        let store = CatalogStore::from_env()?;
        if offline && store.is_configured() && !store.is_local() {
            eprintln!("Refreshing an HTTPS feed requires a network connection.");
            return Ok(1);
        }
        let snapshot = store.load(true).await?;
        if let CatalogStatus::Stale { reason } = snapshot.status {
            eprintln!("Refresh failed. The previous catalog is available: {reason}");
            return Ok(1);
        }
        if let Some(warning) = snapshot.cache_warning {
            eprintln!("{warning}");
            return Ok(1);
        }
        println!(
            "Loaded {} reciters, {} collections, and {} stories.",
            snapshot.catalog.reciters.len(),
            snapshot.catalog.surah_collections.len(),
            snapshot.catalog.audio_stories.len(),
        );
        Ok::<_, CatalogError>(0)
    }
    .await;
    result.unwrap_or_else(|error| {
        eprintln!("Quranify catalog: {error}");
        1
    })
}

pub(super) fn doctor(settings: &Settings) -> i32 {
    println!("Quranify {}", env!("CARGO_PKG_VERSION"));
    println!("Settings: {}", paths::settings_path().display());
    println!("Cache directory: {}", paths::cache_dir().display());
    println!("Downloads: {}", settings.out_path().display());
    println!(
        "Language: {}",
        crate::text::labels::Lang::parse(&settings.ui_lang).native_name()
    );
    println!("Theme: {}", settings.theme);
    match detect_backend(None) {
        Some(backend) => println!("Player: {} ({})", backend.kind, backend.path.display()),
        None => println!("Player: missing. Install mpv, ffplay, mpg123, or VLC to listen."),
    }
    status()
}
