//! Page Genres : liste de recherche à choix multiple et panneau Filtres (petits genres, décennies,
//! niveaux, formats), tirés des albums ; une nouvelle décennie ou un nouveau format
//! apparaît de lui-même.

use std::borrow::Cow;
use std::collections::HashMap;
use crate::app::music_app::MusicApp;
use crate::entity::library::genre_view::GenreView;
use crate::helper::library::genre_split::{delimiters, split_genres_with};
use crate::helper::string::string::hue;
use crate::mapper::genres::genre_detail::short_decade;
use crate::mapper::genres::genre_list::{mosaic, sort_genres};
use crate::mapper::quality::quality_tier::{track_format, track_tier};
use crate::models::app::Msg;
use crate::models::genres::*;
use crate::models::shared::FilterOption;
use crate::models::quality::QualityTier;
use crate::query::album::album_list_row::AlbumListRow;
use crate::query::track::track_list_row::TrackListRow;
use karbon_ui::intl;
use karbon_ui::intl::{t, t_with};

/// Lignes de la liste de recherche.
const MAX_HITS: usize = 8;

/// Ce qu'un album apporte aux filtres : sa décennie, et ses titres par niveau et format.
pub(crate) struct AlbumFacts<'a> {
    pub(crate) decade: Option<i32>,
    pub(crate) album: &'a AlbumListRow,
}

impl<'a> AlbumFacts<'a> {
    pub(crate) fn of(a: &'a AlbumListRow) -> Self {
        Self {
            // Années plausibles seulement : un tag « 1300 » ne fait pas une décennie.
            decade: a.year.filter(|y| (1900..2200).contains(y)).map(|y| y - y.rem_euclid(10)),
            album: a,
        }
    }
}

/// Les albums d'un genre, chacun jugé en entier par les filtres.
pub(crate) type Facts<'a> = Vec<AlbumFacts<'a>>;

/// Le groupe de filtres que l'on ignore (compteurs de ses propres choix).
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Skip {
    None,
    /// Tout le panneau : la recherche seule.
    Panel,
    /// La recherche (texte ou genres cochés) : le nombre que propose le champ.
    Search,
    Size,
    Decade,
    Tier,
    Format,
}

fn toggle<T: PartialEq>(list: &mut Vec<T>, v: T) {
    match list.iter().position(|x| *x == v) {
        Some(i) => {
            list.remove(i);
        }
        None => list.push(v),
    }
}

/// Les albums de chaque genre (nom en minuscules).
pub(crate) fn genre_facts<'a>(albums: &'a [AlbumListRow], delimiters: &str) -> HashMap<String, Facts<'a>> {
    let mut map: HashMap<String, Facts<'a>> = HashMap::new();
    for a in albums {
        let Some(raw) = a.genre.as_deref().filter(|g| !g.trim().is_empty()) else { continue };
        let mut seen: Vec<String> = Vec::new();
        for g in split_genres_with(raw, delimiters) {
            let key = g.to_lowercase();
            if !seen.contains(&key) {
                seen.push(key.clone());
                map.entry(key).or_default().push(AlbumFacts::of(a));
            }
        }
    }
    map
}

/// Un choix du panneau, retiré par sa pastille.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Picked {
    Decade(i32),
    Tier(QualityTier),
    Format(String),
}

impl GenreFilters {
    pub fn count(&self) -> usize {
        usize::from(self.min_step > 0) + self.decades.len() + self.tiers.len() + self.formats.len()
    }

    pub(crate) fn uses_facts(&self) -> bool {
        !self.decades.is_empty() || !self.tiers.is_empty() || !self.formats.is_empty()
    }

    /// L'album passe les filtres, sauf le groupe `skip` : un choix par groupe suffit
    /// (ou), et chaque groupe compte (et).
    pub(crate) fn album_ok(&self, a: &AlbumFacts, skip: Skip) -> bool {
        // Le niveau et le format se jugent sur les mêmes titres.
        let tiers: &[QualityTier] = if skip == Skip::Tier { &[] } else { &self.tiers };
        let formats: &[String] = if skip == Skip::Format { &[] } else { &self.formats };
        (skip == Skip::Decade || self.decades.is_empty() || a.decade.is_some_and(|d| self.decades.contains(&d)))
            && ((tiers.is_empty() && formats.is_empty()) || a.album.qualities.tracks(tiers, formats) > 0)
    }

