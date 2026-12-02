//! Le portrait d'un artiste : image du disque, portrait trouvé sur Deezer ou Wikipédia, ou retiré.

use crate::models::artists::*;
use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::models::layout::{Choice, Popin, PopinBody, PopinSize, ToastKind};
use crate::commands::library::artist_image_command;

/// « not_an_image » vient de la commande : le dire en clair.
fn error_text(e: String) -> String {
    if e == "not_an_image" { t("notify.not_an_image") } else { e }
}

impl MusicApp {
    pub(crate) fn portrait_editor(&mut self) -> Option<&mut PortraitEditor> {
        match self.views.popin.as_mut().map(|p| &mut p.body) {
            Some(PopinBody::Portrait(e)) => Some(e),
            _ => None,
        }
    }

    /// Ouvre la fenêtre et cherche tout de suite le nom de l'artiste.
    pub(crate) fn portrait_open(&mut self, artist_id: String, name: String) -> bool {
        let current = self
            .views
            .artist
            .as_ref()
            .filter(|p| p.id == artist_id)
            .and_then(|p| p.portrait.clone())
            .or_else(|| self.data.artists.iter().find(|a| a.id == artist_id).and_then(|a| a.thumbnail_path.clone()))
            .filter(|p| !p.is_empty());
        let editor = PortraitEditor {
            artist_id,
            query: name.clone(),
            name,
            current,
            hits: Vec::new(),
            searching: false,
            failed: false,
            source: PortraitSource::All,
            selected: None,
            busy: false,
            seq: 0,
        };
        self.open_popin(Popin {
            title: t("portrait.title"),
            icon: Some("material-symbols:account-box-outline-rounded"),
            body: PopinBody::Portrait(Box::new(editor)),
            size: PopinSize::Xxl,
            bare: false,
            flush: true,
        });
        self.portrait_search();
        true
    }

    pub(crate) fn portrait_update(&mut self, msg: PortraitMsg) -> bool {
        match msg {
            PortraitMsg::Query(v) => {
                let Some(e) = self.portrait_editor() else { return false };
                e.query = v;
                return false;
            }
            PortraitMsg::Search => self.portrait_search(),
            PortraitMsg::Source(s) => {
                let Some(e) = self.portrait_editor() else { return false };
                e.source = s;
            }
            PortraitMsg::Select(i) => {
                let Some(e) = self.portrait_editor().filter(|e| !e.busy) else { return false };
                e.selected = if e.selected == Some(i) { None } else { Some(i) };
            }
            PortraitMsg::File => {
                if self.portrait_editor().is_some_and(|e| !e.busy) {
                    self.ask(Choice::ArtistPortrait);
                }
                return false;
            }
            PortraitMsg::Remove => {
                let Some(e) = self.portrait_editor().filter(|e| !e.busy) else { return false };
                e.busy = true;
                let (id, name) = (e.artist_id.clone(), e.name.clone());
                let app = self.backend.app.clone();
                self.backend.call(
                    async move { artist_image_command::clear_artist_image(app.clone(), app.state(), id.clone()).await.map(|_| id) },
                    move |me, r| {
                        if let Some(e) = me.portrait_editor() {
                            e.busy = false;
                        }
                        match r {
                            Ok(id) => {
                                if let Some(e) = me.portrait_editor() {
                                    e.current = None;
                                }
                                me.artist_portrait_ready(&id, "");
                                me.toast(ToastKind::Success, name, Some(t("notify.portrait_removed")));
                            }
                            Err(e) => me.toast(ToastKind::Error, t("notify.error"), Some(e)),
                        }
                        true
                    },
                );
            }
            PortraitMsg::Apply => {
                let Some(e) = self.portrait_editor().filter(|e| !e.busy) else { return false };
                let Some(url) = e.selected.and_then(|i| e.hits.get(i)).map(|h| h.full.clone()) else { return false };
                e.busy = true;
                let (id, name) = (e.artist_id.clone(), e.name.clone());
                let app = self.backend.app.clone();
                let aid = id.clone();
                self.backend.call(
                    async move { artist_image_command::apply_artist_image_url(app.clone(), app.state(), aid, url).await },
                    move |me, r| {
                        match r {
                            Ok(path) => {
                                me.artist_portrait_ready(&id, &path);
                                me.views.popin = None;
                                me.toast(ToastKind::Success, name, Some(t("notify.portrait_updated")));
                            }
                            Err(e) => {
                                if let Some(p) = me.portrait_editor() {
                                    p.busy = false;
                                }
                                me.toast(ToastKind::Error, t("notify.error"), Some(error_text(e)));
                            }
                        }
                        true
                    },
                );
            }
        }
        true
    }

