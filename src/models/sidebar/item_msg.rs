#[derive(Debug, Clone, PartialEq)]
pub enum ItemMsg {
    Play,
    /// « Lancer un mix ».
    Mix,
    Open,
    Pin,
    Check,
    /// La fenêtre du portrait (artiste).
    Portrait,
    /// Le dossier dans l'Explorateur (le Finder).
    Reveal,
    Close,
}
