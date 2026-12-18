/// Un titre de la fenêtre « Séparer l'album ».
pub struct SplitRow {
    pub i: usize,
    pub number: String,
    pub title: String,
    /// Durée, ou artiste quand l'album en réunit plusieurs.
    pub side: String,
    pub on: bool,
}
