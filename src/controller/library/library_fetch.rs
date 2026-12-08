//! Récupération des pochettes et des portraits : progression dans la barre d'état,
//! pochettes affichées au fil de l'eau, bilan à la fin.

use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::commands::library::library_command;
use crate::models::layout::ToastKind;
use crate::models::library::{FetchKind, FetchProgress};
use crate::helper::error::app_error::{AppError, ErrorCode};

impl MusicApp {
    fn fetch_entry(&mut self, kind: FetchKind) -> &mut FetchProgress {
        if let Some(i) = self.data.fetches.iter().position(|f| f.kind == kind) {
            return &mut self.data.fetches[i];
        }
        self.data.fetches.push(FetchProgress { kind, current: 0, total: 0, name: String::new(), found: 0, stopping: false });
        self.data.fetches.last_mut().expect("ajoutée")
    }

    /// Lancée depuis l'interface : la pastille paraît tout de suite, avant le premier album.
    pub(crate) fn fetch_started(&mut self, kind: FetchKind) {
        self.fetch_entry(kind);
    }

    /// La commande a rendu la main. Sans aucun élément à chercher, elle n'a émis aucun
    /// événement : la pastille disparaît et on le dit.
    pub(crate) fn fetch_returned(&mut self, kind: FetchKind, result: Result<(), AppError>) {
        let Some(i) = self.data.fetches.iter().position(|f| f.kind == kind) else { return };
        if self.data.fetches[i].total > 0 {
            return;
        }
        self.data.fetches.remove(i);
        let (title, message) = match (kind, result) {
            (_, Err(AppError::Code(ErrorCode::ImportBusy))) => return,
            (FetchKind::Covers, Err(e)) | (FetchKind::Portraits, Err(e)) => (t("notify.error"), e.full()),
            (FetchKind::Covers, Ok(())) => (t("library_head.covers"), t("library_head.covers_ok")),
            (FetchKind::Portraits, Ok(())) => (t("library_head.artist_images"), t("library_head.artist_images_none")),
        };
        self.toast(ToastKind::Info, title, Some(message));
    }

    pub(crate) fn fetch_cancel(&mut self, kind: FetchKind) -> bool {
        let Some(f) = self.data.fetches.iter_mut().find(|f| f.kind == kind) else { return false };
        f.stopping = true;
        library_command::cancel_task(kind.task().into());
        true
    }

    /// `album-cover-*`, `artist-image-*` : progression, élément trouvé, bilan.
    pub(crate) fn fetch_event(&mut self, name: &str, payload: &serde_json::Value) -> bool {
        let kind = if name.starts_with("album-cover") { FetchKind::Covers } else { FetchKind::Portraits };
        match name {
            "album-cover-progress" | "artist-image-progress" => {
                let f = self.fetch_entry(kind);
                f.current = payload["current"].as_i64().unwrap_or(0);
                f.total = payload["total"].as_i64().unwrap_or(0);
                f.name = payload["name"].as_str().unwrap_or_default().to_string();
            }
            "album-cover-ready" => {
                let id = payload["album_id"].as_str().unwrap_or_default();
                let path = payload["cover_url"].as_str().unwrap_or_default();
                if let Some(a) = self.data.albums.iter_mut().find(|a| a.id == id) {
                    a.cover_url = Some(path.to_string());
                }
                self.fetch_entry(kind).found += 1;
            }
            _ => {
                // `*-complete` : le bilan, puis la bibliothèque à jour.
                self.data.fetches.retain(|f| f.kind != kind);
                let found = payload["found"].as_i64().unwrap_or(0);
                let cancelled = payload["cancelled"].as_bool().unwrap_or(false);
                let title = t(if kind == FetchKind::Covers { "library_head.covers" } else { "library_head.artist_images" });
                let message = match (kind, found) {
                    (FetchKind::Covers, 0) => t("library_head.covers_none"),
                    (FetchKind::Portraits, 0) => t("library_head.artist_images_none"),
                    (FetchKind::Covers, n) => t("library_head.covers_done").replace("{n}", &n.to_string()),
                    (FetchKind::Portraits, n) => t("library_head.artist_images_done").replace("{n}", &n.to_string()),
                };
                let message = if cancelled { format!("{message} — {}", t("library_head.fetch_stopped")) } else { message };
                self.toast(if found > 0 { ToastKind::Success } else { ToastKind::Info }, title, Some(message));
                self.load_library_data();
            }
        }
        true
    }
}
