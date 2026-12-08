use crate::models::quality::QualityPick;
use crate::models::shared::{Facet, YearSpan};

/// Un filtre de la page ouverte : ouvrir son menu, ou choisir (`None` : tout).
#[derive(Debug, Clone, PartialEq)]
pub enum FacetMsg {
    Menu(Facet),
    Genre(Option<String>),
    Years(Option<YearSpan>),
    Quality(Option<QualityPick>),
}
