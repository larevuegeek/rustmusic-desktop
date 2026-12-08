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
    /// Géométrie de la zone défilante de la fiche.
    Scrolled(crate::models::shared::CarouselGeometry),
    Description,
    Expand(i64),
    TogglePlayed(i64),
    Download(i64),
    DeleteDownload(i64),
    EpisodeMenu(i64),
}
