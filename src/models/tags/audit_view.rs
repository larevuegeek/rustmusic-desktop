/// Une catégorie de constat, prête à afficher.
pub struct AuditLine {
    /// Rang dans le compte rendu, pour verser ses fichiers dans l'atelier.
    pub index: usize,
    pub label: String,
    pub samples: String,
    pub count: String,
    /// Largeur de la jauge, en pour cent de la plus grosse catégorie de sa gravité.
    pub share: f32,
}

/// Les catégories d'une même gravité.
pub struct AuditSection {
    pub severity: &'static str,
    pub label: String,
    /// Ce que la gravité veut dire pour l'utilisateur.
    pub hint: String,
    pub icon: &'static str,
    /// Couleur de la pastille et des jauges.
    pub color: &'static str,
    pub lines: Vec<AuditLine>,
}

/// L'état de la bibliothèque, en tête de page.
pub struct AuditHealth {
    /// « 69 % ».
    pub percent: String,
    /// Largeur de la jauge, en pour cent.
    pub bar: f32,
    /// « 4 458 morceaux à revoir sur 14 512 ».
    pub detail: String,
}

pub struct AuditView {
    pub loading: bool,
    pub skeleton: bool,
    pub error: Option<String>,
    pub summary: String,
    pub health: Option<AuditHealth>,
    pub all_good: bool,
    pub sections: Vec<AuditSection>,
}
