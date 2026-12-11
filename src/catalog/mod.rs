//! Runtime Quranify catalog from the project repository, a local file, or an HTTPS feed.

mod cache;
pub(crate) mod model;
mod normalize;
mod remote;

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::{StatusCode, Url};
use sha2::{Digest, Sha256};

use crate::paths::cache_dir;

use self::cache::{read_catalog_file, remove_cache, CacheEntry};
use self::normalize::{decode_catalog, stable_https};
use self::remote::{CachePolicy, RemoteCatalog, Validators};

pub use model::{
    canonical_type, find_reciter, find_story, items_json, Access, CollectionTrack, QfCatalog, QfMoshaf,
    QfReciter, QfSurah, ReciterCollection, SiteLanguage, Story, SurahCollection, SurahEntry, TYPES,
};

const CATALOG_FILE_ENV: &str = "QURANIFY_CATALOG_FILE";
const CATALOG_URL_ENV: &str = "QURANIFY_CATALOG_URL";
const DEFAULT_CATALOG_URL: &str =
    "https://raw.githubusercontent.com/upiksaleh/quranify-rs/refs/heads/main/data/quranify_catalog.json";
const DEFAULT_CATALOG_TTL: Duration = Duration::from_secs(5 * 60);
const CACHE_TTL: Duration = Duration::from_secs(24 * 60 * 60);
const MAX_CATALOG_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogStatus {
    /// Loaded from the configured source or revalidated with the remote source.
    Fresh,
    /// Loaded from a saved snapshot within the refresh interval.
    Cached,
    /// Loaded from an older snapshot or after a refresh failure.
    Stale { reason: String },
}

#[derive(Debug, Clone)]
pub struct CatalogSnapshot {
    pub catalog: QfCatalog,
    pub status: CatalogStatus,
    /// A cache update failure after the catalog itself loaded successfully.
    pub cache_warning: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    Unconfigured,
    InvalidSource(&'static str),
    CacheMiss,
    Unavailable(String),
    InvalidCatalog(String),
    Rejected(StatusCode),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unconfigured => formatter.write_str(
                "Configure QURANIFY_CATALOG_FILE or QURANIFY_CATALOG_URL with an authorized Quranify catalog.",
            ),
            Self::InvalidSource(message) => formatter.write_str(message),
            Self::CacheMiss => formatter.write_str("No cached catalog for the configured source."),
            Self::Unavailable(message) | Self::InvalidCatalog(message) => formatter.write_str(message),
            Self::Rejected(status) => {
                write!(formatter, "The catalog URL returned HTTP {}.", status.as_u16())
            }
        }
    }
}

impl std::error::Error for CatalogError {}

#[derive(Clone)]
enum Source {
    File(PathBuf),
    Url(Url),
}

impl Source {
    fn is_default_feed(&self) -> bool {
        matches!(self, Self::Url(url) if url.as_str() == DEFAULT_CATALOG_URL)
    }

    fn cache_ttl(&self) -> Duration {
        if self.is_default_feed() {
            DEFAULT_CATALOG_TTL
        } else {
            CACHE_TTL
        }
    }

    fn key(&self) -> String {
        let mut digest = Sha256::new();
        match self {
            Self::File(path) => {
                digest.update(b"file\0");
                digest.update(path.as_os_str().as_encoded_bytes());
            }
            Self::Url(url) => {
                digest.update(b"https\0");
                digest.update(url.as_str().as_bytes());
            }
        }
        format!("{:x}", digest.finalize())
    }

    async fn refresh(&self, previous: Option<&Validators>) -> Result<SourceUpdate, CatalogError> {
        match self {
            Self::File(path) => {
                let path = path.clone();
                let catalog = background(move || decode_catalog(&read_catalog_file(&path)?)).await?;
                Ok(SourceUpdate::Loaded(
                    Box::new(catalog),
                    CachePolicy::Store(Validators::default()),
                ))
            }
            Self::Url(url) => {
                SourceUpdate::from_remote(remote::fetch(&remote::client()?, url, previous).await?).await
            }
        }
    }
}

enum SourceUpdate {
    Loaded(Box<QfCatalog>, CachePolicy),
    Revalidated(CachePolicy),
}

impl SourceUpdate {
    async fn from_remote(response: RemoteCatalog) -> Result<Self, CatalogError> {
        match response {
            RemoteCatalog::Modified { bytes, cache } => {
                let catalog = background(move || decode_catalog(&bytes)).await?;
                Ok(Self::Loaded(Box::new(catalog), cache))
            }
            RemoteCatalog::NotModified(cache) => Ok(Self::Revalidated(cache)),
        }
    }

    fn resolve(self, previous: Option<CacheEntry>) -> Result<(QfCatalog, CachePolicy), CatalogError> {
        match self {
            Self::Loaded(catalog, cache) => Ok((*catalog, cache)),
            Self::Revalidated(cache) => {
                let entry = previous.ok_or(CatalogError::CacheMiss)?;
                Ok((entry.catalog, cache.with_previous(entry.validators)))
            }
        }
    }
}

#[derive(Clone)]
struct ConfiguredSource {
    source: Source,
    key: String,
    cache_path: PathBuf,
}

impl ConfiguredSource {
    fn finish_refresh(&self, catalog: QfCatalog, cache: CachePolicy) -> CatalogSnapshot {
        let (catalog, cache_warning) = match cache {
            CachePolicy::Store(validators) => {
                let entry = CacheEntry::new(&self.key, catalog, validators);
                let warning = entry
                    .write(&self.cache_path)
                    .err()
                    .map(|error| format!("Could not save the catalog cache ({error})."));
                (entry.catalog, warning)
            }
            CachePolicy::NoStore => {
                let warning = remove_cache(&self.cache_path)
                    .err()
                    .map(|error| format!("Could not remove the catalog cache ({error})."));
                (catalog, warning)
            }
        };
        CatalogSnapshot {
            catalog,
            status: CatalogStatus::Fresh,
            cache_warning,
        }
    }
}

