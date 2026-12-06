//! L'écran de mise à jour du démarrage et les séparateurs de genres, aussi montrés dans
//! Réglages › Stockage.

use karbon_ui::intl::{self, t, t_with};

use crate::app::music_app::MusicApp;
use crate::helper::library::genre_split::{split_genres_with, ALLOWED};
use crate::models::app::Msg;
use crate::models::maintenance::*;
use crate::models::settings::Pill;

/// Exemples montrés en liste sous le premier ; les autres sont comptés.
const EXAMPLES: usize = 5;

fn delimiter_name(c: char) -> &'static str {
    match c {
        ';' => "genre_split.semicolon",
        '/' => "genre_split.slash",
        ',' => "genre_split.comma",
        _ => "genre_split.bar",
    }
}

/// Une pastille par séparateur permis, cochée s'il est choisi.
pub(crate) fn delimiter_pills(chosen: &str, disabled: bool, msg: impl Fn(char) -> Msg) -> Vec<Pill> {
    ALLOWED
        .chars()
        .map(|c| Pill { label: format!("{c}  {}", t(delimiter_name(c))), checked: chosen.contains(c), disabled, title: None, msg: msg(c) })
        .collect()
}

fn tracks_label(n: i64) -> String {
    format!("{} {}", intl::number(n), t(if n == 1 { "library_head.tracks_one" } else { "library_head.tracks_n" }))
}

fn push_text(out: &mut Vec<TagSegment>, text: &str) {
    let text = text.trim_matches(' ');
    if !text.is_empty() {
        out.push(TagSegment { text: text.to_string(), delimiter: false, cut: false });
    }
}

/// Le tag en texte et séparateurs (espaces autour retirés), chacun marqué s'il coupe.
pub(crate) fn tag_segments(raw: &str, chosen: &str) -> Vec<TagSegment> {
    let mut out = Vec::new();
    let mut text = String::new();
    for c in raw.chars() {
        if ALLOWED.contains(c) {
            push_text(&mut out, &text);
            text.clear();
            out.push(TagSegment { text: c.to_string(), delimiter: true, cut: chosen.contains(c) });
        } else {
            text.push(c);
        }
    }
    push_text(&mut out, &text);
    out
}

fn example(raw: &str, tracks: i64, chosen: &str) -> GenreExample {
    let parts = split_genres_with(raw, chosen);
    GenreExample { segments: tag_segments(raw, chosen), split: parts.len() > 1, parts, tracks: tracks_label(tracks) }
}

impl MusicApp {
    pub(crate) fn genre_question_view(&self) -> Option<GenreQuestionView> {
        let Some(MaintenanceState::GenreQuestion(q)) = self.maintenance.as_ref() else { return None };
        let chosen = q.delimiters.as_str();
        let hero = q.combined.first().map(|(raw, n)| example(raw, *n, chosen));
        let examples = q.combined.iter().skip(1).take(EXAMPLES).map(|(raw, n)| example(raw, *n, chosen)).collect();
        let rest = q.combined.len().saturating_sub(EXAMPLES + 1);
        // Bilan du choix courant : tags découpés, pistes concernées.
        let (tags, tracks) = q
            .combined
            .iter()
            .filter(|(raw, _)| split_genres_with(raw, chosen).len() > 1)
            .fold((0i64, 0i64), |(tags, tracks), (_, n)| (tags + 1, tracks + n));
        let total = intl::number(q.combined.len() as i64);
        let summary = match tags {
            0 => t("genre_split.summary_none"),
            1 => t_with("genre_split.summary_one", &[("total", &total), ("tracks", &tracks_label(tracks))]),
            _ => t_with("genre_split.summary", &[("tags", &intl::number(tags)), ("total", &total), ("tracks", &tracks_label(tracks))]),
        };
        Some(GenreQuestionView {
            pills: delimiter_pills(chosen, false, |c| Msg::Maintenance(MaintenanceMsg::Delimiter(c))),
            hero,
            examples,
            more: (rest > 0).then(|| t_with("genre_split.more", &[("n", &intl::number(rest as i64))])),
            summary,
            can_split: !chosen.is_empty(),
        })
    }

    /// Libellé du travail en cours, s'il y en a un.
    pub(crate) fn maintenance_working(&self) -> Option<String> {
        match self.maintenance.as_ref() {
            Some(MaintenanceState::Working(key)) => Some(t(key)),
            _ => None,
        }
    }
}
