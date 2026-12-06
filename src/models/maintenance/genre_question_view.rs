/// Ce qu'affiche la question « Séparer les genres ? » : le tag le plus fréquent en grand, les
/// suivants en liste, et le bilan du choix courant.
pub(crate) struct GenreQuestionView {
    pub pills: Vec<crate::models::settings::Pill>,
    pub hero: Option<crate::models::maintenance::GenreExample>,
    pub examples: Vec<crate::models::maintenance::GenreExample>,
    /// « et 12 autres », s'il en reste.
    pub more: Option<String>,
    pub summary: String,
    pub can_split: bool,
}
