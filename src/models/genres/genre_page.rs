use crate::query::track::track_list_row::TrackListRow;
use crate::models::shared::ListWindow;

pub struct GenrePage {
    pub name: String,
    /// Période (décennie, année choisie) ; `None` pour un genre.
    pub period: Option<(i64, Option<i64>)>,
    /// Page d'un compositeur (`name` est son nom).
    pub composer: bool,
    /// Fiche d'un mix : sa clé (`name` aussi) ; les morceaux sont son tirage du jour.
    pub mix: Option<String>,
    /// Fiche d'un niveau de qualité (ou d'un groupe) : les titres de ses albums.
    pub quality: Option<crate::models::quality::QualityPick>,
    /// Photo du compositeur cherchée sur Deezer (`fetch_composer_image`).
    pub photo: Option<String>,
    pub tracks: Vec<TrackListRow>,
    pub loading: bool,
    pub error: bool,
    pub view: Option<&'static str>,
    pub sort_albums: &'static str,
    pub sort: String,
    pub asc: bool,
    /// Les filtres qui ne sont pas l'axe de la fiche.
    pub facets: crate::models::shared::Facets,
    /// Décennies, niveaux et formats choisis sur la liste des genres avant d'ouvrir celui-ci.
    pub carried: crate::models::genres::GenreFilters,
    /// Les éléments bâtis de l'onglet ouvert (albums, morceaux ou artistes).
    pub window: ListWindow,
}
