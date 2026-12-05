use crate::models::years::PeriodTile;

pub struct DecadeView {
    pub d: i64,
    pub short: String,
    pub hue: f32,
    pub name: String,
    pub albums_n: (String, String),
    pub tracks_n: (String, String),
    pub artists_n: (String, String),
    /// (année, nombre d'albums, nombre lisible).
    pub chips: Vec<(i64, usize, String)>,
    pub mix: String,
    /// En grille : la décennie puis ses années ayant des albums.
    pub tiles: Vec<PeriodTile>,
}
