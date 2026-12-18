use crate::models::quality::Sound;
use std::collections::HashMap;

/// La qualité lue quand rien n'est choisi (réglage `preferred_quality`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VersionPolicy {
    #[default]
    Best,
    /// Qualité CD au plus.
    Cd,
    Light,
}

/// Un des fichiers d'un titre.
#[derive(Debug, Clone, PartialEq)]
pub struct VersionFile {
    pub id: String,
    pub path: String,
    pub album: String,
    pub sound: Sound,
    pub duration: f64,
    pub size: i64,
    /// Choisi à la main pour ce titre.
    pub picked: bool,
}

/// Un titre présent dans plusieurs qualités, la meilleure d'abord.
#[derive(Debug, Clone, PartialEq)]
pub struct SongVersions {
    pub files: Vec<VersionFile>,
    /// Son album dans `AlbumVersions::albums`.
    pub album: usize,
}

/// Une qualité proposée pour tout l'album.
#[derive(Debug, Clone, PartialEq)]
pub struct AlbumOffer {
    pub sound: Sound,
    pub tracks: i64,
    pub size: i64,
}

/// Un album réuni : sa fiche, et celles qu'elle remplace.
#[derive(Debug, Clone, PartialEq)]
pub struct AlbumGroup {
    pub main: String,
    /// Toutes les fiches, `main` comprise.
    pub cards: Vec<String>,
    /// Titres et durée, chaque titre compté une fois.
    pub songs: i64,
    pub duration: f64,
    /// Deux au moins, ou vide : seuls quelques titres sont en double.
    pub offers: Vec<AlbumOffer>,
    pub choice: Option<String>,
}

/// Les qualités multiples de la bibliothèque ; vide quand le réglage est éteint.
#[derive(Debug, Clone, Default)]
pub struct AlbumVersions {
    pub policy: VersionPolicy,
    pub albums: Vec<AlbumGroup>,
    pub songs: Vec<SongVersions>,
    pub by_album: HashMap<String, usize>,
    pub by_path: HashMap<String, usize>,
}
