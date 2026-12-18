#[derive(Debug, Clone, PartialEq)]
pub enum TrackMenuMsg {
    Play,
    PlayNext,
    Enqueue,
    Like,
    Sub,
    AddTo(i64),
    NewPlaylist,
    Track,
    Album,
    Artist,
    Tags,
    /// Ajouté à la sélection de l'atelier.
    Workshop,
    /// Fichier local : affiché dans l'explorateur de fichiers.
    Reveal,
    /// Fichier local : chemin copié dans le presse-papiers.
    CopyPath,
    /// Morceau d'un serveur : gardé hors ligne, ou plus.
    Offline,
    /// Retirer de la playlist ou de l'historique ouverts.
    Remove,
    Close,
}
