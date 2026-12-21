//! Les années : ce qu'affichent ses gabarits, bâti depuis l'état de la page.

use crate::helper::plural;
use crate::models::years::*;
use crate::models::app::Choice;
use std::collections::HashMap;
use std::collections::HashSet;
use crate::app::music_app::MusicApp;
use karbon_ui::intl;
use karbon_ui::intl::{t, t_with};
use karbon_ui::ui::prelude::*;
use crate::models::app::Msg;
use crate::models::albums::ViewMode;
use crate::models::library::CollectionSource;
use crate::models::tracks::TrackMenuAt;
use crate::mapper::albums::natural_cmp;
use crate::mapper::genres::genre_detail::decade_hue;
use crate::mapper::genres::genre_detail::short_decade;
use crate::mapper::genres::genre_list::mosaic;
use crate::query::album::album_list_row::AlbumListRow;

/// Avant 1900, une année est absente ou fantaisiste.
pub(crate) fn dated(y: Option<i32>) -> Option<i64> {
    y.filter(|y| *y >= 1900).map(i64::from)
}

/// Les albums datés regroupés par décennie, les plus récentes d'abord si `recent`.
pub(crate) fn albums_by_decade(albums: &[AlbumListRow], recent: bool) -> Vec<(i64, Vec<&AlbumListRow>)> {
    let mut by: Vec<(i64, Vec<&AlbumListRow>)> = Vec::new();
    for a in albums {
        let Some(y) = dated(a.year) else { continue };
        let d = y / 10 * 10;
        match by.iter_mut().find(|(k, _)| *k == d) {
            Some((_, l)) => l.push(a),
            None => by.push((d, vec![a])),
        }
    }
    by.sort_by(|x, y| if recent { y.0.cmp(&x.0) } else { x.0.cmp(&y.0) });
    by
}

/// Les années d'une décennie qui ont des albums, dans l'ordre de la page.
pub(crate) fn albums_by_year<'a>(albums: &[&'a AlbumListRow], recent: bool) -> Vec<(i64, Vec<&'a AlbumListRow>)> {
    let mut by: Vec<(i64, Vec<&AlbumListRow>)> = Vec::new();
    for a in albums {
        let Some(y) = dated(a.year) else { continue };
        match by.iter_mut().find(|(k, _)| *k == y) {
            Some((_, l)) => l.push(a),
            None => by.push((y, vec![a])),
        }
    }
    by.sort_by(|x, y| if recent { y.0.cmp(&x.0) } else { x.0.cmp(&y.0) });
    by
}

/// Les artistes les plus présents (en albums), `n` au plus.
pub(crate) fn top_artists<'a>(albums: &[&'a AlbumListRow], n: usize) -> Vec<&'a str> {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for a in albums.iter().filter(|a| !a.artist.is_empty()) {
        *count.entry(a.artist.as_str()).or_default() += 1;
    }
    let mut list: Vec<(&str, usize)> = count.into_iter().collect();
    list.sort_by(|x, y| y.1.cmp(&x.1).then(natural_cmp(x.0, y.0)));
    list.into_iter().take(n).map(|(name, _)| name).collect()
}

/// Quatre pochettes pour la mosaïque, d'artistes différents tant que possible.
pub(crate) fn mosaic_covers(albums: &[&AlbumListRow]) -> [Option<String>; 4] {
    let mut sorted: Vec<&AlbumListRow> = albums.iter().copied().filter(|a| a.cover_url.is_some()).collect();
    sorted.sort_by(|x, y| y.total_tracks.cmp(&x.total_tracks).then(natural_cmp(&x.artist, &y.artist)).then(natural_cmp(&x.title, &y.title)));
    let mut picked: Vec<&AlbumListRow> = Vec::new();
    let mut artists: HashSet<&str> = HashSet::new();
    for a in &sorted {
        if picked.len() < 4 && artists.insert(a.artist.as_str()) {
            picked.push(a);
        }
    }
    for a in &sorted {
        if picked.len() < 4 && !picked.iter().any(|p| p.id == a.id) {
            picked.push(a);
        }
    }
    std::array::from_fn(|k| picked.get(k).and_then(|a| a.cover_url.clone()))
}

