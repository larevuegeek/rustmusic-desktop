//! Export automatique des playlists : la passe relancée après un délai quand les playlists
//! changent (modification, scan, lancement), et ses réglages.

use crate::models::playlists::AutoExportMsg;
use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::models::layout::{Choice, ToastKind};
use crate::commands::playlist::auto_export_command;
use crate::service::playlist::auto_export::{ExportReport, DIR_KEY, FORMAT_KEY, RELATIVE_KEY};

impl MusicApp {
    fn export_dir(&self) -> Option<&str> {
        self.data.setting(DIR_KEY).filter(|d| !d.is_empty())
    }

    fn export_marked(&self) -> bool {
        self.data.playlists.iter().any(|p| p.auto_export)
    }

    /// Relance différée : plusieurs changements rapprochés ne font qu'une passe.
    pub(crate) fn auto_export_schedule(&mut self, delay: std::time::Duration) {
        if !self.export_marked() || self.export_dir().is_none() {
            return;
        }
        let st = &mut self.views.settings.storage;
        st.export_seq += 1;
        let seq = st.export_seq;
        self.backend.call(async move { tokio::time::sleep(delay).await }, move |me, ()| {
            if me.views.settings.storage.export_seq != seq {
                return false;
            }
            me.auto_export_run();
            true
        });
    }

    pub(crate) fn auto_export_run(&mut self) {
        self.views.settings.storage.exporting = true;
        let app = self.backend.app.clone();
        self.backend.call(async move { auto_export_command::playlist_auto_export_run(app.state()).await }, |me, r| {
            me.views.settings.storage.exporting = false;
            match r {
                Ok(report) => me.auto_export_report(report),
                Err(e) => me.toast(ToastKind::Error, t("playlist_export.title"), Some(e)),
            }
            true
        });
    }

    /// Une erreur ne s'affiche qu'une fois tant qu'elle ne change pas.
    fn auto_export_report(&mut self, report: ExportReport) {
        let message = report.errors.join(" · ");
        if !message.is_empty() && message != self.views.settings.storage.export_error {
            self.toast(ToastKind::Error, t("playlist_export.title"), Some(message.clone()));
        }
        self.views.settings.storage.export_error = message;
        self.views.settings.storage.export_report = Some(report);
    }

    pub(crate) fn auto_export_update(&mut self, msg: AutoExportMsg) -> bool {
        match msg {
            AutoExportMsg::ChooseDir => self.ask(Choice::PlaylistExportDir(None)),
            AutoExportMsg::Format(v) => {
                self.set_setting(FORMAT_KEY, v);
                self.auto_export_now_if_marked();
            }
            AutoExportMsg::Relative => {
                let off = self.data.setting(RELATIVE_KEY) == Some("false");
                self.set_setting(RELATIVE_KEY, if off { "true" } else { "false" });
                self.auto_export_now_if_marked();
            }
            AutoExportMsg::Toggle(id) => {
                self.menu = None;
                self.views.playlist_menu = None;
                let Some(p) = self.data.playlists.iter().find(|p| p.id == id) else { return false };
                let enabled = !p.auto_export;
                // À l'activation, le dossier d'abord s'il manque.
                if enabled && self.export_dir().is_none() {
                    self.ask(Choice::PlaylistExportDir(Some(id)));
                } else {
                    self.auto_export_set(id, enabled);
                }
            }
            AutoExportMsg::Now => self.auto_export_run(),
        }
        true
    }

    fn auto_export_now_if_marked(&mut self) {
        if self.export_marked() && self.export_dir().is_some() {
            self.auto_export_run();
        }
    }

    /// Dossier choisi ; `pending` : la playlist dont l'activation l'a demandé.
    pub(crate) fn auto_export_dir_chosen(&mut self, pending: Option<i64>, dir: String) {
        self.set_setting(DIR_KEY, dir);
        match pending {
            Some(id) => self.auto_export_set(id, true),
            None => self.auto_export_now_if_marked(),
        }
    }

    fn auto_export_set(&mut self, id: i64, enabled: bool) {
        let name = self.data.playlists.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
        let app = self.backend.app.clone();
        self.backend.call(async move { auto_export_command::playlist_set_auto_export(app.state(), id, enabled).await }, move |me, r| {
            match r {
                Ok(report) => {
                    me.auto_export_report(report);
                    me.toast(ToastKind::Success, name, Some(t(if enabled { "playlist_export.enabled" } else { "playlist_export.disabled" })));
                    me.load_playlists();
                }
                Err(e) => me.toast(ToastKind::Error, t("playlist_export.title"), Some(e)),
            }
            true
        });
    }
}
