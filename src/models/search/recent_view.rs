use crate::models::app::Msg;

/// La liste des recherches récentes.
#[derive(Debug, Clone)]
pub struct RecentView {
    pub items: Vec<RecentItem>,
    /// Vignettes (sinon liste).
    pub tiles: bool,
}

#[derive(Debug, Clone)]
pub struct RecentItem {
    pub n: usize,
    pub title: String,
    pub cover: Option<String>,
    pub round: bool,
    pub icon: &'static str,
    pub kind: String,
    /// La ligne grise : le type puis l'artiste, l'album, l'année, chacun avec son lien.
    pub links: Vec<(String, Option<Msg>)>,
    pub on: bool,
}
