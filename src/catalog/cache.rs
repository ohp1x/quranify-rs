use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::normalize::normalize;
use super::remote::Validators;
use super::{CatalogError, CACHE_TTL, MAX_CATALOG_BYTES};
use crate::quranify::QfCatalog;

const CACHE_VERSION: u32 = 1;
const MAX_CACHE_BYTES: usize = 16 * 1024 * 1024;

#[derive(Deserialize, Serialize)]
pub(super) struct CacheEntry {
    version: u32,
    source_key: String,
    verified_at: u64,
    pub(super) catalog: QfCatalog,
    #[serde(default)]
    pub(super) validators: Validators,
}

impl CacheEntry {
    pub(super) fn new(source_key: &str, catalog: QfCatalog, validators: Validators) -> Self {
        Self {
            version: CACHE_VERSION,
            source_key: source_key.to_owned(),
            verified_at: now(),
            catalog,
            validators,
        }
    }

    pub(super) fn is_fresh(&self) -> bool {
        now()
            .checked_sub(self.verified_at)
            .is_some_and(|age| age < CACHE_TTL.as_secs())
    }

    pub(super) fn read(path: &Path, source_key: &str) -> Result<Self, CatalogError> {
        let bytes = read_limited(path, MAX_CACHE_BYTES).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => CatalogError::CacheMiss,
            _ => CatalogError::Unavailable(format!("Could not read the catalog cache ({error}).")),
        })?;
        let mut entry: Self = serde_json::from_slice(&bytes)
            .map_err(|_| CatalogError::InvalidCatalog("Invalid catalog cache JSON.".into()))?;
        if entry.version != CACHE_VERSION || entry.source_key != source_key {
            return Err(CatalogError::InvalidCatalog(
                "The catalog cache does not match the configured source or format.".into(),
            ));
        }
        normalize(&mut entry.catalog)?;
        entry.validators.sanitize();
        Ok(entry)
    }

    pub(super) fn write(&self, path: &Path) -> io::Result<()> {
        let directory = path.parent().expect("catalog cache path has a directory");
        fs::create_dir_all(directory)?;
        let mut temp = tempfile::NamedTempFile::new_in(directory)?;
        {
            let mut writer = BufWriter::new(temp.as_file_mut());
            serde_json::to_writer(&mut writer, self)?;
            writer.flush()?;
        }
        if temp.as_file().metadata()?.len() > MAX_CACHE_BYTES as u64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Normalized catalog exceeds the cache size limit",
            ));
        }
        temp.as_file().sync_all()?;
        temp.persist(path)?;
        Ok(())
    }
}

pub(super) fn remove_cache(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

pub(super) fn read_catalog_file(path: &Path) -> Result<Vec<u8>, CatalogError> {
    read_limited(path, MAX_CATALOG_BYTES).map_err(|error| match error.kind() {
        io::ErrorKind::InvalidInput => {
            CatalogError::InvalidSource("QURANIFY_CATALOG_FILE must be a regular file.")
        }
        io::ErrorKind::InvalidData => CatalogError::InvalidCatalog(error.to_string()),
        _ => CatalogError::Unavailable(format!("Could not read QURANIFY_CATALOG_FILE ({error}).")),
    })
}

fn read_limited(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let metadata = fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Expected a regular file",
        ));
    }
    if metadata.len() > limit as u64 {
        return Err(size_limit_error(limit));
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    File::open(path)?.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(size_limit_error(limit));
    }
    Ok(bytes)
}

fn size_limit_error(limit: usize) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("Catalog exceeds the {} MiB size limit.", limit / (1024 * 1024)),
    )
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
