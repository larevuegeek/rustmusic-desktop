//! « Séparer cet album » et « Réunir les albums » (#108).

use std::collections::BTreeSet;

use karbon_ui::intl::t;

use crate::app::music_app::MusicApp;
use crate::commands::library::{album_split_command, library_command};
use crate::mapper::albums::album_split::{proposal, window_order};
use crate::models::albums::*;
use crate::models::app::{Msg, Route};
use crate::models::layout::ToastKind;

/// Le temps de lire l'avis et de cliquer « Annuler ».
const UNDO_MS: u64 = 10_000;

impl AlbumSplit {
    /// Remet la proposition, ou tous les titres ensemble si elle n'est pas sûre.
    fn reset(&mut self) {
        let alone = vec![(0..self.tracks.len()).collect()];
        self.groups = if self.proposal.is_sure() && !self.manual { self.proposal.groups.clone() } else { alone };
        self.selected.clear();
        (self.by_artist, self.edited) = (false, false);
    }

    /// Envoie les titres cochés dans l'album `to`, ou dans un nouveau ; un album vidé disparaît.
    pub(crate) fn move_selected(&mut self, to: Option<usize>) {
        let moving = std::mem::take(&mut self.selected);
        for group in &mut self.groups {
            group.retain(|i| !moving.contains(i));
        }
        match to.and_then(|g| self.groups.get_mut(g)) {
            Some(group) => {
                group.extend(moving);
                group.sort_unstable();
            }
            None => self.groups.push(moving.into_iter().collect()),
        }
        self.groups.retain(|g| !g.is_empty());
        self.edited = true;
    }
}

impl MusicApp {
    pub(crate) fn album_split_update(&mut self, msg: AlbumSplitMsg) -> bool {
        match msg {
            AlbumSplitMsg::Open(id, title) => self.album_split_open(id, title),
            AlbumSplitMsg::Close => self.views.album_split = None,
            AlbumSplitMsg::Apply => self.album_split_apply(),
            AlbumSplitMsg::Reunite(id, title) => self.album_reunite(id, title),
            AlbumSplitMsg::Undo(done) => {
                let app = self.backend.app.clone();
                let (kept, gone) = (done.kept.clone(), done.created.clone());
                self.backend.call(async move { album_split_command::undo_split(app.state(), *done).await }, move |me, r| {
                    match r {
                        Ok(()) => {
                            me.album_split_reload(&gone, kept);
                            me.toast(ToastKind::Success, t("album_split.undone"), None);
                        }
                        Err(e) => me.toast_error(t("notify.error"), e),
                    }
                    true
                });
            }
            AlbumSplitMsg::HintOff => {
                let Some(page) = self.views.album.as_mut() else { return false };
                page.split = None;
                let (app, id) = (self.backend.app.clone(), page.id.clone());
                self.backend.fire(async move {
                    let _ = album_split_command::dismiss_split_hint(app.state(), id).await;
                });
            }
            other => {
                let Some(s) = self.views.album_split.as_mut().filter(|s| !s.applying) else { return false };
                match other {
                    AlbumSplitMsg::Manual(on) => {
                        s.manual = on;
                        s.reset();
                    }
                    AlbumSplitMsg::ByArtist => {
                        s.groups = s.proposal.groups.clone();
                        s.selected.clear();
                        s.by_artist = true;
                    }
                    AlbumSplitMsg::Toggle(i) if !s.selected.remove(&i) => {
                        s.selected.insert(i);
                    }
                    AlbumSplitMsg::ToggleGroup(g) => {
                        let Some(group) = s.groups.get(g) else { return false };
                        if group.iter().all(|i| s.selected.contains(i)) {
                            s.selected.retain(|i| !group.contains(i));
                        } else {
                            s.selected.extend(group);
                        }
                    }
                    AlbumSplitMsg::Move(g) => s.move_selected(Some(g)),
                    AlbumSplitMsg::MoveNew => s.move_selected(None),
                    AlbumSplitMsg::Unselect => s.selected.clear(),
                    _ => {}
                }
            }
        }
        true
    }

    fn album_split_open(&mut self, id: String, title: String) {
        self.views.collection_menu = None;
        let Some(library) = self.data.library_id else { return };
        let app = self.backend.app.clone();
        let album = id.clone();
        self.backend.call(async move { library_command::get_tracks_by_album(app.state(), library, album).await }, move |me, r| {
            match r {
                Ok(tracks) if !tracks.is_empty() => {
                    let tracks = window_order(tracks);
                    let proposal = proposal(&tracks);
                    let mut split = AlbumSplit {
                        album_id: id,
                        title,
                        tracks,
                        proposal,
                        manual: false,
                        by_artist: false,
                        edited: false,
                        groups: Vec::new(),
                        selected: BTreeSet::new(),
                        applying: false,
                    };
                    split.reset();
                    me.views.album_split = Some(split);
                }
                Ok(_) => return false,
                Err(e) => me.toast_error(t("notify.error"), e),
            }
            true
        });
    }

    fn album_split_apply(&mut self) {
        let Some(s) = self.views.album_split.as_mut().filter(|s| s.groups.len() > 1 && !s.applying) else { return };
        s.applying = true;
        let groups: Vec<Vec<String>> = s.groups.iter().map(|g| g.iter().map(|i| s.tracks[*i].id.clone()).collect()).collect();
        let (album, title, n) = (s.album_id.clone(), s.title.clone(), s.groups.len());
        let app = self.backend.app.clone();
        self.backend.call(async move { album_split_command::split_album(app.state(), album, groups).await }, move |me, r| {
            match r {
                Ok(done) => {
                    me.views.album_split = None;
                    me.load_library_data();
                    me.load_page();
                    let title = t("album_split.done").replace("{title}", &title).replace("{n}", &n.to_string());
                    let undo = (t("history.undo"), Msg::AlbumSplit(AlbumSplitMsg::Undo(Box::new(done))));
                    me.toast_action(ToastKind::Success, title, Some(t("album_split.done_text")), undo, UNDO_MS);
                }
                Err(e) => {
                    if let Some(s) = me.views.album_split.as_mut() {
                        s.applying = false;
                    }
                    me.toast_error(t("notify.error"), e);
                }
            }
            true
        });
    }

    fn album_reunite(&mut self, id: String, title: String) {
        self.views.collection_menu = None;
        let app = self.backend.app.clone();
        let asked = id.clone();
        self.backend.call(async move { album_split_command::reunite_album(app.state(), asked).await }, move |me, r| {
            match r {
                Ok(kept) => {
                    me.album_split_reload(&[id], kept);
                    me.toast(ToastKind::Success, t("album_split.reunited").replace("{title}", &title), None);
                }
                Err(e) => me.toast_error(t("notify.error"), e),
            }
            true
        });
    }

    /// Recharge tout ; la page d'un album disparu laisse place à celle de l'album qui reste.
    fn album_split_reload(&mut self, gone: &[String], kept: String) {
        self.load_library_data();
        if matches!(self.route(), Route::Album(id) if *id != kept && gone.contains(id)) {
            self.handle(Msg::Go(Route::Album(kept)));
        } else {
            self.load_page();
        }
    }
}
