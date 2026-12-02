//! Sauvegarde des réglages, profils, playlists et titres aimés : export, aperçu, import.

use crate::app::music_app::MusicApp;
use crate::commands::app::{profile_command, settings_command};
use crate::commands::playlist::export_command;
use crate::models::layout::{Popin, PopinBody, PopinSize, ToastKind};
use crate::models::settings::ImportPreview;
use crate::service::export::import_service::ImportOptions;
use karbon_ui::intl::{self, t};

/// « 3 playlists » : la clé `_one` ou `_n` selon le nombre.
fn count(n: usize, key: &str) -> String {
    let key = if n == 1 { format!("{key}_one") } else { format!("{key}_n") };
    t(&key).replace("{n}", &intl::number(n as i64))
}

impl MusicApp {
    /// Écrit la sauvegarde, puis dit ce qu'elle emporte.
    pub(crate) fn backup_export(&mut self, path: String) {
        self.views.settings.file_busy = Some("backup_export");
        let app = self.backend.app.clone();
        self.backend.call(async move { export_command::export_settings_and_playlists(app.state(), path).await }, |me, r| {
            me.views.settings.file_busy = None;
            match r {
                Ok(s) => {
                    let message = format!(
                        "{}, {} ({}), {}",
                        count(s.settings, "settings.export_done_settings"),
                        count(s.playlists, "settings.backup_playlists"),
                        count(s.tracks, "settings.export_done_tracks"),
                        count(s.liked, "settings.export_done_liked"),
                    );
                    me.toast(ToastKind::Success, t("settings.export_done"), Some(message));
                }
                Err(e) => me.toast(ToastKind::Error, t("settings.export_failed"), Some(e)),
            }
            true
        });
    }

    /// Lit la sauvegarde choisie à blanc et montre ce que l'import ferait.
    pub(crate) fn backup_preview(&mut self, path: String) {
        self.views.settings.file_busy = Some("backup_import");
        let app = self.backend.app.clone();
        let file = path.clone();
        self.backend.call(async move { export_command::preview_import(app.state(), file, None).await }, move |me, r| {
            me.views.settings.file_busy = None;
            match r {
                Ok(report) => {
                    let body = PopinBody::ImportPreview(Box::new(ImportPreview { path, report, replace: false, busy: false }));
                    me.open_popin(Popin { icon: Some("material-symbols:upload-rounded"), flush: true, size: PopinSize::Md, ..Popin::new(t("settings.import_preview_title"), body) });
                }
                Err(e) => me.toast(ToastKind::Error, t("settings.import_rejected"), Some(e)),
            }
            true
        });
    }

    pub(crate) fn import_preview(&mut self) -> Option<&mut ImportPreview> {
        match &mut self.views.popin.as_mut()?.body {
            PopinBody::ImportPreview(p) => Some(p),
            _ => None,
        }
    }

    pub(crate) fn backup_replace(&mut self) -> bool {
        let Some(p) = self.import_preview().filter(|p| !p.busy) else { return false };
        p.replace = !p.replace;
        true
    }

    /// L'import pour de bon, puis tout ce qu'il a pu changer est relu.
    pub(crate) fn backup_confirm(&mut self) -> bool {
        let Some(p) = self.import_preview().filter(|p| !p.busy) else { return false };
        p.busy = true;
        let (path, replace) = (p.path.clone(), p.replace);
        let options = ImportOptions { replace_existing: replace, ..ImportOptions::default() };
        let app = self.backend.app.clone();
        self.backend.call(async move { export_command::import_settings_and_playlists(app.state(), path, Some(options)).await }, |me, r| {
            match r {
                Ok(b) => {
                    me.views.popin = None;
                    let mut parts = vec![
                        count(b.playlists_created + b.playlists_replaced, "settings.backup_playlists"),
                        count(b.tracks_matched_by_path + b.tracks_matched_by_tags, "settings.import_done_found"),
                    ];
                    if b.tracks_missing > 0 {
                        parts.push(count(b.tracks_missing, "settings.import_done_missing"));
                    }
                    let kind = if b.tracks_missing > 0 { ToastKind::Info } else { ToastKind::Success };
                    me.toast(kind, t("settings.import_done"), Some(parts.join(", ")));
                    me.reload_after_import();
                }
                Err(e) => {
                    if let Some(p) = me.import_preview() {
                        p.busy = false;
                    }
                    me.toast(ToastKind::Error, t("settings.import_failed"), Some(e));
                }
            }
            true
        });
        true
    }

    /// Réglages et profils réécrits sous nos pieds : relus, avec la langue, puis les
    /// bibliothèques et les playlists.
    fn reload_after_import(&mut self) {
        let app = self.backend.app.clone();
        self.backend.call(
            async move { (settings_command::get_all_settings(app.state()).await, profile_command::get_all_profiles(app.state()).await) },
            |me, (settings, profiles)| {
                if let Ok(s) = settings {
                    me.data.settings = s;
                }
                crate::app::resources::translations::set_language(me.data.setting("language").unwrap_or(crate::app::resources::translations::system_language()));
                me.tray_refresh();
                if let Ok(p) = profiles {
                    let current = me.data.profile_id();
                    me.data.profile = p.iter().find(|x| Some(x.id) == current).or(p.first()).cloned();
                    me.data.profiles = p;
                }
                me.load_profile_data();
                me.load_playlists();
                true
            },
        );
    }
}
