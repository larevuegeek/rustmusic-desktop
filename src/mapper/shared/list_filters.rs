//! Panneau Filtres des listes (albums, morceaux, artistes) : genres, décennies, types,
//! niveaux, formats et bascules ; chaque rubrique se recompte sur ce qui passe les autres.

use std::collections::HashMap;
use crate::helper::library::genre_split::split_genres_with;
use crate::mapper::genres::genre_detail::short_decade;
use crate::mapper::genres::genre_filters::AlbumFacts;
use crate::models::app::Msg;
use crate::models::quality::{QualityTier, TrackSound};
use crate::models::shared::{FilterMsg, FilterOption, FilterToggle, FiltersView, ListFilters};
use crate::query::track::track_list_row::TrackListRow;
use crate::query::album::album_list_row::AlbumListRow;
use karbon_ui::intl;
use karbon_ui::intl::{t, t_with};

/// Types connus, dans l'ordre du panneau ; les autres suivent.
const TYPES: [&str; 4] = ["album", "single", "ep", "compilation"];
/// Lignes de la liste des genres, au plus.
const MAX_GENRES: usize = 200;

/// Une rubrique : celle ignorée pour compter ses propres choix, ou celle qui définit une
/// fiche (cachée). `Decade` couvre les décennies et les années.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Group {
    None,
    Genre,
    Decade,
    Type,
    Tier,
    Format,
    Image,
    Untagged,
}

/// Ce que les filtres regardent d'un album, ou d'un artiste (réunion de ses albums).
#[derive(Clone, Default)]
pub(crate) struct Traits {
    pub(crate) genres: Vec<String>,
    pub(crate) decades: Vec<i32>,
    pub(crate) years: Vec<i32>,
    pub(crate) kinds: Vec<String>,
    /// Ses titres par niveau et format.
    pub(crate) sounds: Vec<(QualityTier, String, i64)>,
    /// Sans pochette (album) ou sans portrait (artiste).
    pub(crate) no_image: bool,
    /// Ce qu'il compte : 1 album, ses titres, 1 artiste.
    pub(crate) weight: i64,
    /// Compté en titres : seuls ceux du niveau et du format choisis.
    pub(crate) by_title: bool,
}

fn add<T: PartialEq>(list: &mut Vec<T>, v: T) {
    if !list.contains(&v) {
        list.push(v);
    }
}

impl Traits {
    pub(crate) fn of_album(a: &AlbumListRow, delimiters: &str) -> Self {
        let facts = AlbumFacts::of(a);
        Self {
            genres: album_genres(a, delimiters),
            decades: facts.decade.into_iter().collect(),
            years: a.year.filter(|y| *y > 0).into_iter().collect(),
            kinds: vec![album_kind(a)],
            sounds: a.qualities.0.iter().map(|q| (q.tier, q.format.clone(), q.tracks)).collect(),
            no_image: a.cover_url.is_none(),
            weight: 1,
            by_title: false,
        }
    }

    /// Ajoute un album aux traits d'un artiste.
    pub(crate) fn merge(&mut self, a: Traits) {
        for g in a.genres {
            if !self.genres.iter().any(|x| x.eq_ignore_ascii_case(&g)) {
                self.genres.push(g);
            }
        }
        a.decades.into_iter().for_each(|x| add(&mut self.decades, x));
        a.years.into_iter().for_each(|x| add(&mut self.years, x));
        a.kinds.into_iter().for_each(|x| add(&mut self.kinds, x));
        for (tier, format, n) in a.sounds {
            match self.sounds.iter_mut().find(|s| s.0 == tier && s.1 == format) {
                Some(s) => s.2 += n,
                None => self.sounds.push((tier, format, n)),
            }
        }
    }

    /// Titres à l'un de ces niveaux et dans l'un de ces formats (liste vide : tous).
    fn titles(&self, tiers: &[QualityTier], formats: &[String]) -> i64 {
        self.sounds.iter().filter(|s| (tiers.is_empty() || tiers.contains(&s.0)) && (formats.is_empty() || formats.contains(&s.1))).map(|s| s.2).sum()
    }

