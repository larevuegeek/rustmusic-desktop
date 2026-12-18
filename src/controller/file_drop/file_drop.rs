//! Fichiers tirés depuis l'Explorateur : l'écran de dépôt, puis ce qu'ils deviennent (#116).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use karbon_ui::intl::{t, t_count};

use crate::app::music_app::MusicApp;
use crate::app::platform::app_state::AppState;
use crate::app::platform::runtime::spawn_blocking;
use crate::models::file_drop::{DropSide, FileDrop, FileDropMsg};
use crate::models::layout::ToastKind;
use crate::helper::files::reader::Listing;
use crate::service::file_drop::drop_listing::{list, DropKind, Dropped};
use crate::service::file_drop::{drop_playlists, drop_preview, drop_reader};

impl MusicApp {
    pub(crate) fn file_drop_update(&mut self, msg: FileDropMsg) -> bool {
        match msg {
            FileDropMsg::Over(paths, side) => match self.views.file_drop.as_mut().filter(|d| d.paths == paths) {
                Some(drop) => {
                    let moved = drop.side != side;
                    drop.side = side;
                    return moved;
                }
                None => self.file_drop_open(paths, side),
            },
            FileDropMsg::Leave => self.file_drop_close(),
            FileDropMsg::Drop(paths, side) => {
                self.file_drop_close();
                self.file_dropped(paths, side == DropSide::Left);
            }
            FileDropMsg::Keep(keep) => self.drop_keep(*keep),
        }
        true
    }

    /// L'écran s'ouvre tout de suite ; pochette, album et nombre de morceaux arrivent ensuite.
    fn file_drop_open(&mut self, paths: Arc<[PathBuf]>, side: DropSide) {
        self.file_drop_close();
        self.menu = None;
        let cancelled = Arc::new(AtomicBool::new(false));
        self.views.file_drop = Some(FileDrop { paths: Arc::clone(&paths), side, preview: None, cancelled: Arc::clone(&cancelled) });
        let Some(profile) = self.data.profile_id() else { return };
        let app = self.backend.app.clone();
        let stop = Arc::clone(&cancelled);
        self.backend.call(
            async move { drop_preview::preview(&app.state::<AppState>().pool, profile, paths, stop).await },
            move |me, preview| {
                let Some(drop) = me.views.file_drop.as_mut().filter(|d| Arc::ptr_eq(&d.cancelled, &cancelled)) else { return false };
                drop.preview = preview;
                true
            },
        );
    }

    fn file_drop_close(&mut self) {
        if let Some(drop) = self.views.file_drop.take() {
            drop.cancelled.store(true, Ordering::Relaxed);
        }
    }

    /// `first` : la zone de gauche (lire), sinon celle de droite (à la suite, ou importer sans lire).
    fn file_dropped(&mut self, paths: Arc<[PathBuf]>, first: bool) {
        let Some(profile) = self.data.profile_id() else { return };
        let app = self.backend.app.clone();
        self.backend.call(
            async move {
                let mut dropped = spawn_blocking(move || list(&paths, &mut |_| true)).await.unwrap_or_default();
                let pool = &app.state::<AppState>().pool;
                // Listes sans titre de la bibliothèque : leurs fichiers présents se lisent tels quels.
                if dropped.kind() == DropKind::Playlists {
                    let files = drop_playlists::loose_files(pool, profile, dropped.listing.playlists.clone()).await;
                    if !files.is_empty() {
                        dropped = Dropped { listing: Listing { files, ..Default::default() }, folders: Vec::new() };
                    }
                }
                let missing = drop_reader::missing(pool, profile, &dropped.listing.files).await;
                (dropped, missing)
            },
            move |me, (dropped, missing)| {
                match dropped.kind() {
                    DropKind::Tracks => {
                        let ignored = dropped.listing.playlists.len() as i64;
                        if ignored > 0 {
                            let title = t_count(ignored, "file_drop.lists_ignored_one", "file_drop.lists_ignored_n");
                            let text = t(if ignored == 1 { "file_drop.lists_ignored_text_one" } else { "file_drop.lists_ignored_text_n" });
                            me.toast_for(ToastKind::Info, title, Some(text), 6000);
                        }
                        me.drop_tracks(dropped, missing, first);
                    }
                    DropKind::Playlists => me.playlists_import(dropped.listing.playlists.iter().map(|p| p.to_string_lossy().into_owned()).collect(), first),
                    DropKind::Nothing => me.toast(ToastKind::Error, t("file_drop.nothing_title"), None),
                }
                true
            },
        );
    }
}
