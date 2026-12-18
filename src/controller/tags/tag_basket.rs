//! L'atelier en deux lots : la sélection (le panier) et la catégorie ouverte du bilan.
//! Chacun garde ses modifications quand on passe à l'autre.

use std::collections::HashSet;
use crate::app::music_app::MusicApp;
use crate::commands::library::search_command;
use crate::commands::tags::tag_command;
use crate::controller::library::collection_menu::source_tracks;
use crate::controller::tags::{tag_values, tracks_label};
use crate::models::app::{Msg, Route};
use crate::models::layout::{Toast, ToastKind};
use crate::models::library::CollectionSource;
use crate::models::tags::*;
use crate::query::track::track_list_row::TrackListRow;
use crate::service::external_server::track_service::is_remote;
use karbon_ui::intl::t;

/// Réglage du volet : « open » ou « folded » ; sans réglage, replié sous cette largeur.
pub(crate) const RAIL_KEY: &str = "workshop_rail";
pub(crate) const RAIL_FOLD_BELOW: f32 = 1280.;

/// Après un ajout : ouvrir la sélection, le dire par un avis, ou rester (déjà dans l'atelier).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AddThen {
    Open,
    Toast,
    Stay,
}

pub(crate) fn workshop_file(w: tag_command::WorkshopTrack) -> WorkshopFile {
    let original = tag_values(&w.tags);
    WorkshopFile { path: w.path, original, edits: Default::default(), readable: w.readable && w.writable, cover: w.cover.map(Into::into), pending_cover: None }
}

/// Albums, puis artistes, puis morceaux.
fn hit_rank(kind: &str) -> u8 {
    match kind {
        "album" => 0,
        "artist" => 1,
        _ => 2,
    }
}

impl MusicApp {
    /// Une page de l'atelier par son identité, montrée ou en attente.
    pub(crate) fn workshop_page_mut(&mut self, id: u64) -> Option<&mut WorkshopPage> {
        let v = &mut self.views;
        v.tags.iter_mut().chain(v.workshop.basket.iter_mut()).chain(v.workshop.category.iter_mut()).find(|p| p.id == id)
    }

    pub(crate) fn workshop_pages_mut(&mut self) -> impl Iterator<Item = &mut WorkshopPage> {
        let v = &mut self.views;
        v.tags.iter_mut().chain(v.workshop.basket.iter_mut()).chain(v.workshop.category.iter_mut())
    }

    pub(crate) fn basket(&self) -> Option<&WorkshopPage> {
        self.views.tags.as_ref().filter(|p| p.lot == WorkshopLot::Basket).or(self.views.workshop.basket.as_ref())
    }

    pub(crate) fn category_page(&self) -> Option<&WorkshopPage> {
        self.views.tags.as_ref().filter(|p| p.lot != WorkshopLot::Basket).or(self.views.workshop.category.as_ref())
    }

    /// Le volet est-il replié ? Sans choix retenu, oui sur une fenêtre étroite.
    pub(crate) fn rail_folded(&self) -> bool {
        match self.data.setting(RAIL_KEY) {
            Some("folded") => true,
            Some("open") => false,
            _ => self.viewport.get().0 < RAIL_FOLD_BELOW,
        }
    }

    fn workshop_page_new(&mut self, lot: WorkshopLot) -> WorkshopPage {
        let w = &mut self.views.workshop;
        w.next_id += 1;
        let source = if lot == WorkshopLot::Basket { t("workshop.basket") } else { String::new() };
        WorkshopPage { id: w.next_id, lot, source, shown: vec![0, 1, 2, 3, 5, 6], panel: true, ..Default::default() }
    }

    /// La sélection, créée vide au besoin.
    fn basket_ensure(&mut self) -> u64 {
        if let Some(p) = self.basket() {
            return p.id;
        }
        let p = self.workshop_page_new(WorkshopLot::Basket);
        let id = p.id;
        self.views.workshop.basket = Some(p);
        id
    }