    /// Ce qu'il compte une fois le niveau et le format choisis.
    fn amount(&self, tiers: &[QualityTier], formats: &[String]) -> i64 {
        if self.by_title && !(tiers.is_empty() && formats.is_empty()) { self.titles(tiers, formats) } else { self.weight }
    }
}

fn album_genres(a: &AlbumListRow, delimiters: &str) -> Vec<String> {
    a.genre.as_deref().map(|g| split_genres_with(g, delimiters)).unwrap_or_default().into_iter().filter(|g| !g.trim().is_empty()).collect()
}

/// « album » pour un type vide.
pub(crate) fn album_kind(a: &AlbumListRow) -> String {
    let k = a.album_type.trim().to_lowercase();
    if k.is_empty() { "album".into() } else { k }
}

fn kind_label(k: &str) -> String {
    if TYPES.contains(&k) {
        return t(&format!("album_view.type_{k}"));
    }
    let mut c = k.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn flip<T: PartialEq>(list: &mut Vec<T>, v: T) {
    match list.iter().position(|x| *x == v) {
        Some(i) => {
            list.remove(i);
        }
        None => list.push(v),
    }
}

impl ListFilters {
    pub fn count(&self) -> usize {
        self.genres.len() + self.decades.len() + self.years.len() + self.types.len() + self.tiers.len() + self.formats.len()
            + [self.without_cover, self.without_genre, self.favorites, self.without_portrait].iter().filter(|x| **x).count()
    }

    pub fn is_active(&self) -> bool {
        self.count() > 0
    }

    /// Un filtre jugé sur les albums (tout sauf les favoris et le portrait).
    pub(crate) fn on_albums(&self) -> bool {
        !(self.genres.is_empty() && self.decades.is_empty() && self.years.is_empty() && self.types.is_empty() && self.tiers.is_empty() && self.formats.is_empty())
            || self.without_cover
            || self.without_genre
    }

    /// Applique un geste ; `false` si la liste filtrée ne change pas.
    pub(crate) fn apply(&mut self, msg: FilterMsg) -> bool {
        match msg {
            FilterMsg::Genre(g) => match self.genres.iter().position(|x| x.eq_ignore_ascii_case(&g)) {
                Some(i) => {
                    self.genres.remove(i);
                }
                None => self.genres.push(g),
            },
            FilterMsg::Decade(d) => flip(&mut self.decades, d),
            FilterMsg::Year(y) => flip(&mut self.years, y),
            FilterMsg::Type(k) => flip(&mut self.types, k),
            FilterMsg::Tier(x) => flip(&mut self.tiers, x),
            FilterMsg::Format(x) => flip(&mut self.formats, x),
            FilterMsg::NoCover => self.without_cover = !self.without_cover,
            FilterMsg::Untagged => self.without_genre = !self.without_genre,
            FilterMsg::Favorites => self.favorites = !self.favorites,
            FilterMsg::NoPortrait => self.without_portrait = !self.without_portrait,
            FilterMsg::GenreList => {
                self.genre_open = !self.genre_open;
                return false;
            }
            FilterMsg::YearList => {
                self.year_open = !self.year_open;
                return false;
            }
            FilterMsg::Reset => *self = Self::default(),
        }
        true
    }

    /// Niveaux et formats choisis, pour ne garder que leurs titres.
    pub(crate) fn sound(&self) -> Option<TrackSound> {
        (!(self.tiers.is_empty() && self.formats.is_empty()))
            .then(|| TrackSound { ranks: self.tiers.iter().map(|x| x.rank()).collect(), formats: self.formats.clone() })
    }

    /// Passe toutes les rubriques sauf `skip` : un choix par rubrique suffit (ou), et
    /// chaque rubrique compte (et). Les favoris se jugent ailleurs (base).
    pub(crate) fn passes(&self, a: &Traits, skip: Group) -> bool {
        fn any<T: PartialEq>(picked: &[T], have: &[T]) -> bool {
            picked.is_empty() || have.iter().any(|x| picked.contains(x))
        }
        // Le niveau et le format se jugent sur les mêmes titres.
        let tiers: &[QualityTier] = if skip == Group::Tier { &[] } else { &self.tiers };
        let formats: &[String] = if skip == Group::Format { &[] } else { &self.formats };
        (skip == Group::Genre || self.genres.is_empty() || a.genres.iter().any(|g| self.genres.iter().any(|x| x.eq_ignore_ascii_case(g))))
            && (skip == Group::Decade || (self.decades.is_empty() && self.years.is_empty()) || a.decades.iter().any(|d| self.decades.contains(d)) || a.years.iter().any(|y| self.years.contains(y)))
            && (skip == Group::Type || any(&self.types, &a.kinds))
            && ((tiers.is_empty() && formats.is_empty()) || a.titles(tiers, formats) > 0)
            && (skip == Group::Image || !(self.without_cover || self.without_portrait) || a.no_image)
            && (skip == Group::Untagged || !self.without_genre || a.genres.is_empty())
    }

    /// Sans filtre sur les albums, rien à calculer.
    pub(crate) fn album_passes(&self, a: &AlbumListRow, delimiters: &str) -> bool {
        !self.on_albums() || self.passes(&Traits::of_album(a, delimiters), Group::None)
    }
}

/// Une bascule du panneau ; son nombre se compte sur les traits, sauf les favoris.
pub(crate) enum Toggle {
    NoCover(&'static str),
    Untagged(&'static str),
    Favorites(&'static str),
    NoPortrait(&'static str),
}

/// Ce qui distingue le panneau d'une page.
pub(crate) struct PanelSpec {
    pub(crate) anchor: &'static str,
    pub(crate) wrap: fn(FilterMsg) -> Msg,
    /// Clés du nombre compté (« library_head.albums_one », « …_n »).
    pub(crate) unit: (&'static str, &'static str),
    /// Bascules, chacune avec la clé de son infobulle.
    pub(crate) toggles: Vec<Toggle>,
    /// Rubriques tirées des albums (pas pour les compositeurs).
    pub(crate) albums: bool,
    pub(crate) types: bool,
    /// Rubriques qui définissent la fiche, cachées (le genre d'une fiche genre).
    pub(crate) axis: &'static [Group],
    pub(crate) live: String,
    pub(crate) show: String,
}

/// Les choix d'une rubrique et leur nombre, dans l'ordre de `keys`.
fn options<K>(keys: &[K], counts: &[i64], on: impl Fn(&K) -> bool, label: impl Fn(&K) -> String, msg: impl Fn(&K) -> Msg, n_label: &dyn Fn(i64) -> String) -> Vec<FilterOption> {
    keys.iter().zip(counts).map(|(k, n)| FilterOption { count: n_label(*n), ..FilterOption::new(label(k), on(k), msg(k)) }).collect()
}

/// Le panneau : en-tête et pastilles toujours, le reste seulement ouvert (`pool` = ce que
/// la recherche garde).
pub(crate) fn filters_view(f: &ListFilters, spec: PanelSpec, all_genres: usize, open: bool, pool: &dyn Fn() -> Vec<Traits>) -> FiltersView {
    let wrap = spec.wrap;
    let unit = spec.unit;
    let units = move |n: i64| format!("{} {}", intl::number(n), t(if n == 1 { unit.0 } else { unit.1 }));

    // Pastilles des filtres actifs, chacune retire le sien.
    let pill = |label: String, m: FilterMsg| FilterOption::new(label, true, wrap(m));
    let mut pills: Vec<FilterOption> = f.genres.iter().map(|g| pill(g.clone(), FilterMsg::Genre(g.clone()))).collect();
    let mut decades = f.decades.clone();
    decades.sort_unstable();
    pills.extend(decades.into_iter().map(|d| pill(t_with("home.decade_name", &[("d", &short_decade(d as i64))]), FilterMsg::Decade(d))));
    let mut years = f.years.clone();
    years.sort_unstable();
    pills.extend(years.into_iter().map(|y| pill(y.to_string(), FilterMsg::Year(y))));
    pills.extend(f.types.iter().map(|k| pill(kind_label(k), FilterMsg::Type(k.clone()))));
    pills.extend(f.tiers.iter().map(|x| pill(x.name(), FilterMsg::Tier(*x))));
    pills.extend(f.formats.iter().map(|x| pill(x.clone(), FilterMsg::Format(x.clone()))));
    for (on, key, m) in [
        (f.favorites, "tracks_view.favorites", FilterMsg::Favorites),
        (f.without_cover, "albums_view.no_cover", FilterMsg::NoCover),
        (f.without_portrait, "artists_view.no_portrait", FilterMsg::NoPortrait),
        (f.without_genre, "albums_view.untagged", FilterMsg::Untagged),
    ] {
        if on {
            pills.push(pill(t(key), m));
        }
    }

    let mut view = FiltersView {
        anchor: spec.anchor,
        live: spec.live,
        show: spec.show,
        badge: f.count(),
        pills,
        toggles: Vec::new(),
        by_album: spec.albums,
        genre_sum: match f.genres.len() {
            0 => t("albums_view.genres_all"),
            1 => t("albums_view.genres_one"),
            n => t_with("albums_view.genres_n", &[("n", &intl::number(n as i64))]),
        },
        genre_on: !f.genres.is_empty(),
        genre_placeholder: t_with("albums_view.genre_search", &[("n", &intl::number(all_genres as i64))]),
        genre_field: if f.genres.is_empty() { t_with("albums_view.genre_pick", &[("n", &intl::number(all_genres as i64))]) } else { f.genres.join(", ") },
        genre_open: f.genre_open,
        genre_query: f.genre_query.clone(),
        genre_msg: wrap(FilterMsg::GenreList),
        genre_shown: spec.albums && !spec.axis.contains(&Group::Genre),
        untagged: None,
        year_sum: match f.years.len() {
            0 => t("albums_view.years_all"),
            1 => t("albums_view.years_one"),
            n => t_with("albums_view.years_n", &[("n", &intl::number(n as i64))]),
        },
        year_on: !f.years.is_empty(),
        year_field: String::new(),
        year_open: f.year_open,
        year_msg: wrap(FilterMsg::YearList),
        years: Vec::new(),
        reset_msg: wrap(FilterMsg::Reset),
        genres: Vec::new(),
        genre_empty: String::new(),
        decades: Vec::new(),
        types: Vec::new(),
        tiers: Vec::new(),
        formats: Vec::new(),
    };
    if !open {
        return view;
    }

    let pool = pool();
    let count = |skip: Group, pick: &dyn Fn(&Traits) -> bool| pool.iter().filter(|a| pick(a) && f.passes(a, skip)).map(|a| a.amount(&f.tiers, &f.formats)).sum::<i64>();

    for w in &spec.toggles {
        let (label, icon, on, m, n, hint) = match w {
            Toggle::NoCover(h) => ("albums_view.no_cover", "material-symbols:hide-image-outline-rounded", f.without_cover, FilterMsg::NoCover, Some(count(Group::Image, &|a| a.no_image)), *h),
            Toggle::NoPortrait(h) => ("artists_view.no_portrait", "material-symbols:no-accounts-outline-rounded", f.without_portrait, FilterMsg::NoPortrait, Some(count(Group::Image, &|a| a.no_image)), *h),
            Toggle::Untagged(h) => ("albums_view.untagged", "material-symbols:label-off-outline-rounded", f.without_genre, FilterMsg::Untagged, Some(count(Group::Untagged, &|a| a.genres.is_empty())), *h),
            Toggle::Favorites(h) => ("tracks_view.favorites", "material-symbols:favorite-outline-rounded", f.favorites, FilterMsg::Favorites, None, *h),
        };
        let toggle = FilterToggle { label: t(label), count: n.map(units).unwrap_or_else(|| t(hint)), detail: t(hint), icon, on, msg: wrap(m) };
        // « Sans genre » se range avec les genres.
        match w {
            Toggle::Untagged(_) if view.genre_shown => view.untagged = Some(toggle),
            Toggle::Untagged(_) => {}
            _ => view.toggles.push(toggle),
        }
    }
    if !spec.albums {
        return view;
    }

    if view.genre_shown {
        view.genres = genre_options(f, &pool, wrap);
        let gq = f.genre_query.trim();
        if view.genres.is_empty() && !gq.is_empty() {
            view.genre_empty = t_with("albums_view.genre_none", &[("q", gq)]);
        }
    }

    if !spec.axis.contains(&Group::Decade) {
        // Décennies présentes, de la plus ancienne à la plus récente.
        let mut decades: Vec<i32> = pool.iter().flat_map(|a| a.decades.iter().copied()).collect();
        decades.sort_unstable();
        decades.dedup();
        let counts: Vec<i64> = decades.iter().map(|d| count(Group::Decade, &|a| a.decades.contains(d))).collect();
        view.decades = options(&decades, &counts, |d| f.decades.contains(d), |d| short_decade(*d as i64), |d| wrap(FilterMsg::Decade(*d)), &|n| intl::number(n));

        // Années, les plus récentes d'abord ; les choisies restent même vidées.
        let mut years: Vec<i32> = pool.iter().flat_map(|a| a.years.iter().copied()).chain(f.years.iter().copied()).collect();
        years.sort_unstable_by(|a, b| b.cmp(a));
        years.dedup();
        let counts: Vec<i64> = years.iter().map(|y| count(Group::Decade, &|a| a.years.contains(y))).collect();
        view.year_field = if f.years.is_empty() {
            t_with("albums_view.year_pick", &[("n", &intl::number(years.len() as i64))])
        } else {
            let mut l = f.years.clone();
            l.sort_unstable();
            l.iter().map(|y| y.to_string()).collect::<Vec<_>>().join(", ")
        };
        view.years = options(&years, &counts, |y| f.years.contains(y), |y| y.to_string(), |y| wrap(FilterMsg::Year(*y)), &|n| intl::number(n));
    }

    // Types connus d'abord, puis les autres par ordre alphabétique.
    if spec.types {
        let mut kinds: Vec<String> = pool.iter().flat_map(|a| a.kinds.iter().cloned()).collect();
        kinds.sort_by_key(|k| (TYPES.iter().position(|x| x == k).unwrap_or(TYPES.len()), k.clone()));
        kinds.dedup();
        let counts: Vec<i64> = kinds.iter().map(|k| count(Group::Type, &|a| a.kinds.contains(k))).collect();
        view.types = options(&kinds, &counts, |k| f.types.contains(k), |k| kind_label(k), |k| wrap(FilterMsg::Type(k.clone())), &units);
    }

    let sounding = |tiers: &[QualityTier], formats: &[String], skip: Group| {
        pool.iter().filter(|a| f.passes(a, skip) && a.titles(tiers, formats) > 0).map(|a| a.amount(tiers, formats)).sum::<i64>()
    };
    // Niveaux présents, du meilleur au moins bon.
    if !spec.axis.contains(&Group::Tier) {
        let tiers: Vec<QualityTier> = QualityTier::ALL.into_iter().filter(|x| *x != QualityTier::Unknown && pool.iter().any(|a| a.titles(&[*x], &[]) > 0)).collect();
        let counts: Vec<i64> = tiers.iter().map(|x| sounding(&[*x], &f.formats, Group::Tier)).collect();
        view.tiers = options(&tiers, &counts, |x| f.tiers.contains(x), |x| x.name(), |x| wrap(FilterMsg::Tier(*x)), &units)
            .into_iter()
            .zip(&tiers)
            .map(|(o, x)| FilterOption { tag: x.short().into(), detail: x.rule(), hue: x.hue(), ..o })
            .collect();
    }

    // Formats, les plus répandus d'abord.
    if !spec.axis.contains(&Group::Format) {
        let mut seen: Vec<(String, i64)> = Vec::new();
        for a in &pool {
            for (_, x, n) in a.sounds.iter().filter(|s| !s.1.is_empty()) {
                match seen.iter_mut().find(|(k, _)| k == x) {
                    Some(e) => e.1 += n,
                    None => seen.push((x.clone(), *n)),
                }
            }
        }
        seen.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let formats: Vec<String> = seen.into_iter().map(|(k, _)| k).collect();
        let counts: Vec<i64> = formats.iter().map(|x| sounding(&f.tiers, std::slice::from_ref(x), Group::Format)).collect();
        view.formats = options(&formats, &counts, |x| f.formats.contains(x), |x| x.clone(), |x| wrap(FilterMsg::Format(x.clone())), &units);
    }
    view
}

/// Genres : cochés d'abord, puis les plus fournis ; la recherche du panneau les restreint.
fn genre_options(f: &ListFilters, pool: &[Traits], wrap: fn(FilterMsg) -> Msg) -> Vec<FilterOption> {
    let mut tally: HashMap<String, (String, i64)> = HashMap::new();
    for a in pool.iter().filter(|a| f.passes(a, Group::Genre)) {
        for g in &a.genres {
            tally.entry(g.to_lowercase()).or_insert_with(|| (g.clone(), 0)).1 += a.amount(&f.tiers, &f.formats);
        }
    }
    for g in &f.genres {
        tally.entry(g.to_lowercase()).or_insert_with(|| (g.clone(), 0));
    }
    let mut genres: Vec<(String, i64, bool)> = tally
        .into_values()
        .map(|(g, n)| {
            let on = f.genres.iter().any(|x| x.eq_ignore_ascii_case(&g));
            (g, n, on)
        })
        .collect();
    genres.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.cmp(&a.1)).then(a.0.cmp(&b.0)));
    let gq = f.genre_query.trim().to_lowercase();
    genres
        .into_iter()
        .filter(|(g, ..)| gq.is_empty() || g.to_lowercase().contains(&gq))
        .take(MAX_GENRES)
        .map(|(g, n, on)| FilterOption { count: intl::number(n), ..FilterOption::new(g.clone(), on, wrap(FilterMsg::Genre(g))) })
        .collect()
}

impl ListFilters {
    /// Un morceau passe : les rubriques de son album, son niveau et son format à lui, et
    /// « aimés » (`liked`). Sans album connu, ses propres genre et année.
    pub(crate) fn track_passes(&self, x: &TrackListRow, album: Option<&AlbumListRow>, delimiters: &str, liked: bool) -> bool {
        if self.favorites && !liked {
            return false;
        }
        if !self.on_albums() {
            return true;
        }
        let sound = vec![(crate::mapper::quality::quality_tier::track_tier(x), crate::mapper::quality::quality_tier::track_format(x), 1)];
        let traits = match album {
            Some(a) => Traits { sounds: sound, ..Traits::of_album(a, delimiters) },
            None => {
                let year = x.year.as_deref().and_then(|y| y.get(..4)).and_then(|y| y.parse::<i32>().ok()).filter(|y| *y > 0);
                Traits {
                    genres: x.genre.as_deref().map(|g| split_genres_with(g, delimiters)).unwrap_or_default().into_iter().filter(|g| !g.trim().is_empty()).collect(),
                    decades: year.map(|y| y / 10 * 10).into_iter().collect(),
                    years: year.into_iter().collect(),
                    kinds: vec!["album".into()],
                    sounds: sound,
                    no_image: x.thumbnail_path.is_none(),
                    weight: 1,
                    by_title: true,
                }
            }
        };
        self.passes(&traits, Group::None)
    }
}

/// Les albums par identifiant, pour filtrer des morceaux.
pub(crate) fn albums_by_id(albums: &[AlbumListRow]) -> HashMap<&str, &AlbumListRow> {
    albums.iter().map(|a| (a.id.as_str(), a)).collect()
}
