//! La fiche d'un album : chargement des données et réponse aux messages.

use crate::models::albums::*;
use crate::helper::library::genre_split::{delimiters, split_genres_with};
use crate::mapper::albums::album_detail::*;
use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::models::app::Msg;
use crate::models::layout::Popin;
use crate::helper::random::random_sample;
use crate::commands::library::library_command;
use crate::query::album::album_list_row::AlbumListRow;

impl MusicApp {
    pub(crate) fn album_open(&mut self, id: String) {
        let Some(library) = self.data.library_id else { return };
        let other = self.views.album.as_ref().is_none_or(|p| p.id != id);
        if other {
            self.views.album = Some(AlbumPage {
                id: id.clone(),
                album: None,
                files: Vec::new(),
                tracks: Vec::new(),
                loading_state: true,
                error: false,
                sort: None,
                asc: true,
                others_by_year: self.views.album.as_ref().is_none_or(|p| p.others_by_year),
                similar: Vec::new(),
                split: None,
                similar_artists: Vec::new(),
                windows: Default::default(),
            });
        }
        let app = self.backend.app.clone();
        let cards = self.data.versions.cards_of(&id);
        self.backend.call(
            async move {
                let album = library_command::get_album(app.state(), cards[0].clone()).await.ok();
                let tracks = crate::controller::quality::versions::album_files(&app, library, cards).await;
                (album, tracks)
            },
            move |me, (album, tracks)| {
                let Some(page) = me.views.album.as_mut().filter(|p| p.id == id) else { return false };
                page.loading_state = false;
                page.error = album.is_none();
                let local = !tracks.iter().any(|x| crate::service::external_server::track_service::is_remote(&x.path));
                page.split = album.as_ref().filter(|a| local && !a.split_hint_off).and_then(|_| crate::mapper::albums::album_split::hint(&tracks));
                page.album = album;
                page.tracks = me.data.versions.shown(tracks.clone(), None);
                page.files = tracks;
                me.album_draw_neighbours();
                true
            },
        );
    }

    /// Dix albums et dix artistes du même genre au hasard, tirés une fois par album.
    pub(crate) fn album_draw_neighbours(&mut self) {
        let Some(page) = self.views.album.as_ref() else { return };
        let Some(album) = page.album.as_ref() else { return };
        let Some(raw) = album.genre.as_ref() else {
            return;
        };
        // Un album à plusieurs genres a pour voisins ceux qui en partagent au moins un.
        let delimiters = delimiters();
        let genres: Vec<String> = split_genres_with(raw, &delimiters).iter().map(|g| g.to_lowercase()).collect();
        let same_genre: Vec<&AlbumListRow> = self
            .data
            .albums
            .iter()
            .filter(|x| {
                x.genre.as_ref().is_some_and(|g| split_genres_with(g, &delimiters).iter().any(|p| genres.contains(&p.to_lowercase())))
                    && x.artist_id.as_deref() != Some(album.artist_id.as_str())
            })
            .collect();
        let similar = random_sample(&same_genre.iter().map(|a| a.id.clone()).collect::<Vec<_>>(), 10);
        let ids: std::collections::HashSet<&str> = same_genre.iter().filter_map(|x| x.artist_id.as_deref()).collect();
        let artists: Vec<String> = self.data.artists.iter().filter(|a| ids.contains(a.id.as_str())).map(|a| a.id.clone()).collect();
        let artists = random_sample(&artists, 10);
        if let Some(page) = self.views.album.as_mut() {
            page.similar = similar;
            page.similar_artists = artists;
        }
    }

