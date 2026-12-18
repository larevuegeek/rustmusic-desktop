use std::collections::HashSet;

#[derive(Default)]
pub struct SettingsState {
    pub search: String,
    pub replies: HashSet<&'static str>,
    /// « Organiser les onglets » : demandé à l'ouverture de la page, puis le groupe amené à l'écran.
    pub tabs_asked: bool,
    pub show_tabs: bool,
    pub audio: crate::models::settings::AudioState,
    pub dlna: crate::models::settings::DlnaState,
    /// Place prise par les épisodes téléchargés.
    pub downloads_size: Option<i64>,
    pub scrobble: crate::models::settings::ScrobbleState,
    pub remote: crate::models::settings::RemoteState,
    pub storage: crate::models::settings::StorageState,
    /// Serveur en cours de synchronisation.
    pub syncing: Option<i64>,
    /// Action dont les touches sont en saisie.
    pub shortcut_editing: Option<String>,
    /// Combinaison refusée pendant la saisie (déjà prise par une autre action).
    pub shortcut_notice: Option<String>,
    pub hotkeys: crate::models::settings::HotkeysState,
    pub guide: crate::models::settings::GuideState,
    pub license_open: bool,
    /// Échange de fichier en cours (« opml_import », « backup_export »…) : son bouton tourne.
    pub file_busy: Option<&'static str>,
    /// Serveurs RustMusic trouvés sur le réseau, et recherche en cours.
    pub rm_found: Vec<crate::core::rustmusic::discovery::Found>,
    pub rm_searching: bool,
    /// Sélecteur de l'accent personnalisé ouvert, et ses gestes en cours.
    pub accent_open: bool,
    pub accent_colors: karbon_ui::ui::editor::ColorPickerState,
}
