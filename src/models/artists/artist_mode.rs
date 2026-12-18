/// Une entrée de la bascule de la liste des artistes.
#[derive(Debug, Clone)]
pub struct ArtistMode {
    /// Valeur du réglage `artists_tab`.
    pub key: &'static str,
    pub label: String,
    pub icon: &'static str,
    pub count: String,
    pub active: bool,
}
