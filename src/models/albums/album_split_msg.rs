use crate::service::library::album_split::SplitDone;

#[derive(Debug, Clone, PartialEq)]
pub enum AlbumSplitMsg {
    /// Album, titre.
    Open(String, String),
    /// « À la main » ou « Proposition ».
    Manual(bool),
    ByArtist,
    Toggle(usize),
    ToggleGroup(usize),
    /// Les titres choisis vont dans cet album.
    Move(usize),
    MoveNew,
    Unselect,
    Apply,
    Close,
    /// Album, titre.
    Reunite(String, String),
    Undo(Box<SplitDone>),
    HintOff,
}
