/// La phrase sous l'en-tête de la fenêtre « Séparer l'album ».
pub struct SplitNote {
    pub kind: SplitNoteKind,
    pub title: String,
    pub text: String,
    pub by_artist: bool,
    pub reset: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitNoteKind {
    Sure,
    Doubt,
    Plain,
}
