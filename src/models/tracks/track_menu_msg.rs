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
    /// Morceau d'un serveur : gardé hors ligne, ou plus.
    Offline,
    /// Retirer de la playlist ou de l'historique ouverts.
    Remove,
    Close,
}
