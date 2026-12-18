/// Le volet de l'atelier, prêt à afficher.
pub struct RailView {
    pub folded: bool,
    /// Bibliothèque d'un serveur : pas de bilan.
    pub remote: bool,
    pub loading: bool,
    /// Part de la bibliothèque en ordre (0 à 100), et son libellé (« 68 % »).
    pub percent: f32,
    pub percent_label: String,
    /// « 4 656 à revoir ».
    pub to_review: String,
    /// Barre segmentée : couleur et part de chaque gravité.
    pub segments: Vec<(&'static str, f32)>,
    pub basket: RailBasket,
    pub sections: Vec<RailSection>,
    /// Le bilan est vide : rien à corriger.
    pub all_good: bool,
    pub error: Option<String>,
}

/// La carte « Ma sélection ».
pub struct RailBasket {
    pub on: bool,
    pub count: usize,
    /// « 14 morceaux », « Vide » ; « 14 » pour la pastille.
    pub label: String,
    pub short: String,
    /// Les premières pochettes, empilées.
    pub covers: Vec<String>,
}

/// Les catégories d'une gravité.
pub struct RailSection {
    pub severity: &'static str,
    pub label: String,
    pub icon: &'static str,
    pub color: &'static str,
    /// Nombre court, pour la pastille du volet replié (« 1,9k »).
    pub short: String,
    pub lines: Vec<RailLine>,
    /// Volet replié : la fenêtre de la pastille, ouverte sans survol (banc d'essai).
    pub forced: bool,
}

/// Une catégorie.
pub struct RailLine {
    /// Rang dans le bilan.
    pub index: usize,
    pub label: String,
    pub count: String,
    pub on: bool,
}

/// Un album à revoir de la sélection vide.
pub struct ReviewAlbum {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<String>,
    /// Son constat le plus fréquent, et la couleur de sa gravité.
    pub issue: String,
    pub color: &'static str,
    pub added: bool,
}

/// Un résultat de la recherche de la sélection.
pub struct BasketHit {
    pub index: usize,
    pub title: String,
    /// « Album · Nirvana ».
    pub subtitle: String,
    pub cover: Option<String>,
    pub icon: &'static str,
    /// Un artiste : vignette ronde.
    pub round: bool,
    pub added: bool,
    pub picked: bool,
}
