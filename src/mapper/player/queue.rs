use karbon_ui::intl::{self, t, t_count};

use crate::app::music_app::MusicApp;
use crate::entity::queue::queue_track::QueueTrack;
use crate::models::app::{Menu, Status};
use crate::models::player::{QueueNowPlayingView, QueuePanelView, QueuePast, QueuePastView, QueueRowView};
use crate::query::queue::queue_state_row::QueueStateRow;
use crate::models::shared::ListWindow;

/// File mélangée, la piste `keep` (s'il y en a une) en tête. Positions renumérotées.
pub fn shuffled(tracks: &[QueueTrack], keep: Option<usize>) -> Vec<QueueTrack> {
    let first = keep.and_then(|i| tracks.get(i)).cloned();
    let others: Vec<QueueTrack> = tracks.iter().enumerate().filter(|(i, _)| Some(*i) != keep).map(|(_, t)| t.clone()).collect();
    let mut list: Vec<QueueTrack> = first.into_iter().collect();
    list.extend(crate::helper::random::random_sample(&others, others.len()));
    renumbered(list)
}

/// L'ordre d'avant l'aléatoire, pour les pistes encore dans la file ; celles ajoutées
/// depuis suivent, dans l'ordre où elles sont.
pub fn unshuffled(original: &[QueueTrack], current: &[QueueTrack]) -> Vec<QueueTrack> {
    let kept = original.iter().filter(|o| current.iter().any(|c| c.queue_id == o.queue_id));
    let added = current.iter().filter(|c| !original.iter().any(|o| o.queue_id == c.queue_id));
    renumbered(kept.chain(added).cloned().collect())
}

fn renumbered(mut tracks: Vec<QueueTrack>) -> Vec<QueueTrack> {
    for (i, t) in tracks.iter_mut().enumerate() {
        t.position = i as i32;
    }
    tracks
}

/// Rang du morceau qui suivra le courant (`current`, sur `len`) à sa fin, selon la répétition.
pub fn following_index(current: i32, len: usize, repeat_mode: &str) -> Option<usize> {
    let current = usize::try_from(current).ok().filter(|c| *c < len)?;
    match repeat_mode {
        "one" => Some(current),
        "all" if current + 1 >= len => Some(0),
        _ => Some(current + 1).filter(|i| *i < len),
    }
}

/// Rang du premier titre après le morceau en cours.
pub(crate) fn next_index(queue: &QueueStateRow) -> usize {
    usize::try_from(queue.current_index + 1).unwrap_or(0)
}

/// Les titres à venir bâtis (`window`), avec leur rang dans la file.
pub fn upcoming<'a>(queue: &'a QueueStateRow, window: &ListWindow) -> Vec<(usize, &'a QueueTrack)> {
    let range = window.range(upcoming_total(queue));
    queue.tracks.iter().enumerate().skip(next_index(queue) + range.start).take(range.len()).collect()
}

pub fn upcoming_total(queue: &QueueStateRow) -> usize {
    queue.tracks.len().saturating_sub(next_index(queue))
}

/// Titres avant le morceau en cours ; aucun sans morceau en cours.
pub fn past_total(queue: &QueueStateRow) -> usize {
    usize::try_from(queue.current_index).ok().filter(|i| *i < queue.tracks.len()).unwrap_or(0)
}

/// La section « Précédents », bâtie seulement dépliée ; `row` fait la ligne d'un titre.
pub fn past_view<R>(
    queue: &QueueStateRow,
    past: &QueuePast,
    label: impl Fn(usize) -> String,
    row: impl Fn(usize, &QueueTrack) -> R,
) -> QueuePastView<R> {
    let total = past_total(queue);
    let open = past.open && total > 0;
    let range = if open { past.window.range(total) } else { 0..0 };
    QueuePastView {
        label: (total > 0).then(|| label(total)),
        open,
        follow: open && !past.moved,
        view: past.window.view,
        rows: range.clone().map(|i| row(i, &queue.tracks[i])).collect(),
        total,
        shown_from: range.start,
    }
}

