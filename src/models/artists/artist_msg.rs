#[derive(Debug, Clone, PartialEq)]
pub enum ArtistMsg {
    /// `year`, `album` (regroupés) ou `title` (à plat).
    Sort(String),
    Toggle(String),
    ToggleAll,
    Covers,
    /// Discographie : carrousel ou grille dépliée.
    ToggleDiscography,
    PlayAll,
    Shuffle,
    LikeAll,
    PlayGroup(String),
}
