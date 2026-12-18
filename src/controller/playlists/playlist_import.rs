//! Des listes .m3u, .m3u8 ou .xspf deviennent des playlists : bouton « Importer », dépôt de
//! fichiers, listes trouvées pendant l'analyse.

use karbon_ui::intl::{t, t_count, t_with};

use crate::app::music_app::MusicApp;
use crate::commands::playlist::playlist_command;
use crate::models::app::{Msg, Route};
use crate::models::layout::{Toast, ToastKind};
use crate::models::library::CollectionSource;
use crate::service::playlist::m3u_service::{ImportReport, M3uImport};

/// Le temps de lire l'avis et de cliquer son bouton.
pub(crate) const ACTION_MS: u64 = 10_000;

impl MusicApp {
    /// `play` : la première playlist créée démarre.
    pub(crate) fn playlists_import(&mut self, paths: Vec<String>, play: bool) {
        let Some(profile) = self.data.profile_id() else { return };
        let app = self.backend.app.clone();
        self.backend.call(async move { playlist_command::playlist_import_m3u(app.state(), profile, paths).await }, move |me, r| {
            match r {
                Ok(report) => me.playlists_imported(report, play),
                Err(e) => me.toast_error(t("playlists_view.import_m3u"), e),
            }
            true
        });
    }

    /// Un avis pour les playlists créées, un autre pour les fichiers qui n'en ont pas donné.
    pub(crate) fn playlists_imported(&mut self, report: ImportReport, play: bool) {
        for (files, reason) in [(&report.unmatched, "file_drop.unmatched"), (&report.unreadable, "file_drop.unreadable")] {
            if !files.is_empty() {
                let title = t_count(files.len() as i64, "file_drop.not_imported_one", "file_drop.not_imported_n");
                self.toast(ToastKind::Error, title, Some(t_with(reason, &[("files", &files.join(", "))])));
            }
        }
        let Some(first) = report.imported.first().map(|l| l.playlist_id) else { return };
        self.load_playlists();
        if play {
            self.play_collection(CollectionSource::Playlist(first));
        }
        let sum = |of: fn(&M3uImport) -> usize| report.imported.iter().map(of).sum::<usize>() as i64;
        let mut message = t_count(sum(|l| l.added), "file_drop.imported_found_one", "file_drop.imported_found_n");
        let missing = sum(|l| l.missing);
        if missing > 0 {
            message += &format!(" {}", t_count(missing, "file_drop.imported_missing_one", "file_drop.imported_missing_n"));
        }
        let (title, action) = match report.imported.as_slice() {
            [only] => (t_with("file_drop.imported_one", &[("name", &only.name)]), (t("file_drop.open_list"), Msg::Go(Route::Playlist(first)))),
            all => (t_count(all.len() as i64, "file_drop.imported_n", "file_drop.imported_n"), (t("file_drop.open_lists"), Msg::Go(Route::Playlists))),
        };
        self.toast_push(Toast { id: 0, kind: ToastKind::Success, title, message: Some(message), detail: None, action: Some(action), cover: report.cover }, ACTION_MS);
    }
}
