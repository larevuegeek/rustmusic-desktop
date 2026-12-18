//! La fiche d'un genre : chargement des données et réponse aux messages.

use crate::models::genres::*;
use crate::app::music_app::MusicApp;
use crate::commands::library::library_command;

const COMPOSER_ALBUM_SORT: &str = "composer_album_sort";
const ALBUM_SORTS: [&str; 3] = ["year", "title", "artist"];

impl MusicApp {
    pub(crate) fn genre_open(&mut self, name: String) {
        if self.views.genre.as_ref().is_some_and(|p| p.name == name && p.period.is_none() && p.mix.is_none() && p.quality.is_none()) {
            return;
        }
        self.views.genre = Some(GenrePage::new(name, None));
        self.collection_load();
    }

    /// `composers/[composer]` : les morceaux portant ce compositeur.
    pub(crate) fn composer_open(&mut self, name: String) {
        if self.views.genre.as_ref().is_some_and(|p| p.name == name && p.composer) {
            return;
        }
        let mut page = GenrePage::new(name.clone(), None);
        page.composer = true;
        page.sort = "album".into();
        // Le dernier tri des albums choisi sur une fiche de compositeur (#104).
        if let Some(k) = self.data.setting(COMPOSER_ALBUM_SORT).and_then(|v| ALBUM_SORTS.into_iter().find(|k| *k == v)) {
            page.sort_albums = k;
        }
        self.views.genre = Some(page);
        self.collection_load();
        // Sa photo de compositeur, si l'artiste du même nom n'en a pas.
        let artist_name = self.data.artists.iter().any(|a| a.name.trim().eq_ignore_ascii_case(name.trim()) && a.thumbnail_path.is_some());
        if !artist_name {
            let app = self.backend.app.clone();
            let n = name.clone();
            self.backend.call(
                async move { crate::commands::library::composer_command::fetch_composer_image(app.state(), n).await.ok().flatten() },
                move |me, photo| {
                    let Some(page) = me.views.genre.as_mut().filter(|p| p.composer && p.name == name) else { return false };
                    page.photo = photo;
                    true
                },
            );
        }
    }

    /// `years/[decade]` : la décennie, ou l'année choisie avant d'y venir.
    pub(crate) fn period_open(&mut self, decade: i64) {
        if !self.views.genre.as_ref().is_some_and(|p| p.period.is_some_and(|(d, _)| d == decade)) {
            self.views.genre = Some(GenrePage::new(String::new(), Some((decade, None))));
        }
        self.collection_load();
    }

    /// `quality/[tier]` : les titres d'un niveau, ou d'un de ses groupes.
    pub(crate) fn quality_detail_open(&mut self, pick: crate::models::quality::QualityPick) {
        if !self.views.genre.as_ref().is_some_and(|p| p.quality.as_ref() == Some(&pick)) {
            let mut page = GenrePage::new(pick.label(), None);
            page.quality = Some(pick);
            self.views.genre = Some(page);
        }
        self.collection_load();
    }

    /// `mixes/[key]` : le tirage du jour du mix, tiré s'il ne l'est pas encore.
    pub(crate) fn mix_open(&mut self, key: String) {
        if !self.views.genre.as_ref().is_some_and(|p| p.mix.as_deref() == Some(key.as_str())) {
            let mut page = GenrePage::new(key.clone(), None);
            page.mix = Some(key);
            page.view = Some("morceaux");
            page.sort = "draw".into();
            self.views.genre = Some(page);
        }
        self.mixes_open();
        self.mix_page_sync();
    }

    /// La fiche d'un mix suit son tirage : vide pendant qu'il se fait, remplie à son arrivée.
    pub(crate) fn mix_page_sync(&mut self) {
        let Some(page) = self.views.genre.as_mut() else { return };
        let Some(key) = page.mix.as_ref() else { return };
        let draw = self.data.mixes.get(key).filter(|d| d.loaded);
        // Un autre mix tiré : la fiche reste où elle est.
        let same = |d: &crate::models::app::MixDraw| page.loading && d.tracks.len() == page.tracks.len() && d.tracks.iter().zip(&page.tracks).all(|(a, b)| a.path == b.path);
        if draw.is_some_and(same) || (draw.is_none() && !page.loading && page.tracks.is_empty()) {
            return;
        }
        match draw {
            Some(draw) => {
                page.tracks = draw.tracks.clone();
                page.loading = true;
            }
            None => {
                page.tracks.clear();
                page.loading = false;
            }
        }
        page.window.reset();
    }

