#[derive(Debug, Clone, PartialEq)]
pub enum FoldersMsg {
    Root,
    Parent,
    /// Ouvre ce dossier (chemin, nom).
    Open(String, String),
    /// Clic sur un fichier : lecture dans l'ordre du dossier.
    PlayFile(String),
    PlayFolder,
    /// En sélection : coche ou décoche le fichier de ce rang (parmi les fichiers du dossier).
    Pick(usize),
    /// Les fichiers du dossier dans l'atelier de tags.
    EditTags,
    Sort(&'static str),
    Covers,
    /// Éléments à bâtir, demandés par la grille fenêtrée (`onrange`).
    Range(std::ops::Range<usize>),
    /// Fichiers à bâtir, en grille (leur grille fenêtrée suit celle des dossiers).
    FilesRange(std::ops::Range<usize>),
}