/// Les années couvertes par la décennie `d`, ou la seule année `year`.
pub(crate) fn period_source(d: i64, year: Option<i64>) -> CollectionSource {
    match year {
        Some(y) => CollectionSource::Period(y, y),
        None => CollectionSource::Period(d, d + 9),
    }
}

impl PeriodTile {
    pub fn play(&self) -> Msg {
        Msg::Years(YearsMsg::Mix(self.decade, self.year))
    }

    /// Ancre du « … » de la carte.
    pub fn more_id(&self) -> String {
        format!("period.more.{}.{}", self.decade, self.year.unwrap_or(0))
    }

    pub fn menu(&self) -> Msg {
        Msg::CollOpen(TrackMenuAt::Named(self.more_id()), self.label.clone(), period_source(self.decade, self.year))
    }
}

/// Une carte de la grille : la décennie `d` (année `None`) ou l'une de ses années.
fn period_tile(d: i64, year: Option<i64>, albums: &[&AlbumListRow], (open, checked): (Msg, Option<bool>)) -> PeriodTile {
    let h = decade_hue(d);
    let color = Color::oklch(0.7, 0.17, h, 1.);
    let (tiles, fade) = mosaic(h, 1., color);
    let tracks: i64 = albums.iter().map(|a| a.total_tracks).sum();
    let pl = |n: i64, one: &str, many: &str| plural::count(n, one, many);
    let decade = short_decade(d);
    PeriodTile {
        decade: d,
        year,
        kicker: t(if year.is_some() { "period_view.kicker_year" } else { "period_view.kicker_decade" }),
        label: match year {
            Some(y) => y.to_string(),
            None => t_with("home.decade_name", &[("d", &decade)]),
        },
        covers: mosaic_covers(albums),
        tiles,
        color,
        fade,
        albums_n: intl::number(albums.len() as i64),
        albums_label: pl(albums.len() as i64, "library_head.albums_one", "library_head.albums_n"),
        tracks_n: intl::number(tracks),
        tracks_label: pl(tracks, "library_head.tracks_one", "library_head.tracks_n"),
        artists: top_artists(albums, 3).join(", "),
        mix: match year {
            Some(y) => t_with("years_view.mix_year", &[("y", &y.to_string())]),
            None => t_with("years_view.mix_decade", &[("d", &decade)]),
        },
        open,
        checked,
    }
}

impl MusicApp {
    /// La fiche de la période, ou sa case à cocher en mode sélection.
    fn period_pick(&self, d: i64, year: Option<i64>) -> (Msg, Option<bool>) {
        self.pickable(Some(period_source(d, year)), Msg::Years(YearsMsg::Open(d, year)))
    }

    /// Les périodes de la page, dans l'ordre de l'écran : chaque décennie puis ses années.
    pub(crate) fn years_sources(&self) -> Vec<CollectionSource> {
        let Some(page) = self.views.years.as_ref() else { return Vec::new() };
        albums_by_decade(&self.data.albums, page.recent_items)
            .into_iter()
            .skip_while(|(d, _)| page.since.is_some_and(|x| x != *d))
            .flat_map(|(d, albums)| {
                std::iter::once(period_source(d, None)).chain(albums_by_year(&albums, page.recent_items).into_iter().map(move |(y, _)| period_source(d, Some(y))))
            })
            .collect()
    }

