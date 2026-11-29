/// Ce qu'une récupération en ligne va chercher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchKind {
    Covers,
    Portraits,
}

impl FetchKind {
    /// Identifiant de la tâche, pour l'annuler (`cancel_task`).
    pub fn task(self) -> &'static str {
        match self {
            FetchKind::Covers => "album-covers",
            FetchKind::Portraits => "artist-images",
        }
    }
}

/// Une récupération de pochettes ou de portraits en cours.
#[derive(Debug, Clone)]
pub struct FetchProgress {
    pub kind: FetchKind,
    pub current: i64,
    pub total: i64,
    /// Album ou artiste en cours.
    pub name: String,
    pub found: i64,
    pub stopping: bool,
}
