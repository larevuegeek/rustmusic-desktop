//! Les filtres Genre, Année, Qualité : ce qui les passe, et leurs menus.

use std::collections::HashMap;
use crate::app::music_app::MusicApp;
use crate::helper::library::genre_split::{delimiters, split_genres_with};
use crate::mapper::albums::album_list::NO_GENRE;
use crate::mapper::genres::genre_detail::short_decade;
use crate::mapper::quality::quality_list::albums_by_group;
use crate::mapper::quality::quality_tier::album_tier;
use crate::models::app::Msg;
use crate::models::quality::{QualityPick, QualityTier};
use crate::models::shared::*;
use crate::query::album::album_list_row::AlbumListRow;
use crate::query::track::track_list_row::TrackListRow;
use karbon_ui::intl;
use karbon_ui::intl::{t, t_with};

impl Facet {
    pub fn anchor(self) -> &'static str {
        match self {
            Facet::Genre => "facet.genre",
            Facet::Year => "facet.year",
            Facet::Quality => "facet.quality",
        }
    }
}

impl YearSpan {
    pub fn contains(self, year: i32) -> bool {
        match self {
            YearSpan::Decade(d) => (d..d + 10).contains(&year),
            YearSpan::Year(y) => y == year,
        }
    }

    /// Première et dernière année incluses.
    pub fn bounds(self) -> (i64, i64) {
        match self {
            YearSpan::Decade(d) => (d as i64, d as i64 + 9),
            YearSpan::Year(y) => (y as i64, y as i64),
        }
    }

    /// « Années 90 », « 1994 ».
    pub fn label(self) -> String {
        match self {
            YearSpan::Decade(d) => t_with("home.decade_name", &[("d", &short_decade(d as i64))]),
            YearSpan::Year(y) => y.to_string(),
        }
    }
}

/// Le genre brut porte `genre` (sans la casse), ou aucun genre pour `NO_GENRE`.
fn genre_matches(raw: Option<&str>, genre: &str, delimiters: &str) -> bool {
    match (genre, raw) {
        (NO_GENRE, raw) => raw.is_none_or(|r| r.trim().is_empty()),
        (_, None) => false,
        (g, Some(raw)) => split_genres_with(raw, delimiters).iter().any(|p| p.eq_ignore_ascii_case(g)),
    }
}

/// Les quatre premiers chiffres d'une date (« 1994-05-02 »).
fn year_of(raw: Option<&str>) -> Option<i32> {
    raw.and_then(|y| y.get(..4)).and_then(|y| y.parse().ok()).filter(|y| *y > 0)
}

impl Facets {
    pub fn is_active(&self) -> bool {
        self.genre.is_some() || self.years.is_some() || self.quality.is_some()
    }

    /// L'album passe les filtres, sauf `skip` (le menu qui compte ses choix).
    pub fn album_passes(&self, a: &AlbumListRow, delimiters: &str, skip: Option<Facet>) -> bool {
        (skip == Some(Facet::Genre) || self.genre.as_deref().is_none_or(|g| genre_matches(a.genre.as_deref(), g, delimiters)))
            && (skip == Some(Facet::Year) || self.years.is_none_or(|s| a.year.is_some_and(|y| s.contains(y))))
            && (skip == Some(Facet::Quality) || self.quality.as_ref().is_none_or(|q| q.matches(a)))
    }

    /// Le morceau passe les filtres : son genre, l'année et le niveau de son album
    /// (`albums` : les albums par identifiant).
    pub fn track_passes(&self, x: &TrackListRow, albums: &HashMap<&str, &AlbumListRow>, delimiters: &str) -> bool {
        let album = x.album_id.as_deref().and_then(|id| albums.get(id));
        self.genre.as_deref().is_none_or(|g| genre_matches(x.genre.as_deref(), g, delimiters))
            && self.years.is_none_or(|s| album.and_then(|a| a.year).or_else(|| year_of(x.year.as_deref())).is_some_and(|y| s.contains(y)))
            && self.quality.as_ref().is_none_or(|q| album.is_some_and(|a| q.matches(a)))
    }
}

/// Les albums par identifiant, pour filtrer des morceaux.
pub(crate) fn albums_by_id(albums: &[AlbumListRow]) -> HashMap<&str, &AlbumListRow> {
    albums.iter().map(|a| (a.id.as_str(), a)).collect()
}

