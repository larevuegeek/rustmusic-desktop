use crate::models::app::Msg;

/// Une carte (grille) ou ligne (liste) d'album.
#[derive(Debug, Clone)]
pub struct AlbumItem {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: String,
    pub cover: Option<String>,
    /// Mini badges, à partir de deux qualités.
    pub versions: Vec<(crate::models::tracks::Tier, String)>,
    pub tracks: String,
    pub tracks_n: String,
    pub tracks_label: String,
    pub duration: String,
    pub compilation: bool,
    /// Clic sur la carte : la page de l'album (la discographie d'un artiste ouvre son groupe).
    pub open: Msg,
    /// En sélection : cochée ou non.
    pub checked: Option<bool>,
}
