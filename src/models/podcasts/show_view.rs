use crate::models::podcasts::*;

pub struct ShowView {
    pub title: String,
    pub title_long: bool,
    pub author: Option<String>,
    pub cover: Option<String>,
    pub episodes_n: String,
    pub unplayed: Option<String>,
    pub latest: Option<String>,
    pub to_listen: Option<i64>,
    pub resume: Option<(String, f32, String, bool)>,
    pub pinned: bool,
    pub auto_download: bool,
    pub has_unplayed: bool,
    pub description: Option<String>,
    pub description_open: bool,
    /// Épisodes bâtis, chacun avec le titre de son mois s'il l'ouvre.
    pub episodes: Vec<(Option<String>, EpisodeRow)>,
    /// Épisodes en tout et rang du premier bâti (grille fenêtrée).
    pub total: usize,
    pub shown_from: usize,
    pub empty: bool,
    pub older: bool,
    pub unplayed_only: bool,
    pub verification: bool,
    pub menu: bool,
    pub confirm: bool,
}