    /// Le fichier choisi devient le portrait ; la fenêtre reste ouverte et le montre.
    pub(crate) fn portrait_from_file(&mut self, path: String) {
        let Some(e) = self.portrait_editor().filter(|e| !e.busy) else { return };
        e.busy = true;
        let (id, name) = (e.artist_id.clone(), e.name.clone());
        let app = self.backend.app.clone();
        let aid = id.clone();
        self.backend.call(
            async move { artist_image_command::set_artist_image(app.clone(), app.state(), aid, path).await },
            move |me, r| {
                if let Some(e) = me.portrait_editor() {
                    e.busy = false;
                }
                match r {
                    Ok(path) => {
                        if let Some(e) = me.portrait_editor() {
                            e.current = Some(path.clone());
                            e.selected = None;
                        }
                        me.artist_portrait_ready(&id, &path);
                        me.toast(ToastKind::Success, name, Some(t("notify.portrait_updated")));
                    }
                    Err(e) => me.toast(ToastKind::Error, t("notify.error"), Some(error_text(e))),
                }
                true
            },
        );
    }

    /// Deezer et Wikipédia, puis les vignettes une à une.
    pub(crate) fn portrait_search(&mut self) {
        let lang = self.data.setting("language").unwrap_or(crate::app::resources::translations::system_language()).to_string();
        let Some(e) = self.portrait_editor() else { return };
        let query = e.query.trim().to_string();
        if query.is_empty() {
            return;
        }
        e.seq += 1;
        e.searching = true;
        e.failed = false;
        e.selected = None;
        e.hits.clear();
        let seq = e.seq;
        self.backend.call(async move { artist_image_command::search_artist_portraits(query, Some(lang)).await }, move |me, r| {
            let Some(e) = me.portrait_editor().filter(|e| e.seq == seq) else { return false };
            e.searching = false;
            let found = match r {
                Ok(found) => found,
                Err(err) => {
                    log::warn!("[portraits] recherche : {err}");
                    e.failed = true;
                    return true;
                }
            };
            let thumbs: Vec<String> = found.iter().map(|c| c.thumb.clone()).collect();
            e.hits = found
                .into_iter()
                .map(|c| PortraitHit {
                    source: if c.source == "deezer" { PortraitSource::Deezer } else { PortraitSource::Wikipedia },
                    title: c.title,
                    detail: c.detail,
                    full: c.full,
                    thumb: None,
                })
                .collect();
            for (i, url) in thumbs.into_iter().enumerate() {
                me.backend.call(async move { crate::service::radio::radio_service::logo(&url).await }, move |me, path| {
                    let Some(e) = me.portrait_editor().filter(|e| e.seq == seq) else { return false };
                    if let Some(h) = e.hits.get_mut(i) {
                        h.thumb = path;
                    }
                    true
                });
            }
            true
        });
    }

    /// Un portrait changé (fenêtre, passe Deezer) : la liste, la fiche et la fenêtre le
    /// montrent ; "" = sans portrait.
    pub(crate) fn artist_portrait_ready(&mut self, artist_id: &str, path: &str) {
        let portrait = Some(path.to_string()).filter(|p| !p.is_empty());
        if let Some(a) = self.data.artists.iter_mut().find(|a| a.id == artist_id) {
            a.thumbnail_path = portrait.clone();
        }
        if let Some(page) = self.views.artist.as_mut().filter(|p| p.id == artist_id) {
            page.portrait = portrait.clone();
            if let Some(a) = page.artist.as_mut() {
                a.thumbnail_path = portrait.clone();
            }
        }
        if let Some(e) = self.portrait_editor().filter(|e| e.artist_id == artist_id && !e.busy) {
            e.current = portrait;
        }
    }
}
