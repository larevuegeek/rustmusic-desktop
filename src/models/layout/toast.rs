use crate::models::layout::*;

#[derive(Debug, Clone)]
pub struct Toast {
    pub id: u64,
    pub kind: ToastKind,
    pub title: String,
    pub message: Option<String>,
    /// Texte technique d'une erreur, en petit sous le message.
    pub detail: Option<String>,
    /// Un bouton (« Annuler ») et son message.
    pub action: Option<(String, crate::models::app::Msg)>,
    /// Pochette à gauche du texte.
    pub cover: Option<String>,
}
