//! La liste des genres : ce qu'affichent ses gabarits, bâti depuis l'état de la page.

use crate::helper::plural;
use crate::models::genres::*;
use karbon_ui::ui::prelude::*;
use crate::models::app::Choice;
use crate::models::app::Msg;
use crate::app::music_app::MusicApp;
use karbon_ui::intl;
use crate::helper::string::string::hue;
use karbon_ui::intl::{t, t_with};
use crate::models::app::Route;
use crate::mapper::albums::natural_cmp;
use crate::mapper::albums::sort_key;
use crate::mapper::albums::sort_letter;
use crate::mapper::tracks::track_list::LETTERS;
use crate::entity::library::genre_view::GenreView;

/// Clé de mémoire d'une carte (`memo={…}`) : ce qu'elle affiche (les dégradés et le
/// message d'ouverture découlent du nom et de la couleur).
impl std::hash::Hash for GenreItem {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        let c = self.color;
        (&self.name, &self.label, &self.covers, [c.red, c.green, c.blue, c.alpha]).hash(h);
        (&self.albums_n, &self.albums_label, &self.tracks_n, &self.tracks_label, &self.artists, &self.part).hash(h);
        (self.bar.to_bits(), self.special, self.checked).hash(h);
    }
}

pub const SORTS: [(&str, &str, &str); 4] = [
    ("tracks", "genres_view.sort_tracks", "material-symbols:library-music-outline-rounded"),
    ("albums", "genres_view.sort_albums", "material-symbols:album-outline-rounded"),
    ("name", "genres_view.sort_name", "material-symbols:sort-by-alpha-rounded"),
    ("recent", "genres_view.sort_recent", "material-symbols:history-rounded"),
];

pub(crate) fn gradient(angle: f32, from: Color, to: Color) -> Vec<Background> {
    vec![LinearGradient::new(angle, [GradientStop { position: 0., color: from }, GradientStop { position: 1., color: to }]).into()]
}

pub(crate) fn mix_black(c: Color, part: f32) -> Color {
    let m = |v: u8| (f32::from(v) * part).round() as u8;
    Color::rgba(m(c.red), m(c.green), m(c.blue), 255)
}

/// Cases sans pochette (dégradés autour de la teinte `h`) et fondu du bas de la mosaïque.
pub(crate) fn mosaic(h: f32, chroma: f32, color: Color) -> ([Vec<Background>; 4], Vec<Background>) {
    let tiles = std::array::from_fn(|k| {
        let kf = k as f32;
        let hk = (h + kf * 23.) % 360.;
        gradient(45. + kf * 40., Color::oklch(0.55 - kf * 0.06, 0.1 * chroma, hk, 1.), Color::oklch(0.2, 0.04 * chroma, hk, 1.))
    });
    let fade = vec![
        // CSS 180deg (vers le bas) : l'API compte depuis la droite (CSS − 90°).
        LinearGradient::new(
            90.,
            [
                GradientStop { position: 0.35, color: Color::rgba(0, 0, 0, 0) },
                GradientStop { position: 1., color: mix_black(color, 0.35) },
            ],
        )
        .into(),
    ];
    (tiles, fade)
}

/// `formatNumber(part, part < 1 ? 1 : 0)` : « 12 », « 0,4 ».
pub(crate) fn share(p: f64) -> String {
    if p < 1. {
        format!("{:.1}", p).trim_end_matches('0').trim_end_matches('.').replace('.', ",")
    } else {
        format!("{:.0}", p)
    }
}

impl GenreItem {
    /// Ancre du « … » de la carte ou de la ligne.
    pub fn more_id(&self) -> String {
        format!("genre.more.{}", self.name)
    }

    pub fn menu(&self) -> Msg {
        Msg::CollOpen(crate::models::tracks::TrackMenuAt::Named(self.more_id()), self.label.clone(), crate::models::library::CollectionSource::Genre(self.name.clone()))
    }

    /// « 120 titres · 8 albums ».
    pub fn summary(&self) -> String {
        format!("{} · {} {}", self.tracks_label, self.albums_n, self.albums_label)
    }
}

impl GenresPage {
    pub fn active_filters(&self) -> bool {
        !self.search.trim().is_empty() || !self.picked.is_empty() || self.filters.count() > 0 || self.without_genre
    }
}

/// Les genres par nom, nombre d'albums, dernière écoute ou nombre de titres (par défaut).
pub(crate) fn sort_genres<G: std::ops::Deref<Target = GenreView>>(list: &mut [G], sort: &str) {
    let by_name = |x: &G, y: &G| natural_cmp(&sort_key(&x.name), &sort_key(&y.name));
    match sort {
        "albums" => list.sort_by(|x, y| y.total_albums.cmp(&x.total_albums).then(by_name(x, y))),
        "name" => list.sort_by(by_name),
        "recent" => list.sort_by(|x, y| y.last_played_at.cmp(&x.last_played_at).then(by_name(x, y))),
        _ => list.sort_by(|x, y| y.total_tracks.cmp(&x.total_tracks).then(by_name(x, y))),
    }
}

