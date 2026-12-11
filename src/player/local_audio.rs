//! Index MP3Quran downloads from their existing metadata and audio files.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::player::sources::{Origin, Track};
use crate::providers::mp3quran::{Moshaf, Mp3Catalog, Mp3Reciter};
use crate::text::surah;

#[derive(Deserialize)]
struct Metadata {
    reciter_id: i64,
    reciter_name: String,
    #[serde(default)]
    reciter_name_en: String,
    moshaf_id: i64,
    #[serde(default)]
    moshaf_name: String,
    #[serde(default)]
    riwayah: String,
    #[serde(default)]
    style: String,
}

pub(crate) struct LocalAudio {
    pub catalog: Mp3Catalog,
    paths: BTreeMap<(i64, i64, u32), PathBuf>,
}

impl LocalAudio {
    pub(crate) fn scan(root: &Path) -> Self {
        let mut folders = child_directories(&root.join("audio"));
        folders.extend(child_directories(root));
        folders.push(root.to_path_buf());

        let mut reciters = BTreeMap::<i64, Mp3Reciter>::new();
        let mut paths = BTreeMap::new();
        for folder in folders {
            let Some(meta) = read_metadata(&folder) else {
                continue;
            };
            let files = audio_files(&folder);
            if files.is_empty() {
                continue;
            }
            let reciter = reciters.entry(meta.reciter_id).or_insert_with(|| Mp3Reciter {
                id: meta.reciter_id,
                name: meta.reciter_name,
                name_en: meta.reciter_name_en,
                letter: None,
                moshafs: Vec::new(),
            });
            let position = reciter
                .moshafs
                .iter()
                .position(|moshaf| moshaf.id == meta.moshaf_id);
            let moshaf = if let Some(position) = position {
                &mut reciter.moshafs[position]
            } else {
                reciter.moshafs.push(Moshaf {
                    id: meta.moshaf_id,
                    name: meta.moshaf_name,
                    riwayah: meta.riwayah,
                    rewaya_id: None,
                    server: String::new(),
                    surah_list: Vec::new(),
                    surah_count: 0,
                    surah_total: 0,
                    complete: false,
                    style: meta.style,
                });
                reciter.moshafs.last_mut().expect("just added moshaf")
            };
            for (number, path) in files {
                if let std::collections::btree_map::Entry::Vacant(slot) =
                    paths.entry((reciter.id, moshaf.id, number))
                {
                    slot.insert(path);
                    moshaf.surah_list.push(number);
                }
            }
            moshaf.surah_list.sort_unstable();
            moshaf.surah_count = moshaf.surah_list.len();
            moshaf.surah_total = moshaf.surah_count;
            moshaf.complete = moshaf.surah_count == 114;
        }

        Self {
            catalog: Mp3Catalog {
                lang: "eng".into(),
                reciters: reciters.into_values().collect(),
                ..Mp3Catalog::default()
            },
            paths,
        }
    }

    pub(crate) fn track(&self, reciter: &Mp3Reciter, moshaf: &Moshaf, number: u32) -> Option<Track> {
        let path = self.paths.get(&(reciter.id, moshaf.id, number))?;
        let path = path.canonicalize().ok()?;
        let metadata = path.metadata().ok()?;
        if !metadata.is_file() || metadata.len() == 0 {
            return None;
        }
        let (name, arabic) = surah::names(number);
        Some(Track::mp3quran(
            reciter,
            moshaf,
            number,
            name,
            arabic,
            path.to_string_lossy().into_owned(),
            Origin::Local,
        ))
    }
}

fn child_directories(parent: &Path) -> Vec<PathBuf> {
    let mut directories: Vec<_> = fs::read_dir(parent)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            entry.file_type().ok()?.is_dir().then(|| entry.path())
        })
        .collect();
    directories.sort_unstable();
    directories
}

fn read_metadata(folder: &Path) -> Option<Metadata> {
    let metadata: Metadata = serde_json::from_reader(fs::File::open(folder.join("meta.json")).ok()?).ok()?;
    (metadata.reciter_id > 0 && metadata.moshaf_id > 0 && !metadata.reciter_name.trim().is_empty())
        .then_some(metadata)
}

fn audio_files(folder: &Path) -> Vec<(u32, PathBuf)> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let number = entry.file_name();
            let number = number.to_str()?.strip_suffix(".mp3")?;
            if number.len() != 3 || !number.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let number = number.parse().ok()?;
            let metadata = entry.metadata().ok()?;
            ((1..=114).contains(&number) && metadata.is_file() && metadata.len() != 0)
                .then(|| (number, entry.path()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexes_existing_downloads_without_a_network_catalog() {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path().join("audio/123_82_alafasy-murattal");
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("meta.json"),
            r#"{"reciter_id":123,"reciter_name":"Mishary Alafasy","moshaf_id":82,"requested_surahs":[1,2,3],"downloaded_surahs":[1,2]}"#,
        ).unwrap();
        fs::write(folder.join("001.mp3"), b"audio").unwrap();
        fs::write(folder.join("002.mp3"), []).unwrap();
        fs::write(folder.join("003.mp3.part"), b"partial audio").unwrap();

        let index = LocalAudio::scan(directory.path());
        let reciter = &index.catalog.reciters[0];
        let moshaf = &reciter.moshafs[0];
        assert_eq!(moshaf.surah_list, [1]);
        assert!(index.track(reciter, moshaf, 2).is_none());
        let track = index.track(reciter, moshaf, 1).unwrap();
        assert_eq!(track.origin, Origin::Local);
        assert!(track.source.ends_with("001.mp3"));
    }
}
