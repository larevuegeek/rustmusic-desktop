#[derive(Debug, Clone)]
pub struct WorkshopFile {
    pub path: String,
    pub original: [String; 12],
    pub edits: [Option<String>; 12],
    pub readable: bool,
    /// Vignette du fichier, partagée : chaque étape d'annulation copie tous les fichiers.
    pub cover: Option<std::sync::Arc<str>>,
    /// Pochette posée par « Compléter en ligne » (fichier, aperçu).
    pub pending_cover: Option<(String, String)>,
}