    /// Montre un lot ; la page montrée attend à sa place, avec ses modifications.
    pub(crate) fn workshop_show(&mut self, lot: WorkshopLot) {
        self.views.workshop.lot = lot.clone();
        if self.views.tags.as_ref().is_some_and(|p| p.lot == lot) {
            return;
        }
        self.tags_flush();
        let w = &mut self.views.workshop;
        w.pending = None;
        w.search.open = false;
        if let Some(mut cur) = self.views.tags.take() {
            cur.menu = None;
            cur.confirm_leave = false;
            cur.editing = None;
            match cur.lot {
                WorkshopLot::Basket => w.basket = Some(cur),
                WorkshopLot::Category(_) => w.category = Some(cur),
            }
        }
        let kept = match &lot {
            WorkshopLot::Basket => w.basket.take(),
            WorkshopLot::Category(_) => w.category.take().filter(|p| p.lot == lot),
        };
        let page = match kept {
            Some(p) => p,
            None => self.workshop_page_new(lot),
        };
        self.views.tags = Some(page);
    }

    /// Lit les fichiers d'une page (une catégorie) ; ils remplacent les siens.
    pub(crate) fn workshop_load(&mut self, id: u64, paths: Vec<String>) {
        self.backend.call(async move { tag_command::read_workshop_tracks(paths).await.unwrap_or_default() }, move |me, read| {
            let Some(p) = me.workshop_page_mut(id) else { return false };
            p.loading = false;
            p.files = read.into_iter().map(workshop_file).collect();
            p.selected = p.files.iter().filter(|f| f.readable).map(|f| f.path.clone()).collect();
            let paths = p.files.iter().map(|f| f.path.clone()).collect();
            me.tags_load_covers(id, paths);
            true
        });
    }

    /// Verse des fichiers dans la sélection ; un fichier déjà là n'entre pas deux fois.
    /// Rend le nombre de nouveaux.
    pub(crate) fn basket_add(&mut self, paths: Vec<String>) -> usize {
        let id = self.basket_ensure();
        let Some(page) = self.workshop_page_mut(id) else { return 0 };
        let mut seen: HashSet<String> = page.files.iter().map(|f| f.path.clone()).collect();
        let fresh: Vec<String> = paths.into_iter().filter(|p| seen.insert(p.clone())).collect();
        if fresh.is_empty() {
            return 0;
        }
        let n = fresh.len();
        page.loading |= page.files.is_empty();
        self.views.workshop.adding += 1;
        self.backend.call(async move { tag_command::read_workshop_tracks(fresh).await.unwrap_or_default() }, move |me, read| {
            me.views.workshop.adding = me.views.workshop.adding.saturating_sub(1);
            let Some(p) = me.workshop_page_mut(id) else { return true };
            p.loading = false;
            let mut added = Vec::new();
            for w in read {
                if p.files.iter().any(|f| f.path == w.path) {
                    continue;
                }
                let file = workshop_file(w);
                if file.readable {
                    p.selected.insert(file.path.clone());
                }
                added.push(file.path.clone());
                p.files.push(file);
            }
            me.tags_load_covers(id, added);
            true
        });
        n
    }

    /// Des fichiers venus d'ailleurs : seuls les réinscriptibles entrent.
    pub(crate) fn basket_add_paths(&mut self, paths: Vec<String>, title: String, cover: Option<String>, then: AddThen) {
        let paths: Vec<String> = paths.into_iter().filter(|p| !p.is_empty() && !is_remote(p)).collect();
        if paths.is_empty() {
            self.toast(ToastKind::Info, t("workshop.title"), Some(t("tags.none_writable")));
            return;
        }
        self.with_writable(paths, t("workshop.title"), move |me, paths| {
            let added = me.basket_add(paths);
            match then {
                AddThen::Open => return me.basket_open(),
                AddThen::Toast => me.basket_toast(&title, added, cover),
                AddThen::Stay => {}
            }
            true
        });
    }

    pub(crate) fn basket_add_rows(&mut self, rows: Vec<TrackListRow>, title: String, then: AddThen) {
        let cover = rows.iter().find_map(|r| r.thumbnail_path.clone().filter(|c| !c.is_empty()));
        let paths = rows.into_iter().map(|r| r.path).collect();
        self.basket_add_paths(paths, title, cover, then);
    }

    /// Un album, un artiste, une playlist… : ses morceaux, toutes qualités comprises.
    pub(crate) fn basket_add_source(&mut self, source: CollectionSource, title: String, then: AddThen) {
        if let CollectionSource::Mix(key) = &source {
            let rows = self.data.mixes.get(key).map(|d| d.tracks.clone()).unwrap_or_default();
            return self.basket_add_rows(rows, title, then);
        }
        let app = self.backend.app.clone();
        let library = self.data.library_id.unwrap_or(0);
        let cards = self.source_cards(&source);
        self.backend.call(async move { source_tracks(&app, library, source, cards).await }, move |me, rows| {
            me.basket_add_rows(rows, title, then);
            false
        });
    }

