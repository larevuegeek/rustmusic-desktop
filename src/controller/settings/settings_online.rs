use crate::app::music_app::MusicApp;
use karbon_ui::intl::{t, t_with};
use crate::models::layout::ToastKind;
use crate::models::app::Msg;
use crate::models::layout::Popin;
use crate::models::settings::SettingsMsg;
use crate::commands::online::{podcast_command, radio_command};

impl MusicApp {
    /// La place prise par les épisodes téléchargés du profil.
    pub(crate) fn settings_online_load(&mut self) {
        let Some(profile) = self.data.profile.as_ref().map(|p| p.id) else { return };
        let app = self.backend.app.clone();
        if self.data.flag("podcasts") {
            self.backend.call(async move { podcast_command::get_podcast_downloads(app.state(), profile).await }, |me, r| {
                me.views.settings.downloads_size = r.ok().map(|l| l.iter().map(|d| d.size as i64).sum::<i64>());
                true
            });
        }
        self.settings_scrobble_load();
    }

    /// Abonne le profil aux flux d'un fichier OPML, puis recharge ses podcasts.
    pub(crate) fn opml_import(&mut self, path: String) {
        let Some(profile) = self.data.profile_id() else { return };
        self.views.settings.file_busy = Some("opml_import");
        let app = self.backend.app.clone();
        self.backend.call(
            async move {
                let r = podcast_command::podcast_import_opml(app.state(), profile, path).await;
                (r, podcast_command::get_podcasts(app.state(), profile).await)
            },
            |me, (r, podcasts)| {
                me.views.settings.file_busy = None;
                if let Ok(p) = podcasts {
                    me.data.podcasts = p;
                }
                match r {
                    Ok(r) => {
                        let mut message = t_with("podcasts.opml_imported", &[("added", &r.added.to_string()), ("existing", &r.existing.to_string())]);
                        if r.failed > 0 {
                            message += &format!(" · {}", t("podcasts.opml_failed").replace("{n}", &r.failed.to_string()));
                        }
                        let kind = if r.added + r.existing > 0 { ToastKind::Success } else { ToastKind::Error };
                        me.toast(kind, t("podcasts.opml_import"), Some(message));
                    }
                    Err(e) => me.toast_error(t("podcasts.opml_import"), e),
                }
                true
            },
        );
    }

    /// Les abonnements du profil écrits en OPML.
    pub(crate) fn opml_export(&mut self, path: String) {
        let Some(profile) = self.data.profile_id() else { return };
        self.views.settings.file_busy = Some("opml_export");
        let app = self.backend.app.clone();
        self.backend.call(async move { podcast_command::podcast_export_opml(app.state(), profile, path).await }, |me, r| {
            me.views.settings.file_busy = None;
            match r {
                Ok(n) => me.toast(ToastKind::Success, t("podcasts.opml_export"), Some(t("podcasts.opml_exported").replace("{n}", &n.to_string()))),
                Err(e) => me.toast_error(t("podcasts.opml_export"), e),
            }
            true
        });
    }

    /// La confirmation, puis l'effacement.
    pub(crate) fn settings_clear_history(&mut self, kind: &'static str, confirmed: bool) -> bool {
        if !confirmed {
            self.open_popin(Popin::confirm(
                t(&format!("{kind}.clear_history")),
                t(&format!("{kind}.clear_history_confirm")),
                t("common.delete"),
                t("common.cancel"),
                true,
                Msg::Settings(SettingsMsg::ClearHistory(kind, true)),
            ));
            return true;
        }
        if kind == "search" {
            self.recent_clear_all();
            return true;
        }
        let Some(profile) = self.data.profile.as_ref().map(|p| p.id) else { return false };
        let app = self.backend.app.clone();
        self.backend.call(
            async move {
                if kind == "podcasts" {
                    podcast_command::podcast_clear_history(app.state(), profile).await
                } else {
                    radio_command::clear_radio_history(app.state(), profile).await
                }
            },
            move |me, r| {
                if let Err(e) = r {
                    log::warn!("Historique {kind} : {e}");
                }
                // Le toast « Historique effacé » attend les toasts globaux.
                let app = me.backend.app.clone();
                if kind == "podcasts" {
                    me.backend.call(async move { podcast_command::get_podcasts(app.state(), profile).await }, |me, r| {
                        if let Ok(p) = r {
                            me.data.podcasts = p;
                        }
                        true
                    });
                } else {
                    me.backend.call(async move { radio_command::get_radios(app.state(), profile).await }, |me, r| {
                        if let Ok(l) = r {
                            me.data.radios = l;
                        }
                        true
                    });
                }
                true
            },
        );
        true
    }
}