    /// Le genre a au moins un album qui passe tous les groupes à la fois.
    pub(crate) fn passes(&self, f: Option<&Facts>, skip: Skip) -> bool {
        let active = |s: Skip, chosen: bool| skip != s && chosen;
        if !(active(Skip::Decade, !self.decades.is_empty()) || active(Skip::Tier, !self.tiers.is_empty()) || active(Skip::Format, !self.formats.is_empty())) {
            return true;
        }
        f.is_some_and(|f| f.iter().any(|a| self.album_ok(a, skip)))
    }

    /// Filtres de la liste portés sur la fiche d'un genre : décennies, niveaux, formats.
    pub(crate) fn album_passes(&self, a: &AlbumListRow) -> bool {
        !self.uses_facts() || self.album_ok(&AlbumFacts::of(a), Skip::None)
    }

    /// Les titres de l'album aux niveaux et formats choisis.
    pub(crate) fn album_tracks(&self, a: &AlbumListRow) -> i64 {
        if self.tiers.is_empty() && self.formats.is_empty() { a.total_tracks } else { a.qualities.tracks(&self.tiers, &self.formats) }
    }

    /// Le titre est à un niveau et dans un format choisis.
    pub(crate) fn track_sounds(&self, x: &TrackListRow) -> bool {
        (self.tiers.is_empty() || self.tiers.contains(&track_tier(x))) && (self.formats.is_empty() || self.formats.contains(&track_format(x)))
    }

    /// Une pastille par décennie, niveau et format choisis ; `msg` : celui qui la retire.
    pub(crate) fn pills(&self, msg: impl Fn(Picked) -> Msg) -> Vec<FilterOption> {
        let pill = |label: String, c: Picked| FilterOption { label, tag: String::new(), detail: String::new(), count: String::new(), on: true, msg: msg(c), hue: 0. };
        let mut decades = self.decades.clone();
        decades.sort_unstable();
        let decades = decades.into_iter().map(|d| pill(t_with("home.decade_name", &[("d", &short_decade(d as i64))]), Picked::Decade(d)));
        let tiers = self.tiers.iter().map(|x| pill(x.name(), Picked::Tier(*x)));
        let formats = self.formats.iter().map(|x| pill(x.clone(), Picked::Format(x.clone())));
        decades.chain(tiers).chain(formats).collect()
    }

    /// Les filtres sans le minimum de titres, celui de la liste seule.
    pub(crate) fn carried(&self) -> Self {
        Self { min_step: 0, ..self.clone() }
    }
}

impl GenreFilters {
    pub(crate) fn toggle_decade(&mut self, d: i32) {
        toggle(&mut self.decades, d);
    }

    pub(crate) fn toggle_tier(&mut self, x: QualityTier) {
        toggle(&mut self.tiers, x);
    }

    pub(crate) fn toggle_format(&mut self, x: String) {
        toggle(&mut self.formats, x);
    }
}

/// Le genre réduit à ses albums qui passent les filtres : nombres, pochettes (les plus
/// récents d'abord) et artistes principaux.
fn narrowed(g: &GenreView, facts: Option<&Facts>, filters: &GenreFilters) -> GenreView {
    let mut albums: Vec<&AlbumListRow> = facts.into_iter().flatten().filter(|a| filters.album_ok(a, Skip::None)).map(|a| a.album).collect();
    albums.sort_by_key(|a| std::cmp::Reverse(a.year.unwrap_or(0)));
    let mut artists: Vec<(&str, i64)> = Vec::new();
    for a in &albums {
        match artists.iter_mut().find(|(n, _)| *n == a.artist) {
            Some((_, k)) => *k += filters.album_tracks(a),
            None => artists.push((&a.artist, filters.album_tracks(a))),
        }
    }
    artists.sort_by_key(|(_, k)| std::cmp::Reverse(*k));
    GenreView {
        name: g.name.clone(),
        total_albums: albums.len() as i64,
        total_tracks: albums.iter().map(|a| filters.album_tracks(a)).sum(),
        covers: albums.iter().filter_map(|a| a.cover_url.clone()).take(4).collect(),
        top_artists: artists.into_iter().filter(|(n, _)| !n.is_empty()).take(3).map(|(n, _)| n.to_string()).collect(),
        last_played_at: g.last_played_at.clone(),
    }
}

