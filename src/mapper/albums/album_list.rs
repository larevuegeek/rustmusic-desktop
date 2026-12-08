//! La liste des albums : ce qu'affichent ses gabarits, bâti depuis l'état de la page.

use crate::models::albums::*;
use crate::helper::library::genre_split::delimiters;
use crate::mapper::albums::*;
use crate::models::app::Choice;
use crate::models::app::Msg;
use crate::app::music_app::MusicApp;
use karbon_ui::intl;
use karbon_ui::intl::{t, t_with};
use crate::mapper::tracks::track_list::LETTERS;
use crate::query::album::album_list_row::AlbumListRow;
use crate::models::shared::{Facet, ListWindow, YearSpan};
use crate::mapper::shared::facet_filters::FacetSpec;

/// Albums affichés au plus : leurs pochettes décodées (448 px) tiennent dans le cache
/// (`ImageLoader::budget` dans `assets.rs`) ; au-delà, le cache évince ce que la vue redemande aussitôt.
/// « Sans genre » dans le filtre de genre.
pub const NO_GENRE: &str = "__sans__";

pub const SORTS: [(&str, &str, &str); 4] = [
    ("title", "albums_view.sort_title", "material-symbols:sort-by-alpha-rounded"),
    ("artist", "albums_view.sort_artist", "material-symbols:person-outline-rounded"),
    ("year", "albums_view.sort_year", "material-symbols:calendar-month-outline-rounded"),
    ("added", "albums_view.sort_added", "material-symbols:schedule-outline-rounded"),
];

/// « 24/96 », « DSD64 », sinon rien.
pub fn hires_label(bits: Option<i64>, rate: Option<i64>) -> Option<String> {
    if bits == Some(1) {
        return Some(crate::helper::audio::dsd_label(rate.map_or(0, |r| r as u32)));
    }
    let (b, r) = (bits?, rate?);
    if b <= 16 && r <= 48_000 {
        return None;
    }
    Some(format!("{b}/{}", r / 1000))
}

impl AlbumsPage {
    pub(crate) fn new(library_id: i64) -> Self {
        Self {
            library_id,
            sort: "title".into(),
            search: String::new(),
            search_term: String::new(),
            search_gen: 0,
            compilations: false,
            without_cover: false,
            facets: Default::default(),
            window: ListWindow::default(),
        }
    }

    pub fn active_filters(&self) -> bool {
        !self.search.trim().is_empty()
            || self.compilations
            || self.without_cover
            || self.facets.is_active()
    }
}

/// Les albums que montrent les filtres de la page, dans l'ordre choisi, avec leur lettre.
pub(crate) fn filter_albums<'a>(page: &AlbumsPage, albums: &'a [AlbumListRow]) -> Vec<(&'a AlbumListRow, &'static str)> {
    let q = page.search_term.trim().to_lowercase();
    let delimiters = delimiters();
    let mut list: Vec<(&AlbumListRow, String, &'static str)> = albums
        .iter()
        .map(|a| (a, sort_key(&a.title), sort_letter(&a.title)))
        .filter(|(a, ..)| {
            let text = format!("{} {} {}", a.title, a.artist, a.genre.clone().unwrap_or_default()).to_lowercase();
            (q.is_empty() || text.contains(&q))
                && (!page.compilations || a.album_type == "compilation")
                && (!page.without_cover || a.cover_url.is_none())
                && page.facets.album_passes(a, &delimiters, None)
        })
        .collect();
    match page.sort.as_str() {
        "artist" => list.sort_by(|x, y| natural_cmp(&x.0.artist, &y.0.artist).then(natural_cmp(&x.1, &y.1))),
        "year" => list.sort_by(|x, y| y.0.year.unwrap_or(0).cmp(&x.0.year.unwrap_or(0)).then(natural_cmp(&x.1, &y.1))),
        "added" => list.sort_by(|x, y| y.0.created_at.cmp(&x.0.created_at)),
        _ => list.sort_by(|x, y| natural_cmp(&x.1, &y.1)),
    }
    list.into_iter().map(|(a, _, l)| (a, l)).collect()
}

/// Ce que coche la sélection sur une carte d'album.
pub(crate) fn album_source(a: &AlbumListRow) -> crate::models::library::CollectionSource {
    crate::models::library::CollectionSource::Album { id: a.id.clone(), artist: Some(a.artist.clone()) }
}

impl MusicApp {
    /// Les albums filtrés et triés, avec leur lettre.
    pub(crate) fn albums_filtered(&self) -> Vec<(&AlbumListRow, &'static str)> {
        let Some(page) = self.views.albums.as_ref() else { return Vec::new() };
        filter_albums(page, &self.data.albums)
    }

    pub fn albums_view(&self) -> Option<AlbumsView> {
        let page = self.views.albums.as_ref()?;
        let filtered = self.albums_filtered();
        let total = filtered.len();
        let range = page.window.range(total);
        let (start, end) = (range.start, range.end);
        let items: Vec<AlbumItem> = filtered[range]
            .iter()
            .map(|(a, _)| {
                let item = crate::mapper::albums::album_detail::album_item(a);
                let (open, checked) = self.pickable(Some(album_source(a)), item.open.clone());
                AlbumItem { open, checked, ..item }
            })
            .collect();
        let scope: Vec<&AlbumListRow> = self.data.albums.iter().collect();
        let facets = self.facets_view(&page.facets, &scope, FacetSpec { shown: &[Facet::Genre, Facet::Year, Facet::Quality], tracks: false, untagged: true });
        let (sort_label, sort_icon) = SORTS
            .iter()
            .find(|(k, ..)| *k == page.sort)
            .map(|(_, l, i)| (t(l), *i))
            .unwrap_or_else(|| (t("albums_view.sort_title"), "material-symbols:sort-by-alpha-rounded"));
        let sorts = SORTS
            .iter()
            .map(|(k, l, i)| Choice {
                label: t(l),
                icon: (*i).into(),
                active: *k == page.sort,
                msg: Msg::Albums(AlbumsMsg::Sort((*k).into())),
                icon_only: false,
            })
            .collect();
        let views = self.view_choices();
        // Seule l'année filtre : « Aucun album en 1994 ».
        let year_only = page.facets.years.is_some()
            && page.search.trim().is_empty()
            && !page.compilations
            && !page.without_cover
            && page.facets.genre.is_none()
            && page.facets.quality.is_none();
        let empty = match page.facets.years {
            Some(YearSpan::Year(y)) if year_only => t_with("library.year_none", &[("y", &y.to_string())]),
            _ => t("albums_view.no_match"),
        };
        let letters = LETTERS
            .iter()
            .map(|l| (*l, filtered.iter().any(|(_, x)| x == l)))
            .collect();
        Some(AlbumsView {
            target: page.window.target_slot().and_then(|k| items.get(k)).map(|it| it.id.clone()),
            items,
            total,
            shown_from: start,
            shown_to: end,
            sort_label,
            sort_icon,
            sorts,
            views,
            facets,
            placeholder: t_with("albums_view.filter", &[("n", &intl::number(self.data.albums.len() as i64))]),
            empty,
            letters,
        })
    }


    /// Les pochettes de la tranche affichée.
    pub(crate) fn albums_covers(&self) -> Vec<String> {
        self.albums_view()
            .map(|v| v.items.into_iter().filter_map(|i| i.cover).collect())
            .unwrap_or_default()
    }
}