#[derive(Clone)]
pub struct CatalogStore {
    configured: Option<ConfiguredSource>,
}

impl CatalogStore {
    /// Prefer a local file or HTTPS override, then the catalog in the project repository.
    pub fn from_env() -> Result<Self, CatalogError> {
        let file = std::env::var_os(CATALOG_FILE_ENV)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let url = if file.is_none() {
            std::env::var_os(CATALOG_URL_ENV)
                .filter(|value| !value.is_empty())
                .map(|value| {
                    value
                        .into_string()
                        .map_err(|_| CatalogError::InvalidSource("QURANIFY_CATALOG_URL must be valid UTF-8."))
                })
                .transpose()?
        } else {
            None
        };
        Self::new(
            cache_dir().join("quranify-meta"),
            file,
            Some(url.as_deref().unwrap_or(DEFAULT_CATALOG_URL)),
        )
    }

    /// Use the given cache directory and source configuration.
    pub fn new(
        cache_directory: PathBuf,
        file: Option<PathBuf>,
        url: Option<&str>,
    ) -> Result<Self, CatalogError> {
        let source = if let Some(file) = file {
            let absolute = std::path::absolute(file)
                .map_err(|_| CatalogError::InvalidSource("Could not resolve QURANIFY_CATALOG_FILE."))?;
            Some(Source::File(absolute))
        } else if let Some(url) = url {
            Some(Source::Url(stable_https(url).ok_or(CatalogError::InvalidSource(
                "QURANIFY_CATALOG_URL must be an HTTPS JSON endpoint without credentials, a query, or a fragment.",
            ))?))
        } else {
            None
        };
        Ok(Self {
            configured: source.map(|source| {
                let key = source.key();
                let cache_path = cache_directory.join(format!("{key}.json"));
                ConfiguredSource {
                    source,
                    key,
                    cache_path,
                }
            }),
        })
    }

    pub fn is_configured(&self) -> bool {
        self.configured.is_some()
    }

    pub fn is_local(&self) -> bool {
        self.configured
            .as_ref()
            .is_some_and(|configured| matches!(configured.source, Source::File(_)))
    }

    pub(crate) fn is_default_feed(&self) -> bool {
        self.configured
            .as_ref()
            .is_some_and(|configured| configured.source.is_default_feed())
    }

    pub fn cache_path(&self) -> Option<&Path> {
        self.configured
            .as_ref()
            .map(|configured| configured.cache_path.as_path())
    }

    /// Read the last validated snapshot for the configured source from disk.
    pub fn cached(&self) -> Result<CatalogSnapshot, CatalogError> {
        let configured = self.configured.as_ref().ok_or(CatalogError::Unconfigured)?;
        CacheEntry::read(&configured.cache_path, &configured.key)
            .map(|entry| cached_snapshot(entry, configured.source.cache_ttl()))
    }

    /// Read a configured local file or use the saved snapshot of an HTTPS source.
    pub async fn load_offline(&self) -> Result<CatalogSnapshot, CatalogError> {
        if self.is_local() {
            self.load(false).await
        } else {
            let store = self.clone();
            background(move || store.cached()).await
        }
    }

    /// Read a local file or refresh a remote catalog when its cache has expired.
    pub async fn load(&self, force_refresh: bool) -> Result<CatalogSnapshot, CatalogError> {
        let configured = self.configured.as_ref().ok_or(CatalogError::Unconfigured)?;
        let ttl = configured.source.cache_ttl();
        let cache_path = configured.cache_path.clone();
        let cache_key = configured.key.clone();
        let cached = match background(move || CacheEntry::read(&cache_path, &cache_key)).await {
            Ok(entry) if !force_refresh && !self.is_local() && entry.is_fresh(ttl) => {
                return Ok(cached_snapshot(entry, ttl));
            }
            result => result.ok(),
        };

        let previous = cached.as_ref().map(|entry| &entry.validators);
        let update = match configured.source.refresh(previous).await {
            Ok(update) => update,
            Err(error) => {
                return match cached {
                    Some(entry)
                        if matches!(
                            error,
                            CatalogError::Unavailable(_) | CatalogError::InvalidCatalog(_)
                        ) =>
                    {
                        Ok(CatalogSnapshot {
                            catalog: entry.catalog,
                            status: CatalogStatus::Stale {
                                reason: error.to_string(),
                            },
                            cache_warning: None,
                        })
                    }
                    _ => Err(error),
                };
            }
        };
        let (catalog, cache) = update.resolve(cached)?;
        let configured = configured.clone();
        background(move || Ok(configured.finish_refresh(catalog, cache))).await
    }
}

fn cached_snapshot(entry: CacheEntry, ttl: Duration) -> CatalogSnapshot {
    let status = if entry.is_fresh(ttl) {
        CatalogStatus::Cached
    } else {
        CatalogStatus::Stale {
            reason: "The catalog cache is past its refresh interval.".into(),
        }
    };
    CatalogSnapshot {
        catalog: entry.catalog,
        status,
        cache_warning: None,
    }
}

async fn background<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, CatalogError> + Send + 'static,
) -> Result<T, CatalogError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| CatalogError::Unavailable("The catalog operation could not complete.".into()))?
}

#[cfg(test)]
mod tests;
