#[derive(Debug, Clone, PartialEq)]
pub enum CollectionMenuMsg {
    PlayAll,
    PlayNext,
    Enqueue,
    SubPlaylists,
    SubCover,
    AddTo(i64),
    Pin,
    FetchCover,
    SearchCover,
    /// Pochette choisie sur le disque.
    PickCover,
    EditTags,
    /// Le dossier de l'album, ou celui de l'artiste, dans l'Explorateur (le Finder).
    Reveal,
    /// Bibliothèque d'un serveur : tous les morceaux gardés hors ligne.
    KeepOffline,
    Close,
}
