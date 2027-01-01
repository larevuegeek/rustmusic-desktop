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
    /// « Lancer un mix » : l'artiste et ceux qui lui ressemblent.
    Mix,
    LikeAll,
    PlayGroup(String),
}
