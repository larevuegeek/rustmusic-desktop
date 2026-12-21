use crate::helper::plural;
use crate::models::tracks::*;
use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::models::app::Route;
use crate::models::app::Section;
use crate::commands::library::library_command;
use crate::controller::tracks::track_rows::to_queue;
use crate::models::layout::ToastKind;
use crate::commands::playlist::playlist_command;
use crate::query::track::track_list_row::TrackListRow;
use crate::models::library::CollectionSource;
use crate::controller::library::collection_menu::source_tracks;
use crate::mapper::albums::album_list::album_source;
use crate::app::AppHandle;
use crate::helper::error::app_error::AppError;

/// « 1 morceau sélectionné » / « n morceaux sélectionnés ».
pub fn count_label(n: usize, one: &str, many: &str) -> String {
    plural::count(n, one, many)
}

/// Verse ces morceaux (id, chemin) dans la playlist : (ajoutés, premier refus).
pub(crate) async fn add_all_to_playlist(app: AppHandle, id: i64, items: Vec<(String, String)>) -> (usize, Option<AppError>) {
    let (mut added, mut error) = (0, None);
    for (track_id, path) in items {
        match playlist_command::add_track_to_playlist(app.state(), id, Some(track_id), Some(path)).await {
            Ok(()) => added += 1,
            Err(e) => {
                error.get_or_insert(e);
            }
        }
    }
    (added, error)
}

impl MusicApp {
    /// L'avis d'un ajout de plusieurs morceaux à une playlist : le vrai compte, et la raison des refus.
    pub(crate) fn toast_added(&mut self, name: &str, added: usize, total: usize, error: Option<AppError>) {
        let done = count_label(added, "notify.added_to_one", "notify.added_to_n").replace("{name}", name);
        match error {
            Some(e) if added == 0 => self.toast_error(t("notify.added_none").replace("{name}", name), e),
            Some(e) => {
                let refused = count_label(total - added, "notify.refused_one", "notify.refused_n");
                let toast = crate::models::layout::Toast { id: 0, kind: ToastKind::Warning, title: t("notify.added"), message: Some(format!("{done} · {refused}")), detail: Some(e.message()), action: None, cover: None };
                self.toast_push(toast, 6000);
            }
            None => self.toast(ToastKind::Success, t("notify.added"), Some(done)),
        }
    }

    /// Un clic de ligne en mode sélection : coche ou décoche.
    pub(crate) fn selection_toggle_row(&mut self, i: usize, track: Option<TrackListRow>) -> bool {
        let Some(s) = self.views.selection.as_mut() else { return false };
        s.all = false;
        if s.picked.remove(&i).is_none() {
            if let Some(tr) = track {
                s.picked.insert(i, tr);
            }
        }
        true
    }

    /// Les cartes de la page de liste (albums, artistes, genres, playlists, années, mix),
    /// filtrées et triées comme à l'écran.
    pub(crate) fn selection_sources(&self) -> Option<Vec<CollectionSource>> {
        match self.route() {
            Route::Library(Section::Albums) => Some(self.albums_filtered().iter().map(|(a, _)| album_source(a)).collect()),
            Route::Library(Section::Artists) => Some(self.artists_filtered().iter().filter_map(|e| e.item.source()).collect()),
            Route::Library(Section::Genres) if self.views.genres.as_ref().is_some_and(|g| !g.without_genre) => {
                Some(self.genres_visible().iter().map(|g| CollectionSource::Genre(g.name.clone())).collect())
            }
            Route::Playlists => Some(self.playlists_visible().iter().map(|p| CollectionSource::Playlist(p.id)).collect()),
            Route::Library(Section::Folders) if self.views.folders.as_ref().is_some_and(|f| f.path.is_none() && !f.is_remote) => {
                Some(self.folders_root_dirs().iter().map(|d| CollectionSource::Folder(d.path.clone())).collect())
            }
            Route::Library(Section::Years) => Some(self.years_sources()),
            Route::Library(Section::Mixes) => Some(self.mixes_sources()),
            _ => None,
        }
    }

    /// Coche toute la liste de la page. La page Morceaux ne tient qu'une fenêtre de lignes :
    /// toute la liste filtrée est lue d'abord.
    fn selection_select_all(&mut self) -> bool {
        if let Some(sets) = self.selection_sources() {
            let s = self.views.selection.get_or_insert_with(Selection::default);
            s.sets = sets;
            s.all = true;
            return true;
        }
        if let (Route::Library(Section::Tracks), Some(page)) = (self.route(), self.views.tracks.as_ref()) {
            let p = page.params();
            let total = page.total.max(0);
            let app = self.backend.app.clone();
            self.backend.call(
                async move {
                    library_command::get_tracks_paginated(
                        app.state(), p.library, 0, total, p.sort_by, p.sort_dir, p.filter, p.missing_cover, p.quality, p.favorites, p.genre, p.years, p.albums,
                    )
                    .await
                },
                |me, result| {
                    let Ok(r) = result else { return false };
                    if !matches!(me.route(), Route::Library(Section::Tracks)) {
                        return false;
                    }
                    me.selection_pick_all(r.tracks);
                    true
                },
            );
            return false;
        }
        let Some(tracks) = self.table_tracks() else { return false };
        self.selection_pick_all(tracks);
        true
    }

    /// `tracks` : toute la liste, du rang 0.
    fn selection_pick_all(&mut self, tracks: Vec<TrackListRow>) {
        let s = self.views.selection.get_or_insert_with(Selection::default);
        s.picked = tracks.into_iter().enumerate().collect();
        s.all = true;
    }

