/// La plage bâtie d'une longue liste en mémoire : celle que sa grille fenêtrée demande
/// (`<k-virtual-grid onrange>`), atteinte par pas en bas pour ne pas tout bâtir d'un coup.
#[derive(Debug, Clone, PartialEq)]
pub struct ListWindow {
    /// Éléments bâtis à l'ouverture, avant la première demande de la grille.
    pub initial: usize,
    pub start: usize,
    pub end: usize,
    /// Fin visée quand la fenêtre grandit par pas ; 0 : rien en cours.
    pub(crate) target_end: usize,
    /// Génération de la zone défilante : une nouvelle zone (filtres, tri, saut à une
    /// lettre) repart du haut, ou de `target`.
    pub view: u64,
    /// Index de l'élément amené en haut d'une nouvelle zone (saut à une lettre).
    pub target: Option<usize>,
}