    /// Le cœur d'un album ou d'un artiste : ajoute les titres manquants, ou retire tous
    /// les titres s'ils sont tous aimés, après confirmation. Un clic n'efface plus sans
    /// prévenir les choix faits titre par titre (#45).
    pub(crate) fn ask_like_all(&mut self, paths: Vec<String>, name: String) -> bool {
        if paths.is_empty() {
            return false;
        }
        let total = paths.len();
        let liked = paths.iter().filter(|p| self.data.is_liked(p)).count();
        let fill = |key: &str, n: usize| t(key).replace("{n}", &n.to_string()).replace("{total}", &total.to_string()).replace("{name}", &name);
        let popin = if liked == total {
            Popin::confirm(t("playlist_page.liked_title"), fill("album_view.fav_remove_confirm", total), t("album_view.fav_remove_button"), t("common.cancel"), true, Msg::LikeMany(paths, false))
        } else {
            let message = if liked == 0 { fill("album_view.fav_add_confirm", total) } else { fill("album_view.fav_add_partial", total - liked).replace("{liked}", &liked.to_string()) };
            Popin::confirm(t("playlist_page.liked_title"), message, t("album_view.fav_add_button"), t("common.cancel"), false, Msg::LikeMany(paths, true))
        };
        self.open_popin(popin);
        true
    }

    /// Aime ou retire ces titres ; ceux déjà dans l'état voulu ne bougent pas.
    pub(crate) fn like_many(&mut self, paths: Vec<String>, like: bool) {
        let Some(profile) = self.data.profile_id() else { return };
        for path in paths {
            if like && !self.data.is_liked(&path) {
                self.data.liked.insert(path.clone());
                let app = self.backend.app.clone();
                self.backend.fire(async move {
                    let _ = crate::commands::playlist::playlist_command::add_track_liked(app.state(), path, profile).await;
                });
            } else if !like {
                // Le J'aime vaut pour toutes les qualités du titre.
                for path in self.data.versions.paths_of(&path) {
                    if !self.data.liked.remove(&path) {
                        continue;
                    }
                    let app = self.backend.app.clone();
                    self.backend.fire(async move {
                        let _ = crate::commands::playlist::playlist_command::remove_track_liked(app.state(), path, profile).await;
                    });
                }
            }
        }
    }

    /// « n » revient à l'ordre du disque ; la même clé inverse le sens.
    pub(crate) fn album_sort(&mut self, key: String) -> bool {
        let Some(page) = self.views.album.as_mut() else { return false };
        if key == "n" {
            page.sort = None;
            page.asc = true;
        } else if page.sort.as_deref() == Some(key.as_str()) {
            page.asc = !page.asc;
        } else {
            page.sort = Some(key);
            page.asc = true;
        }
        true
    }

    pub(crate) fn album_update(&mut self, msg: AlbumMsg) -> bool {
        match msg {
            AlbumMsg::Sort(key) => return self.album_sort(key),
            AlbumMsg::Covers => self.views.without_artwork = !self.views.without_artwork,
            AlbumMsg::OthersByYear(year) => {
                let Some(page) = self.views.album.as_mut() else { return false };
                page.others_by_year = year;
                self.carousel_rewind("autres");
            }
            AlbumMsg::PlayAll | AlbumMsg::Shuffle => {
                let mut tracks = self.album_sorted();
                if self.views.album.as_ref().is_some_and(|p| p.sort.is_some()) {
                    // La lecture suit l'ordre du disque, pas le tri affiché.
                    let page = self.views.album.as_ref().unwrap();
                    tracks = page.tracks.clone();
                    tracks.sort_by(disc_order);
                }
                if msg == AlbumMsg::Shuffle {
                    tracks = random_sample(&tracks, tracks.len());
                }
                if let Some(first) = tracks.first().map(|t| t.path.clone()) {
                    self.play_tracks_view(tracks, &first);
                }
            }
            AlbumMsg::LikeAll => {
                let paths: Vec<String> = self.views.album.as_ref().map(|p| p.tracks.iter().map(|x| x.path.clone()).collect()).unwrap_or_default();
                let name = self.views.album.as_ref().and_then(|p| p.album.as_ref()).map(|a| a.title.clone()).unwrap_or_default();
                return self.ask_like_all(paths, name);
            }
        }
        true
    }
}
