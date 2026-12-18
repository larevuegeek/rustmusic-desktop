//! La fiche d'une playlist : ce qu'affichent ses gabarits, bâti depuis l'état de la page,
//! et les pochettes à charger.

use crate::models::playlists::*;
use crate::app::music_app::MusicApp;
use karbon_ui::intl;
use karbon_ui::intl::t;
use crate::models::app::Route;
use crate::mapper::albums::album_detail::sort_tracks;
use crate::models::albums::AlbumTrack;
use crate::models::albums::SortChoice;
use crate::models::albums::ViewMode;
use crate::query::track::track_list_row::TrackListRow;
use crate::helper::library::genre_split::delimiters;
use crate::mapper::shared::list_filters::{albums_by_id, filters_view, PanelSpec, Toggle, Traits};
use crate::models::app::Msg;
use crate::models::shared::FiltersView;
use karbon_ui::intl::t_with;

impl MusicApp {
    /// L'ordre affiché : celui de la playlist (ou inversé), sinon une colonne ; seulement ce
    /// qui passe les filtres.
    pub(crate) fn playlist_sorted(&self) -> Vec<TrackListRow> {
        let Some(page) = self.views.playlist.as_ref() else { return Vec::new() };
        let f = &page.filters;
        let mut l = if f.is_active() {
            let index = albums_by_id(&self.data.albums);
            let delimiters = delimiters();
            page.tracks.iter().filter(|x| f.track_passes(x, x.album_id.as_deref().and_then(|id| index.get(id)).copied(), &delimiters, self.data.is_liked(&x.path))).cloned().collect()
        } else {
            page.tracks.clone()
        };
        if page.sort == "order" {
            if !page.asc {
                l.reverse();
            }
        } else {
            sort_tracks(&mut l, &page.sort, page.asc);
        }
        l
    }

