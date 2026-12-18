/// D'où viennent les morceaux.
#[derive(Debug, Clone, PartialEq)]
pub enum CollectionSource {
    Album { id: String, artist: Option<String> },
    Genre(String),
    Composer(String),
    /// Années incluses (une décennie, ou une seule année).
    Period(i64, i64),
    Playlist(i64),
    Artist(String),
    /// Un dossier et ses sous-dossiers (vue Dossiers).
    Folder(String),
    /// Le tirage du jour d'un mix (clé de la tuile), déjà en mémoire.
    Mix(String),
    /// Des titres choisis dans ces albums (un niveau de qualité).
    Albums { ids: Vec<String>, tracks: std::collections::HashSet<String> },
}

impl CollectionSource {
    /// Une playlist et un dossier gardent leurs fichiers ; un niveau de qualité, les siens.
    pub(crate) fn keeps_files(&self) -> bool {
        matches!(self, Self::Playlist(_) | Self::Folder(_) | Self::Albums { .. })
    }
}
