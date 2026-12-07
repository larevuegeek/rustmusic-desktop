#[derive(Debug, Clone, PartialEq)]
pub enum PlaylistsMsg {
    Kind(&'static str),
    Sort(&'static str),
    ClearFilters,
    Pin(i64, bool),
    /// Le bouton ▶ d'une carte : toute la playlist, depuis le début.
    Play(i64),
}
