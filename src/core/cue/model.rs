//! Ce qu'une feuille CUE contient, et ce qui en sort une fois rapprochée de son fichier audio.

/// Trames par seconde d'une position CUE (`mm:ss:ff`).
pub const FRAMES_PER_SECOND: u64 = 75;

pub fn frames_to_seconds(frames: u64) -> f64 {
    frames as f64 / FRAMES_PER_SECOND as f64
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sheet {
    pub title: Option<String>,
    pub performer: Option<String>,
    pub songwriter: Option<String>,
    pub date: Option<String>,
    pub genre: Option<String>,
    pub comment: Option<String>,
    pub disc_number: Option<u16>,
    pub total_discs: Option<u16>,
    /// Noms des lignes FILE, dans l'ordre.
    pub files: Vec<String>,
    pub tracks: Vec<SheetTrack>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SheetTrack {
    pub number: u32,
    /// Faux pour une piste de données (`MODE1/2352`…).
    pub audio: bool,
    /// Rang, dans `files`, du fichier qui porte l'INDEX 01.
    pub file: usize,
    pub title: Option<String>,
    pub performer: Option<String>,
    pub songwriter: Option<String>,
    pub isrc: Option<String>,
    /// Positions en trames depuis le début du fichier.
    pub pregap: Option<u64>,
    pub index0: Option<u64>,
    pub index1: Option<u64>,
}

/// Une piste prête pour la bibliothèque, bornes en trames ; `end` absente : fin du fichier.
#[derive(Debug, Clone, PartialEq)]
pub struct CueTrack {
    pub number: u32,
    pub start: u64,
    pub end: Option<u64>,
    /// En secondes, fin du fichier comprise.
    pub duration: f64,
    pub title: Option<String>,
    pub performer: Option<String>,
    pub songwriter: Option<String>,
    pub isrc: Option<String>,
}
