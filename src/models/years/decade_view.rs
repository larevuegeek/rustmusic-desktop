use crate::models::app::Msg;
use crate::models::years::PeriodTile;

/// Une pastille d'année sous une décennie (vue liste).
pub struct YearChip {
    pub year: i64,
    pub albums: usize,
    /// « 3 albums ».
    pub label: String,
    pub open: Msg,
    pub checked: Option<bool>,
}

pub struct DecadeView {
    pub d: i64,
    pub short: String,
    pub hue: f32,
    pub name: String,
    pub albums_n: (String, String),
    pub tracks_n: (String, String),
    pub artists_n: (String, String),
    pub chips: Vec<YearChip>,
    pub mix: String,
    /// En grille : la décennie puis ses années ayant des albums.
    pub tiles: Vec<PeriodTile>,
    /// La fiche, ou la case à cocher en mode sélection.
    pub open: Msg,
    pub checked: Option<bool>,
}
