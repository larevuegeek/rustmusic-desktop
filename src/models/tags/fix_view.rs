use crate::models::app::Msg;

/// Une part du chemin, colorée selon le champ qu'elle donne (« artist », « album »,
/// « year », « track », « title », ou vide).
pub struct PathPiece {
    pub text: String,
    pub kind: &'static str,
}

pub struct FixField {
    pub index: usize,
    pub label: String,
    pub value: String,
    pub source: String,
    pub online: bool,
}

pub struct FixRow {
    pub index: usize,
    pub number: String,
    pub title: String,
    pub file: String,
    pub on: bool,
    /// Rien à compléter : déjà tagué.
    pub done: bool,
}

pub struct FixHit {
    pub title: String,
    pub meta: String,
    pub count: String,
    pub fits: String,
    pub ok: bool,
    pub thumb: Option<String>,
    pub busy: bool,
    pub msg: Msg,
}

pub struct FixView {
    pub path: Vec<PathPiece>,
    pub fields: Vec<FixField>,
    pub rows: Vec<FixRow>,
    pub siblings_label: Option<String>,
    pub siblings_hint: String,
    pub hits: Vec<FixHit>,
    pub strip: Option<(String, String)>,
    pub write_label: String,
    pub can_write: bool,
}
