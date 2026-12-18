use crate::models::albums::AlbumSplitMsg;
use crate::models::library::*;
use karbon_ui::intl;
use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::models::app::Msg;
use crate::models::app::Route;
use crate::models::tracks::TrackMenuAt;
use crate::models::layout::ToastKind;
use crate::commands::library::{album_split_command, library_command, pin_command};
use crate::commands::playlist::playlist_command;
use crate::query::track::track_list_row::TrackListRow;
use crate::app::AppHandle;

/// « 3 morceaux ajoutés à … » : clé `_one` ou `_n`.
pub(crate) fn count(n: usize, one: &str, many: &str) -> String {
    t(if n == 1 { one } else { many }).replace("{n}", &intl::number(n as i64))
}

/// Les morceaux d'un album (dans l'ordre des disques ; `cards` : ses fiches réunies), d'un artiste, d'un genre, d'un dossier…
pub(crate) async fn source_tracks(app: &AppHandle, library: i64, source: CollectionSource, cards: Vec<String>) -> Vec<TrackListRow> {
    let tracks = match source {
        CollectionSource::Album { .. } => return crate::controller::quality::versions::album_files(app, library, cards).await,
        CollectionSource::Genre(g) => library_command::get_tracks_by_genre(app.state(), library, g).await,
        CollectionSource::Composer(n) => crate::commands::library::composer_command::get_tracks_by_composer(app.state(), library, n).await,
        CollectionSource::Period(a, b) => library_command::get_tracks_by_years(app.state(), library, a, b).await,
        CollectionSource::Playlist(id) => crate::commands::playlist::playlist_view_command::get_playlist_tracks_view(app.state(), id).await,
        CollectionSource::Artist(id) => library_command::get_tracks_by_artist(app.state(), library, id).await,
        CollectionSource::Folder(path) => library_command::get_tracks_under_path(app.state(), library, path).await,
        // Tirage en mémoire : l'appelant le lit dans `data.mixes`.
        CollectionSource::Mix(_) => return Vec::new(),
        CollectionSource::Albums { ids, tracks } => library_command::get_tracks_by_albums(app.state(), library, ids).await.map(|mut l| {
            l.retain(|x| tracks.contains(&x.id));
            l
        }),
    };
    tracks.unwrap_or_default()
}

impl MusicApp {
    /// La pochette de l'album remplacée par une image du disque.
    pub(crate) fn album_cover_from_file(&mut self, album: String, image: String) {
        let app = self.backend.app.clone();
        self.backend.call(async move { library_command::set_album_cover(app.state(), album, image).await }, |me, r| {
            match r {
                Ok(_) => {
                    me.toast(ToastKind::Success, t("tags.cover"), Some(t("notify.cover_updated")));
                    me.load_library_data();
                    me.load_page();
                }
                Err(e) => me.toast_error(t("notify.error"), e),
            }
            true
        });
    }

    pub(crate) fn collection_menu_open(&mut self, at: TrackMenuAt, title: String, source: CollectionSource) -> bool {
        self.menu = None;
        self.views.track_menu = None;
        let album = match &source {
            CollectionSource::Album { id, .. } => Some(id.clone()),
            _ => None,
        };
        self.views.collection_menu = Some(CollectionMenu { at, title, source, sub_playlists: false, sub_cover: false, pinned: None, siblings: 0 });
        if let (Some(album), Some(library)) = (album, self.data.library_id) {
            let app = self.backend.app.clone();
            let asked = album.clone();
            self.backend.call(
                async move {
                    let pins = pin_command::get_library_pins(app.state(), library).await;
                    (pins, album_split_command::split_siblings(app.state(), asked).await.unwrap_or(0))
                },
                move |me, (pins, siblings)| {
                    let Some(m) = me.views.collection_menu.as_mut() else { return false };
                    m.pinned = Some(pins.map(|l| l.iter().any(|p| p.kind == "album" && p.id == album)).unwrap_or(false));
                    m.siblings = siblings;
                    true
                },
            );
        }
        true
    }

