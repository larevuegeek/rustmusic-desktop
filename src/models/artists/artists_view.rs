use crate::models::app::Choice;
use crate::models::artists::ArtistItem;

pub struct ArtistsView {
    pub items: Vec<ArtistItem>,
    /// Élément amené en haut d'une nouvelle zone (`scroll-initial-target`).
    pub target: Option<String>,
    pub total: usize,
    pub shown_from: usize,
    pub shown_to: usize,
    pub sort_label: String,
    pub sort_icon: &'static str,
    pub sorts: Vec<Choice>,
    pub views: Vec<Choice>,
    pub placeholder: String,
    pub letters: Vec<(&'static str, bool)>,
    /// Bascule tous les artistes / artistes d'album / compositeurs (s'il y en a).
    pub modes: Vec<crate::models::artists::ArtistMode>,
    pub by_composer: bool,
}
