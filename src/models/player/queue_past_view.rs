/// La section « Précédents », lignes du volet (`QueueRowView`) ou du mini (`MiniQueueRow`).
pub struct QueuePastView<R> {
    /// « 12 pistes » ou « Précédents · 12 titres » ; absent quand rien ne précède.
    pub label: Option<String>,
    pub open: bool,
    /// La vue suit le titre en cours.
    pub follow: bool,
    /// Génération de la zone défilante.
    pub view: u64,
    pub rows: Vec<R>,
    /// Titres précédents en tout et rang du premier bâti (grille fenêtrée).
    pub total: usize,
    pub shown_from: usize,
}
