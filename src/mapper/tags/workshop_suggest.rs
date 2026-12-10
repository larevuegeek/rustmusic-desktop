//! Atelier : les propositions tirées du chemin sous la case en cours d'édition.

use crate::app::music_app::MusicApp;
use crate::controller::tags::tracks_label;
use crate::core::tag_guess::guess::{read, Hint, Origin};
use crate::mapper::tags::FIELDS;
use crate::models::app::Msg;
use crate::models::tags::*;
use karbon_ui::intl::{t, t_with};

/// Une proposition repérée par sa source et son rang dans cette source : « de la même
/// façon » pour un autre fichier.
fn way(hints: &[Hint], i: usize) -> Option<(Origin, usize)> {
    let h = hints.get(i)?;
    Some((h.origin, hints[..i].iter().filter(|x| x.origin == h.origin).count()))
}

fn by_way(hints: &[Hint], (origin, rank): (Origin, usize)) -> Option<&Hint> {
    hints.iter().filter(|x| x.origin == origin).nth(rank)
}

/// Les sources, dans l'ordre où elles paraissent.
fn origins(hints: &[Hint]) -> Vec<Origin> {
    let mut out: Vec<Origin> = Vec::new();
    for h in hints {
        if !out.contains(&h.origin) {
            out.push(h.origin);
        }
    }
    out
}

fn origin_key(o: Origin) -> &'static str {
    match o {
        Origin::File => "from_file",
        Origin::Folder => "from_folder",
        Origin::Parent => "from_parent",
    }
}

impl MusicApp {
    pub(crate) fn library_roots(&self) -> Vec<&str> {
        self.data.library_dirs.iter().map(|d| d.path.as_str()).collect()
    }

    fn hints_of(&self, path: &str, f: usize) -> Vec<Hint> {
        if path.contains("://") {
            return Vec::new();
        }
        read(path, &self.library_roots()).field(FIELDS[f]).to_vec()
    }

    /// Les propositions de la case en cours d'édition, filtrées par la saisie ; seulement
    /// pour une case vide.
    pub(crate) fn workshop_hints(&self) -> Vec<Hint> {
        let Some(p) = self.views.tags.as_ref().filter(|p| !p.suggest_off) else { return Vec::new() };
        let Some((path, f)) = p.editing.as_ref() else { return Vec::new() };
        let Some(file) = p.files.iter().find(|x| x.path == *path) else { return Vec::new() };
        if !file.value(*f).trim().is_empty() {
            return Vec::new();
        }
        let typed = p.draft.trim().to_lowercase();
        let mut hints: Vec<Hint> = self.hints_of(path, *f).into_iter().filter(|h| typed.is_empty() || h.value.to_lowercase().contains(&typed)).collect();
        // Groupées par source, dans l'ordre où chacune paraît : les flèches suivent l'affichage.
        let order = origins(&hints);
        hints.sort_by_key(|h| order.iter().position(|o| *o == h.origin));
        hints
    }

    /// Les fichiers à la case vide dans la colonne, remplis comme la proposition `i`.
    pub(crate) fn workshop_column_fill(&self, i: usize) -> Vec<(String, String)> {
        let Some(p) = self.views.tags.as_ref() else { return Vec::new() };
        let Some((path, f)) = p.editing.as_ref() else { return Vec::new() };
        // Le rang se compte sur toutes les propositions du fichier, pas sur la liste filtrée.
        let Some(chosen) = self.workshop_hints().get(i).map(|h| h.value.clone()) else { return Vec::new() };
        let all = self.hints_of(path, *f);
        let Some(w) = all.iter().position(|h| h.value == chosen).and_then(|i| way(&all, i)) else { return Vec::new() };
        p.readable()
            .filter(|x| x.value(*f).trim().is_empty())
            .filter_map(|x| by_way(&self.hints_of(&x.path, *f), w).map(|h| (x.path.clone(), h.value.clone())))
            .collect()
    }

    /// La proposition surlignée : la première tant que la case est vide, aucune dès que
    /// l'on tape (Entrée garde alors la saisie).
    pub(crate) fn workshop_pick(&self, n: usize) -> Option<usize> {
        let p = self.views.tags.as_ref()?;
        let pick = p.pick.or(p.draft.trim().is_empty().then_some(0))?;
        (n > 0).then(|| pick.min(n - 1))
    }

    pub fn workshop_suggest_view(&self) -> Option<SuggestView> {
        let hints = self.workshop_hints();
        if hints.is_empty() {
            return None;
        }
        let p = self.views.tags.as_ref()?;
        let (path, f) = p.editing.clone()?;
        let pick = self.workshop_pick(hints.len());
        let mut groups: Vec<SuggestGroup> = Vec::new();
        for origin in origins(&hints) {
            let items: Vec<SuggestItem> = hints
                .iter()
                .enumerate()
                .filter(|(_, h)| h.origin == origin)
                .map(|(index, h)| SuggestItem {
                    msg: Msg::Tags(TagsMsg::Suggest(path.clone(), f, h.value.clone())),
                    value: h.value.clone(),
                    // Le groupe « Du nom du fichier » le dit déjà.
                    from: if origin == Origin::File { String::new() } else { h.from.clone() },
                    on: Some(index) == pick,
                })
                .collect();
            if !items.is_empty() {
                groups.push(SuggestGroup { label: t(&format!("workshop.{}", origin_key(origin))), items });
            }
        }
        let n = self.workshop_column_fill(pick.unwrap_or(0)).len();
        let fill = (n > 1).then(|| {
            t_with("workshop.fill_column", &[("field", &t(&format!("tags.{}", FIELDS[f]))), ("tracks", &tracks_label(n))])
        });
        Some(SuggestView { groups, fill })
    }
}
