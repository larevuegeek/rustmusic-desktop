/// Une ligne de la file ou des playlists, sur l'écran de dépôt.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DropRow {
    pub covers: Vec<String>,
    pub title: String,
    pub detail: String,
}
