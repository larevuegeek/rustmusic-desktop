#[derive(Debug, Clone, PartialEq)]
pub enum ShowMsg {
    Play(i64),
    PlayFirst,
    Refresh,
    Pin,
    AutoDownload,
    SubscriptionMenu,
    ConfirmUnsubscribe(bool),
    Unsubscribe,
    MarkAllPlayed,
    Order,
    Filter(bool),
    /// Éléments à bâtir, demandés par la grille fenêtrée (`onrange`).
    Range(std::ops::Range<usize>),
    Description,
    Expand(i64),
    TogglePlayed(i64),
    Download(i64),
    DeleteDownload(i64),
    EpisodeMenu(i64),
}
