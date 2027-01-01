#[derive(Debug, Clone, PartialEq)]
pub enum CollectionMenuMsg {
    PlayAll,
    PlayNext,
    Enqueue,
    /// « Lancer un mix » (album, artiste).
    Mix,
    SubPlaylists,
    SubCover,
    AddTo(i64),
    Pin,
    FetchCover,
    SearchCover,
    /// Pochette choisie sur le disque.
    PickCover,
    EditTags,
    /// Ses morceaux ajoutés à la sélection de l'atelier.
    Workshop,
    /// « Séparer cet album… »
    Split,
    /// « Réunir les albums »
    Reunite,
    /// Le dossier de l'album, ou celui de l'artiste, dans l'Explorateur (le Finder).
    Reveal,
    /// Bibliothèque d'un serveur : tous les morceaux gardés hors ligne.
    KeepOffline,
    Close,
}
