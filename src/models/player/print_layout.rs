use crate::models::player::*;

/// Mise en page des paroles imprimées, gardée d'une fois sur l'autre (réglage `lyrics_print`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrintLayout {
    pub size: PrintSize,
    pub centered: bool,
    pub columns: u8,
    pub title: bool,
    pub artist: bool,
    pub album: bool,
    pub cover: bool,
    pub translation: bool,
}

impl Default for PrintLayout {
    fn default() -> Self {
        Self { size: PrintSize::Medium, centered: false, columns: 1, title: true, artist: true, album: true, cover: true, translation: true }
    }
}
