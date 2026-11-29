//! Dossiers introuvables au scan : partage réseau non monté, disque débranché, ou
//! partage remonté sous un autre nom (qu'on propose alors de suivre).

use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::models::app::Msg;
use crate::models::layout::{Popin, ToastKind};
use crate::commands::library::library_command;

/// Dernier dossier du chemin, pour le message.
fn folder_name(path: &str) -> String {
    let path = path.trim_end_matches(['/', '\\']);
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}

/// Nom lisible d'un montage GVFS : la valeur de `server=` (`10.0.0.170`, `nas.local`).
fn server_name(root: &str) -> String {
    root.split_once("server=").map(|(_, r)| r.split([',', '/']).next().unwrap_or(r).to_string()).unwrap_or_else(|| root.to_string())
}

impl MusicApp {
    /// `library-dirs-unavailable` : propose de suivre un partage retrouvé, sinon prévient.
    pub(crate) fn library_unavailable(&mut self, payload: &serde_json::Value) -> bool {
        let library = payload["library_id"].as_i64().unwrap_or(0);
        let dirs = payload["dirs"].as_array().map(Vec::as_slice).unwrap_or_default();
        let found = dirs.iter().find_map(|d| {
            let r = d.get("remount")?;
            Some((d["path"].as_str()?.to_string(), r["old_root"].as_str()?.to_string(), r["new_root"].as_str()?.to_string()))
        });
        if let Some((path, old, new)) = found {
            let message = t("library_unavailable.remount_found")
                .replace("{folder}", &folder_name(&path))
                .replace("{old}", &server_name(&old))
                .replace("{new}", &server_name(&new));
            let mut popin = Popin::confirm(t("library_unavailable.title"), message, t("library_unavailable.relocate"), t("updater.later"), false, Msg::Relocate(library, old, new));
            popin.icon = Some("material-symbols:folder-off-outline-rounded");
            self.open_popin(popin);
            return true;
        }
        let message = match dirs {
            [] => return false,
            [one] => t("library_unavailable.one").replace("{folder}", &folder_name(one["path"].as_str().unwrap_or_default())),
            many => t("library_unavailable.many").replace("{n}", &many.len().to_string()),
        };
        self.toast_for(ToastKind::Warning, t("library_unavailable.title"), Some(message), 9000);
        true
    }

    /// Réécrit les chemins vers le nouveau montage, puis rescanne.
    pub(crate) fn library_relocate(&mut self, library: i64, old: String, new: String) -> bool {
        // Un scan en cours tient le verrou d'import : on attend qu'il finisse.
        if self.data.scan.is_some() {
            self.backend.call(async { tokio::time::sleep(std::time::Duration::from_secs(1)).await }, move |me, ()| me.library_relocate(library, old, new));
            return false;
        }
        let app = self.backend.app.clone();
        self.backend.call(async move { library_command::relocate_library_root(app.state(), old, new).await }, move |me, r| {
            match r {
                Ok(_) => me.rescan_library(library),
                Err(e) => {
                    log::warn!("Bibliothèque : relocalisation impossible : {e}");
                    me.toast(ToastKind::Error, t("notify.error"), Some(t("library_unavailable.relocate_failed")));
                }
            }
            true
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_for_the_message() {
        assert_eq!(folder_name("/run/user/1000/gvfs/smb-share:server=nas.local,share=music/Flac/"), "Flac");
        assert_eq!(folder_name(r"E:\Musique"), "Musique");
        assert_eq!(server_name("/run/user/1000/gvfs/smb-share:server=10.0.0.170,share=music"), "10.0.0.170");
        assert_eq!(server_name("/mnt/music"), "/mnt/music");
    }
}
