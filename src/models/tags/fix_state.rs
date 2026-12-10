use crate::core::metadata_source::model::AlbumHit;
use crate::models::tags::RemoteCover;
use std::collections::HashMap;

/// Champs de la fiche, dans l'ordre affiché : titre, artiste, album, année, numéro
/// (indices dans `FIELDS`).
pub const FIX_FIELDS: [usize; 5] = [1, 2, 3, 5, 0];

/// Un fichier du dossier : ses tags lus et le titre et le numéro proposés.
#[derive(Debug, Clone, Default)]
pub struct FixFile {
    pub path: String,
    pub tags: [String; 12],
    pub readable: bool,
    pub has_cover: bool,
    pub title: String,
    pub track: String,
    pub on: bool,
    /// Artiste propre au titre (compilation trouvée en ligne).
    pub artist: Option<String>,
}

/// Album retenu en ligne : ce que dit la bande verte.
#[derive(Debug, Clone, Default)]
pub struct FixPicked {
    pub title: String,
    pub meta: String,
    pub source: String,
    pub titles: usize,
}

/// Avant l'album en ligne, pour « Retirer ».
#[derive(Debug, Clone, Default)]
pub struct FixBefore {
    pub values: [String; 5],
    pub sources: [&'static str; 5],
    /// Titre et numéro de chaque fichier.
    pub titles: Vec<(String, String)>,
}

/// « Compléter ce morceau », ouvert depuis le lecteur.
#[derive(Debug, Clone, Default)]
pub struct FixState {
    pub path: String,
    pub loading: bool,
    pub online: bool,
    pub values: [String; 5],
    /// D'où vient chaque valeur : « tag », « file », « folder », « parent », « online ».
    pub sources: [&'static str; 5],
    /// Le morceau d'abord, puis les autres fichiers du dossier.
    pub files: Vec<FixFile>,
    pub siblings: bool,
    pub query: String,
    pub musicbrainz: bool,
    pub hits: Vec<AlbumHit>,
    pub thumbs: HashMap<String, String>,
    pub searching: bool,
    pub searched: bool,
    pub seq: u64,
    pub matching: Option<String>,
    pub picked: Option<FixPicked>,
    pub cover: Option<RemoteCover>,
    pub error: Option<String>,
    pub writing: bool,
    /// Aperçu : le premier album trouvé est choisi.
    pub auto: bool,
    pub before: Option<Box<FixBefore>>,
}
