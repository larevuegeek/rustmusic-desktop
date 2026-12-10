//! « Compléter ce morceau » : ce qu'affiche la popin, et ce qu'elle écrira.

use crate::app::music_app::MusicApp;
use crate::controller::tags::tracks_label;
use crate::mapper::tags::FIELDS;
use crate::models::app::Msg;
use crate::models::layout::{Popin, PopinBody};
use crate::models::tags::*;
use karbon_ui::intl::{t, t_with};

/// Les champs remplis d'un fichier, à écrire : rien de ce qui est déjà tagué chez les
/// autres fichiers du dossier n'est remplacé.
fn file_edit(s: &FixState, i: usize) -> serde_json::Map<String, serde_json::Value> {
    let mut edit = serde_json::Map::new();
    let Some(f) = s.files.get(i).filter(|f| f.readable) else { return edit };
    let mut set = |field: usize, value: &str, only_empty: bool| {
        let value = value.trim();
        let current = f.tags[field].trim();
        if !value.is_empty() && value != current && (!only_empty || current.is_empty()) {
            edit.insert(FIELDS[field].to_string(), serde_json::Value::String(value.to_string()));
        }
    };
    let artist = f.artist.clone().unwrap_or_else(|| s.values[1].clone());
    if i == 0 {
        for (k, field) in FIX_FIELDS.iter().enumerate() {
            set(*field, if k == 1 { &artist } else { &s.values[k] }, false);
        }
    } else {
        set(FIX_FIELDS[1], &artist, true);
        set(FIX_FIELDS[2], &s.values[2], true);
        set(FIX_FIELDS[3], &s.values[3], true);
        set(FIX_FIELDS[0], &f.title, true);
        set(FIX_FIELDS[4], &f.track, true);
    }
    if let Some(c) = s.cover.as_ref().filter(|_| !f.has_cover) {
        edit.insert("cover".into(), serde_json::json!({ "path": c.path, "picture_type": 3 }));
    }
    edit
}

/// Les fichiers à écrire (`TagEditItem`) : le morceau, et les autres cochés.
pub fn fix_items(s: &FixState) -> Vec<serde_json::Value> {
    (0..s.files.len())
        .filter(|i| *i == 0 || (s.siblings && s.files[*i].on))
        .filter_map(|i| {
            let edit = file_edit(s, i);
            (!edit.is_empty()).then(|| serde_json::json!({ "path": s.files[i].path, "edit": edit }))
        })
        .collect()
}

