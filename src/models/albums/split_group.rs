use crate::models::albums::*;

/// Un des albums de la fenêtre « Séparer l'album ».
pub struct SplitGroup {
    pub i: usize,
    pub name: String,
    /// « 1981, 8 titres ».
    pub line: String,
    pub cover: Option<String>,
    /// Teinte et intensité de la pochette (`--h`, `--s`).
    pub tint: (f32, f32),
    /// Tous ses titres sont cochés.
    pub all: bool,
    /// Destination possible des titres cochés.
    pub target: bool,
    pub columns: Vec<Vec<SplitRow>>,
}
