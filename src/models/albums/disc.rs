use crate::models::albums::*;

pub struct Disc {
    pub n: i32,
    pub label: String,
    /// Colonnes lues de haut en bas.
    pub columns: Vec<Vec<AlbumTrack>>,
}
