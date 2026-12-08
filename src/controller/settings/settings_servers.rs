use crate::models::settings::*;
use crate::mapper::settings::*;
use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::models::layout::ToastKind;
use crate::commands::network::server_command;
use crate::helper::error::app_error::AppError;

impl MusicApp {
    pub(crate) fn reload_servers(&mut self) {
        let Some(profile) = self.data.profile.as_ref().map(|p| p.id) else { return };
        let app = self.backend.app.clone();
        self.backend.call(async move { server_command::get_servers(app.state(), profile).await }, |me, r| {
            if let Ok(s) = r {
                me.data.servers = s;
                me.follow_library_source();
            }
            true
        });
    }

    /// Synchronise un serveur : ses nouvelles bibliothèques sont proposées, cochées, et celles
    /// déjà ajoutées reprennent ce qui a changé.
    pub(crate) fn server_sync(&mut self, id: i64) -> bool {
        if self.views.settings.syncing.is_some() {
            return false;
        }
        let Some(s) = self.data.servers.iter().find(|s| s.server.id == id) else { return false };
        let ids: Vec<i64> = s.libraries.iter().map(|l| l.id).collect();
        let existing: Vec<String> = s.libraries.iter().filter_map(|l| l.remote_folder_id.clone()).collect();
        let name = s.server.name.clone();
        let dlna = s.server.kind == "dlna";
        self.views.settings.syncing = Some(id);
        let app = self.backend.app.clone();
        if !dlna {
            let app = app.clone();
            self.backend.call(async move { server_command::server_folders(app.state(), id).await }, move |me, r| {
                // Injoignable : la synchro le dira.
                let Ok(folders) = r else { return false };
                let fresh: Vec<String> = folders.iter().map(|f| f.id.clone()).filter(|f| !existing.contains(f)).collect();
                if fresh.is_empty() || me.views.popin.is_some() {
                    return false;
                }
                me.server_folders_popin(id, Some((folders.into_iter().map(|f| (f.id, f.name)).collect(), fresh)))
            });
        }
        self.backend.call(
            async move {
                for l in ids {
                    crate::commands::library::library_command::rescan_library(app.clone(), app.state(), l).await?;
                }
                Ok(())
            },
            move |me, r: Result<(), AppError>| {
                me.views.settings.syncing = None;
                match r {
                    Ok(()) => me.toast(ToastKind::Success, t("servers.synced_toast").replace("{name}", &name), None),
                    Err(e) => me.toast_error(t("notify.error"), e),
                }
                me.reload_servers();
                me.load_profile_data();
                true
            },
        );
        true
    }

    pub(crate) fn settings_server_update(&mut self, msg: ServerMsg) -> bool {
        let app = self.backend.app.clone();
        let error = |me: &mut MusicApp, r: Result<(), AppError>| {
            if let Err(e) = r {
                me.toast_error(t("notify.error"), e);
            }
            me.reload_servers();
            true
        };
        match msg {
            ServerMsg::Enabled(id) => {
                let on = !self.data.servers.iter().any(|s| s.server.id == id && s.server.enabled);
                self.backend.call(async move { server_command::server_set_enabled(app.state(), id, on).await }, error);
            }
            ServerMsg::PinPlaylists(id) => {
                let on = !self.data.servers.iter().any(|s| s.server.id == id && s.server.pin_playlists);
                self.backend.call(async move { server_command::server_set_pin_playlists(app.state(), id, on).await }, error);
            }
            ServerMsg::Quality(id, i) => {
                let (format, bitrate) = QUALITIES.get(i as usize).copied().unwrap_or((None, None));
                self.backend.call(async move { server_command::server_set_transcode(app.state(), id, format.map(String::from), bitrate).await }, error);
            }
            ServerMsg::Sync(id) => return self.server_sync(id),
            ServerMsg::ClearOffline(id) => self.offline_clear(id),
            ServerMsg::Discover => {
                if self.views.settings.rm_searching {
                    return false;
                }
                self.views.settings.rm_searching = true;
                self.backend.call(async move { Ok::<_, AppError>(server_command::rustmusic_discover().await) }, |me, r| {
                    me.views.settings.rm_searching = false;
                    me.views.settings.rm_found = r.unwrap_or_default();
                    true
                });
            }
            ServerMsg::AskRemove(id) => return self.typed_update(crate::models::layout::TypedMsg::RemoveServer(id)),
            ServerMsg::Remove(id) => {
                self.backend.call(async move { server_command::server_remove(app.state(), id).await }, error);
            }
        }
        true
    }
}
