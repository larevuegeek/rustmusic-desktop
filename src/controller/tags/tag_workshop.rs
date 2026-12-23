//! L'atelier des tags : chargement des données et réponse aux messages.

use crate::helper::plural;
use crate::models::tags::*;
use crate::mapper::tags::*;
use std::collections::HashSet;
use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::commands::tags::tag_command;

/// « 3 morceaux ».
pub fn tracks_label(n: usize) -> String {
    format!("{n} {}", plural::count(n, "workshop.track_one", "workshop.track_many"))
}

/// Les tags lus, dans l'ordre de `FIELDS`.
pub(crate) fn tag_values(tags: &tag_command::EditableTags) -> [String; 12] {
    let tags = serde_json::to_value(tags).unwrap_or_default();
    FIELDS.map(|f| match &tags[f] {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(s) => s.clone(),
        v => v.to_string(),
    })
}

/// Majuscule en tête de chaque mot.
pub(crate) fn title_case(v: &str) -> String {
    v.split(' ')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|p| p.to_uppercase().collect::<String>() + &c.as_str().to_lowercase()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl WorkshopFile {
    /// La modification disparaît si la valeur revient à l'original.
    pub(crate) fn apply(&mut self, f: usize, value: String) {
        self.edits[f] = (value != self.original[f]).then_some(value);
    }
}

impl WorkshopPage {
    /// Une étape d'annulation : l'état d'avant.
    pub(crate) fn snapshot(&mut self) {
        self.undo.push(self.files.clone());
    }

    /// Annule l'étape si rien n'a changé ; dit si quelque chose a changé.
    pub(crate) fn settle(&mut self) -> bool {
        let changed = self.undo.last().is_some_and(|before| before.iter().zip(&self.files).any(|(a, b)| a.edits != b.edits || a.pending_cover != b.pending_cover));
        if !changed {
            self.undo.pop();
        }
        changed
    }
}

impl MusicApp {
    /// L'onglet Atelier : une sélection envoyée (barre de sélection, dossier, album) entre
    /// dans la sélection, qui s'ouvre ; le bilan se relance.
    pub(crate) fn tags_open(&mut self, album: Option<String>) {
        if let Some(paths) = self.views.workshop_paths.take() {
            self.workshop_show(WorkshopLot::Basket);
            self.basket_add(paths);
        } else if let Some(album) = album {
            self.workshop_show(WorkshopLot::Basket);
            let source = crate::models::library::CollectionSource::Album { id: album, artist: None };
            self.basket_add_source(source, String::new(), crate::controller::tags::tag_basket::AddThen::Stay);
        } else if self.views.tags.is_none() {
            let lot = self.views.workshop.lot.clone();
            self.workshop_show(lot);
        }
        self.tags_audit_run();
    }

    /// Les pochettes, par paquets dans l'ordre de la liste : les premières lignes se
    /// remplissent d'abord. S'arrête si l'atelier est fermé.
    pub(crate) fn tags_load_covers(&mut self, id: u64, mut rest: Vec<String>) {
        const BATCH: usize = 48;
        if rest.is_empty() || self.workshop_page_mut(id).is_none() {
            return;
        }
        let batch: Vec<String> = rest.drain(..BATCH.min(rest.len())).collect();
        self.backend.call(
            async move { tag_command::read_workshop_covers(batch).await.unwrap_or_default() },
            move |me, covers| {
                let Some(p) = me.workshop_page_mut(id) else { return false };
                let mut changed = false;
                for (path, cover) in covers {
                    // Une pochette déjà posée (écrite entre-temps) n'est pas remplacée.
                    if let (Some(f), Some(c)) = (p.files.iter_mut().find(|f| f.path == path && f.cover.is_none()), cover) {
                        f.cover = Some(c.into());
                        changed = true;
                    }
                }
                me.tags_load_covers(id, rest);
                changed
            },
        );
    }

    /// `say` : l'avis s'efface après 2,6 s (4,5 s s'il propose « Annuler »).
    /// Clavier de la case : ↑ ↓ parcourent les propositions, Entrée prend la surlignée,
    /// Tab valide et passe à la ligne suivante, Échap abandonne.
    fn tags_cell_key(&mut self, key: karbon_ui::ui::runtime::Key) -> bool {
        use karbon_ui::ui::runtime::Key;
        let hints = self.workshop_hints();
        let pick = self.workshop_pick(hints.len());
        let Some(p) = self.views.tags.as_mut() else { return false };
        let Some((path, f)) = p.editing.clone() else { return false };
        let n = hints.len();
        match key {
            Key::Down if n > 0 => p.pick = Some(pick.map_or(0, |i| (i + 1).min(n - 1))),
            Key::Up if n > 0 => p.pick = pick.and_then(|i| i.checked_sub(1)),
            // La valeur part avec `onchange`, qui suit.
            Key::Enter => match pick.and_then(|i| hints.get(i)) {
                Some(h) => p.draft = h.value.clone(),
                None => return false,
            },
            Key::Tab => {
                if let Some(h) = pick.and_then(|i| hints.get(i)) {
                    p.draft = h.value.clone();
                }
                let lines = p.lines();
                let next = lines
                    .iter()
                    .position(|x| x.path == path)
                    .and_then(|i| lines[i + 1..].iter().find(|x| x.readable))
                    .map(|x| x.path.clone());
                self.tags_update(TagsMsg::Commit);
                if let Some(next) = next {
                    self.tags_update(TagsMsg::Edit(next, f));
                }
            }
            Key::Escape => p.editing = None,
            _ => return false,
        }
        true
    }

    /// La saisie pas encore validée (case, panneau) passe avant toute autre action :
    /// sans Entrée, elle se perdait et « Écrire » restait éteint (#83).
    pub(crate) fn tags_flush(&mut self) {
        let Some(p) = self.views.tags.as_ref() else { return };
        let cell = p.editing.is_some();
        let fields: Vec<usize> = p.drafts.keys().copied().collect();
        if cell {
            self.tags_update(TagsMsg::Commit);
        }
        for f in fields {
            self.tags_update(TagsMsg::InspectorApply(f));
        }
    }

    /// Toute la colonne : chaque case vide prend la proposition de même source et de
    /// même rang que celle surlignée.
    fn tags_fill_column(&mut self) -> bool {
        let pick = self.workshop_pick(self.workshop_hints().len()).unwrap_or(0);
        let fills = self.workshop_column_fill(pick);
        let Some(p) = self.views.tags.as_mut() else { return false };
        let Some((_, f)) = p.editing.take() else { return false };
        if fills.is_empty() {
            return true;
        }
        p.snapshot();
        for (path, value) in &fills {
            if let Some(file) = p.files.iter_mut().find(|x| x.path == *path) {
                file.apply(f, value.clone());
            }
        }
        p.settle();
        let text = format!("{} · {} · {}", t(&format!("tags.{}", FIELDS[f])), t("workshop.done_guess"), tracks_label(fills.len()));
        self.tags_say(text, true);
        true
    }

    /// Pochette en attente sur la sélection, écrite avec le reste ; les autres images restent.
    pub(crate) fn workshop_cover(&mut self, image: String) {
        let source = image.clone();
        self.backend.call(
            async move {
                crate::app::platform::runtime::spawn_blocking(move || tag_command::prepare_image(source))
                    .await
                    .unwrap_or_else(|e| Err(crate::helper::error::app_error::AppError::from(e)))
            },
            move |me, r| {
                let prepared = match r {
                    Ok(prepared) => prepared,
                    Err(err) => {
                        me.tags_say(err.full(), false);
                        return true;
                    }
                };
                let Some(p) = me.views.tags.as_mut() else { return false };
                let targets: HashSet<String> = p.targets().iter().map(|x| x.path.clone()).collect();
                p.snapshot();
                for file in p.files.iter_mut().filter(|x| targets.contains(&x.path)) {
                    file.pending_cover = Some((image.clone(), prepared.src.clone()));
                }
                if p.settle() {
                    me.tags_say(t("workshop.cover_ready"), true);
                }
                true
            },
        );
    }

    pub(crate) fn tags_say(&mut self, text: String, undoable: bool) {
        let Some(p) = self.views.tags.as_mut() else { return };
        p.next_notice += 1;
        let id = p.next_notice;
        p.notice = Some(Notice { text, undoable, id });
        let ms = if undoable { 4500 } else { 2600 };
        self.backend.call(async move { tokio::time::sleep(std::time::Duration::from_millis(ms)).await }, move |me, ()| {
            me.tags_update(TagsMsg::NoticeEnd(id))
        });
    }

    pub(crate) fn tags_update(&mut self, msg: TagsMsg) -> bool {
        use crate::controller::tags::tag_basket::AddThen;
        match msg {
            TagsMsg::AuditPick(i) => return self.tags_audit_pick(i),
            TagsMsg::AuditRefresh => {
                self.tags_audit_run();
                return true;
            }
            TagsMsg::Basket => return self.basket_open(),
            TagsMsg::Rail => {
                let folded = !self.rail_folded();
                self.views.workshop.flyout = None;
                self.set_setting(crate::controller::tags::tag_basket::RAIL_KEY, if folded { "folded" } else { "open" });
                return true;
            }
            TagsMsg::Clear => return self.basket_clear(),
            TagsMsg::PickCover => {
                if let Some(p) = self.views.tags.as_mut() {
                    p.menu = None;
                }
                self.ask(crate::models::layout::Choice::WorkshopCover);
                return true;
            }
            TagsMsg::AddToBasket => return self.basket_take_checked(),
            TagsMsg::AddAlbum(id) => {
                self.views.workshop.search.added.insert(format!("album:{id}"));
                self.basket_add_source(crate::models::library::CollectionSource::Album { id, artist: None }, String::new(), AddThen::Stay);
                return true;
            }
            TagsMsg::SearchOpen => {
                // La sélection vide a son champ ; sinon une fenêtre sous « Ajouter ».
                self.workshop_show(WorkshopLot::Basket);
                let empty = self.views.tags.as_ref().is_some_and(|p| p.files.is_empty());
                let s = &mut self.views.workshop.search;
                s.open = !empty && !s.open;
                s.focus = s.focus.wrapping_add(1).max(1);
                if !matches!(self.route(), crate::models::app::Route::Tags(_)) {
                    return self.handle(crate::models::app::Msg::Go(crate::models::app::Route::Tags(None)));
                }
                return true;
            }
            TagsMsg::SearchInput(q) => return self.basket_search(q),
            TagsMsg::SearchKey(k) => return self.basket_search_key(k),
            TagsMsg::SearchAdd(i) => return self.basket_search_add(i),
            TagsMsg::SearchClose => {
                self.views.workshop.search.open = false;
                return true;
            }
            TagsMsg::Leave => return self.workshop_discard(),
            TagsMsg::CellKey(key) => return self.tags_cell_key(key),
            TagsMsg::FillColumn => return self.tags_fill_column(),
            TagsMsg::Draft(_) | TagsMsg::Suggest(..) | TagsMsg::SuggestClose | TagsMsg::Commit | TagsMsg::InspectorDraft(..) | TagsMsg::InspectorApply(_) => {}
            TagsMsg::Undo | TagsMsg::Range(_) | TagsMsg::NoticeEnd(_) | TagsMsg::Cleaned(_) | TagsMsg::Completed(..) => {}
            _ => self.tags_flush(),
        }
        let export = self.export;
        let Some(p) = self.views.tags.as_mut() else { return false };
        match msg {
            TagsMsg::Range(range) => {
                return p.window.requested(range, export);
            }
            TagsMsg::Pick(path) => {
                if p.files.iter().any(|f| f.path == path && f.readable) {
                    p.selected = [path].into_iter().collect();
                }
            }
            TagsMsg::Toggle(path) => {
                if !p.selected.remove(&path) {
                    p.selected.insert(path);
                }
            }
            TagsMsg::ToggleAll => {
                let readable: Vec<String> = p.readable().map(|f| f.path.clone()).collect();
                if readable.iter().all(|x| p.selected.contains(x)) {
                    p.selected.clear();
                } else {
                    p.selected.extend(readable);
                }
            }
            TagsMsg::Edit(path, f) => {
                let Some(file) = p.files.iter().find(|x| x.path == path && x.readable) else { return false };
                p.draft = file.value(f).to_string();
                p.editing = Some((path, f));
                p.pick = None;
                p.suggest_off = false;
            }
            TagsMsg::Draft(v) => {
                p.draft = v;
                p.pick = None;
            }
            TagsMsg::Suggest(path, f, value) => {
                p.snapshot();
                if let Some(file) = p.files.iter_mut().find(|x| x.path == path) {
                    file.apply(f, value);
                }
                p.editing = None;
                p.settle();
            }
            TagsMsg::SuggestClose => p.suggest_off = true,
            TagsMsg::Commit => {
                let Some((path, f)) = p.editing.take() else { return false };
                let value = tidy(&p.draft);
                p.snapshot();
                if let Some(file) = p.files.iter_mut().find(|x| x.path == path) {
                    file.apply(f, value);
                }
                p.settle();
            }
            TagsMsg::Sort(f) => {
                let asc = p.sort.is_none_or(|(g, a)| g != f || !a);
                p.sort = Some((f, asc));
                p.window.reset();
                let num = [0usize, 5, 7, 8, 9].contains(&f);
                p.files.sort_by(|a, b| {
                    let o = if num {
                        a.value(f).parse::<f64>().unwrap_or(f64::MAX).total_cmp(&b.value(f).parse::<f64>().unwrap_or(f64::MAX))
                    } else {
                        a.value(f).to_lowercase().cmp(&b.value(f).to_lowercase())
                    };
                    if asc { o } else { o.reverse() }
                });
            }
            TagsMsg::Menu(m) => p.menu = if p.menu == m { None } else { m },
            TagsMsg::Column(c) => {
                if c != TITLE && !p.shown.contains(&c) {
                    p.shown.push(c);
                } else {
                    p.shown.retain(|x| *x != c);
                }
            }
            TagsMsg::ColumnAction(f, action) => {
                p.menu = None;
                if action == 3 {
                    p.shown.retain(|x| *x != f);
                    return true;
                }
                let n = p.targets().len();
                let first = p.targets().first().map(|x| x.value(f).to_string()).unwrap_or_default();
                let targets: HashSet<String> = p.targets().iter().map(|x| x.path.clone()).collect();
                p.snapshot();
                for file in p.files.iter_mut().filter(|x| targets.contains(&x.path)) {
                    let v = match action {
                        0 => first.clone(),
                        1 => title_case(file.value(f)),
                        _ => String::new(),
                    };
                    file.apply(f, v);
                }
                let text = if p.settle() {
                    let what = ["done_fill", "done_case", "done_clear"][action as usize];
                    (format!("{} · {} · {}", t(&format!("tags.{}", FIELDS[f])), t(&format!("workshop.{what}")), tracks_label(n)), true)
                } else {
                    (t("workshop.nothing_changed"), false)
                };
                self.tags_say(text.0, text.1);
            }
            TagsMsg::OnlyIssues => {
                p.only_issues = !p.only_issues;
                p.window.reset();
            }
            TagsMsg::Panel => p.panel = !p.panel,
            TagsMsg::Undo => {
                let Some(mut before) = p.undo.pop() else { return false };
                // La pochette lue sur le disque n'est pas une modification : celles arrivées
                // depuis l'instantané restent.
                for f in &mut before {
                    if let Some(now) = p.files.iter().find(|n| n.path == f.path) {
                        f.cover = now.cover.clone();
                    }
                }
                p.files = before;
                p.editing = None;
                self.tags_say(t("workshop.undone"), false);
            }
            TagsMsg::RevertAll => {
                p.snapshot();
                for f in &mut p.files {
                    f.edits = Default::default();
                }
                p.settle();
                self.tags_say(t("workshop.all_reverted"), true);
            }
            TagsMsg::InspectorDraft(f, v) => {
                p.drafts.insert(f, v);
            }
            TagsMsg::InspectorApply(f) => {
                let Some(raw) = p.drafts.remove(&f) else { return false };
                let value = tidy(&raw);
                return self.tags_set_on_selected(f, value);
            }
            TagsMsg::Genre(g) => return self.tags_set_on_selected(GENRE, g),
            TagsMsg::Revert(f) => {
                let targets: HashSet<String> = p.targets().iter().map(|x| x.path.clone()).collect();
                p.snapshot();
                for file in p.files.iter_mut().filter(|x| targets.contains(&x.path)) {
                    file.edits[f] = None;
                }
                p.settle();
            }
            TagsMsg::Number => {
                p.menu = None;
                let targets: Vec<String> = p.targets().iter().map(|x| x.path.clone()).collect();
                p.snapshot();
                for (i, path) in targets.iter().enumerate() {
                    if let Some(file) = p.files.iter_mut().find(|x| x.path == *path) {
                        file.apply(TRACK_NUMBER, (i + 1).to_string());
                    }
                }
                let text = if p.settle() { (t("workshop.numbered").replace("{n}", &targets.len().to_string()), true) } else { (t("workshop.already_numbered"), false) };
                self.tags_say(text.0, text.1);
            }
            TagsMsg::FillAlbumArtist => return self.tags_fill_album_artist(),
            TagsMsg::PickCover => {}
            TagsMsg::Write => return self.tags_write(),
            TagsMsg::AuditPick(_) | TagsMsg::AuditRefresh | TagsMsg::CellKey(_) | TagsMsg::FillColumn | TagsMsg::Leave => {}
            TagsMsg::Basket | TagsMsg::Rail | TagsMsg::Clear | TagsMsg::AddToBasket | TagsMsg::AddAlbum(_) => {}
            TagsMsg::SearchOpen | TagsMsg::SearchInput(_) | TagsMsg::SearchKey(_) | TagsMsg::SearchAdd(_) | TagsMsg::SearchClose => {}
            TagsMsg::KeepEditing => {
                p.confirm_leave = false;
                self.views.workshop.pending = None;
            }
            TagsMsg::Cleaned(n) => {
                if n > 0 {
                    self.tags_say(t("workshop.cleaned").replace("{n}", &n.to_string()), true);
                }
                return true;
            }
            TagsMsg::Completed(v, n) => {
                if v > 0 {
                    let files = crate::mapper::tags::plural(n, "workshop.file_one", "workshop.file_many");
                    self.tags_say(t("workshop.completed").replace("{v}", &v.to_string()).replace("{n}", &files), true);
                }
                return true;
            }
            TagsMsg::NoticeEnd(id) => {
                if p.notice.as_ref().is_some_and(|n| n.id == id) {
                    p.notice = None;
                } else {
                    return false;
                }
            }
        }
        true
    }

    /// La même valeur sur toute la sélection.
    pub(crate) fn tags_set_on_selected(&mut self, f: usize, value: String) -> bool {
        let Some(p) = self.views.tags.as_mut() else { return false };
        let targets: HashSet<String> = p.targets().iter().map(|x| x.path.clone()).collect();
        let n = targets.len();
        p.snapshot();
        for file in p.files.iter_mut().filter(|x| targets.contains(&x.path)) {
            file.apply(f, value.clone());
        }
        if p.settle() && n > 1 {
            self.tags_say(format!("{} · {}", t(&format!("tags.{}", FIELDS[f])), tracks_label(n)), true);
        }
        true
    }

    /// Artiste de l'album vide : l'artiste le plus fréquent, sans ses invités.
    pub(crate) fn tags_fill_album_artist(&mut self) -> bool {
        let Some(p) = self.views.tags.as_mut() else { return false };
        let mut counts: Vec<(String, usize)> = Vec::new();
        for f in p.readable() {
            let v = f.value(ARTIST);
            let main = [" feat. ", " feat ", " ft. ", " ft ", " featuring "]
                .iter()
                .filter_map(|s| v.to_lowercase().find(s))
                .min()
                .map_or(v, |i| &v[..i])
                .trim()
                .to_string();
            if main.is_empty() {
                continue;
            }
            match counts.iter_mut().find(|(a, _)| *a == main) {
                Some((_, n)) => *n += 1,
                None => counts.push((main, 1)),
            }
        }
        counts.sort_by(|a, b| b.1.cmp(&a.1));
        let Some((best, _)) = counts.into_iter().next() else { return false };
        p.snapshot();
        let mut n = 0;
        for f in p.files.iter_mut().filter(|f| f.readable && f.value(ALBUM_ARTIST).trim().is_empty()) {
            f.apply(ALBUM_ARTIST, best.clone());
            n += 1;
        }
        p.settle();
        self.tags_say(t("workshop.album_artist_filled").replace("{v}", &best).replace("{n}", &tracks_label(n)), true);
        true
    }

    /// `write` : chaque fichier porte ses modifications ; le lot part en tâche de fond.
    pub(crate) fn tags_write(&mut self) -> bool {
        let Some(p) = self.views.tags.as_mut() else { return false };
        if p.launching {
            return false;
        }
        let items: Vec<serde_json::Value> = p
            .readable()
            .filter(|f| f.dirty())
            .map(|f| {
                let mut edit: serde_json::Map<String, serde_json::Value> =
                    FIELDS.iter().enumerate().filter_map(|(i, k)| f.edits[i].clone().map(|v| (k.to_string(), serde_json::Value::String(v)))).collect();
                if let Some((path, _)) = &f.pending_cover {
                    edit.insert("cover".into(), serde_json::json!({ "path": path, "picture_type": 3 }));
                }
                serde_json::json!({ "path": f.path, "edit": edit })
            })
            .collect();
        let Ok(items) = serde_json::from_value::<Vec<tag_command::TagEditItem>>(serde_json::Value::Array(items)) else { return false };
        if items.is_empty() {
            return false;
        }
        let written_items: HashSet<String> = items.iter().map(|i| i.path.clone()).collect();
        let id = p.id;
        p.launching = true;
        p.error = None;
        let app = self.backend.app.clone();
        self.backend.call(async move { tag_command::write_tags_each(app.clone(), app.state(), items).await }, move |me, r| {
            let Some(p) = me.workshop_page_mut(id) else { return false };
            p.launching = false;
            match r {
                Ok(job) => {
                    me.batch_begin(job, t("batch.writing_tags"));
                    let Some(p) = me.workshop_page_mut(id) else { return true };
                    // Ce qui est écrit ne se défait plus ici.
                    p.undo.clear();
                    for f in p.files.iter_mut().filter(|f| written_items.contains(&f.path)) {
                        if let Some((_, src)) = f.pending_cover.take() {
                            f.cover = Some(src.into());
                        }
                        for (i, e) in f.edits.iter_mut().enumerate() {
                            if let Some(v) = e.take() {
                                f.original[i] = v;
                            }
                        }
                    }
                }
                Err(e) => p.error = Some(e.full()),
            }
            true
        });
        true
    }
}
