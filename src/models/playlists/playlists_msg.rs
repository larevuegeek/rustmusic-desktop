#[derive(Debug, Clone, PartialEq)]
pub enum PlaylistsMsg {
    Kind(&'static str),
    Sort(&'static str),
    ClearFilters,
    Pin(i64, bool),
    /// Supprime la playlist (id, nom), confirmée si elle vient d'un serveur.
    Delete(i64, String),
    /// Le bouton ▶ d'une carte : toute la playlist, depuis le début.
    Play(i64),
}
