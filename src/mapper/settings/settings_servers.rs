use crate::models::settings::*;
use karbon_ui::intl;
use crate::helper::date::parse_date;
use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::models::app::Msg;
use crate::models::settings::Control;
use crate::models::settings::Ghost;
use crate::models::settings::GroupAction;
use crate::models::settings::OptionGroup;
use crate::models::settings::OptionRow;
use crate::models::settings::SettingsMsg;
use crate::entity::server::server::ServerEntry;

/// Qualité de lecture : l'original, ou un transcodage fait par le serveur.
pub const QUALITIES: [(Option<&str>, Option<i64>); 4] = [(None, None), (Some("mp3"), Some(320)), (Some("mp3"), Some(192)), (Some("mp3"), Some(128))];

/// Les libellés de `QUALITIES` ; RustMusic Server réduit en AAC.
pub fn quality_labels(s: &ServerEntry) -> Vec<String> {
    let codec = if s.server.kind == "rustmusic" { "AAC" } else { "MP3" };
    let mut labels = vec![t(if s.server.kind == "rustmusic" { "servers.quality_original_rustmusic" } else { "servers.quality_original" })];
    labels.extend([320, 192, 128].map(|k| format!("{codec} {k} kbit/s")));
    labels
}

/// L'indice de la qualité du serveur.
pub fn quality_of(s: &ServerEntry) -> u64 {
    match (&s.server.transcode_format, s.server.transcode_bitrate.unwrap_or(192)) {
        (None, _) => 0,
        (Some(_), 320) => 1,
        (Some(_), 128) => 3,
        _ => 2,
    }
}

/// `describe` : type, version, utilisateur, adresse.
pub fn describe(s: &ServerEntry) -> String {
    let v = &s.server;
    let mut type_ = v.server_type.clone().unwrap_or_default();
    if let Some(c) = type_.get(..1) {
        type_ = c.to_uppercase() + &type_[1..];
    }
    [Some(type_), v.server_version.as_ref().and_then(|x| x.split(' ').next()).map(String::from), Some(v.username.clone()), Some(v.url.clone())]
        .into_iter()
        .flatten()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// « Synchronisé le … » ou « Jamais synchronisé ».
pub fn synced_label(s: &ServerEntry) -> String {
    match &s.server.last_sync_at {
        Some(d) => t("servers.synced_at").replace("{date}", &parse_date(d).map_or_else(|| (d).to_string(), |d| intl::date_time(d.into()))),
        None => t("servers.never_synced"),
    }
}

impl MusicApp {
    /// RustMusic Server en tête, dans son propre bloc ; puis les autres serveurs.
    pub(crate) fn settings_servers(&self) -> Vec<OptionGroup> {
        let row = |s: &ServerEntry| {
            self.keep(
                OptionRow::block(&s.server.id.to_string(), Control::Block("server")),
                &format!("serveur rustmusic subsonic opensubsonic navidrome jellyfin emby dlna minidlna {} {}", s.server.name, s.server.url),
            )
        };
        let (own, others): (Vec<&ServerEntry>, Vec<&ServerEntry>) = self.data.servers.iter().partition(|s| s.server.kind == "rustmusic");
        let mut rustmusic: Vec<Option<OptionRow>> = own.iter().map(|s| row(s)).collect();
        rustmusic.push(self.keep(OptionRow::block("rm_connect", Control::Block("rm-connect")), "rustmusic server serveur appairage code qr connecter réseau nas"));
        let mut lines: Vec<Option<OptionRow>> = others.iter().map(|s| row(s)).collect();
        if others.is_empty() {
            lines.push(self.keep(
                OptionRow::new("servers_empty", String::new(), t("servers.empty"), Control::Block("servers-empty")),
                "serveur subsonic opensubsonic navidrome jellyfin emby dlna minidlna gonic airsonic",
            ));
        }
        if !self.data.servers.is_empty() {
            lines.push(self.keep(
                OptionRow::new(
                    "duplicate_version",
                    t("sources.duplicate"),
                    t("sources.duplicate_hint"),
                    Control::Select(
                        "duplicate_version",
                        self.data.setting("duplicate_version").unwrap_or("local").to_string(),
                        vec![("local".into(), t("sources.duplicate_local")), ("server".into(), t("sources.duplicate_server"))],
                    ),
                ),
                "double doublon version locale serveur toutes les sources",
            ));
        }
        lines.push(self.keep(OptionRow::block("servers_add", Control::Block("servers-add")), "ajouter serveur subsonic navidrome jellyfin emby dlna"));
        vec![
            self.option_group("rustmusic", Some("RustMusic Server".into()), Some(t("servers.rm_tagline")), None, rustmusic)
                .with_action(GroupAction::Badge(t("settings.beta_badge"), "amber")),
            self.option_group("servers", Some(t("servers.others")), Some(t("servers.others_hint")), Some("servers.group"), lines)
                .with_action(GroupAction::Badge(t("settings.beta_badge"), "amber")),
        ]
    }

    /// Serveurs RustMusic trouvés sur le réseau et pas encore ajoutés.
    pub fn rm_unadded(&self) -> Vec<crate::core::rustmusic::discovery::Found> {
        let added = |f: &crate::core::rustmusic::discovery::Found| {
            self.data.servers.iter().any(|s| s.server.kind == "rustmusic" && (s.server.device_id.as_deref() == Some(f.id.as_str()) || s.server.url == f.url))
        };
        self.views.settings.rm_found.iter().filter(|f| !added(f)).cloned().collect()
    }

    /// Un serveur RustMusic est déjà ajouté.
    pub fn has_rustmusic_server(&self) -> bool {
        self.data.servers.iter().any(|s| s.server.kind == "rustmusic")
    }

    /// Le serveur d'une ligne `server`.
    pub fn server_of(&self, key: &str) -> Option<&ServerEntry> {
        self.data.servers.iter().find(|s| s.server.id.to_string() == key)
    }

    /// Ses boutons : dossiers, synchroniser (actif), retirer.
    pub fn server_buttons(&self, s: &ServerEntry) -> Vec<Ghost> {
        let sm = |m: ServerMsg| Msg::Settings(SettingsMsg::Server(m));
        let mut b = Vec::new();
        if s.server.enabled {
            b.push(Ghost::new("material-symbols:create-new-folder-outline-rounded", t("servers.folders"), Msg::ServerForm(crate::models::servers::ServerFormMsg::OpenFolders(s.server.id))));
            let sync = self.views.settings.syncing;
            b.push(Ghost::new("material-symbols:sync-rounded", t("servers.sync"), sm(ServerMsg::Sync(s.server.id))).busy(sync == Some(s.server.id)).disabled(sync.is_some()));
        }
        b.push(Ghost::new("material-symbols:delete-outline-rounded", t("servers.remove"), sm(ServerMsg::AskRemove(s.server.id))));
        b
    }
}
