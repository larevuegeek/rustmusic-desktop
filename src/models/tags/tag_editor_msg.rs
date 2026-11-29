#[derive(Debug, Clone, PartialEq)]
pub enum TagEditorMsg {
    Open(String),
    Field(usize, String),
    Revert(usize),
    RevertAll,
    SetCover(usize),
    Move(usize, bool),
    Remove(usize),
    /// Image choisie sur le disque, ajoutée aux médias.
    AddImage,
    /// Image choisie sur le disque à la place de celle-ci (rôle et description gardés).
    ReplaceImage(usize),
    Zoom(Option<usize>),
    Fetch,
    Submit,
    /// Fermeture demandée (croix, fond, Annuler) : refusée tant qu'il reste des changements.
    Close,
    Discard,
    KeepEditing,
}
