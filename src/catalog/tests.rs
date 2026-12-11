use std::fs;

use serde_json::json;

use super::*;
use crate::player::sources::Origin;
use crate::providers::quranify::{resolve_reciter_offline, resolve_story_offline, ResStatus};

#[tokio::test]
async fn local_catalog_preserves_valid_last_good_and_stable_streams() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("authorized.json");
    let data = json!({
        "reciters": [{
            "id": 10,
            "name": "Sample Reciter",
            "moshafs": [{
                "id": 1,
                "server": "https://streams.example.com/reciter/",
                "surah_list": [{"surah_id": 23, "surah_number": 1}]
            }],
            "collection_tracks": [
                {"title": "Preview", "audio_url": "https://streams.example.com/free.mp3"},
                {"title": "Signed", "audio_URL": "https://streams.example.com/file?token=signed-link-canary"}
            ]
        }],
        "surahs": [{"id": 1, "transliteration": "Al-Fatihah"}],
        "audio_stories": [
            {"id": 1, "access": "free", "free_audio_urls": {
                "en": "https://streams.example.com/sample.mp3",
                "ar": "https://user:password-canary@streams.example.com/preview.mp3"
            }},
            {"id": 2, "access": "gated", "free_audio_urls": {
                "en": "https://streams.example.com/locked-track-canary.mp3"
            }}
        ],
        "help_pages_en": [{
            "title": "Listening",
            "url": "https://www.example.com/help",
            "payload": "unrecognized-field-canary"
        }],
        "audio_data": "raw-audio-canary"
    });
    fs::write(&source, data.to_string()).unwrap();
    let store = CatalogStore::new(
        directory.path().join("cache"),
        Some(source.clone()),
        Some("http://unused.invalid/"),
    )
    .unwrap();
    assert!(store.is_local());
    assert!(matches!(store.cached(), Err(CatalogError::CacheMiss)));

    let snapshot = store.load_offline().await.unwrap();
    assert_eq!(snapshot.status, CatalogStatus::Fresh);
    assert!(snapshot.cache_warning.is_none());
    let cat = snapshot.catalog;
    let reciter = cat.reciter(10).unwrap();
    let track = &resolve_reciter_offline(reciter, Some(&[1]), None, &cat).tracks[0];
    assert_eq!(track.origin, Origin::Quranify);
    assert_eq!(track.source, "https://streams.example.com/reciter/23.mp3");
    assert_eq!(track.surah_name, "Al-Fatihah");
    assert_eq!(
        reciter.collection_tracks[0].audio_url.as_deref(),
        Some("https://streams.example.com/free.mp3")
    );
    assert!(reciter.collection_tracks[1].audio_url.is_none());
    assert!(resolve_story_offline(&cat.audio_stories[0], "ar").ok());
    assert_eq!(
        resolve_story_offline(&cat.audio_stories[1], "en").status,
        ResStatus::Gated
    );

    let cache_path = store.cache_path().unwrap();
    let cache = fs::read_to_string(cache_path).unwrap();
    assert!(!cache.contains("-canary"));
    assert!(!cache.contains("authorized.json"));
    fs::write(&source, br#"{"reciters":"invalid"}"#).unwrap();
    let stale = store.load(true).await.unwrap();
    assert!(matches!(stale.status, CatalogStatus::Stale { .. }));
    assert!(stale.catalog.reciter(10).is_some());
    assert_eq!(fs::read_to_string(cache_path).unwrap(), cache);

    fs::write(&source, br#"{"reciters":[]}"#).unwrap();
    let refreshed = store.load(false).await.unwrap();
    assert_eq!(refreshed.status, CatalogStatus::Fresh);
    assert!(refreshed.catalog.reciters.is_empty());
    assert!(store.cached().unwrap().catalog.reciters.is_empty());
}

#[tokio::test]
async fn offline_cache_is_scoped_to_the_configured_source() {
    let directory = tempfile::tempdir().unwrap();
    let cache_directory = directory.path().to_path_buf();
    let unconfigured = CatalogStore::new(cache_directory.clone(), None, None).unwrap();
    assert!(matches!(
        unconfigured.load(false).await,
        Err(CatalogError::Unconfigured)
    ));
    for unsafe_url in [
        "http://feed.example.com/catalog.json",
        "https://user:pass@feed.example.com/catalog.json",
        "https://feed.example.com/catalog.json?token=key",
        "https://feed.example.com/catalog.json#archive",
        "https://quranify.pro/api/unpublished",
    ] {
        assert!(matches!(
            CatalogStore::new(cache_directory.clone(), None, Some(unsafe_url)),
            Err(CatalogError::InvalidSource(_))
        ));
    }

    let a = CatalogStore::new(
        cache_directory.clone(),
        None,
        Some("https://feed.example.invalid/a.json"),
    )
    .unwrap();
    let b = CatalogStore::new(cache_directory, None, Some("https://feed.example.invalid/b.json")).unwrap();
    assert_ne!(a.cache_path(), b.cache_path());
    let key = &a.configured.as_ref().unwrap().key;
    let catalog = decode_catalog(br#"{"surahs":[{"id":1,"transliteration":"Al-Fatihah"}]}"#).unwrap();
    CacheEntry::new(key, catalog, Validators::default())
        .write(a.cache_path().unwrap())
        .unwrap();

    let current = a.load(false).await.unwrap();
    assert_eq!(current.status, CatalogStatus::Cached);
    assert!(current.catalog.surah(1).is_some());
    assert!(matches!(b.load_offline().await, Err(CatalogError::CacheMiss)));
    fs::copy(a.cache_path().unwrap(), b.cache_path().unwrap()).unwrap();
    assert!(matches!(
        b.load_offline().await,
        Err(CatalogError::InvalidCatalog(_))
    ));

    let cache_path = a.cache_path().unwrap();
    let mut expired: serde_json::Value = serde_json::from_slice(&fs::read(cache_path).unwrap()).unwrap();
    expired["verified_at"] = json!(0);
    fs::write(cache_path, expired.to_string()).unwrap();
    let saved = a.load_offline().await.unwrap();
    assert!(matches!(saved.status, CatalogStatus::Stale { .. }));
    assert!(saved.catalog.surah(1).is_some());
}

#[test]
fn default_feed_cache_expires_before_a_custom_feed_cache() {
    use std::time::{SystemTime, UNIX_EPOCH};

    let directory = tempfile::tempdir().unwrap();
    let catalog = decode_catalog(br#"{"surahs":[{"id":1}]}"#).unwrap();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    for (url, should_refresh) in [
        (DEFAULT_CATALOG_URL, true),
        ("https://feed.example.invalid/catalog.json", false),
    ] {
        let store = CatalogStore::new(directory.path().into(), None, Some(url)).unwrap();
        let configured = store.configured.as_ref().unwrap();
        assert_eq!(store.is_default_feed(), should_refresh);
        let mut entry = serde_json::to_value(CacheEntry::new(
            &configured.key,
            catalog.clone(),
            Validators::default(),
        ))
        .unwrap();
        entry["verified_at"] = json!(now - DEFAULT_CATALOG_TTL.as_secs() - 1);
        fs::write(&configured.cache_path, entry.to_string()).unwrap();

        let snapshot = store.cached().unwrap();
        assert_eq!(
            matches!(snapshot.status, CatalogStatus::Stale { .. }),
            should_refresh
        );
        assert!(snapshot.catalog.surah(1).is_some());
    }
}

#[tokio::test]
async fn remote_json_refresh_revalidates_and_replaces_a_snapshot() {
    let directory = tempfile::tempdir().unwrap();
    let store = CatalogStore::new(directory.path().into(), None, Some(DEFAULT_CATALOG_URL)).unwrap();
    let configured = store.configured.as_ref().unwrap();

    for (response, expected_surah, expected_etag) in [
        (
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nETag: \"first\"\r\nConnection: close\r\n\r\n{\"surahs\":[{\"id\":1}]}",
            1,
            None,
        ),
        (
            "HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n",
            1,
            Some("first"),
        ),
        (
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nETag: \"second\"\r\nConnection: close\r\n\r\n{\"surahs\":[{\"id\":2}]}",
            2,
            Some("first"),
        ),
    ] {
        let cached = CacheEntry::read(&configured.cache_path, &configured.key).ok();
        let validators = cached.as_ref().map(|entry| &entry.validators);
        let (result, request) = remote::tests::local_response(response, validators).await;
        assert_eq!(
            request.lines().find_map(|line| line.strip_prefix("if-none-match: ")),
            expected_etag.map(|etag| format!("\"{etag}\"")).as_deref(),
        );
        let (catalog, cache) = SourceUpdate::from_remote(result.unwrap())
            .await
            .unwrap()
            .resolve(cached)
            .unwrap();
        let updated = configured.finish_refresh(catalog, cache);
        assert!(updated.cache_warning.is_none());

        let saved = store.load_offline().await.unwrap();
        assert_eq!(saved.status, CatalogStatus::Cached);
        assert_eq!(saved.catalog.surahs.len(), 1);
        assert_eq!(saved.catalog.surahs[0].id, expected_surah);
    }
}

#[test]
fn rejects_unrelated_payloads_and_ambiguous_metadata() {
    for bytes in [
        br#"{"response":"ok"}"#.as_slice(),
        br#"{"surahs":[{"id":115}]}"#,
        br#"{"reciters":[{"id":1},{"id":1}]}"#,
        br#"{"surah_collections":[{"slug":"first"},{"slug":"first"}]}"#,
    ] {
        assert!(matches!(
            decode_catalog(bytes),
            Err(CatalogError::InvalidCatalog(_))
        ));
    }
}

#[tokio::test]
async fn no_store_returns_the_catalog_and_evicts_only_its_saved_snapshot() {
    use reqwest::header::{HeaderMap, HeaderValue, ETAG};

    let directory = tempfile::tempdir().unwrap();
    let store = CatalogStore::new(
        directory.path().to_path_buf(),
        None,
        Some("https://feed.example.invalid/catalog.json"),
    )
    .unwrap();
    let other = CatalogStore::new(
        directory.path().to_path_buf(),
        None,
        Some("https://feed.example.invalid/other.json"),
    )
    .unwrap();
    let configured = store.configured.as_ref().unwrap();
    let other_source = other.configured.as_ref().unwrap();
    let old = decode_catalog(br#"{"surahs":[{"id":1}]}"#).unwrap();
    CacheEntry::new(&other_source.key, old.clone(), Validators::default())
        .write(&other_source.cache_path)
        .unwrap();

    for (response, expected_surah) in [
        (
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: private\r\nCache-Control: No-Store\r\nConnection: close\r\n\r\n{\"surahs\":[{\"id\":2}]}",
            2,
        ),
        (
            "HTTP/1.1 304 Not Modified\r\nCache-Control: private, no-store\r\nConnection: close\r\n\r\n",
            1,
        ),
    ] {
        let headers = HeaderMap::from_iter([(ETAG, HeaderValue::from_static("\"existing\""))]);
        CacheEntry::new(&configured.key, old.clone(), Validators::from_headers(&headers))
            .write(&configured.cache_path)
            .unwrap();
        let existing = CacheEntry::read(&configured.cache_path, &configured.key).unwrap();
        let (response, request) =
            remote::tests::local_response(response, Some(&existing.validators)).await;
        assert!(request.contains("if-none-match: \"existing\""));
        let (catalog, cache) = SourceUpdate::from_remote(response.unwrap())
            .await
            .unwrap()
            .resolve(Some(existing))
            .unwrap();
        let snapshot = configured.finish_refresh(catalog, cache);
        assert_eq!(snapshot.status, CatalogStatus::Fresh);
        assert!(snapshot.catalog.surah(expected_surah).is_some());
        assert!(snapshot.cache_warning.is_none());
        assert!(matches!(store.load_offline().await, Err(CatalogError::CacheMiss)));
        assert!(other.cached().unwrap().catalog.surah(1).is_some());
    }
}