    pub fn years_view(&self) -> Option<YearsView> {
        let page = self.views.years.as_ref()?;
        let grid = self.views.view_mode == ViewMode::Grid;
        let by = albums_by_decade(&self.data.albums, page.recent_items);
        let pl = |n: usize, one: &str, many: &str| (intl::number(n as i64), plural::count(n, one, many));
        let index = by
            .iter()
            .map(|(d, _)| (*d, t_with("home.decade_short", &[("d", &short_decade(*d))]), decade_hue(*d), t_with("home.decade_name", &[("d", &short_decade(*d))])))
            .collect();
        let decades = by
            .into_iter()
            .skip_while(|(d, _)| page.since.is_some_and(|x| x != *d))
            .map(|(d, albums)| {
                let decade_pick = self.period_pick(d, None);
                let tracks_count: i64 = albums.iter().map(|a| a.total_tracks).sum();
                let artists: HashSet<&str> = albums.iter().map(|a| a.artist_id.as_deref().unwrap_or(a.artist.as_str())).filter(|s| !s.is_empty()).collect();
                let tiles = if grid {
                    std::iter::once(period_tile(d, None, &albums, self.period_pick(d, None)))
                        .chain(albums_by_year(&albums, page.recent_items).into_iter().map(|(y, list)| period_tile(d, Some(y), &list, self.period_pick(d, Some(y)))))
                        .collect()
                } else {
                    Vec::new()
                };
                DecadeView {
                    d,
                    short: short_decade(d),
                    hue: decade_hue(d),
                    name: t_with("home.decade_name", &[("d", &short_decade(d))]),
                    albums_n: pl(albums.len(), "library_head.albums_one", "library_head.albums_n"),
                    tracks_n: (intl::number(tracks_count), plural::count(tracks_count, "library_head.tracks_one", "library_head.tracks_n")),
                    artists_n: pl(artists.len(), "library_head.artists_one", "library_head.artists_n"),
                    chips: (d..d + 10)
                        .map(|yy| {
                            let n = albums.iter().filter(|a| dated(a.year) == Some(yy)).count();
                            let (open, checked) = self.period_pick(d, Some(yy));
                            YearChip {
                                year: yy,
                                albums: n,
                                label: match n {
                                    0 => t("years_view.year_empty"),
                                    1 => t("years_view.year_album"),
                                    n => t_with("years_view.year_albums", &[("n", &intl::number(n as i64))]),
                                },
                                open,
                                checked,
                            }
                        })
                        .collect(),
                    mix: t_with("years_view.mix_decade", &[("d", &short_decade(d))]),
                    tiles,
                    open: decade_pick.0,
                    checked: decade_pick.1,
                }
            })
            .collect();
        let orders = [(true, "years_view.newest_first", "material-symbols:arrow-downward-rounded"), (false, "years_view.oldest_first", "material-symbols:arrow-upward-rounded")]
            .into_iter()
            .map(|(r, l, i)| Choice { label: t(l), icon: i.into(), active: page.recent_items == r, msg: Msg::Years(YearsMsg::Order(r)), icon_only: false })
            .collect();
        let views = self.view_choices();
        Some(YearsView {
            decades,
            index,
            order_label: t(if page.recent_items { "years_view.newest_first" } else { "years_view.oldest_first" }),
            order_icon: if page.recent_items { "material-symbols:arrow-downward-rounded" } else { "material-symbols:arrow-upward-rounded" },
            orders,
            views,
        })
    }

    pub(crate) fn years_covers(&self) -> Vec<String> {
        self.years_view()
            .map(|v| {
                v.decades
                    .into_iter()
                    .flat_map(|d| d.tiles.into_iter().flat_map(|t| t.covers.into_iter().flatten()))
                    .map(|p| crate::app::resources::assets::small_key(&p))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// La page d'une année (dans sa décennie).
pub fn year_open(year: i64) -> crate::models::app::Msg {
    crate::models::app::Msg::Years(crate::models::years::YearsMsg::Open(year - year.rem_euclid(10), Some(year)))
}

/// La page d'une décennie.
pub fn decade_open(decade: i64) -> crate::models::app::Msg {
    crate::models::app::Msg::Years(crate::models::years::YearsMsg::Open(decade, None))
}
