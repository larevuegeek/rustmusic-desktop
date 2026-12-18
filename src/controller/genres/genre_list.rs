//! La liste des genres : chargement des données et réponse aux messages.

use crate::models::genres::*;
use crate::app::music_app::MusicApp;
use crate::models::app::Msg;
use crate::models::app::Route;
use crate::models::app::Section;
use crate::mapper::albums::sort_letter;
use crate::models::shared::ListWindow;
use crate::commands::library::library_command;
use crate::mapper::genres::genre_filters::GENRES_SEARCH;
use crate::models::app::Menu;
use karbon_ui::ui::runtime::Key;

impl MusicApp {
    pub(crate) fn genres_open(&mut self) {
        let Some(library) = self.data.library_id else { return };
        if !self.views.genres.as_ref().is_some_and(|p| p.library_id == library) {
            self.views.genres = Some(GenresPage {
                library_id: library,
                sort: "tracks".into(),
                search: String::new(),
                picked: Vec::new(),
                cursor: None,
                filters: GenreFilters::default(),
                without_genre: false,
                window: ListWindow::default(),
            });
        }
    }

    pub(crate) fn genres_search(&mut self, value: String) -> bool {
        let Some(page) = self.views.genres.as_mut() else { return false };
        let typed = !value.trim().is_empty();
        page.search = value;
        page.cursor = None;
        // Sans genre coché, le texte filtre la grille.
        if page.picked.is_empty() {
            page.window.reset();
        }
        if typed {
            self.menu = Some(Menu::Popup(GENRES_SEARCH));
        }
        true
    }

    /// Flèches : ligne de la liste ; Entrée : coche la ligne, ou ferme la liste ;
    /// Échap : ferme ; effacement dans un champ vide : retire le dernier genre coché.
    fn genres_key(&mut self, key: Key) -> bool {
        let n = self.genre_hits().len();
        let open = self.popup(GENRES_SEARCH);
        let Some(page) = self.views.genres.as_mut() else { return false };
        match key {
            Key::Down => {
                page.cursor = Some(page.cursor.map_or(0, |i| (i + 1).min(n.saturating_sub(1))));
                self.menu = Some(Menu::Popup(GENRES_SEARCH));
            }
            Key::Up if open => page.cursor = page.cursor.and_then(|i| i.checked_sub(1)),
            Key::Enter => match page.cursor.filter(|_| open) {
                Some(i) => {
                    let Some(name) = self.genre_hits().get(i).map(|g| g.name.clone()) else { return false };
                    return self.genres_update(GenresMsg::Pick(name));
                }
                None => self.menu = None,
            },
            Key::Escape if open => self.menu = None,
            Key::Backspace if page.search.is_empty() && !page.picked.is_empty() => {
                page.picked.pop();
                page.window.reset();
            }
            _ => return false,
        }
        true
    }


    pub(crate) fn genres_update(&mut self, msg: GenresMsg) -> bool {
        match msg {
            GenresMsg::Play(name, shuffle) => {
                self.genre_play(name, shuffle);
                return true;
            }
            GenresMsg::Open(name) => {
                let carried = self.views.genres.as_ref().map(|p| p.filters.carried()).unwrap_or_default();
                let mut page = GenrePage::new(name.clone(), None);
                page.filters = crate::models::shared::ListFilters { decades: carried.decades, tiers: carried.tiers, formats: carried.formats, ..Default::default() };
                self.views.genre = Some(page);
                self.collection_load();
                return self.handle(Msg::Go(Route::Genre(name)));
            }
            GenresMsg::OpenUntagged => {
                self.albums_open();
                if let Some(a) = self.views.albums.as_mut() {
                    a.filters = crate::models::shared::ListFilters { without_genre: true, ..Default::default() };
                    a.window.reset();
                }
                return self.handle(Msg::Go(Route::Library(Section::Albums)));
            }
            GenresMsg::Range(range) => {
                let export = self.export;
                let Some(page) = self.views.genres.as_mut() else { return false };
                return page.window.requested(range, export);
            }
            GenresMsg::SearchKey(key) => return self.genres_key(key),
            GenresMsg::Letter(l) => {
                let Some(i) = self.genres_visible().iter().position(|g| sort_letter(&g.name) == l) else { return false };
                let Some(page) = self.views.genres.as_mut() else { return false };
                page.window.jump(i);
                return true;
            }
            _ => {}
        }
        let Some(page) = self.views.genres.as_mut() else { return false };
        match msg {
            GenresMsg::Sort(k) => {
                page.sort = k;
                self.menu = None;
            }
            GenresMsg::MinStep(i) => page.filters.min_step = i.min(GENRE_MIN_STEPS.len() - 1),
            GenresMsg::Decade(d) => page.filters.toggle_decade(d),
            GenresMsg::Tier(x) => page.filters.toggle_tier(x),
            GenresMsg::Format(x) => page.filters.toggle_format(x),
            GenresMsg::Pick(name) => match page.picked.iter().position(|p| p.eq_ignore_ascii_case(&name)) {
                Some(i) => {
                    page.picked.remove(i);
                }
                None => page.picked.push(name),
            },
            GenresMsg::Untagged => page.without_genre = !page.without_genre,
            GenresMsg::ResetPanel => {
                page.filters = GenreFilters::default();
                page.without_genre = false;
            }
            GenresMsg::ClearFilters => {
                page.search.clear();
                page.picked.clear();
                page.filters = GenreFilters::default();
                page.without_genre = false;
            }
            GenresMsg::Play(..) | GenresMsg::Open(_) | GenresMsg::OpenUntagged | GenresMsg::Range(..) | GenresMsg::Letter(_) | GenresMsg::SearchKey(_) => {}
        }
        page.window.reset();
        true
    }

    /// Les titres du genre, dans l'ordre ou mélangés.
    pub(crate) fn genre_play(&mut self, genre: String, shuffle: bool) {
        let Some(library) = self.data.library_id else { return };
        let app = self.backend.app.clone();
        // Les décennies, niveaux et formats choisis valent aussi pour la lecture.
        let filters = self.views.genres.as_ref().map(|p| p.filters.carried()).filter(|f| f.uses_facts());
        self.backend.call(
            async move { library_command::get_tracks_by_genre(app.state(), library, genre).await.unwrap_or_default() },
            move |me, mut tracks| {
                if let Some(f) = &filters {
                    let index = crate::mapper::shared::list_filters::albums_by_id(&me.data.albums);
                    tracks.retain(|x| x.album_id.as_deref().and_then(|id| index.get(id)).is_some_and(|a| f.album_passes(a)) && f.track_sounds(x));
                }
                let tracks = if shuffle { crate::helper::random::random_sample(&tracks, tracks.len()) } else { tracks };
                if let Some(first) = tracks.first().map(|t| t.path.clone()) {
                    me.play_tracks_view(tracks, &first);
                }
                true
            },
        );
    }
}
