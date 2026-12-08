//! Les mix : chargement des données et réponse aux messages.

use crate::models::mixes::*;
use chrono::Utc;
use crate::app::music_app::MusicApp;
use crate::models::app::MixDraw;
use karbon_ui::intl::t_with;
use crate::models::app::Menu;
use crate::commands::library::library_command;
use crate::commands::playlist::{playlist_command, playlist_view_command};

/// Taille d'un tirage.
pub(crate) const SIZE: i64 = 50;

impl MusicApp {
    /// Clé du mix de « Pour vous » au rang `index`.
    pub(crate) fn mix_key(&self, index: usize) -> Option<String> {
        let vm = crate::models::home::ViewModel::build(&self.data, self.route(), self.source, Utc::now());
        vm.mixes.get(index).map(|m| m.key.clone())
    }

    /// Tire les mix qui n'ont pas encore leur liste du jour.
    pub(crate) fn mixes_open(&mut self) {
        let (a, b, c, d) = self.mix_specs();
        self.draw_mix_tiles(a.into_iter().chain(b).chain(c).chain(d).collect());
    }

    /// Tire ceux de ces mix qui n'ont pas encore leur liste du jour.
    pub(crate) fn draw_mix_tiles(&mut self, specs: Vec<MixTile>) {
        let Some(library) = self.data.library_id else { return };
        for spec in specs {
            if self.data.mixes.contains_key(&spec.key) {
                continue;
            }
            self.data.mixes.insert(spec.key.clone(), MixDraw::default());
            let app = self.backend.app.clone();
            let key = spec.key.clone();
            let source = spec.source.clone();
            self.backend.call(
                async move {
                    match source {
                        MixSource::Playlist(id) => playlist_view_command::get_playlist_tracks_view(app.state(), id).await,
                        MixSource::Kind { kind, genre, decade } => {
                            library_command::get_mix_tracks(app.state(), library, kind.into(), genre, decade, None, SIZE).await
                        }
                    }
                },
                move |me, tracks| {
                    if me.data.library_id != Some(library) {
                        return false;
                    }
                    me.data.mixes.insert(key, MixDraw { tracks: tracks.unwrap_or_default(), loaded: true });
                    me.mix_page_sync();
                    true
                },
            );
        }
    }

    pub(crate) fn mixes_update(&mut self, msg: MixesMsg) -> bool {
        match msg {
            MixesMsg::Play(key) => {
                let tracks = self.data.mixes.get(&key).map(|d| d.tracks.clone()).unwrap_or_default();
                if let Some(first) = tracks.first().map(|t| t.path.clone()) {
                    self.play_tracks_view(tracks, &first);
                }
            }
            MixesMsg::Menu(key) => {
                let open = self.menu == Some(Menu::Popup("mix")) && self.views.mix_menu.as_deref() == Some(key.as_str());
                self.menu = if open { None } else { Some(Menu::Popup("mix")) };
                self.views.mix_menu = Some(key);
            }
            MixesMsg::Redraw(key) => {
                self.menu = None;
                match key {
                    Some(c) => {
                        self.data.mixes.remove(&c);
                    }
                    None => self.data.mixes.clear(),
                }
                self.mixes_open();
                self.draw_mixes();
                self.mix_page_sync();
            }
            MixesMsg::Enqueue(key) => {
                self.menu = None;
                let tracks = self.data.mixes.get(&key).map(|d| d.tracks.clone()).unwrap_or_default();
                if tracks.is_empty() {
                    return false;
                }
                self.enqueue_views(&tracks);
                self.toast(crate::models::layout::ToastKind::Success, karbon_ui::intl::t("notify.queued"), Some(crate::controller::tracks::track_selection::count_label(tracks.len(), "notify.queued_one", "notify.queued_n")));
            }
            MixesMsg::Keep(key) => {
                self.menu = None;
                let Some(profile) = self.data.profile_id() else { return false };
                let tracks = self.data.mixes.get(&key).map(|d| d.tracks.clone()).unwrap_or_default();
                if tracks.is_empty() {
                    return false;
                }
                let (a, b, c, d) = self.mix_specs();
                let name = a.into_iter().chain(b).chain(c).chain(d).find(|m| m.key == key).map(|m| m.name).unwrap_or_default();
                let now = Utc::now().with_timezone(&chrono::Local);
                let date = crate::helper::date::day_month(chrono::Datelike::day(&now), chrono::Datelike::month(&now));
                let name = t_with("mix_view.keep_name", &[("name", &name), ("date", &date)]);
                let app = self.backend.app.clone();
                self.backend.call(
                    async move {
                        let payload = playlist_command::CreatePlaylistPayload {
                            profile_id: profile,
                            name,
                            description: None,
                            color: "#8b5cf6".into(),
                            icon: String::new(),
                            server_id: None,
                            source_id: None,
                        };
                        if let Ok(p) = playlist_command::create_playlist(app.state(), payload).await {
                            for x in tracks {
                                let _ = playlist_command::add_track_to_playlist(app.state(), p.id, Some(x.id), None).await;
                            }
                        }
                    },
                    |me, ()| {
                        me.load_playlists();
                        true
                    },
                );
            }
            MixesMsg::Delete(id) => {
                self.menu = None;
                // Supprimé depuis sa fiche : retour aux mix.
                if *self.route() == crate::models::app::Route::Mix(format!("perso:{id}")) {
                    self.handle(crate::models::app::Msg::Go(crate::models::app::Route::Library(crate::models::app::Section::Mixes)));
                }
                let app = self.backend.app.clone();
                self.backend.call(
                    async move {
                        let _ = playlist_command::delete_playlist(app.state(), id).await;
                    },
                    |me, ()| {
                        me.load_playlists();
                        true
                    },
                );
            }
        }
        true
    }
}
