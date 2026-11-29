//! Morceaux de serveur gardés hors ligne : l'état, l'ajout et le retrait.

use crate::models::servers::{OfflineCount, OfflineState};
use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::models::layout::ToastKind;
use crate::commands::network::server_command;
use crate::controller::library::collection_menu::count;

impl MusicApp {
    /// Relit l'état ; des morceaux en attente relancent leur téléchargement.
    pub(crate) fn offline_load(&mut self) {
        let app = self.backend.app.clone();
        self.backend.call(async move { server_command::offline_list(app.clone(), app.state()).await }, |me, r| {
            let Ok(items) = r else { return false };
            let mut state = OfflineState::default();
            for i in items {
                let c = state.by_server.entry(i.server_id).or_insert_with(OfflineCount::default);
                if i.ready {
                    c.ready += 1;
                    state.ready.insert(i.path);
                } else {
                    c.pending += 1;
                    state.pending.insert(i.path);
                }
                c.bytes += i.size.unwrap_or(0).max(0) as u64;
            }
            me.data.offline = state;
            true
        });
    }

    /// Garde ces morceaux hors ligne ; `title` : ce que dit le message (un morceau), sinon le nombre ajouté.
    pub(crate) fn offline_keep(&mut self, paths: Vec<String>, title: Option<String>) {
        let app = self.backend.app.clone();
        self.backend.call(async move { server_command::offline_add(app.clone(), app.state(), paths).await }, move |me, r| {
            match r {
                Ok(n) => {
                    let message = title.unwrap_or_else(|| count(n as usize, "servers.offline_added_one", "servers.offline_added_n"));
                    me.toast(ToastKind::Success, t("servers.offline_keep"), Some(message));
                }
                Err(e) => me.toast(ToastKind::Error, t("notify.error"), Some(e)),
            }
            true
        });
    }

    pub(crate) fn offline_drop(&mut self, paths: Vec<String>) {
        if paths.is_empty() {
            return;
        }
        let app = self.backend.app.clone();
        self.backend.call(async move { server_command::offline_remove(app.clone(), app.state(), paths).await }, |me, r| {
            if let Err(e) = r {
                me.toast(ToastKind::Error, t("notify.error"), Some(e));
            }
            true
        });
    }

    /// Tous les morceaux hors ligne d'un serveur, prêts ou en attente.
    pub(crate) fn offline_clear(&mut self, server: i64) {
        let prefix = format!("{}{server}/", crate::core::remote::SCHEME);
        let o = &self.data.offline;
        let paths = o.ready.iter().chain(&o.pending).filter(|p| p.starts_with(&prefix)).cloned().collect();
        self.offline_drop(paths);
    }
}
