//! La liste des recherches récentes, sous le champ de recherche vide.

use crate::app::music_app::MusicApp;
use crate::entity::search::recent_search::RecentSearch;
use crate::models::app::{Msg, Route};
use crate::models::home::ResultKind;
use crate::models::search::{RecentItem, RecentMsg, RecentView};
use crate::models::years::YearsMsg;

impl MusicApp {
    /// `None` : champ non vide, historique coupé ou vide.
    pub fn recent_view(&self) -> Option<RecentView> {
        if !self.search.trim().is_empty() || !self.recent_enabled() {
            return None;
        }
        let items: Vec<RecentItem> = self
            .data
            .recent_searches
            .iter()
            .take(self.recent_shown())
            .enumerate()
            .map(|(n, r)| recent_item(n, r, self.suggestion == Some(n)))
            .collect();
        (!items.is_empty()).then(|| RecentView { items, tiles: self.setting_or_default("search_recent_style") == "tiles" })
    }
}

pub(crate) fn recent_item(n: usize, r: &RecentSearch, on: bool) -> RecentItem {
    let kind = ResultKind::parse(&r.kind);
    let link = |msg: Msg| Some(Msg::Recent(RecentMsg::Link(Box::new(msg))));
    let mut links = vec![(kind.label(), None)];
    if matches!(kind, ResultKind::Track | ResultKind::Album) {
        if let Some(name) = r.artist.clone().filter(|a| !a.trim().is_empty()) {
            links.push((name, r.artist_id.clone().and_then(|id| link(Msg::Go(Route::Artist(id))))));
        }
    }
    if let (ResultKind::Track, Some(album)) = (kind, r.album.clone().filter(|a| !a.trim().is_empty())) {
        links.push((album, r.album_id.clone().and_then(|id| link(Msg::Go(Route::Album(id))))));
    }
    if let Some(year) = r.year.as_deref().and_then(year_of) {
        links.push((year.to_string(), link(Msg::Years(YearsMsg::Open(year - year % 10, Some(year))))));
    }
    RecentItem {
        n,
        title: r.title.clone(),
        cover: r.cover.clone().filter(|c| !c.is_empty()),
        round: matches!(kind, ResultKind::Artist | ResultKind::Composer),
        icon: kind.icon(),
        kind: kind.label(),
        links,
        on,
    }
}

/// « 1997 », « 1997-05-12 » : l'année, si elle est plausible.
pub(crate) fn year_of(v: &str) -> Option<i64> {
    v.trim().get(..4)?.parse().ok().filter(|y| *y > 0)
}
