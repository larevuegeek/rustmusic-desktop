/// Source d'un portrait proposé ; `All` ne sert qu'au filtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortraitSource {
    All,
    Deezer,
    Wikipedia,
}

/// Un portrait trouvé en ligne.
#[derive(Debug, Clone)]
pub struct PortraitHit {
    pub source: PortraitSource,
    pub title: String,
    /// Fans (Deezer) ou description de l'article (Wikipédia).
    pub detail: Option<String>,
    /// Adresse de l'image en grand, téléchargée si on la choisit.
    pub full: String,
    /// Vignette en cache sur le disque, le temps qu'elle arrive : rien.
    pub thumb: Option<String>,
}

/// La fenêtre du portrait d'un artiste.
#[derive(Debug, Clone)]
pub struct PortraitEditor {
    pub artist_id: String,
    pub name: String,
    pub current: Option<String>,
    pub query: String,
    pub hits: Vec<PortraitHit>,
    pub searching: bool,
    pub failed: bool,
    pub source: PortraitSource,
    pub selected: Option<usize>,
    pub busy: bool,
    /// Seule la dernière recherche lancée s'affiche.
    pub seq: u64,
}
