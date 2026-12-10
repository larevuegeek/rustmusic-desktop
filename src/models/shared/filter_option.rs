use crate::models::app::Msg;

/// Un choix d'un panneau Filtres (genre, décennie, type, niveau, format) ou une pastille active.
#[derive(Clone)]
pub struct FilterOption {
    pub label: String,
    /// Sigle d'un niveau (« HR »), règle sous son nom.
    pub tag: String,
    pub detail: String,
    pub count: String,
    pub on: bool,
    pub msg: Msg,
    /// Teinte du sigle d'un niveau.
    pub hue: f32,
}

impl FilterOption {
    pub fn new(label: String, on: bool, msg: Msg) -> Self {
        Self { label, tag: String::new(), detail: String::new(), count: String::new(), on, msg, hue: 0. }
    }
}

/// Une bascule en tête d'un panneau Filtres (« Sans pochette »).
#[derive(Clone)]
pub struct FilterToggle {
    pub label: String,
    pub count: String,
    pub detail: String,
    pub icon: &'static str,
    pub on: bool,
    pub msg: Msg,
}
