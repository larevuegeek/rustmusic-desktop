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
    /// Des albums choisis (un niveau de qualité).
    Albums(Vec<String>),
}
