#[derive(Debug, Clone, PartialEq)]
pub enum SettingsMsg {
    Search(String),
    Fold(&'static str),
    /// Replie (`true`) ou déplie toutes les sections de la page.
    FoldAll(bool),
    Restore,
    Toggle(&'static str),
    Set(&'static str, String),
    /// Audio : relister les sorties, mode exclusif, qualité, Replay Gain, test du DAC.
    RefreshDevices,
    Exclusive(bool),
    Quality(&'static str),
    ReplayGain(&'static str),
    DacTest,
    /// Réseau : serveur DLNA (marche, nom et port saisis, enregistrement).
    DlnaToggle,
    DlnaName(String),
    DlnaPort(String),
    DlnaSave,
    /// Réseau : oublie les appareils AirPlay 2 associés.
    AirplayForget,
    /// Écoute en ligne : historique des podcasts ou des radios (demande, puis confirmé).
    ClearHistory(&'static str, bool),
    Scrobble(crate::models::settings::ScrobbleMsg),
    /// Télécommande : chercher les amplis, en piloter un (ou aucun).
    AmpSearch,
    AmpSelect(Option<crate::core::amp_remote::model::Amp>),
    /// Stockage : une tâche (rescan, portraits…), une action sur un serveur.
    Storage(crate::models::settings::StorageTask),
    Server(crate::models::settings::ServerMsg),
    /// Aperçu d'import de sauvegarde : remplacer les playlists du même nom, importer.
    BackupReplace,
    BackupConfirm,
    /// Raccourcis : saisie d'une action, retour aux touches d'origine (une, toutes).
    ShortcutEdit(&'static str),
    ShortcutReset(&'static str),
    ShortcutResetAll,
    /// Raccourcis globaux : saisie d'une action, retrait de sa combinaison, réglages du bureau.
    GlobalEdit(&'static str),
    GlobalClear(&'static str),
    GlobalConfigure,
    /// Guide : mode du schéma, étape, terme du glossaire. À propos : licence, liens.
    GuideMode(bool),
    GuideStep(usize),
    GuideTerm(&'static str),
    LicenseToggle,
    OpenUrl(&'static str),
    /// Accent personnalisé : ouvre ou ferme le sélecteur, geste dans le sélecteur.
    AccentPicker,
    AccentColor(karbon_ui::ui::editor::ColorMsg),
}