    /// Les fiches réunies d'un album.
    pub(crate) fn source_cards(&self, source: &CollectionSource) -> Vec<String> {
        match source {
            CollectionSource::Album { id, .. } => self.data.versions.cards_of(id),
            _ => Vec::new(),
        }
    }

    /// Charge les morceaux, puis fait l'action.
    pub(crate) fn collection_with_tracks(&mut self, source: CollectionSource, then: impl FnOnce(&mut MusicApp, Vec<TrackListRow>) -> bool + Send + 'static) {
        let app = self.backend.app.clone();
        let library = self.data.library_id.unwrap_or(0);
        let cards = self.source_cards(&source);
        let as_is = source.keeps_files();
        self.backend.call(
            async move { source_tracks(&app, library, source, cards).await },
            move |me, tracks_list| {
                let tracks_list = if as_is { tracks_list } else { me.data.versions.shown(tracks_list, None) };
                if tracks_list.is_empty() {
                    return false;
                }
                then(me, tracks_list)
            },
        );
    }

    /// Le dossier d'un album ou d'un artiste dans l'Explorateur (le Finder).
    pub(crate) fn reveal_collection(&mut self, source: CollectionSource) {
        self.collection_with_tracks(source, |me, tracks_list| {
            let roots: Vec<&str> = me.data.library_dirs.iter().map(|d| d.path.as_str()).collect();
            let paths: Vec<&str> = tracks_list.iter().map(|x| x.path.as_str()).collect();
            if let Some(target) = crate::mapper::library::collection_menu::reveal_target(&paths, &roots) {
                crate::app::music_app::tasks::reveal(&target);
            }
            false
        })
    }

    /// Toute la collection dans la file, lecture depuis le premier morceau.
    pub(crate) fn play_collection(&mut self, source: CollectionSource) {
        let profile = self.data.profile_id().unwrap_or(0);
        self.collection_with_tracks(source, move |me, tracks_list| {
            let file = crate::controller::tracks::track_rows::to_queue(profile, &tracks_list);
            let first = tracks_list[0].path.clone();
            me.play_list(file, &first);
            true
        })
    }

