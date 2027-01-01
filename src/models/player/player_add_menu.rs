/// Menu « Ajouter à une playlist » du lecteur, tel qu'il s'affiche.
pub struct PlayerAddMenu {
    /// Assez de playlists pour un champ de recherche.
    pub search: bool,
    /// Texte cherché : les playlists trouvées remplacent « Nouvelle playlist » et les groupes.
    pub searching: bool,
    pub groups: Vec<PlayerAddGroup>,
    /// Hauteur laissée à la liste, en px.
    pub room: f32,
}

pub struct PlayerAddGroup {
    pub title: Option<String>,
    pub rows: Vec<PlayerAddRow>,
}

pub struct PlayerAddRow {
    pub id: i64,
    /// Le nom en trois parties : avant, le texte trouvé, après.
    pub name: [String; 3],
    pub count: String,
    pub color: String,
    pub icon: String,
    pub covers: Vec<String>,
    /// La ligne qu'Entrée choisit.
    pub active: bool,
}

impl PlayerAddMenu {
    /// Les playlists affichées, de haut en bas.
    pub fn ids(&self) -> Vec<i64> {
        self.groups.iter().flat_map(|g| &g.rows).map(|r| r.id).collect()
    }
}