/// Les morceaux qui passent les filtres.
pub(crate) fn filter_tracks<'a>(facets: &Facets, tracks: &'a [TrackListRow], albums: &[AlbumListRow]) -> Vec<&'a TrackListRow> {
    if !facets.is_active() {
        return tracks.iter().collect();
    }
    let index = albums_by_id(albums);
    let delimiters = delimiters();
    tracks.iter().filter(|x| facets.track_passes(x, &index, &delimiters)).collect()
}

/// Ce que propose une page : `shown` (les filtres qui ne sont pas l'axe de la page), le
/// nombre de titres plutôt que d'albums (`tracks`), et « Sans genre » (`untagged`).
pub struct FacetSpec<'a> {
    pub shown: &'a [Facet],
    pub tracks: bool,
    pub untagged: bool,
}

impl MusicApp {
    /// Les menus des filtres. `scope` : les albums de la page ; chaque menu compte ceux que
    /// laissent passer les deux autres filtres, et tait les choix vides.
    pub(crate) fn facets_view(&self, facets: &Facets, scope: &[&AlbumListRow], spec: FacetSpec) -> FacetsView {
        let delimiters = delimiters();
        let weight = |a: &AlbumListRow| if spec.tracks { a.total_tracks.max(0) as usize } else { 1 };
        let menus = spec
            .shown
            .iter()
            .map(|&facet| {
                let pool: Vec<&AlbumListRow> = scope.iter().copied().filter(|a| facets.album_passes(a, &delimiters, Some(facet))).collect();
                let (label, active, all, options) = match facet {
                    Facet::Genre => {
                        let label = match facets.genre.as_deref() {
                            Some(NO_GENRE) => t("albums_view.untagged"),
                            Some(g) => g.to_string(),
                            None => t("albums_view.genre"),
                        };
                        (label, facets.genre.is_some(), t("albums_view.all_genres"), self.genre_options(facets, &pool, &weight, spec.untagged, &delimiters))
                    }
                    Facet::Year => {
                        let label = facets.years.map(YearSpan::label).unwrap_or_else(|| t("albums_view.year"));
                        (label, facets.years.is_some(), t("albums_view.all_years"), year_options(facets, &pool, &weight))
                    }
                    Facet::Quality => {
                        let label = facets.quality.as_ref().map(QualityPick::label).unwrap_or_else(|| t("library.quality"));
                        (label, facets.quality.is_some(), t("albums_view.all_qualities"), quality_options(facets, &pool, &weight))
                    }
                };
                let none = match facet {
                    Facet::Genre => FacetMsg::Genre(None),
                    Facet::Year => FacetMsg::Years(None),
                    Facet::Quality => FacetMsg::Quality(None),
                };
                let mut list = vec![FacetOption { label: all, count: String::new(), active: !active, msg: Msg::Facet(none), nested: false }];
                list.extend(options);
                FacetMenu {
                    anchor: facet.anchor(),
                    icon: match facet {
                        Facet::Genre => "material-symbols:sell-outline-rounded",
                        Facet::Year => "material-symbols:calendar-month-outline-rounded",
                        Facet::Quality => "material-symbols:graphic-eq-rounded",
                    },
                    title: t(match facet {
                        Facet::Genre => "albums_view.genre",
                        Facet::Year => "albums_view.year",
                        Facet::Quality => "library.quality",
                    }),
                    label,
                    active,
                    open: self.popup(facet.anchor()),
                    toggle: Msg::Facet(FacetMsg::Menu(facet)),
                    options: list,
                }
            })
            .collect();
        FacetsView { menus }
    }

