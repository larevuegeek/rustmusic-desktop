use crate::models::mixes::*;

pub struct MixesView {
    /// Grille ou liste.
    pub views: Vec<crate::models::app::Choice>,
    pub loading: bool,
    pub for_you: Vec<MixTile>,
    pub custom: Vec<MixTile>,
    pub genres: Vec<MixTile>,
    pub decades: Vec<MixTile>,
}
