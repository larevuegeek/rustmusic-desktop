/// La fenêtre « Playlists trouvées », prête à dessiner.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundPlaylistsView {
    pub title: String,
    pub subtitle: String,
    pub rows: Vec<FoundPlaylistRow>,
    pub loading: bool,
    /// « Importer 4 playlists ».
    pub confirm: String,
    pub ready: bool,
    pub importing: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoundPlaylistRow {
    pub id: i64,
    pub name: String,
    pub file: String,
    pub covers: Vec<String>,
    pub count: String,
    pub state: String,
    /// Part des titres retrouvés, de 0 à 100.
    pub share: f32,
    pub on: bool,
    /// Tous les titres sont là.
    pub complete: bool,
    /// Aucun titre connu : la ligne ne se coche pas.
    pub empty: bool,
}