/// Les parts d'un nom, colorées là où paraît une valeur de la fiche.
pub(crate) fn pieces(segment: &str, marks: &[(String, &'static str)]) -> Vec<PathPiece> {
    let lower = segment.to_ascii_lowercase();
    let mut spans: Vec<(usize, usize, &'static str)> = Vec::new();
    for (value, kind) in marks {
        let v = value.trim().to_ascii_lowercase();
        if v.is_empty() {
            continue;
        }
        let Some(at) = lower.find(&v) else { continue };
        let end = at + v.len();
        if segment.is_char_boundary(at) && segment.is_char_boundary(end) && !spans.iter().any(|(a, b, _)| at < *b && end > *a) {
            spans.push((at, end, kind));
        }
    }
    spans.sort();
    let mut out = Vec::new();
    let mut at = 0;
    for (a, b, kind) in spans {
        if a > at {
            out.push(PathPiece { text: segment[at..a].to_string(), kind: "" });
        }
        out.push(PathPiece { text: segment[a..b].to_string(), kind });
        at = b;
    }
    if at < segment.len() {
        out.push(PathPiece { text: segment[at..].to_string(), kind: "" });
    }
    out
}

/// Le numéro en tête du nom de fichier (« 03 », « 03- »), s'il vaut `track`.
fn leading_number(name: &str, track: &str) -> Option<String> {
    let digits: String = name.chars().take_while(char::is_ascii_digit).collect();
    let n: u32 = track.trim().parse().ok()?;
    (!digits.is_empty() && digits.parse::<u32>().ok() == Some(n)).then_some(digits)
}

fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_string()
}

impl Popin {
    pub fn fix(&self) -> Option<&FixState> {
        match &self.body {
            PopinBody::Fix(s) => Some(s),
            _ => None,
        }
    }
}

impl MusicApp {
    /// Le morceau du lecteur n'a pas de titre, d'artiste ou d'album dans ses tags.
    pub fn player_needs_tags(&self) -> bool {
        let Some(path) = self.data.player.path.as_deref() else { return false };
        let Some(audio) = self.data.player.audio.as_ref() else { return false };
        let empty = |v: &Option<String>| v.as_deref().is_none_or(|x| x.trim().is_empty());
        !path.contains("://") && !self.library_remote() && (empty(&audio.tags.title) || empty(&audio.tags.artist) || empty(&audio.tags.album))
    }

    fn fix_source_label(s: &FixState, k: usize) -> String {
        match s.sources[k] {
            "online" => s.picked.as_ref().map(|p| p.source.clone()).unwrap_or_default(),
            "" => String::new(),
            key => t(&format!("fix.src_{key}")),
        }
    }

    pub fn fix_view(&self, s: &FixState) -> FixView {
        let labels = ["title", "artist", "album", "year", "track_number"];
        let fields = (0..5)
            .map(|k| FixField { index: k, label: t(&format!("tags.{}", labels[k])), value: s.values[k].clone(), source: Self::fix_source_label(s, k), online: s.sources[k] == "online" })
            .collect();

        // Le chemin : dossier parent, dossier, fichier.
        let segments: Vec<&str> = s.path.split(['\\', '/']).filter(|x| !x.is_empty()).collect();
        let from = segments.len().saturating_sub(3);
        let mut path = Vec::new();
        if from > 0 {
            path.push(PathPiece { text: "…".into(), kind: "sep" });
        }
        for (i, seg) in segments[from..].iter().enumerate() {
            if i > 0 || from > 0 {
                path.push(PathPiece { text: " / ".into(), kind: "sep" });
            }
            let is_file = i + from == segments.len() - 1;
            let mut marks = vec![(s.values[1].clone(), "artist"), (s.values[2].clone(), "album"), (s.values[3].clone(), "year")];
            if is_file {
                let stem = seg.rsplit_once('.').map(|(a, _)| a).unwrap_or(seg);
                marks.insert(0, (s.values[0].clone(), "title"));
                if let Some(n) = leading_number(stem, &s.values[4]) {
                    marks.insert(0, (n, "track"));
                }
            }
            path.extend(pieces(seg, &marks));
        }

        let rows: Vec<FixRow> = s
            .files
            .iter()
            .enumerate()
            .skip(1)
            .map(|(i, f)| FixRow {
                index: i,
                number: if f.tags[0].trim().is_empty() { f.track.clone() } else { f.tags[0].clone() },
                title: if f.tags[1].trim().is_empty() { f.title.clone() } else { f.tags[1].clone() },
                file: file_name(&f.path),
                on: f.on && f.readable,
                done: file_edit(s, i).is_empty(),
            })
            .collect();
        let todo = rows.iter().filter(|r| !r.done).count();
        let siblings_label = (todo > 0).then(|| t_with("fix.siblings", &[("n", &todo.to_string())]));

        let files = if s.siblings { s.files.len() } else { 1 };
        let hits = s
            .hits
            .iter()
            .map(|h| {
                let ok = h.track_count as usize == files;
                FixHit {
                    title: h.title.clone(),
                    meta: [Some(h.artist.clone()), h.detail.clone()].into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "),
                    count: t_with("fix.titles", &[("n", &h.track_count.to_string())]),
                    fits: if ok { t("fix.fits") } else { t_with("fix.your_files", &[("n", &files.to_string())]) },
                    ok,
                    thumb: s.thumbs.get(&h.id).cloned(),
                    busy: s.matching.as_deref() == Some(h.id.as_str()),
                    msg: Msg::Fix(FixMsg::Pick(h.id.clone())),
                }
            })
            .collect();

        let strip = s.picked.as_ref().map(|p| {
            let what = if s.cover.is_some() { "fix.picked_cover" } else { "fix.picked" };
            let head = if p.meta.is_empty() { p.title.clone() } else { format!("{} · {}", p.title, p.meta) };
            (head, t_with(what, &[("n", &p.titles.to_string()), ("source", &p.source)]))
        });

        let n = fix_items(s).len();
        FixView {
            path,
            fields,
            rows,
            siblings_label,
            siblings_hint: t("fix.siblings_hint"),
            hits,
            strip,
            write_label: if n > 1 { t_with("fix.write", &[("files", &tracks_label(n))]) } else { t("fix.write_one") },
            can_write: n > 0 && !s.writing,
        }
    }
}