    pub fn playlist_view(&self) -> Option<PlaylistView> {
        let page = self.views.playlist.as_ref()?;
        let sorted = self.playlist_sorted();
        let mut covers: Vec<String> = Vec::new();
        for c in page.tracks.iter().filter_map(|x| x.thumbnail_path.clone()) {
            if !covers.contains(&c) {
                covers.push(c);
                if covers.len() == 4 {
                    break;
                }
            }
        }
        let duration: f64 = page.tracks.iter().map(|x| x.duration.unwrap_or(0.)).sum();
        let n = page.tracks.len() as i64;
        let arrow = |k: &str| (page.sort == k).then_some(if page.asc { "material-symbols:arrow-upward-rounded" } else { "material-symbols:arrow-downward-rounded" });
        let sorts = [("order", "playlist_page.sort_order"), ("title", "artist_view.sort_title"), ("artist", "genre_view.sort_artist"), ("album", "playlist_page.sort_album")]
            .into_iter()
            .map(|(k, l)| SortChoice { key: k, label: t(l), active: page.sort == k, arrow: arrow(k) })
            .collect();
        let (mut grid, mut table) = (None, None);
        if self.views.view_mode == ViewMode::Grid {
            let playing = self.data.player.path.as_deref();
            grid = Some(self.row_grid(&page.windows, 0, 0, sorted.len(), |i| {
                let x = &sorted[i];
                AlbumTrack {
                    i,
                    number: (i + 1).to_string(),
                    numbered: true,
                    cover: x.thumbnail_path.clone(),
                    title: x.title.clone(),
                    invite: Some([x.artist.clone(), x.album.clone()].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")).filter(|s| !s.is_empty()),
                    duration: x.duration.map(intl::clock).unwrap_or_default(),
                    liked: self.data.is_liked(&x.path),
                    in_progress: playing == Some(x.path.as_str()),
                    cloud: self.cloud_mark(&x.path),
                    unreachable: self.track_unreachable(&x.path),
                    artwork: true,
                    mark: false,
                    density: self.row_density(),
                    version: None,
                    path: x.path.clone(),
                }
            }));
        } else {
            table = Some(self.section_table(&page.windows, (0, 0), &sorted, (page.sort != "order").then_some(page.sort.as_str()), page.asc, page.sort == "order"));
        }
        let (playlist_id, pinned) = match page.route {
            Route::Playlist(id) => (Some(id), self.data.playlists.iter().find(|p| p.id == id).is_some_and(|p| p.pinned)),
            _ => (None, false),
        };
        let empty = match page.route {
            Route::Liked => (t("playlist_page.empty_liked"), t("playlist_page.empty_liked_desc")),
            Route::Recent => (t("playlist_page.empty_recent"), t("playlist_page.empty_recent_desc")),
            _ => (t("playlist_page.empty_playlist"), t("playlist_page.empty_playlist_desc")),
        };
        let remove = match page.route {
            Route::Liked => Some(t("playlist_page.remove_liked")),
            Route::Playlist(_) if !page.smart => Some(t("playlist_page.remove_playlist")),
            _ => None,
        };
        let tint = covers.first().and_then(|c| self.assets.as_ref()?.covers.get(c)).map(|img| img.dominant_hue()).unwrap_or((150., 0.));
        let confirm = page.confirm.then(|| {
            let key = if n == 1 { "playlist_page.delete_confirm_one" } else { "playlist_page.delete_confirm_n" };
            let text = t(key).replace("{n}", &intl::number(n));
            let (a, b) = text.split_once("{name}").map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((text.clone(), String::new()));
            (a, b)
        });
        Some(PlaylistView {
            title: page.title.clone(),
            title_long: page.title.chars().count() > 24,
            kicker: page.kicker.clone(),
            color: page.color.clone(),
            icon: page.icon.clone(),
            tint,
            covers,
            count: (intl::number(n), t(if n == 1 { "library_head.tracks_one" } else { "library_head.tracks_n" })),
            duration: if duration > 0. { intl::duration(duration) } else { String::new() },
            sorts,
            grid,
            table,
            empty,
            remove,
            playlist_id,
            pinned,
            smart: page.smart,
            drawn: page.drawn,
            confirm,
        })
    }

    /// Le panneau Filtres, compté en titres de la playlist.
    pub fn playlist_filters_view(&self, open: bool) -> Option<FiltersView> {
        let page = self.views.playlist.as_ref()?;
        let all = page.tracks.len() as i64;
        let shown = if page.filters.is_active() { self.playlist_sorted().len() as i64 } else { all };
        let nums = |one: &str, many: &str| t_with(if shown == 1 { one } else { many }, &[("n", &intl::number(shown)), ("total", &intl::number(all))]);
        let mut toggles = Vec::new();
        if page.route != Route::Liked {
            toggles.push(Toggle::Favorites("tracks_view.favorites_hint"));
        }
        toggles.push(Toggle::NoCover("tracks_view.no_cover_hint"));
        toggles.push(Toggle::Untagged("albums_view.untagged_hint"));
        let spec = PanelSpec {
            anchor: "playlist.filters",
            wrap: |m| Msg::Playlist(PlaylistMsg::Filter(m)),
            unit: ("library_head.tracks_one", "library_head.tracks_n"),
            toggles,
            albums: true,
            types: true,
            axis: &[],
            live: nums("tracks_view.live_one", "tracks_view.live_n"),
            show: nums("tracks_view.show_one", "tracks_view.show_n"),
        };
        // Les albums des morceaux, chacun pesant ses titres dans la playlist.
        let pool = || {
            let delims = delimiters();
            let mut per_album: Vec<(&str, i64)> = Vec::new();
            for id in page.tracks.iter().filter_map(|x| x.album_id.as_deref()) {
                match per_album.iter_mut().find(|(k, _)| *k == id) {
                    Some(e) => e.1 += 1,
                    None => per_album.push((id, 1)),
                }
            }
            let index = albums_by_id(&self.data.albums);
            per_album.into_iter().filter_map(|(id, n)| index.get(id).map(|a| Traits { weight: n, by_title: true, ..Traits::of_album(a, &delims) })).collect()
        };
        Some(filters_view(&page.filters, spec, self.data.genres.len(), open, &pool))
    }

    pub(crate) fn playlist_covers(&self) -> Vec<String> {
        let Some(v) = self.playlist_view() else { return Vec::new() };
        let small = crate::app::resources::assets::small_key;
        let mut paths: Vec<String> = if v.covers.len() >= 4 { v.covers.iter().map(|c| small(c)).collect() } else { v.covers.iter().take(1).cloned().collect() };
        paths.extend(v.grid.iter().flat_map(|g| &g.rows).filter_map(|x| x.cover.as_deref().map(small)));
        if let Some(tb) = &v.table {
            paths.extend(tb.rows.iter().filter_map(|r| r.cover.as_deref().map(small)));
        }
        paths
    }
}