    pub(crate) fn collection_menu_update(&mut self, msg: CollectionMenuMsg) -> bool {
        let Some(m) = self.views.collection_menu.as_mut() else { return false };
        match msg {
            CollectionMenuMsg::SubPlaylists => {
                m.sub_playlists = !m.sub_playlists;
                return true;
            }
            CollectionMenuMsg::SubCover => {
                m.sub_cover = !m.sub_cover;
                return true;
            }
            _ => {}
        }
        let Some(m) = self.views.collection_menu.take() else { return false };
        let profile = self.data.profile_id().unwrap_or(0);
        match msg {
            CollectionMenuMsg::PlayAll => self.play_collection(m.source),
            CollectionMenuMsg::PlayNext => self.collection_with_tracks(m.source, move |me, tracks_list| {
                // Insérés un à un après le morceau en cours : le dernier ajouté passe en premier.
                for q in crate::controller::tracks::track_rows::to_queue(profile, &tracks_list).into_iter().rev() {
                    me.queue_add_next(q);
                }
                me.toast(ToastKind::Success, t("notify.added_next"), Some(count(tracks_list.len(), "notify.next_one", "notify.next_n")));
                true
            }),
            CollectionMenuMsg::Enqueue => self.collection_with_tracks(m.source, |me, tracks_list| {
                me.enqueue_views(&tracks_list);
                me.toast(ToastKind::Success, t("notify.queued"), Some(count(tracks_list.len(), "notify.queued_one", "notify.queued_n")));
                true
            }),
            CollectionMenuMsg::AddTo(id) => {
                let name = self.data.playlists.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
                self.collection_with_tracks(m.source, move |me, tracks_list| {
                    let app = me.backend.app.clone();
                    me.backend.call(
                        async move {
                            let mut added_items = 0;
                            for x in tracks_list {
                                if playlist_command::add_track_to_playlist(app.state(), id, Some(x.id), Some(x.path)).await.is_ok() {
                                    added_items += 1;
                                }
                            }
                            added_items
                        },
                        move |me, added_items| {
                            me.toast(ToastKind::Success, t("notify.added"), Some(count(added_items, "notify.added_to_one", "notify.added_to_n").replace("{name}", &name)));
                            me.load_playlists();
                            true
                        },
                    );
                    false
                });
            }
            CollectionMenuMsg::Pin => {
                let (CollectionSource::Album { id, .. }, Some(library)) = (m.source, self.data.library_id) else { return true };
                let pin = m.pinned.unwrap_or(false);
                let title = m.title;
                let app = self.backend.app.clone();
                self.backend.call(
                    async move {
                        if pin {
                            pin_command::unpin_album(app.state(), library, id).await
                        } else {
                            pin_command::pin_album(app.state(), library, id).await
                        }
                    },
                    move |me, r| {
                        match r {
                            Ok(_) => {
                                me.toast(ToastKind::Success, title, Some(t(if pin { "sidebar.unpinned" } else { "sidebar.pinned" })));
                                // La section des épinglés de la barre suit.
                                me.sidebar_load_pins();
                            }
                            Err(e) => me.toast_error(t("notify.error"), e),
                        }
                        true
                    },
                );
            }
            CollectionMenuMsg::FetchCover => {
                let CollectionSource::Album { id, artist } = m.source else { return true };
                let app = self.backend.app.clone();
                let title = m.title;
                self.backend.call(async move { library_command::fetch_album_cover(app.state(), id, title, artist).await }, |me, r| {
                    match r {
                        Ok(Some(_)) => {
                            me.toast(ToastKind::Success, t("tags.cover"), Some(t("notify.cover_fetched")));
                            me.load_library_data();
                        }
                        Ok(None) => me.toast(ToastKind::Error, t("tags.cover"), Some(t("notify.cover_not_found"))),
                        Err(e) => me.toast_error(t("notify.error"), e),
                    }
                    true
                });
            }
            CollectionMenuMsg::SearchCover => {
                let CollectionSource::Album { id, artist } = m.source else { return true };
                let query = match artist {
                    Some(a) if !a.is_empty() => format!("{a} {}", m.title),
                    _ => m.title,
                };
                return self.cover_search_update(crate::models::albums::CoverMsg::Open(id, query));
            }
            CollectionMenuMsg::PickCover => {
                if let CollectionSource::Album { id, .. } = m.source {
                    self.ask(crate::models::layout::Choice::AlbumCover(id));
                }
            }
            CollectionMenuMsg::KeepOffline => self.collection_with_tracks(m.source, |me, tracks_list| {
                let paths = tracks_list.into_iter().map(|x| x.path).filter(|p| crate::service::external_server::track_service::is_remote(p)).collect();
                me.offline_keep(paths, None);
                false
            }),
            CollectionMenuMsg::Reveal => self.reveal_collection(m.source),
            CollectionMenuMsg::EditTags => self.basket_add_source(m.source, m.title, crate::controller::tags::tag_basket::AddThen::Open),
            CollectionMenuMsg::Workshop => self.basket_add_source(m.source, m.title, crate::controller::tags::tag_basket::AddThen::Toast),
            CollectionMenuMsg::Split | CollectionMenuMsg::Reunite => {
                let CollectionSource::Album { id, .. } = m.source else { return true };
                let msg = if msg == CollectionMenuMsg::Split { AlbumSplitMsg::Open(id, m.title) } else { AlbumSplitMsg::Reunite(id, m.title) };
                return self.album_split_update(msg);
            }
            CollectionMenuMsg::Close | CollectionMenuMsg::SubPlaylists | CollectionMenuMsg::SubCover => {}
        }
        true
    }
}
