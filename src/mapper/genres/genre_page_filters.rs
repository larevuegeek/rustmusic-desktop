//! Panneau Filtres des fiches genre, période, compositeur, mix et niveau de qualité.

use std::collections::HashMap;
use crate::app::music_app::MusicApp;
use crate::helper::library::genre_split::delimiters;
use crate::mapper::genres::genre_detail::genre_scope;
use crate::mapper::shared::list_filters::{filters_view, Group, PanelSpec, Toggle, Traits};
use crate::models::app::Msg;
use crate::models::genres::{GenreMsg, GenrePage};
use crate::models::shared::FiltersView;
use karbon_ui::intl;
use karbon_ui::intl::t_with;

/// Les rubriques qui définissent la fiche, cachées.
pub(crate) fn page_axis(page: &GenrePage) -> &'static [Group] {
    if page.quality.is_some() {
        &[Group::Tier, Group::Format]
    } else if page.composer || page.mix.is_some() {
        &[]
    } else if page.period.is_some() {
        &[Group::Decade]
    } else {
        &[Group::Genre]
    }
}

impl MusicApp {
    /// Compté en albums sur l'onglet Albums, en titres sinon.
    pub fn genre_page_filters_view(&self, open: bool) -> Option<FiltersView> {
        let page = self.views.genre.as_ref()?;
        let albums_tab = self.genre_tab(&self.genre_albums()) == "albums";
        let (shown, all) = if albums_tab {
            (self.genre_albums().len() as i64, genre_scope(page, &self.data.albums).len() as i64)
        } else {
            (self.genre_tracks().len() as i64, page.tracks.len() as i64)
        };
        let keys = if albums_tab { ("albums_view", "library_head.albums_one", "library_head.albums_n") } else { ("tracks_view", "library_head.tracks_one", "library_head.tracks_n") };
        let nums = |what: &str| t_with(&format!("{}.{what}_{}", keys.0, if shown == 1 { "one" } else { "n" }), &[("n", &intl::number(shown)), ("total", &intl::number(all))]);
        let axis = page_axis(page);
        let mut toggles = Vec::new();
        if !albums_tab {
            toggles.push(Toggle::Favorites("tracks_view.favorites_hint"));
        }
        toggles.push(Toggle::NoCover("albums_view.no_cover_hint"));
        toggles.push(Toggle::Untagged("albums_view.untagged_hint"));
        let spec = PanelSpec {
            anchor: "genre.filters",
            wrap: |m| Msg::Genre(GenreMsg::Filter(m)),
            unit: (keys.1, keys.2),
            toggles,
            albums: true,
            types: true,
            axis,
            live: nums("live"),
            show: nums("show"),
        };
        // Les albums de la fiche ; en titres, chacun pèse ses morceaux de la fiche.
        let pool = || {
            let delims = delimiters();
            let mut per_album: HashMap<&str, i64> = HashMap::new();
            if !albums_tab {
                for x in &page.tracks {
                    if let Some(id) = x.album_id.as_deref() {
                        *per_album.entry(id).or_default() += 1;
                    }
                }
            }
            genre_scope(page, &self.data.albums)
                .into_iter()
                .map(|a| {
                    let traits = Traits::of_album(a, &delims);
                    if albums_tab { traits } else { Traits { weight: per_album.get(a.id.as_str()).copied().unwrap_or(0), by_title: true, ..traits } }
                })
                .collect()
        };
        Some(filters_view(&page.filters, spec, self.data.genres.len(), open, &pool))
    }
}
