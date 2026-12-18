use crate::models::tracks::TrackMenuAt;

#[derive(Debug, Clone, PartialEq)]
pub enum PlaylistMenuMsg {
    Open(TrackMenuAt, i64),
    Play,
    Edit,
    KeepOffline,
    Export,
    /// Ses morceaux ajoutés à la sélection de l'atelier.
    Workshop,
    Pin,
    Delete,
    Close,
}
