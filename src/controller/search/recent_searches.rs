//! Les recherches récentes : chargées au focus du champ vide, notées à chaque élément
//! ouvert depuis la recherche.

use crate::app::music_app::MusicApp;
use crate::commands::library::search_command;
use crate::models::app::{Menu, Msg, Route};
use crate::models::search::RecentMsg;
use karbon_ui::ui::runtime::Key;

impl MusicApp {
    pub(crate) fn recent_enabled(&self) -> bool {
        self.setting_or_default("search_recent") == "true"
    }

    /// Le nombre d'éléments montrés (réglage), parmi ceux chargés.
    pub(crate) fn recent_shown(&self) -> usize {
        let max = self.setting_or_default("search_recent_count").parse().unwrap_or(5);
        self.data.recent_searches.len().min(max)
    }

    /// Relit l'historique ; la liste s'ouvre s'il n'est pas vide.
    pub(crate) fn recent_load(&mut self) {
        if !self.recent_enabled() {
            self.data.recent_searches.clear();
            return;
        }
        let Some(profile) = self.data.profile_id() else { return };
        let source = self.source_id();
        let app = self.backend.app.clone();
        self.backend.call(async move { search_command::recent_searches(app.state(), profile, source).await }, |me, r| {
            me.recent_update(RecentMsg::Loaded(r.unwrap_or_default()))
        });
    }

    /// Note un élément ouvert depuis la recherche (`kind` : `track`, `album`…).
    pub(crate) fn recent_record(&mut self, kind: &str, item: String, cover: Option<String>) {
        if !self.recent_enabled() || item.is_empty() {
            return;
        }
        let Some(profile) = self.data.profile_id() else { return };
        let source = self.source_id();
        let (app, kind) = (self.backend.app.clone(), kind.to_string());
        self.backend.fire(async move {
            if let Err(e) = search_command::recent_search_add(app.state(), profile, source, kind, item, cover).await {
                log::warn!("Recherches récentes : {e}");
            }
        });
    }

    pub(crate) fn recent_update(&mut self, msg: RecentMsg) -> bool {
        match msg {
            RecentMsg::Focus(focused) => {
                if focused && self.search.trim().is_empty() {
                    self.recent_load();
                }
                return false;
            }
            RecentMsg::Loaded(list) => {
                self.data.recent_searches = list;
                if !self.search.trim().is_empty() {
                    return false;
                }
                self.suggestion = None;
                self.menu = (self.recent_shown() > 0).then_some(Menu::Search);
            }
            RecentMsg::Open(i) => {
                let Some(r) = self.data.recent_searches.get(i).cloned() else { return false };
                self.menu = None;
                self.suggestion = None;
                self.recent_record(&r.kind, r.item.clone(), r.cover.clone());
                let route = match r.kind.as_str() {
                    "album" => Route::Album(r.item),
                    "artist" => Route::Artist(r.item),
                    "composer" => Route::Composer(r.item),
                    _ => return r.path.is_some_and(|p| self.handle(Msg::PlayPath(p))),
                };
                return self.handle(Msg::Go(route));
            }
            RecentMsg::Remove(i) => {
                if i >= self.data.recent_searches.len() {
                    return false;
                }
                let r = self.data.recent_searches.remove(i);
                let shown = self.recent_shown();
                self.suggestion = self.suggestion.filter(|_| shown > 0).map(|s| s.min(shown.saturating_sub(1)));
                if shown == 0 {
                    self.menu = None;
                }
                self.recent_forget(Some((r.kind, r.item)));
            }
            RecentMsg::Clear => {
                self.data.recent_searches.clear();
                self.menu = None;
                self.suggestion = None;
                self.recent_forget(None);
            }
            RecentMsg::Link(msg) => {
                self.menu = None;
                self.suggestion = None;
                return self.handle(*msg);
            }
        }
        true
    }

    /// Clavier de la liste : flèches, Entrée ouvre, Suppr retire.
    pub(crate) fn recent_key(&mut self, key: Key) -> bool {
        let n = self.recent_shown();
        if n == 0 {
            return false;
        }
        let tiles = self.setting_or_default("search_recent_style") == "tiles";
        // En vignettes, ← → parcourent aussi.
        let next = key == Key::Down || (tiles && key == Key::Right);
        let prev = key == Key::Up || (tiles && key == Key::Left);
        if next {
            self.suggestion = Some(self.suggestion.map_or(0, |i| (i + 1).min(n - 1)));
        } else if prev {
            self.suggestion = self.suggestion.and_then(|i| i.checked_sub(1));
        } else {
            return match key {
                Key::Enter => self.suggestion.is_some_and(|i| self.recent_update(RecentMsg::Open(i))),
                Key::Delete => self.suggestion.is_some_and(|i| self.recent_update(RecentMsg::Remove(i))),
                _ => false,
            };
        }
        true
    }

    /// Tout l'historique du profil, toutes sources (réglages).
    pub(crate) fn recent_clear_all(&mut self) {
        self.data.recent_searches.clear();
        let Some(profile) = self.data.profile_id() else { return };
        let app = self.backend.app.clone();
        self.backend.fire(async move {
            if let Err(e) = search_command::recent_search_clear(app.state(), profile, None, true).await {
                log::warn!("Recherches récentes : {e}");
            }
        });
    }

    /// Retire un élément de la base, ou toute la source ouverte.
    fn recent_forget(&mut self, one: Option<(String, String)>) {
        let Some(profile) = self.data.profile_id() else { return };
        let source = self.source_id();
        let app = self.backend.app.clone();
        self.backend.fire(async move {
            let r = match one {
                Some((kind, item)) => search_command::recent_search_remove(app.state(), profile, source, kind, item).await,
                None => search_command::recent_search_clear(app.state(), profile, source, false).await,
            };
            if let Err(e) = r {
                log::warn!("Recherches récentes : {e}");
            }
        });
    }
}
