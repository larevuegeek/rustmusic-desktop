//! Panneau Filtres des albums.

use crate::app::music_app::MusicApp;
use crate::helper::library::genre_split::delimiters;
use crate::mapper::shared::list_filters::{filters_view, PanelSpec, Toggle, Traits};
use crate::models::albums::AlbumsMsg;
use crate::models::app::Msg;
use crate::models::shared::FiltersView;
use crate::query::album::album_list_row::AlbumListRow;
use karbon_ui::intl;
use karbon_ui::intl::t_with;

impl MusicApp {
    pub fn album_filters_view(&self, open: bool) -> Option<FiltersView> {
        let page = self.views.albums.as_ref()?;
        let all = self.data.albums.len() as i64;
        let shown = self.albums_filtered().len() as i64;
        let nums = |one: &str, many: &str| t_with(if shown == 1 { one } else { many }, &[("n", &intl::number(shown)), ("total", &intl::number(all))]);
        let spec = PanelSpec {
            anchor: "albums.filters",
            wrap: |m| Msg::Albums(AlbumsMsg::Filter(m)),
            unit: ("library_head.albums_one", "library_head.albums_n"),
            toggles: vec![Toggle::NoCover("albums_view.no_cover_hint"), Toggle::Untagged("albums_view.untagged_hint")],
            albums: true,
            types: true,
            axis: &[],
            live: nums("albums_view.live_one", "albums_view.live_n"),
            show: nums("albums_view.show_one", "albums_view.show_n"),
        };
        // Les albums de la recherche, chacun décrit une fois.
        let pool = || {
            let q = crate::helper::string::string::search_fold(page.search_term.trim());
            let delims = delimiters();
            self.data.albums.iter().filter(|a| search_hits(a, &q)).map(|a| Traits::of_album(a, &delims)).collect()
        };
        Some(filters_view(&page.filters, spec, self.data.genres.len(), open, &pool))
    }
}

/// Le titre, l'artiste ou le genre contient le texte cherché (déjà passé par `search_fold`).
pub(crate) fn search_hits(a: &AlbumListRow, q: &str) -> bool {
    q.is_empty() || crate::helper::string::string::search_fold(&format!("{} {} {}", a.title, a.artist, a.genre.as_deref().unwrap_or_default())).contains(q)
}
