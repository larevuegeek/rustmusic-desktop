//! La liste des morceaux : ce qu'affichent ses gabarits, bâti depuis l'état de la page,
//! et les pochettes à charger.

use crate::models::tracks::*;
use crate::app::music_app::MusicApp;
use karbon_ui::intl;
use karbon_ui::intl::{t, t_with};
use crate::models::app::Choice;
use crate::models::app::{Field, Msg};
use crate::models::shared::{Toolbar, ToolbarSearch, ToolbarSort};
use crate::helper::library::genre_split::delimiters;
use crate::mapper::shared::list_filters::{filters_view, PanelSpec, Toggle, Traits};
use crate::models::shared::FiltersView;

/// Les tris proposés (`SORTS`) : clé, libellé, icône.
pub const SORTS: [(&str, &str, &str); 6] = [
    ("title", "tracks_view.sort_title", "material-symbols:sort-by-alpha-rounded"),
    ("artist", "tracks_view.sort_artist", "material-symbols:person-outline-rounded"),
    ("album", "tracks_view.sort_album", "material-symbols:album-outline-rounded"),
    ("rating", "tracks_view.sort_rating", "material-symbols:star-outline-rounded"),
    ("duration", "tracks_view.sort_duration", "material-symbols:schedule-outline-rounded"),
    ("date", "tracks_view.sort_added", "material-symbols:calendar-month-outline-rounded"),
];

pub const LETTERS: [&str; 27] = [
    "#", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T",
    "U", "V", "W", "X", "Y", "Z",
];

impl TracksPage {
    pub(crate) fn new(library_id: i64) -> Self {
        Self {
            library_id,
            sort: "title".into(),
            asc: true,
            search: String::new(),
            sent: String::new(),
            search_gen: 0,
            filters: Default::default(),
            album_ids: None,
            tracks: Vec::new(),
            a_venir: Vec::new(),
            upcoming_start: None,
            start: 0,
            total: 0,
            loading_state: true,
            following: false,
            token: 0,
            view: 0,
            anchor: None,
            letters: Vec::new(),
        }
    }

    pub fn active_filters(&self) -> bool {
        !self.search.trim().is_empty() || self.filters.is_active()
    }

    pub(crate) fn params(&self) -> Params {
        Params {
            library: self.library_id,
            sort_dir: Some(if self.asc { "asc" } else { "desc" }.to_string()),
            filter: (!self.sent.is_empty()).then(|| self.sent.clone()),
            missing_cover: Some(false),
            quality: self.filters.sound(),
            favorites: Some(self.filters.favorites),
            genre: None,
            years: None,
            albums: self.album_ids.clone(),
            sort_by: Some(self.sort.clone()),
        }
    }
}

impl MusicApp {
    /// Un lot reçu attend d'entrer dans la liste.
    pub fn tracks_has_frame_work(&self) -> bool {
        self.views.tracks.as_ref().is_some_and(|p| !p.a_venir.is_empty())
    }

    /// Le modèle de la page.
    pub fn tracks_view(&self) -> Option<TracksView> {
        let page = self.views.tracks.as_ref()?;
        let start = usize::try_from(page.start).unwrap_or(0);
        let mut table = self.track_table_at(&page.tracks, start, Some(&page.sort), page.asc, false);
        // `scrollToIndex(anchor)` : la ligne d'ancre est la cible initiale de la zone.
        table.target = page.anchor.and_then(|i| usize::try_from(i).ok());
        let (sort_label, sort_icon) = SORTS
            .iter()
            .find(|(k, ..)| *k == page.sort)
            .map(|(_, l, i)| (t(l), *i))
            .unwrap_or_else(|| (page.sort.trim_start_matches("tag:").trim_start_matches("custom:").to_string(), "material-symbols:sort-rounded"));
        let sorts: Vec<Choice> = SORTS
            .iter()
            .map(|(k, l, i)| Choice {
                label: t(l),
                icon: (*i).into(),
                active: *k == page.sort,
                msg: Msg::Tracks(TracksMsg::Sort((*k).into())),
                icon_only: false,
            })
            .collect();
        let bar = Toolbar {
            search: Some(ToolbarSearch { value: page.search.clone(), placeholder: t("tracks_view.search"), clear: t("tracks_view.clear_filters"), field: Field::TracksSearch }),
            sort: Some(ToolbarSort {
                anchor: "tracks.sort",
                open: self.popup("tracks.sort"),
                label: sort_label,
                icon: sort_icon.into(),
                options: sorts,
                arrow: Some(if page.asc { "material-symbols:arrow-upward-rounded" } else { "material-symbols:arrow-downward-rounded" }),
                reverse: Some(Msg::Tracks(TracksMsg::Reverse)),
            }),
            columns: Some(Msg::Columns(ColumnsMsg::Open)),
            density: self.density_choices(false),
            select: Some(self.selecting()),
            ..Default::default()
        };
        let loaded = t_with(
            "tracks_view.loaded",
            &[
                ("n", &intl::number(page.start + page.tracks.len() as i64)),
                ("total", &intl::number(page.total)),
            ],
        );
        let letters = LETTERS
            .iter()
            .map(|l| (*l, page.letters.iter().any(|(x, _)| x == l)))
            .collect();
        Some(TracksView {
            table,
            bar,
            loaded,
            letters,
        })
    }
}

impl MusicApp {
    /// Le panneau Filtres : ses rubriques se comptent en titres, sur les albums.
    pub fn track_filters_view(&self, open: bool) -> Option<FiltersView> {
        let page = self.views.tracks.as_ref()?;
        let all = self.data.stats.as_ref().map(|s| s.total_tracks).unwrap_or_else(|| self.data.albums.iter().map(|a| a.total_tracks).sum());
        let shown = page.total;
        let nums = |one: &str, many: &str| t_with(if shown == 1 { one } else { many }, &[("n", &intl::number(shown)), ("total", &intl::number(all))]);
        let spec = PanelSpec {
            anchor: "tracks.filters",
            wrap: |m| Msg::Tracks(TracksMsg::Filter(m)),
            unit: ("library_head.tracks_one", "library_head.tracks_n"),
            toggles: vec![Toggle::Favorites("tracks_view.favorites_hint"), Toggle::NoCover("tracks_view.no_cover_hint")],
            albums: true,
            types: true,
            axis: &[],
            live: nums("tracks_view.live_one", "tracks_view.live_n"),
            show: nums("tracks_view.show_one", "tracks_view.show_n"),
        };
        let pool = || {
            let delims = delimiters();
            self.data.albums.iter().map(|a| Traits { weight: a.total_tracks, by_title: true, ..Traits::of_album(a, &delims) }).collect()
        };
        Some(filters_view(&page.filters, spec, self.data.genres.len(), open, &pool))
    }
}
