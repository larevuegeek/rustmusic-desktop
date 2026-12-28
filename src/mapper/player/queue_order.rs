//! Réordonner la file : seuls les titres à venir bougent, celui en cours reste à son rang.

use std::hash::{DefaultHasher, Hash, Hasher};

use karbon_ui::ui::prelude::ElementId;

use crate::app::music_app::MusicApp;
use crate::mapper::player::queue::{next_index, upcoming_total};
use crate::models::player::{QueueMenuView, QueueShift};
use crate::query::queue::queue_state_row::QueueStateRow;

/// Groupe du glisser-déposer des titres de la file.
pub const DRAG_QUEUE: u64 = 0x51_01;

/// Clé d'une ligne pour le glisser : elle suit le titre, pas son rang, qui change quand la
/// lecture avance.
pub fn drag_key(queue_id: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    queue_id.hash(&mut hasher);
    hasher.finish()
}

/// Identifiant d'élément de la ligne, le même pour son double hors de la fenêtre bâtie.
pub fn row_id(queue_id: &str) -> ElementId {
    ElementId::named(&format!("queue.row.{queue_id}"))
}

/// Rang d'un titre à venir ; `None` pour le titre en cours et les précédents.
fn upcoming_index(queue: &QueueStateRow, is: impl Fn(&str) -> bool) -> Option<usize> {
    let first = next_index(queue);
    queue.tracks.iter().skip(first).position(|t| is(&t.queue_id)).map(|i| first + i)
}

/// Rangs de départ et d'arrivée d'un dépôt avant ou après la ligne `target`.
pub fn dropped(queue: &QueueStateRow, source: u64, target: u64, after: bool) -> Option<(usize, usize)> {
    let from = upcoming_index(queue, |id| drag_key(id) == source)?;
    let onto = queue.tracks.iter().position(|t| drag_key(&t.queue_id) == target)?;
    // La lecture a pu avancer pendant le geste : jamais avant le titre qui suit.
    let slot = (onto + usize::from(after)).max(next_index(queue));
    let to = if slot > from { slot - 1 } else { slot };
    (to != from).then_some((from, to))
}

/// Rangs de départ et d'arrivée d'une action du menu.
pub fn shifted(queue: &QueueStateRow, queue_id: &str, shift: QueueShift) -> Option<(usize, usize)> {
    let from = upcoming_index(queue, |id| id == queue_id)?;
    let first = next_index(queue);
    let to = match shift {
        QueueShift::Next => first,
        QueueShift::Up => from.saturating_sub(1).max(first),
        QueueShift::Down => (from + 1).min(queue.tracks.len() - 1),
    };
    (to != from).then_some((from, to))
}

/// Déplace un titre du rang `from` au rang `to`.
pub fn move_track(queue: &mut QueueStateRow, from: usize, to: usize) {
    let track = queue.tracks.remove(from);
    queue.tracks.insert(to, track);
}

impl MusicApp {
    /// Le menu ouvert, tant que son titre est encore à venir.
    pub fn queue_menu_view(&self) -> Option<QueueMenuView> {
        let menu = self.views.queue_menu.as_ref()?;
        let queue = &self.data.queue;
        let at = upcoming_index(queue, |id| id == menu.queue_id)?;
        Some(QueueMenuView {
            at: menu.at.clone(),
            title: queue.tracks[at].title.clone(),
            can_rise: at > next_index(queue),
            can_sink: at + 1 < queue.tracks.len(),
        })
    }

    /// Le titre saisi, quand le défilement l'a sorti des lignes bâties : le moteur abandonne
    /// un glisser dont la source a disparu.
    pub fn queue_grab_outside(&self) -> Option<&str> {
        let grab = self.views.queue_grab.as_deref()?;
        let queue = &self.data.queue;
        let slot = upcoming_index(queue, |id| id == grab)? - next_index(queue);
        (!self.views.queue_window.range(upcoming_total(queue)).contains(&slot)).then_some(grab)
    }
}

#[cfg(test)]
mod tests;
