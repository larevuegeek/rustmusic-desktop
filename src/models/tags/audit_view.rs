/// Une catégorie de constat, prête à afficher.
pub struct AuditLine {
    /// Rang dans le compte rendu, pour verser ses fichiers dans l'atelier.
    pub index: usize,
    pub label: String,
    pub samples: String,
    pub count: String,
}

/// Les catégories d'une même gravité.
pub struct AuditSection {
    pub severity: &'static str,
    pub label: String,
    pub icon: &'static str,
    pub lines: Vec<AuditLine>,
}

pub struct AuditView {
    pub loading: bool,
    pub skeleton: bool,
    pub error: Option<String>,
    pub summary: String,
    pub all_good: bool,
    pub sections: Vec<AuditSection>,
}
