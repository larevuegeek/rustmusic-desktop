/// Fenêtre glissante sur une liste déjà en mémoire : seuls les éléments `start..end` sont
/// bâtis. Elle grandit par pas à l'approche du bas et lâche une tranche en haut au-delà de
/// `capacity`, quand la vue en est assez loin ; l'ancrage du défilement garde l'élément regardé en place.
#[derive(Debug, Clone, PartialEq)]
pub struct ListWindow {
    /// Nombre d'éléments visé quand la vue permet de retirer une tranche.
    pub capacity: usize,
    pub start: usize,
    pub end: usize,
    /// Fin visée quand la fenêtre grandit par pas ; 0 : rien en cours.
    pub(crate) target_end: usize,
    /// Génération de la zone défilante : une nouvelle zone (filtres, tri, saut à une
    /// lettre) repart du haut, ou de `target`.
    pub view: u64,
    /// Index de l'élément amené en haut d'une nouvelle zone (saut à une lettre).
    pub target: Option<usize>,
    /// Éléments par rangée d'une grille (1 : une liste). Le haut de la fenêtre reste sur un
    /// début de rangée, sans quoi chaque carte change de colonne quand une tranche part.
    pub(crate) columns: usize,
}
