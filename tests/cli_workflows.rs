use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn quranify(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_quranify"));
    command
        .current_dir(root)
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env_remove("QURANIFY_CATALOG_FILE")
        .env_remove("QURANIFY_CATALOG_URL");
    command
}

fn stdout(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn catalog_defaults_to_github_and_honors_an_https_override() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let result = quranify(root).args(["catalog", "status"]).output().unwrap();
    let status = stdout(&result);
    assert!(status.contains("Source: GitHub (default)"));
    assert!(status.contains("Cache is empty"));
    let result = quranify(root)
        .env(
            "QURANIFY_CATALOG_URL",
            "https://feed.example.invalid/catalog.json",
        )
        .args(["catalog", "status"])
        .output()
        .unwrap();
    let custom = stdout(&result);
    assert!(custom.contains("Source: HTTPS feed"));
    assert_ne!(
        status.lines().find(|line| line.starts_with("Cache:")),
        custom.lines().find(|line| line.starts_with("Cache:")),
    );
    let result = quranify(root)
        .args(["--offline", "catalog", "refresh"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).contains("requires a network connection"));
}

#[test]
fn catalog_commands_validate_and_reuse_the_same_source() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let feed = root.join("feed.json");
    fs::write(&feed, br#"{"reciters":[{"id":7,"name":"Example Reciter"}],"audio_stories":[{"id":1,"title":"Locked Story","access":"gated"}]}"#).unwrap();
    let mut command = quranify(root);
    let result = command
        .env("QURANIFY_CATALOG_FILE", &feed)
        .env("QURANIFY_CATALOG_URL", "http://ignored.invalid/catalog.json")
        .args(["--offline", "catalog", "refresh"])
        .output()
        .unwrap();
    assert!(stdout(&result).contains("Loaded 1 reciters"));

    fs::write(&feed, b"invalid JSON").unwrap();
    let result = quranify(root)
        .env("QURANIFY_CATALOG_FILE", &feed)
        .args(["list-quranify", "reciters", "--json", "--offline"])
        .output()
        .unwrap();
    let reciters: Value = serde_json::from_str(&stdout(&result)).unwrap();
    assert_eq!(reciters[0]["name"], "Example Reciter");
    assert!(String::from_utf8_lossy(&result.stderr).contains("Using cached Quranify metadata"));

    let result = quranify(root)
        .env("QURANIFY_CATALOG_FILE", &feed)
        .args(["play-quranify", "--story", "1"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(3));
}

#[cfg(unix)]
#[test]
fn cli_plays_a_download_with_no_network_or_cached_catalog() {
    use std::os::unix::fs::PermissionsExt;

    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let audio = root.join("quran-data/audio/123_82_alafasy");
    fs::create_dir_all(&audio).unwrap();
    fs::write(
        audio.join("meta.json"),
        br#"{"reciter_id":123,"reciter_name":"Mishary Alafasy","moshaf_id":82}"#,
    )
    .unwrap();
    let path = audio.join("001.mp3");
    fs::write(&path, b"playback fixture").unwrap();
    let path = path.canonicalize().unwrap();

    let player = root.join("ffplay");
    let arguments = root.join("player-arguments");
    fs::write(
        &player,
        b"#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$QURANIFY_TEST_PLAYER_ARGUMENTS\"\n",
    )
    .unwrap();
    fs::set_permissions(&player, fs::Permissions::from_mode(0o700)).unwrap();

    for flags in [&["--offline"][..], &[][..]] {
        let result = quranify(root)
            .env("PATH", root)
            .env("QURANIFY_TEST_PLAYER_ARGUMENTS", &arguments)
            .args(flags)
            .args([
                "play",
                "--reciter",
                "alafasy",
                "--surah",
                "1",
                "--local",
                "quran-data",
                "--backend",
                "ffplay",
                "--no-input",
                "--max-seconds",
                "2",
            ])
            .output()
            .unwrap();
        assert!(stdout(&result).contains("Source: local files."));
        let received = fs::read_to_string(&arguments).unwrap();
        assert!(received.lines().any(|line| Path::new(line) == path), "{received}");
        fs::remove_file(&arguments).unwrap();
    }
}