/// Plus petit nombre de titres d'un genre retenu (0 : tous).
pub(crate) fn min_tracks(step: usize) -> i64 {
    if step == 0 { 0 } else { GENRE_MIN_STEPS[step.min(GENRE_MIN_STEPS.len() - 1)] }
}

/// Le nom coupé autour de `q` (déjà en minuscules), sans surlignage si la casse change sa longueur.
fn split_hit(name: &str, q: &str) -> (String, String, String) {
    let lower = name.to_lowercase();
    match lower.find(q).filter(|_| !q.is_empty() && lower.len() == name.len()) {
        Some(i) if name.is_char_boundary(i) && name.is_char_boundary(i + q.len()) => {
            (name[..i].to_string(), name[i..i + q.len()].to_string(), name[i + q.len()..].to_string())
        }
        _ => (name.to_string(), String::new(), String::new()),
    }
}

impl MusicApp {
    fn facts_for(&self, page: &GenresPage, always: bool) -> Option<HashMap<String, Facts<'_>>> {
        (always || page.filters.uses_facts()).then(|| genre_facts(&self.data.albums, &delimiters()))
    }

    /// Recherche (texte ou genres cochés), puis taille et panneau, sauf le groupe `skip`.
    fn genres_matching<'a>(&'a self, page: &GenresPage, facts: Option<&HashMap<String, Facts>>, skip: Skip) -> Vec<&'a GenreView> {
        let q = page.search.trim().to_lowercase();
        let min = if matches!(skip, Skip::Size | Skip::Panel) { 0 } else { min_tracks(page.filters.min_step) };
        let facts = facts.filter(|_| skip != Skip::Panel);
        self.data
            .genres
            .iter()
            .filter(|g| {
                if skip == Skip::Search {
                    true
                } else if page.picked.is_empty() {
                    q.is_empty() || format!("{} {}", g.name, g.top_artists.join(", ")).to_lowercase().contains(&q)
                } else {
                    page.picked.iter().any(|p| p.eq_ignore_ascii_case(&g.name))
                }
            })
            .filter(|g| g.total_tracks >= min)
            .filter(|g| facts.is_none_or(|m| page.filters.passes(m.get(&g.name.to_lowercase()), skip)))
            .collect()
    }

    /// Genres retenus par les filtres, recherche non comprise : le nombre du champ.
    pub(crate) fn genres_filterable(&self, page: &GenresPage) -> usize {
        if page.filters.count() == 0 {
            return self.data.genres.len();
        }
        let facts = self.facts_for(page, false);
        self.genres_matching(page, facts.as_ref(), Skip::Search).len()
    }

    /// Les genres filtrés et triés (sans la carte « Sans genre ») ; avec décennies, niveaux
    /// ou formats, chacun ne compte que ses albums qui les passent.
    pub(crate) fn genres_visible(&self) -> Vec<Cow<'_, GenreView>> {
        let Some(page) = self.views.genres.as_ref() else { return Vec::new() };
        if page.without_genre {
            return Vec::new();
        }
        let facts = self.facts_for(page, false);
        let matching = self.genres_matching(page, facts.as_ref(), Skip::None);
        let mut visible: Vec<Cow<GenreView>> = match &facts {
            Some(m) => matching.into_iter().map(|g| Cow::Owned(narrowed(g, m.get(&g.name.to_lowercase()), &page.filters))).collect(),
            None => matching.into_iter().map(Cow::Borrowed).collect(),
        };
        sort_genres(&mut visible, &page.sort);
        visible
    }

    /// Le panneau et les pastilles ; les compteurs seulement panneau ouvert.
    pub fn genre_filters_view(&self, open: bool) -> Option<GenreFiltersView> {
        let page = self.views.genres.as_ref()?;
        let f = &page.filters;
        let all = self.data.genres.len() as i64;
        let shown = if page.without_genre { 0 } else { self.genres_visible().len() as i64 };
        let n_label = |n: i64, one: &str, many: &str| t_with(if n == 1 { one } else { many }, &[("n", &intl::number(n)), ("total", &intl::number(all))]);
        let untagged = self.data.albums.iter().filter(|a| a.genre.as_deref().is_none_or(|g| g.trim().is_empty())).count() as i64;
        let opt = |label: String, on: bool, msg: Msg| FilterOption { label, tag: String::new(), detail: String::new(), count: String::new(), on, msg, hue: 0. };

        // Pastilles des filtres actifs, chacune retire le sien.
        let mut pills = Vec::new();
        if f.min_step > 0 {
            pills.push(opt(t_with("genres_view.min_pill", &[("n", &intl::number(min_tracks(f.min_step)))]), true, Msg::Genres(GenresMsg::MinStep(0))));
        }
        pills.extend(f.pills(|c| {
            Msg::Genres(match c {
                Picked::Decade(d) => GenresMsg::Decade(d),
                Picked::Tier(x) => GenresMsg::Tier(x),
                Picked::Format(x) => GenresMsg::Format(x),
            })
        }));
        if page.without_genre {
            pills.push(opt(t("genres_view.untagged"), true, Msg::Genres(GenresMsg::Untagged)));
        }

        let mut view = GenreFiltersView {
            live: n_label(shown, "genres_view.live_one", "genres_view.live_n"),
            show: n_label(shown, "genres_view.show_one", "genres_view.show_n"),
            badge: f.count() + usize::from(page.without_genre),
            min_step: f.min_step as f64,
            min_last: (GENRE_MIN_STEPS.len() - 1) as f64,
            min_fill: f.min_step as f32 / (GENRE_MIN_STEPS.len() - 1) as f32,
            min_label: if f.min_step == 0 { t("genres_view.hide_none") } else { t_with("genres_view.hide_keep", &[("n", &intl::number(min_tracks(f.min_step)))]) },
            min_on: f.min_step > 0,
            min_ticks: (0..GENRE_MIN_STEPS.len()).map(|k| k <= f.min_step).collect(),
            min_kept: Default::default(),
            min_hidden: Default::default(),
            min_names: String::new(),
            decades: Vec::new(),
            tiers: Vec::new(),
            formats: Vec::new(),
            untagged: (untagged > 0).then(|| t_with(if untagged == 1 { "genres_view.untagged_one" } else { "genres_view.untagged_n" }, &[("n", &intl::number(untagged))])),
            untagged_on: page.without_genre,
            pills,
            kept: if f.uses_facts() && !page.without_genre {
                let kept: Vec<&AlbumListRow> = self.data.albums.iter().filter(|a| f.album_passes(a)).collect();
                let (n, a) = (kept.iter().map(|a| f.album_tracks(a)).sum::<i64>(), kept.len() as i64);
                let pl = |n: i64, one: &str, many: &str| format!("{} {}", intl::number(n), t(if n == 1 { one } else { many }));
                format!("{} · {}", pl(n, "library_head.tracks_one", "library_head.tracks_n"), pl(a, "library_head.albums_one", "library_head.albums_n"))
            } else {
                String::new()
            },
        };
        if !open {
            return Some(view);
        }

        let facts = self.facts_for(page, true);
        let facts = facts.as_ref();
        let fact = |g: &GenreView| facts.and_then(|m| m.get(&g.name.to_lowercase()));
        // Le genre a un album qui porte ce choix et passe les autres groupes.
        let has = |g: &GenreView, skip: Skip, pick: &dyn Fn(&AlbumFacts) -> bool| fact(g).is_some_and(|v| v.iter().any(|a| pick(a) && f.album_ok(a, skip)));
        let every = |pick: &dyn Fn(&AlbumFacts) -> bool| facts.is_some_and(|m| m.values().flatten().any(pick));

        // Petits genres : gardés et masqués par le curseur, les plus gros masqués nommés.
        let min = min_tracks(f.min_step);
        let pool = self.genres_matching(page, facts, Skip::Size);
        let (kept, mut hidden): (Vec<&GenreView>, Vec<&GenreView>) = pool.into_iter().partition(|g| g.total_tracks >= min);
        hidden.sort_by(|a, b| b.total_tracks.cmp(&a.total_tracks).then(a.name.cmp(&b.name)));
        let n = |x: usize| intl::number(x as i64);
        view.min_kept = (n(kept.len()), t(if kept.len() == 1 { "genres_view.hide_kept_one" } else { "genres_view.hide_kept_n" }));
        if !hidden.is_empty() {
            view.min_hidden = (n(hidden.len()), t(if hidden.len() == 1 { "genres_view.hide_hidden_one" } else { "genres_view.hide_hidden_n" }));
        }
        let names = hidden.iter().take(3).map(|g| format!("{} ({})", g.name, intl::number(g.total_tracks))).collect::<Vec<_>>().join(", ");
        view.min_names = match hidden.len() {
            0 => t("genres_view.hide_all_shown"),
            1..=3 => t_with("genres_view.hide_list", &[("list", &names)]),
            x => t_with("genres_view.hide_list_more", &[("list", &names), ("n", &n(x - 3))]),
        };

        // Décennies présentes, de la plus ancienne à la plus récente.
        let pool = self.genres_matching(page, facts, Skip::Decade);
        let mut all_decades: Vec<i32> = facts.map(|m| m.values().flatten().filter_map(|a| a.decade).collect()).unwrap_or_default();
        all_decades.sort_unstable();
        all_decades.dedup();
        let counts: Vec<i64> = all_decades.iter().map(|d| pool.iter().filter(|g| has(g, Skip::Decade, &|a| a.decade == Some(*d))).count() as i64).collect();
        view.decades = all_decades
            .iter()
            .zip(&counts)
            .map(|(d, n)| FilterOption { count: intl::number(*n), ..opt(short_decade(*d as i64), f.decades.contains(d), Msg::Genres(GenresMsg::Decade(*d))) })
            .collect();

        let genres_n = |n: i64| format!("{} {}", intl::number(n), t(if n == 1 { "library_head.genres_one" } else { "library_head.genres_n" }));
        // Niveaux, du meilleur au moins bon.
        let pool = self.genres_matching(page, facts, Skip::Tier);
        view.tiers = QualityTier::ALL
            .into_iter()
            .filter(|x| *x != QualityTier::Unknown && every(&|a| a.album.qualities.has_tier(*x)))
            .map(|x| {
                let n = pool.iter().filter(|g| has(g, Skip::Tier, &|a| a.album.qualities.tracks(&[x], &f.formats) > 0)).count() as i64;
                FilterOption { tag: x.short().into(), detail: x.rule(), count: genres_n(n), hue: x.hue(), ..opt(x.name(), f.tiers.contains(&x), Msg::Genres(GenresMsg::Tier(x))) }
            })
            .collect();

        // Formats, les plus répandus d'abord.
        let pool = self.genres_matching(page, facts, Skip::Format);
        let mut formats: Vec<(String, i64)> = Vec::new();
        for x in facts.map(|m| m.values().flatten().flat_map(|a| a.album.qualities.formats()).collect::<Vec<_>>()).unwrap_or_default() {
            if !formats.iter().any(|(k, _)| *k == x) {
                let n = pool.iter().filter(|g| has(g, Skip::Format, &|a| a.album.qualities.tracks(&f.tiers, std::slice::from_ref(&x)) > 0)).count() as i64;
                formats.push((x, n));
            }
        }
        formats.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        view.formats = formats
            .into_iter()
            .map(|(x, n)| FilterOption { count: genres_n(n), ..opt(x.clone(), f.formats.contains(&x), Msg::Genres(GenresMsg::Format(x))) })
            .collect();
        Some(view)
    }

    /// Hauteur de la partie défilante du panneau et de la liste : tient sous la barre
    /// d'outils, pied compris, jusqu'à la fenêtre minimale.
    pub fn genres_popup_room(&self) -> f32 {
        (self.viewport.get().1 - 440.).clamp(160., 640.)
    }

    /// Les lignes de la liste : genres dont le nom contient le texte, les plus gros d'abord.
    pub(crate) fn genre_hits(&self) -> Vec<&GenreView> {
        let Some(page) = self.views.genres.as_ref() else { return Vec::new() };
        let q = page.search.trim().to_lowercase();
        let mut hits: Vec<&GenreView> = self.data.genres.iter().filter(|g| q.is_empty() || g.name.to_lowercase().contains(&q)).collect();
        hits.sort_by(|a, b| b.total_tracks.cmp(&a.total_tracks).then(a.name.cmp(&b.name)));
        hits.truncate(MAX_HITS);
        hits
    }

    pub fn genre_search_view(&self) -> Option<GenreSearchView> {
        let page = self.views.genres.as_ref()?;
        let q = page.search.trim().to_lowercase();
        let pl = |n: i64, one: &str, many: &str| t(if n == 1 { one } else { many });
        let n_matching = if q.is_empty() { 0 } else { self.data.genres.iter().filter(|g| g.name.to_lowercase().contains(&q)).count() as i64 };
        let hits = self
            .genre_hits()
            .into_iter()
            .enumerate()
            .map(|(i, g)| {
                let (before, hit, after) = split_hit(&g.name, &q);
                let (tiles, _) = mosaic(hue(&g.name), 1., karbon_ui::ui::prelude::Color::rgba(0, 0, 0, 255));
                GenreHit {
                    name: g.name.clone(),
                    before,
                    hit,
                    after,
                    covers: std::array::from_fn(|k| g.covers.get(k).cloned()),
                    tiles,
                    summary: format!(
                        "{} {} · {} {}",
                        intl::number(g.total_tracks),
                        pl(g.total_tracks, "library_head.tracks_one", "library_head.tracks_n"),
                        intl::number(g.total_albums),
                        pl(g.total_albums, "library_head.albums_one", "library_head.albums_n")
                    ),
                    on: page.picked.iter().any(|p| p.eq_ignore_ascii_case(&g.name)),
                    active: page.cursor == Some(i),
                    msg: Msg::Genres(GenresMsg::Pick(g.name.clone())),
                }
            })
            .collect();
        let picked = page.picked.len() as i64;
        let pick = |label: String, msg: Msg| FilterOption { label, tag: String::new(), detail: String::new(), count: String::new(), on: true, msg, hue: 0. };
        let picks = if page.picked.len() <= 2 {
            page.picked.iter().map(|p| pick(p.clone(), Msg::Genres(GenresMsg::Pick(p.clone())))).collect()
        } else {
            vec![pick(t_with("genres_view.picked_pill", &[("n", &intl::number(picked))]), Msg::Menu(crate::models::app::Menu::Popup(GENRES_SEARCH)))]
        };
        Some(GenreSearchView {
            head: if q.is_empty() {
                t("genres_view.list_top")
            } else {
                t_with(if n_matching == 1 { "genres_view.list_one" } else { "genres_view.list_n" }, &[("n", &intl::number(n_matching)), ("q", page.search.trim())])
            },
            picked: if picked == 0 { String::new() } else { t_with(if picked == 1 { "genres_view.picked_one" } else { "genres_view.picked_n" }, &[("n", &intl::number(picked))]) },
            hits,
            picks,
        })
    }
}

/// Ancre de la liste de recherche.
pub const GENRES_SEARCH: &str = "genres.search";