fn tracks_label(n: usize) -> String {
    t_count(n as i64, "queue_panel.upcoming_one", "queue_panel.upcoming_n")
}

/// Une ligne du volet ; `current` est le rang du morceau en cours, −1 sans morceau.
fn row_view(index: usize, current: i32, track: &QueueTrack) -> QueueRowView {
    let rank = index as i32 - current;
    QueueRowView {
        index,
        rank: if rank < 0 { format!("\u{2212}{}", -rank) } else { rank.to_string() },
        queue_id: track.queue_id.clone(),
        title: track.title.clone(),
        artist: artist(track),
        cover: track.cover.clone(),
        duration: duration(track),
    }
}

fn artist(track: &QueueTrack) -> String {
    track.artist.clone().unwrap_or_else(|| t("common.unknown_artist"))
}

fn duration(track: &QueueTrack) -> String {
    intl::clock_padded(track.duration.unwrap_or(0.))
}

/// La carte du morceau en cours (volet de la file, paroles).
pub fn now_playing(track: &QueueTrack) -> QueueNowPlayingView {
    QueueNowPlayingView {
        title: track.title.clone(),
        artist: artist(track),
        cover: track.cover.clone(),
        duration: duration(track),
    }
}

/// « 8 morceaux · 29 min » : ce qui reste à écouter, morceau en cours compris (#96).
fn count_label(queue: &QueueStateRow, position: f64) -> String {
    let from = usize::try_from(queue.current_index).ok().filter(|i| *i < queue.tracks.len());
    let left = &queue.tracks[from.unwrap_or(0)..];
    let count = t_count(left.len() as i64, "queue_panel.tracks_one", "queue_panel.tracks_n");
    let total: f64 = left.iter().filter_map(|t| t.duration).sum();
    let heard = if from.is_some() { position.clamp(0., left[0].duration.unwrap_or(0.)) } else { 0. };
    let seconds = total - heard;
    if seconds > 0. { format!("{count} · {}", intl::duration(seconds)) } else { count }
}

/// Le volet de la file : `current` est le morceau en cours, `position` l'endroit où il en est,
/// `window` les titres à venir bâtis, `past` la section des précédents.
pub fn panel(
    queue: &QueueStateRow,
    current: Option<&QueueTrack>,
    status: Status,
    position: f64,
    window: &ListWindow,
    past: &QueuePast,
) -> QueuePanelView {
    let playing = status == Status::Playing;
    let at = queue.current_index;
    let total = upcoming_total(queue);
    QueuePanelView {
        playing,
        paused: status == Status::Paused,
        count: count_label(queue, position),
        has_tracks: !queue.tracks.is_empty(),
        past: past_view(queue, past, tracks_label, |i, track| row_view(i, at, track)),
        now_playing: current.map(now_playing),
        upcoming_count: (total > 0).then(|| tracks_label(total)),
        total,
        shown_from: window.range(total).start,
        upcoming: upcoming(queue, window)
            .into_iter()
            .map(|(index, track)| row_view(index, at, track))
            .collect(),
    }
}

impl MusicApp {
    /// Le volet de la file, quand il est ouvert.
    pub fn queue_panel(&self) -> Option<QueuePanelView> {
        self.open(Menu::File).then(|| {
            let player = &self.data.player;
            let v = &self.views;
            panel(&self.data.queue, self.data.current_track(), player.status, player.position, &v.queue_window, &v.queue_past)
        })
    }

    /// La carte du morceau en cours.
    pub fn now_playing_card(&self) -> Option<QueueNowPlayingView> {
        self.data.current_track().map(now_playing)
    }

    /// Les titres à venir montrés, avec leur rang dans la file.
    pub fn queue_upcoming(&self) -> Vec<(usize, &QueueTrack)> {
        upcoming(&self.data.queue, &self.views.queue_window)
    }
}

#[cfg(test)]
mod tests;
