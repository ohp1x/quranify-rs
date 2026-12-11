//! Background catalog loading and browse state updates.

use crate::catalog::{CatalogError, CatalogSnapshot, CatalogStatus, CatalogStore, QfCatalog};

use super::app::{App, AppMsg, BrowseId};
use super::qf::RowAction;

#[derive(Default)]
pub(super) enum CatalogState {
    #[default]
    Loading,
    Ready(CatalogStatus),
    Unavailable(CatalogError),
}

pub(super) fn with_chapter_index(mut catalog: QfCatalog) -> QfCatalog {
    crate::text::surah::complete_index(&mut catalog.surahs);
    catalog
}

impl App {
    pub(super) fn start_catalog(&mut self, offline: bool) {
        self.offline = offline;
        let Some(runtime) = &self.rt else { return };
        let tx = self.tx.clone();
        runtime.spawn(async move {
            let result = async {
                let store = CatalogStore::from_env()?;
                if offline {
                    return store.load_offline().await.map(Some);
                }
                if !store.is_local() {
                    if let Ok(snapshot) = store.load_offline().await {
                        let cached = snapshot.status == CatalogStatus::Cached;
                        let _ = tx.send(AppMsg::CatalogLoaded(Ok(Box::new(snapshot))));
                        if cached {
                            return Ok(None);
                        }
                    }
                }
                store.load(false).await.map(Some)
            };
            match result.await {
                Ok(Some(snapshot)) => {
                    let _ = tx.send(AppMsg::CatalogLoaded(Ok(Box::new(snapshot))));
                }
                Ok(None) => {}
                Err(error) => {
                    let _ = tx.send(AppMsg::CatalogLoaded(Err(error)));
                }
            }
        });
    }

    pub(super) fn on_catalog_loaded(&mut self, result: Result<Box<CatalogSnapshot>, CatalogError>) {
        match result {
            Ok(snapshot) => {
                let CatalogSnapshot {
                    catalog,
                    status,
                    cache_warning,
                } = *snapshot;
                self.replace_catalog(catalog);
                self.catalog_state = CatalogState::Ready(status);
                if let Some(warning) = cache_warning {
                    self.flash(self.format_message("catalog.cache_write_failed", &[("error", &warning)]));
                }
            }
            Err(error) => {
                if matches!(error, CatalogError::Rejected(_)) {
                    self.replace_catalog(QfCatalog::default());
                }
                self.catalog_state = CatalogState::Unavailable(error);
            }
        }
        if self.needs_mp3_catalog() {
            self.ensure_mp3();
        }
    }

    fn replace_catalog(&mut self, catalog: QfCatalog) {
        self.catalog = with_chapter_index(catalog);
        for id in BrowseId::ALL {
            let selected = self.b(id).current_action();
            self.rebuild(id);
            let browse = self.b_mut(id);
            if selected != RowAction::None {
                if let Some(index) = browse
                    .rows
                    .iter()
                    .position(|row| !row.section && row.action == selected)
                {
                    browse.selected = index;
                }
            }
        }
        self.sync_details();
    }

    pub(super) fn catalog_notice(&self) -> Option<String> {
        match &self.catalog_state {
            CatalogState::Loading => Some(self.translate("common.loading").into()),
            CatalogState::Ready(CatalogStatus::Stale { .. }) => {
                Some(self.translate("catalog.stale_cache").into())
            }
            CatalogState::Ready(_) => None,
            CatalogState::Unavailable(CatalogError::Unconfigured) => {
                Some(self.translate("catalog.source_unconfigured").into())
            }
            CatalogState::Unavailable(error) => {
                Some(self.format_message("catalog.source_unavailable", &[("error", &error.to_string())]))
            }
        }
    }
}

#[cfg(test)]
pub(super) fn test_catalog() -> QfCatalog {
    let catalog =
        serde_json::from_str(include_str!("../../tests/fixtures/quranify.json")).expect("valid test catalog");
    with_chapter_index(catalog)
}
