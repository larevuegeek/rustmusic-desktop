//! Affichage du hors ligne : marque d'un morceau de serveur, résumé par serveur.

use crate::app::music_app::MusicApp;
use karbon_ui::intl;
use karbon_ui::intl::t;
use crate::core::remote::source_of;
use crate::models::servers::CloudMark;

impl MusicApp {
    /// Gardé hors ligne, téléchargé ou en attente.
    pub fn offline_held(&self, path: &str) -> bool {
        self.data.offline.ready.contains(path) || self.data.offline.pending.contains(path)
    }

    /// Morceau d'un serveur qui ne répond pas, et pas téléchargé : il ne se lira pas.
    pub fn track_unreachable(&self, path: &str) -> bool {
        let server = source_of(path);
        server != 0 && self.server_online(server) == Some(false) && !self.data.offline.ready.contains(path)
    }

    /// Nuage d'un morceau de serveur ; dans la source de ce serveur, seuls « hors ligne » et
    /// « en attente » renseignent.
    pub fn cloud_mark(&self, path: &str) -> Option<CloudMark> {
        let server = source_of(path);
        if server == 0 {
            return None;
        }
        let kept = self.data.offline.ready.contains(path);
        let pending = self.data.offline.pending.contains(path);
        let in_source = self.data.servers.iter().any(|s| s.server.id == server && s.libraries.iter().any(|l| Some(l.id) == self.data.library_id));
        if !kept && !pending && in_source {
            return None;
        }
        let unreachable = !kept && self.server_online(server) == Some(false);
        let name = self.data.servers.iter().find(|s| s.server.id == server).map(|s| s.server.name.clone()).unwrap_or_default();
        let (icon, title) = if kept {
            ("material-symbols:cloud-done-outline-rounded", t("servers.offline_kept"))
        } else if pending {
            ("material-symbols:cloud-download-outline-rounded", t("servers.offline_pending"))
        } else if unreachable {
            ("material-symbols:cloud-outline-rounded", t("servers.offline"))
        } else {
            ("material-symbols:cloud-outline-rounded", t("servers.streamed_from").replace("{name}", &name))
        };
        Some(CloudMark { icon, unreachable, title })
    }

    /// « Hors ligne : 12 morceaux · 84 Mo · 3 en attente ».
    pub fn offline_summary(&self, server: i64) -> Option<String> {
        let o = self.data.offline.by_server.get(&server)?;
        let mut parts = vec![t("servers.offline_summary")
            .replace("{n}", &intl::number((o.ready + o.pending) as i64))
            .replace("{size}", &intl::bytes(o.bytes))];
        if o.pending > 0 {
            parts.push(t("servers.offline_waiting").replace("{n}", &intl::number(o.pending as i64)));
        }
        Some(parts.join(" · "))
    }

    /// La bibliothèque ouverte vient d'un serveur.
    pub fn library_remote(&self) -> bool {
        self.data.libraries.iter().any(|l| Some(l.id) == self.data.library_id && l.server_id.is_some())
    }
}
