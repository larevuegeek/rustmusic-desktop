/// Ce que montre l'éditeur de l'atelier : la sélection, ou une catégorie du bilan.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum WorkshopLot {
    #[default]
    Basket,
    /// La catégorie, par sa clé (`missing_title`…).
    Category(String),
}

/// Geste qui attend que des modifications non écrites soient abandonnées.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkshopPending {
    /// Vider la sélection.
    Clear,
    /// Ouvrir une autre catégorie (rang dans le bilan).
    Category(usize),
}
