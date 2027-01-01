use karbon_ui::ui::runtime::Key;

#[derive(Debug, Clone, PartialEq)]
pub enum TrackMenuMsg {
    Play,
    PlayNext,
    Enqueue,
    /// « Lancer un mix » : des titres proches, à la place de la file.
    Mix,
    Like,
    Sub,
    AddTo(i64),
    NewPlaylist,
    /// Menu du lecteur : texte du champ de recherche, puis ses touches.
    PlaylistQuery(String),
    PlaylistKey(Key),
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
