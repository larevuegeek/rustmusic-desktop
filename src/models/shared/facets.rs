use crate::models::quality::QualityPick;

/// Les filtres Genre, Année et Qualité d'une liste (onglets Albums et Morceaux, fiches).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Facets {
    /// Un genre, ou `NO_GENRE` pour les albums sans genre.
    pub genre: Option<String>,
    pub years: Option<YearSpan>,
    pub quality: Option<QualityPick>,
}

/// Une décennie entière, ou une seule année.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum YearSpan {
    Decade(i32),
    Year(i32),
}

/// L'un des trois filtres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Facet {
    Genre,
    Year,
    Quality,
}
