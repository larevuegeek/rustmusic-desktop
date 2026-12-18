use std::collections::HashMap;
use crate::models::shared::ListWindow;

/// Les plages bâties d'une page de morceaux, une par section (disque, groupe d'un artiste) ;
/// une page sans section n'a que la première.
#[derive(Debug, Clone, Default)]
pub struct SectionWindows {
    pub(crate) windows: HashMap<usize, ListWindow>,
    /// Sections demandées par leur grille, la plus récente d'abord.
    pub(crate) recent: Vec<usize>,
}