impl MusicApp {
    pub(crate) fn genre_item(&self, g: &GenreView, total: i64, max: i64, special: bool) -> GenreItem {
        let h = if special { 0. } else { hue(&g.name) };
        let chroma = if special { 0. } else { 1. };
        let color = if special { Color::rgba(0x8a, 0x93, 0x8e, 255) } else { Color::oklch(0.7, 0.17, h, 1.) };
        let (tiles, fade) = mosaic(h, chroma, color);
        let covers = std::array::from_fn(|k| g.covers.get(k).cloned());
        let part = g.total_tracks as f64 / total.max(1) as f64 * 100.;
        let pl = |n: i64, one: &str, many: &str| plural::count(n, one, many);
        let carry = self.views.genres.as_ref().is_some_and(|p| p.filters.uses_facts());
        let open = match () {
            _ if special => Msg::Genres(GenresMsg::OpenUntagged),
            _ if carry => Msg::Genres(GenresMsg::Open(g.name.clone())),
            _ => Msg::Go(Route::Genre(g.name.clone())),
        };
        let (open, checked) = self.pickable((!special).then(|| crate::models::library::CollectionSource::Genre(g.name.clone())), open);
        GenreItem {
            name: g.name.clone(),
            label: if special { t("genres_view.untagged") } else { g.name.clone() },
            covers,
            tiles,
            color,
            fade,
            albums_n: intl::number(g.total_albums),
            albums_label: pl(g.total_albums, "library_head.albums_one", "library_head.albums_n"),
            tracks_n: intl::number(g.total_tracks),
            tracks_label: pl(g.total_tracks, "library_head.tracks_one", "library_head.tracks_n"),
            artists: if special { t("genres_view.untagged_hint") } else { g.top_artists.join(", ") },
            part: t_with("genres_view.share", &[("p", &share(part))]),
            bar: (g.total_tracks as f32 / max.max(1) as f32 * 100.).clamp(0., 100.),
            special,
            open,
            checked,
        }
    }

    pub fn genres_view(&self) -> Option<GenresView> {
        let page = self.views.genres.as_ref()?;
        let library = self.data.library()?;
        let genres = &self.data.genres;
        let visible = self.genres_visible();
        // Filtres par album : parts et barres rapportées aux titres qui les passent.
        let (total, max) = if page.filters.uses_facts() {
            let kept = self.data.albums.iter().filter(|a| page.filters.album_passes(a)).map(|a| page.filters.album_tracks(a)).sum();
            (kept, visible.iter().map(|g| g.total_tracks).max().unwrap_or(1))
        } else {
            let total = if library.total_tracks > 0 { library.total_tracks } else { genres.iter().map(|g| g.total_tracks).sum() };
            (total, genres.iter().map(|g| g.total_tracks).max().unwrap_or(1))
        };
        let without: Vec<_> = self.data.albums.iter().filter(|a| a.genre.is_none()).collect();
        let pseudo = GenreView {
            name: String::new(),
            total_albums: without.len() as i64,
            total_tracks: without.iter().map(|a| a.total_tracks).sum(),
            covers: without.iter().filter_map(|a| a.cover_url.clone()).take(4).collect(),
            top_artists: Vec::new(),
            last_played_at: None,
        };
        let letters = LETTERS.iter().map(|l| (*l, visible.iter().any(|g| sort_letter(&g.name) == *l))).collect();
        let (items, count, shown_from): (Vec<GenreItem>, usize, usize) = if page.without_genre {
            (vec![self.genre_item(&pseudo, total, max, true)], 1, 0)
        } else {
            let range = page.window.range(visible.len());
            let from = range.start;
            (visible[range].iter().map(|g| self.genre_item(g, total, max, false)).collect(), visible.len(), from)
        };
        let target = page.window.target_slot().and_then(|k| items.get(k)).map(|g| g.name.clone());
        let (sort_label, sort_icon) = SORTS
            .iter()
            .find(|(k, ..)| *k == page.sort)
            .map(|(_, l, i)| (t(l), *i))
            .unwrap_or_else(|| (t(SORTS[0].1), SORTS[0].2));
        let sorts = SORTS
            .iter()
            .map(|(k, l, i)| Choice { label: t(l), icon: (*i).into(), active: *k == page.sort, msg: Msg::Genres(GenresMsg::Sort((*k).into())), icon_only: false })
            .collect();
        let views = self.view_choices();
        Some(GenresView {
            items,
            total: count,
            shown_from,
            target,
            untagged: pseudo.total_albums,
            untagged_n: intl::number(pseudo.total_albums),
            sort_label,
            sort_icon,
            sorts,
            views,
            placeholder: t_with("genres_view.filter", &[("n", &intl::number(self.genres_filterable(page) as i64))]),
            letters,
        })
    }

    pub(crate) fn genres_covers(&self) -> Vec<String> {
        // Liste de recherche ouverte : ses pochettes d'abord.
        let hits = if self.popup(crate::mapper::genres::genre_filters::GENRES_SEARCH) { self.genre_hits() } else { Vec::new() };
        let hits = hits.into_iter().flat_map(|g| g.covers.iter().take(4).cloned());
        let page = self.genres_view().map(|v| v.items.into_iter().flat_map(|i| i.covers.into_iter().flatten()).collect::<Vec<_>>()).unwrap_or_default();
        hits.chain(page).map(|p| crate::app::resources::assets::small_key(&p)).collect()
    }
}
