//! Morceaux déposés : lus ou mis à la suite, et proposés à la bibliothèque.

use std::path::Path;
use std::sync::Arc;

use karbon_ui::intl::{t, t_count, t_with};

use crate::app::music_app::MusicApp;
use crate::app::platform::app_state::AppState;
use crate::app::platform::runtime::spawn_blocking;
use crate::commands::library::library_command;
use crate::entity::queue::queue_track::QueueTrack;
use crate::controller::playlists::playlist_import::ACTION_MS;
use crate::models::app::Msg;
use crate::models::file_drop::{DropFeed, DropKeep, FileDropMsg};
use crate::models::layout::{Toast, ToastKind};
use crate::repository::library::library_dirs_repository::LibraryDirRepository;
use crate::service::file_drop::drop_listing::Dropped;
use crate::service::file_drop::drop_reader::{batches, read};
use crate::service::library::cue_sheets::CueSheets;

impl MusicApp {
    pub(crate) fn drop_tracks(&mut self, dropped: Dropped, missing: Vec<String>, play: bool) {
        let files = dropped.listing.files;
        let text = |p: &std::path::PathBuf| p.to_string_lossy().into_owned();
        let keep = self.import_library_id().filter(|_| !missing.is_empty()).map(|library| DropKeep { library, folders: dropped.folders.iter().map(text).collect(), files: missing });
        let feed = DropFeed {
            sheets: Arc::new(CueSheets::new(&files, &dropped.listing.sheets, &[])),
            batches: batches(&files).into(),
            files: Arc::new(files),
            play,
            keep,
            last: None,
        };
        self.drop_next_batch(feed);
    }

    fn drop_next_batch(&mut self, mut feed: DropFeed) {
        let Some(range) = feed.batches.pop_front() else {
            if feed.last.is_none() {
                self.toast(ToastKind::Error, t("file_drop.nothing_title"), None);
            }
            return;
        };
        let (files, sheets) = (Arc::clone(&feed.files), Arc::clone(&feed.sheets));
        let app = self.backend.app.clone();
        self.backend.call(
            async move {
                let covers = crate::app::platform::paths::covers_dir();
                let found = spawn_blocking(move || read(&files[range], &sheets, &covers)).await.unwrap_or_default();
                let album = found.first().and_then(|f| f.cache.album.clone()).filter(|a| !a.trim().is_empty());
                let one_album = album.is_some() && found.iter().all(|f| f.cache.album == album);
                // Le cache porte les bornes des pistes CUE : écrit avant de les lire.
                let mut tracks = Vec::with_capacity(found.len());
                for f in found {
                    let _ = library_command::create_library_cache(app.state(), f.cache).await;
                    tracks.push(f.track);
                }
                (tracks, one_album)
            },
            move |me, (tracks, one_album)| {
                me.drop_batch_read(feed, tracks, one_album);
                true
            },
        );
    }

    fn drop_batch_read(&mut self, mut feed: DropFeed, mut tracks: Vec<QueueTrack>, one_album: bool) {
        for track in &mut tracks {
            track.queue_id = uuid::Uuid::new_v4().to_string();
        }
        let Some(last) = tracks.last().map(|t| t.queue_id.clone()) else { return self.drop_next_batch(feed) };
        match &feed.last {
            // File vidée ou remplacée pendant la lecture des fichiers : la suite n'a plus lieu d'être.
            Some(previous) if !self.data.queue.tracks.iter().any(|t| t.queue_id == *previous) => return,
            Some(_) => self.enqueue(tracks),
            None => {
                self.drop_toast(&mut feed, &tracks, one_album);
                if feed.play {
                    let path = tracks[0].path.clone();
                    self.play_list(tracks, &path);
                } else {
                    self.enqueue(tracks);
                }
            }
        }
        feed.last = Some(last);
        self.drop_next_batch(feed);
    }

    /// « Lecture de 15 morceaux », et l'ajout à la bibliothèque si elle ne les a pas.
    fn drop_toast(&mut self, feed: &mut DropFeed, tracks: &[QueueTrack], one_album: bool) {
        let count = tracks.len() + feed.batches.iter().map(|b| b.len()).sum::<usize>();
        let verb = if feed.play { "play" } else { "add" };
        let title = match tracks {
            [only] if count == 1 => t_with(&format!("file_drop.toast_{verb}_one"), &[("title", &only.title)]),
            _ => t_count(count as i64, &format!("file_drop.toast_{verb}_n"), &format!("file_drop.toast_{verb}_n")),
        };
        let offer = feed.keep.take().and_then(|keep| {
            let library = self.data.libraries.iter().find(|l| l.id == keep.library)?;
            let reason = match count {
                1 => "file_drop.missing_track",
                _ if one_album && feed.batches.is_empty() && keep.files.len() == feed.files.len() => "file_drop.missing_album",
                _ => "file_drop.missing_tracks",
            };
            let label = t_with("file_drop.keep", &[("library", &library.name)]);
            Some((t(reason), (label, Msg::FileDrop(FileDropMsg::Keep(Box::new(keep))))))
        });
        let (message, action) = offer.unzip();
        let ms = if action.is_some() { ACTION_MS } else { 2500 };
        let cover = tracks[0].cover.clone();
        self.toast_push(Toast { id: 0, kind: ToastKind::Success, title, message, detail: None, action, cover }, ms);
    }

    /// Les dossiers déposés deviennent des dossiers suivis, comme par le menu « Ouvrir » ; un
    /// dossier déjà suivi par un autre ne l'est pas deux fois, ses fichiers manquants suffisent.
    pub(crate) fn drop_keep(&mut self, keep: DropKeep) {
        let app = self.backend.app.clone();
        let library = keep.library;
        self.backend.call(async move { LibraryDirRepository::find_active(&app.state::<AppState>().pool, library).await.unwrap_or_default() }, move |me, dirs| {
            let followed: Vec<String> = dirs.into_iter().map(|d| d.path).collect();
            let (folders, files) = split_keep(keep, &followed);
            me.import_paths(library, false, folders, files);
            false
        });
    }
}

/// Dossiers à suivre, et fichiers qu'aucun d'eux ne contient.
pub(crate) fn split_keep(keep: DropKeep, followed: &[String]) -> (Vec<String>, Vec<String>) {
    let under = |path: &str, dirs: &[String]| dirs.iter().any(|d| Path::new(path).starts_with(d));
    let folders: Vec<String> = keep.folders.into_iter().filter(|f| followed.contains(f) || !under(f, followed)).collect();
    let files = keep.files.into_iter().filter(|f| !under(f, &folders)).collect();
    (folders, files)
}