    /// Une action de la barre, sur les morceaux cochés.
    fn selection_act(&mut self, msg: SelectionMsg, tracks: Vec<TrackListRow>) -> bool {
        match msg {
            SelectionMsg::Play => {
                let Some(first) = tracks.first().map(|t| t.path.clone()) else { return false };
                let profile = self.data.profile_id().unwrap_or(0);
                self.views.selection = None;
                self.play_list(to_queue(profile, &tracks), &first);
            }
            SelectionMsg::Queue => {
                if tracks.is_empty() {
                    return false;
                }
                self.enqueue_views(&tracks);
                self.views.selection = None;
                self.toast(ToastKind::Success, t("notify.queued"), Some(count_label(tracks.len(), "notify.queued_one", "notify.queued_n")));
            }
            SelectionMsg::AddTo(id) => {
                let name = self.data.playlists.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
                if let Some(s) = self.views.selection.as_mut() {
                    s.playlists_open = false;
                }
                let app = self.backend.app.clone();
                let items: Vec<(String, String)> = tracks.iter().map(|t| (t.id.clone(), t.path.clone())).collect();
                let total = items.len();
                self.backend.call(add_all_to_playlist(app, id, items), move |me, (added, error)| {
                    // Rien d'ajouté : la sélection reste, pour réessayer ailleurs.
                    if added > 0 {
                        me.views.selection = None;
                        me.load_playlists();
                    }
                    me.toast_added(&name, added, total, error);
                    true
                });
            }
            SelectionMsg::EditTags => {
                let paths: Vec<String> = tracks.into_iter().map(|t| t.path).collect();
                if paths.is_empty() {
                    return false;
                }
                self.views.selection = None;
                self.with_writable(paths, t("tags.edit"), |me, paths| me.batch_editor_update(crate::models::tags::BatchEditorMsg::Open(paths)));
            }
            SelectionMsg::Workshop => {
                let paths: Vec<String> = tracks.into_iter().map(|t| t.path).collect();
                if paths.is_empty() {
                    return false;
                }
                self.views.selection = None;
                // Ajoutés à la sélection de l'atelier, qui s'ouvre.
                self.with_writable(paths, t("workshop.title"), |me, paths| {
                    me.basket_add(paths);
                    me.basket_open()
                });
            }
            _ => return false,
        }
        true
    }

    pub(crate) fn selection_update(&mut self, msg: SelectionMsg) -> bool {
        match msg {
            SelectionMsg::Toggle => {
                self.views.selection = if self.views.selection.is_some() { None } else { Some(Selection::default()) };
            }
            SelectionMsg::Stop => self.views.selection = None,
            SelectionMsg::SelectAll => return self.selection_select_all(),
            SelectionMsg::DeselectAll => {
                if let Some(s) = self.views.selection.as_mut() {
                    s.picked.clear();
                    s.sets.clear();
                    s.all = false;
                }
            }
            SelectionMsg::Pick(source) => {
                let s = self.views.selection.get_or_insert_with(Selection::default);
                s.all = false;
                match s.sets.iter().position(|x| *x == source) {
                    Some(i) => {
                        s.sets.remove(i);
                    }
                    None => s.sets.push(source),
                }
            }
            SelectionMsg::PickNth(n) => {
                let Some(source) = self.selection_sources().and_then(|l| l.into_iter().nth(n)) else { return false };
                return self.selection_update(SelectionMsg::Pick(source));
            }
            SelectionMsg::PlaylistMenu => {
                if let Some(s) = self.views.selection.as_mut() {
                    s.playlists_open = !s.playlists_open;
                }
            }
            SelectionMsg::Play | SelectionMsg::Queue | SelectionMsg::AddTo(_) | SelectionMsg::EditTags | SelectionMsg::Workshop => {
                let sets = self.views.selection.as_ref().map(|s| s.sets.clone()).unwrap_or_default();
                let tracks = self.selection_tracks();
                if sets.is_empty() {
                    return self.selection_act(msg, tracks);
                }
                // Les mix cochés : leur tirage du jour, déjà en mémoire.
                let sets: Vec<(CollectionSource, Vec<String>, Option<Vec<TrackListRow>>)> = sets
                    .into_iter()
                    .map(|s| {
                        let drawn = match &s {
                            CollectionSource::Mix(key) => Some(self.data.mixes.get(key).map(|d| d.tracks.clone()).unwrap_or_default()),
                            _ => None,
                        };
                        (s.clone(), self.source_cards(&s), drawn)
                    })
                    .collect();
                // Les tags se corrigent sur tous les fichiers.
                let every_file = matches!(msg, SelectionMsg::EditTags | SelectionMsg::Workshop);
                let app = self.backend.app.clone();
                let library = self.data.library_id.unwrap_or(0);
                self.backend.call(
                    async move {
                        let mut all = Vec::new();
                        for (source, cards, drawn) in sets {
                            let as_is = every_file || source.keeps_files();
                            all.push((as_is, match drawn {
                                Some(t) => t,
                                None => source_tracks(&app, library, source, cards).await,
                            }));
                        }
                        all.push((true, tracks));
                        all
                    },
                    move |me, sets| {
                        let versions = &me.data.versions;
                        let mut all: Vec<TrackListRow> = sets.into_iter().flat_map(|(as_is, l)| if as_is { l } else { versions.shown(l, None) }).collect();
                        // Un artiste et l'un de ses albums cochés ensemble : chaque morceau une fois.
                        let mut seen = std::collections::HashSet::new();
                        all.retain(|t| seen.insert(t.path.clone()));
                        me.selection_act(msg, all)
                    },
                );
                return false;
            }
        }
        true
    }
}