    /// « Ajouté à l'Atelier », avec la pochette et de quoi l'ouvrir.
    fn basket_toast(&mut self, title: &str, added: usize, cover: Option<String>) {
        let message = match added {
            0 => t("workshop.already_in"),
            n if title.is_empty() => tracks_label(n),
            n => format!("{title}, {}", tracks_label(n)),
        };
        let action = (t("workshop.open"), Msg::Tags(TagsMsg::Basket));
        self.toast_push(Toast { id: 0, kind: ToastKind::Success, title: t("workshop.added_title"), message: Some(message), detail: None, action: Some(action), cover }, 5000);
    }

    /// La sélection, dans l'onglet Atelier.
    pub(crate) fn basket_open(&mut self) -> bool {
        self.workshop_show(WorkshopLot::Basket);
        if matches!(self.route(), Route::Tags(_)) {
            return true;
        }
        self.handle(Msg::Go(Route::Tags(None)))
    }

    /// Vider : des modifications non écrites demandent d'abord confirmation.
    pub(crate) fn basket_clear(&mut self) -> bool {
        if self.basket().is_some_and(|p| p.readable().any(WorkshopFile::dirty)) {
            self.workshop_show(WorkshopLot::Basket);
            self.views.workshop.pending = Some(WorkshopPending::Clear);
            if let Some(p) = self.views.tags.as_mut() {
                p.confirm_leave = true;
            }
            return true;
        }
        self.basket_reset();
        true
    }

    pub(crate) fn basket_reset(&mut self) {
        let fresh = self.workshop_page_new(WorkshopLot::Basket);
        let w = &mut self.views.workshop;
        w.search.added.clear();
        match self.views.tags.as_mut() {
            Some(p) if p.lot == WorkshopLot::Basket => *p = fresh,
            _ => w.basket = Some(fresh),
        }
    }

    /// « Ajouter à ma sélection » : les fichiers cochés de la catégorie, tels que lus.
    pub(crate) fn basket_take_checked(&mut self) -> bool {
        let Some(p) = self.views.tags.as_ref().filter(|p| p.lot != WorkshopLot::Basket) else { return false };
        let files: Vec<WorkshopFile> = p
            .files
            .iter()
            .filter(|f| f.readable && p.selected.contains(&f.path))
            .map(|f| WorkshopFile { edits: Default::default(), pending_cover: None, ..f.clone() })
            .collect();
        if files.is_empty() {
            return false;
        }
        let id = self.basket_ensure();
        let Some(b) = self.workshop_page_mut(id) else { return false };
        let mut n = 0;
        for f in files {
            if !b.files.iter().any(|x| x.path == f.path) {
                b.selected.insert(f.path.clone());
                b.files.push(f);
                n += 1;
            }
        }
        let text = if n == 0 { t("workshop.already_in") } else { t("workshop.added_basket").replace("{n}", &tracks_label(n)) };
        self.tags_say(text, false);
        true
    }

    /// Ouvre une catégorie du bilan ; une autre catégorie modifiée demande confirmation.
    pub(crate) fn tags_audit_pick(&mut self, index: usize) -> bool {
        let Some(g) = self.views.tag_audit.report.as_ref().and_then(|r| r.groups.get(index)) else { return false };
        let (paths, label) = (g.paths.clone(), t(&format!("audit.kind.{}", g.kind)));
        let lot = WorkshopLot::Category(g.kind.clone());
        self.views.workshop.flyout = None;
        if self.category_page().is_some_and(|p| p.lot == lot) {
            self.workshop_show(lot);
            return true;
        }
        if let Some(old) = self.category_page().filter(|p| p.readable().any(WorkshopFile::dirty)).map(|p| p.lot.clone()) {
            self.workshop_show(old);
            self.views.workshop.pending = Some(WorkshopPending::Category(index));
            if let Some(p) = self.views.tags.as_mut() {
                p.confirm_leave = true;
            }
            return true;
        }
        self.workshop_drop_category();
        self.workshop_show(lot);
        let Some(p) = self.views.tags.as_mut() else { return false };
        p.source = label;
        p.loading = true;
        let id = p.id;
        self.workshop_load(id, paths);
        true
    }

    fn workshop_drop_category(&mut self) {
        if self.views.tags.as_ref().is_some_and(|p| p.lot != WorkshopLot::Basket) {
            self.views.tags = None;
        }
        self.views.workshop.category = None;
    }