    /// Les genres, les plus fournis d'abord ; un nom par genre (l'orthographe la plus fréquente).
    fn genre_options(&self, facets: &Facets, pool: &[&AlbumListRow], weight: &dyn Fn(&AlbumListRow) -> usize, untagged: bool, delimiters: &str) -> Vec<FacetOption> {
        let mut spellings: Vec<(String, HashMap<String, usize>)> = Vec::new();
        let mut without = 0;
        for a in pool {
            let Some(raw) = a.genre.as_deref().filter(|g| !g.trim().is_empty()) else {
                without += weight(a);
                continue;
            };
            for g in split_genres_with(raw, delimiters) {
                let key = g.to_lowercase();
                match spellings.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, m)) => *m.entry(g).or_default() += weight(a),
                    None => spellings.push((key, [(g, weight(a))].into_iter().collect())),
                }
            }
        }
        let mut genres: Vec<(String, usize)> = spellings
            .into_iter()
            .map(|(_, m)| {
                let total = m.values().sum();
                let name = m.into_iter().max_by(|x, y| x.1.cmp(&y.1).then(y.0.cmp(&x.0))).map(|(n, _)| n).unwrap_or_default();
                (name, total)
            })
            .collect();
        genres.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let chosen = facets.genre.as_deref();
        let mut options = Vec::new();
        if untagged && (without > 0 || chosen == Some(NO_GENRE)) {
            options.push(FacetOption {
                label: t("albums_view.untagged"),
                count: intl::number(without as i64),
                active: chosen == Some(NO_GENRE),
                msg: Msg::Facet(FacetMsg::Genre(Some(NO_GENRE.into()))),
                nested: false,
            });
        }
        // Le genre choisi reste proposé, même si les autres filtres l'ont vidé.
        if let Some(g) = chosen.filter(|g| *g != NO_GENRE && !genres.iter().any(|(n, _)| n.eq_ignore_ascii_case(g))) {
            genres.insert(0, (g.to_string(), 0));
        }
        options.extend(genres.into_iter().map(|(g, n)| FacetOption {
            active: chosen.is_some_and(|c| c.eq_ignore_ascii_case(&g)),
            count: intl::number(n as i64),
            msg: Msg::Facet(FacetMsg::Genre(Some(g.clone()))),
            label: g,
            nested: false,
        }));
        options
    }
}

/// Les décennies, les plus récentes d'abord, chacune suivie de ses années.
fn year_options(facets: &Facets, pool: &[&AlbumListRow], weight: &dyn Fn(&AlbumListRow) -> usize) -> Vec<FacetOption> {
    let mut by_year: std::collections::BTreeMap<i32, usize> = Default::default();
    for a in pool {
        if let Some(y) = a.year.filter(|y| *y > 0) {
            *by_year.entry(y).or_default() += weight(a);
        }
    }
    let mut decades: Vec<i32> = by_year.keys().map(|y| y / 10 * 10).collect();
    decades.dedup();
    decades.reverse();
    let mut options = Vec::new();
    for d in decades {
        let n: usize = by_year.range(d..d + 10).map(|(_, n)| n).sum();
        let span = YearSpan::Decade(d);
        options.push(FacetOption { label: span.label(), count: intl::number(n as i64), active: facets.years == Some(span), msg: Msg::Facet(FacetMsg::Years(Some(span))), nested: false });
        for (y, n) in by_year.range(d..d + 10).rev() {
            let span = YearSpan::Year(*y);
            options.push(FacetOption { label: y.to_string(), count: intl::number(*n as i64), active: facets.years == Some(span), msg: Msg::Facet(FacetMsg::Years(Some(span))), nested: true });
        }
    }
    options
}

/// Les niveaux, du meilleur au moins bon, chacun suivi de ses groupes (« 24/96 », « FLAC »).
fn quality_options(facets: &Facets, pool: &[&AlbumListRow], weight: &dyn Fn(&AlbumListRow) -> usize) -> Vec<FacetOption> {
    let mut options = Vec::new();
    for tier in QualityTier::ALL {
        let albums: Vec<&AlbumListRow> = pool.iter().copied().filter(|a| album_tier(a) == tier).collect();
        if albums.is_empty() {
            continue;
        }
        let pick = QualityPick { tier, group: None };
        let n: usize = albums.iter().map(|a| weight(a)).sum();
        options.push(FacetOption { label: tier.name(), count: intl::number(n as i64), active: facets.quality.as_ref() == Some(&pick), msg: Msg::Facet(FacetMsg::Quality(Some(pick))), nested: false });
        for (group, list) in albums_by_group(&albums, tier) {
            let pick = QualityPick { tier, group: Some(group.clone()) };
            let n: usize = list.iter().map(|a| weight(a)).sum();
            options.push(FacetOption { label: group, count: intl::number(n as i64), active: facets.quality.as_ref() == Some(&pick), msg: Msg::Facet(FacetMsg::Quality(Some(pick))), nested: true });
        }
    }
    options
}