    /// Les titres de la collection ouverte (genre, décennie ou année).
    pub(crate) fn collection_load(&mut self) {
        let Some(library) = self.data.library_id else { return };
        let Some(page) = self.views.genre.as_mut() else { return };
        page.loading = false;
        page.error = false;
        let (name, period, composer, quality) = (page.name.clone(), page.period, page.composer, page.quality.clone());
        // Un niveau de qualité : ses albums, classés en mémoire ; seuls les titres de ce niveau restent.
        let album_ids: Option<Vec<String>> = quality.as_ref().map(|q| self.data.albums.iter().filter(|a| q.matches(a)).flat_map(|a| self.data.versions.cards_of(&a.id)).collect());
        let app = self.backend.app.clone();
        let g = name.clone();
        self.backend.call(
            async move {
                if composer {
                    return crate::commands::library::composer_command::get_tracks_by_composer(app.state(), library, g).await;
                }
                if let Some(ids) = album_ids {
                    return library_command::get_tracks_by_albums(app.state(), library, ids).await;
                }
                match period {
                    Some((d, y)) => {
                        let (a, b) = y.map(|y| (y, y)).unwrap_or((d, d + 9));
                        library_command::get_tracks_by_years(app.state(), library, a, b).await
                    }
                    None => library_command::get_tracks_by_genre(app.state(), library, g).await,
                }
            },
            move |me, mut result| {
                if let (Some(pick), Ok(tracks)) = (&quality, &mut result) {
                    let index = crate::mapper::shared::list_filters::albums_by_id(&me.data.albums);
                    tracks.retain(|x| pick.keeps(x, x.album_id.as_deref().and_then(|id| index.get(me.data.versions.main_of(id))).copied()));
                }
                let Some(page) = me.views.genre.as_mut().filter(|p| p.name == name && p.period == period && p.composer == composer && p.quality == quality) else { return false };
                page.loading = true;
                match result {
                    Ok(tracks) => page.tracks = tracks,
                    Err(_) => page.error = true,
                }
                true
            },
        );
    }

    /// La même clé inverse le sens ; année et ajout partent des plus récents.
    pub(crate) fn genre_sort(&mut self, key: String, from_table: bool) -> bool {
        let Some(page) = self.views.genre.as_mut() else { return false };
        if page.sort == key {
            page.asc = !page.asc;
        } else {
            page.asc = from_table || !(key == "year" || key == "created_at");
            page.sort = key;
        }
        page.window.reset();
        true
    }


    pub(crate) fn genre_update(&mut self, msg: GenreMsg) -> bool {
        match msg {
            GenreMsg::Sort(key) => return self.genre_sort(key, false),
            GenreMsg::PlayAll | GenreMsg::Shuffle => {
                let tracks = if msg == GenreMsg::Shuffle {
                    let l: Vec<_> = self.genre_tracks().into_iter().cloned().collect();
                    crate::helper::random::random_sample(&l, l.len())
                } else {
                    self.genre_sorted()
                };
                if let Some(first) = tracks.first().map(|t| t.path.clone()) {
                    self.play_tracks_view(tracks, &first);
                }
                return true;
            }
            GenreMsg::Year(y) => {
                let Some(page) = self.views.genre.as_mut() else { return false };
                if let Some((_, year)) = page.period.as_mut() {
                    *year = y;
                    page.window.reset();
                    self.collection_load();
                }
                return true;
            }
            GenreMsg::Range(range) => {
                let export = self.export;
                let Some(page) = self.views.genre.as_mut() else { return false };
                return page.window.requested(range, export);
            }
            _ => {}
        }
        let Some(page) = self.views.genre.as_mut() else { return false };
        match msg {
            GenreMsg::View(v) => {
                page.view = Some(v);
                page.window.reset();
            }
            GenreMsg::SortAlbums(k) => {
                page.sort_albums = k;
                page.window.reset();
                if page.composer {
                    self.set_setting(COMPOSER_ALBUM_SORT, k);
                }
            }
            GenreMsg::Filter(m) => {
                if page.filters.apply(m) {
                    page.window.reset();
                }
            }
            _ => {}
        }
        true
    }
}