    /// « Abandonner » : le geste en attente se fait, sans les modifications.
    pub(crate) fn workshop_discard(&mut self) -> bool {
        match self.views.workshop.pending.take() {
            Some(WorkshopPending::Clear) => self.basket_reset(),
            Some(WorkshopPending::Category(i)) => {
                self.workshop_drop_category();
                return self.tags_audit_pick(i);
            }
            None => {
                if let Some(p) = self.views.tags.as_mut() {
                    p.confirm_leave = false;
                }
            }
        }
        true
    }

    /// Recherche de la sélection : albums, artistes et morceaux de la bibliothèque.
    pub(crate) fn basket_search(&mut self, query: String) -> bool {
        let s = &mut self.views.workshop.search;
        s.query = query.clone();
        s.pick = None;
        s.seq += 1;
        let seq = s.seq;
        let q = query.trim().to_string();
        if q.chars().count() < 2 {
            s.hits.clear();
            return true;
        }
        let Some(profile) = self.data.profile_id() else { return true };
        let source = self.source_id();
        let app = self.backend.app.clone();
        self.backend.call(async move { search_command::search(app.state(), q, Some(24), profile, source).await }, move |me, r| {
            let s = &mut me.views.workshop.search;
            if s.seq != seq {
                return false;
            }
            let mut hits: Vec<_> = r.unwrap_or_default().into_iter().filter(|h| matches!(h.result_type.as_str(), "album" | "artist" | "track")).collect();
            hits.sort_by_key(|h| hit_rank(&h.result_type));
            hits.truncate(12);
            s.hits = hits;
            true
        });
        true
    }

    /// Clavier de la recherche : ↑ ↓ parcourent, Entrée ajoute, Échap ferme.
    pub(crate) fn basket_search_key(&mut self, key: karbon_ui::ui::runtime::Key) -> bool {
        use karbon_ui::ui::runtime::Key;
        let s = &mut self.views.workshop.search;
        let n = s.hits.len();
        match key {
            Key::Down if n > 0 => s.pick = Some(s.pick.map_or(0, |i| (i + 1).min(n - 1))),
            Key::Up if n > 0 => s.pick = s.pick.and_then(|i| i.checked_sub(1)),
            Key::Enter if n > 0 => {
                let i = s.pick.unwrap_or(0);
                return self.basket_search_add(i);
            }
            Key::Escape => {
                s.open = false;
                s.query.clear();
                s.hits.clear();
            }
            _ => return false,
        }
        true
    }

    pub(crate) fn basket_search_add(&mut self, index: usize) -> bool {
        let Some(h) = self.views.workshop.search.hits.get(index).cloned() else { return false };
        self.views.workshop.search.added.insert(format!("{}:{}", h.result_type, h.id));
        self.views.workshop.search.pick = Some(index);
        match h.result_type.as_str() {
            "album" => self.basket_add_source(CollectionSource::Album { id: h.id, artist: None }, h.title, AddThen::Stay),
            "artist" => self.basket_add_source(CollectionSource::Artist(h.id), h.title, AddThen::Stay),
            _ => self.basket_add_paths(h.path.into_iter().collect(), h.title, h.thumbnail_path, AddThen::Stay),
        }
        true
    }

    /// Les touches de l'atelier : Ctrl B replie le volet, Ctrl F cherche dans une sélection vide.
    pub(crate) fn workshop_key(&mut self, hotkey: &karbon_ui::hotkeys::Hotkey) -> Option<bool> {
        if !matches!(self.route(), Route::Tags(_)) {
            return None;
        }
        let taken = |me: &MusicApp| crate::mapper::settings::ACTIONS.iter().any(|a| me.shortcut_hotkeys(a.0).contains(hotkey));
        if karbon_ui::hotkeys::Hotkey::parse("Mod+B").as_ref() == Some(hotkey) && !taken(self) {
            return Some(self.tags_update(TagsMsg::Rail));
        }
        let empty_basket = self.views.tags.as_ref().is_some_and(|p| p.lot == WorkshopLot::Basket && p.files.is_empty() && !p.loading);
        if karbon_ui::hotkeys::Hotkey::parse("Mod+F").as_ref() == Some(hotkey) && empty_basket && !self.library_remote() {
            let s = &mut self.views.workshop.search;
            s.focus = s.focus.wrapping_add(1).max(1);
            return Some(true);
        }
        None
    }
}
