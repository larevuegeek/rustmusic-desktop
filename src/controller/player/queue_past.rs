//! Les titres précédents de la file (#111) : section dépliée, et vue placée sur le titre
//! en cours tant que l'utilisateur ne fait pas défiler.

use std::time::{Duration, Instant};

use karbon_ui::storage;

use crate::app::music_app::MusicApp;
use crate::mapper::player::queue::past_total;
use crate::models::player::{QueuePast, QUEUE_PAST_KEY};
use crate::models::shared::ListWindow;

/// Durée laissée à la vue pour glisser jusqu'au titre en cours.
const SETTLE: Duration = Duration::from_millis(700);
/// Écart au-delà duquel c'est l'utilisateur qui a fait défiler.
const MOVED: f32 = 24.;

impl QueuePast {
    pub(crate) fn new(open: bool) -> Self {
        Self { open, window: ListWindow::default(), placed: None, offset: 0., moved: false }
    }

    /// La vue repart du titre en cours.
    pub(crate) fn follow(&mut self, now: Instant) {
        self.placed = Some(now);
        self.moved = false;
    }

    pub(crate) fn scrolled(&mut self, offset: f32, now: Instant) {
        if self.placed.is_some_and(|at| now.duration_since(at) < SETTLE) {
            self.offset = offset;
        } else if (offset - self.offset).abs() > MOVED {
            self.moved = true;
        }
    }
}

impl Default for QueuePast {
    fn default() -> Self {
        Self::new(storage::local().get(QUEUE_PAST_KEY).as_deref() == Some("1"))
    }
}

impl MusicApp {
    /// Plie ou déplie la section.
    pub(crate) fn queue_past_toggle(&mut self) -> bool {
        let open = !self.views.queue_past.open;
        self.views.queue_past.open = open;
        if !self.export {
            if let Err(e) = storage::local().set(QUEUE_PAST_KEY, if open { "1" } else { "0" }) {
                log::warn!("Préférences locales : {e}");
            }
        }
        self.queue_place();
        true
    }

    /// Une nouvelle zone défilante, placée sur le titre en cours.
    pub(crate) fn queue_place(&mut self) {
        let before = past_total(&self.data.queue);
        self.views.queue_window.reset();
        self.views.queue_past.window.tail(before);
        self.views.queue_past.follow(Instant::now());
    }

    /// Le titre `index` de la file devient celui en cours.
    pub(crate) fn queue_moved_to(&mut self, index: usize) {
        let before = past_total(&self.data.queue);
        self.data.queue.current_index = index as i32;
        let past = &mut self.views.queue_past;
        if past.window.end >= before {
            past.window.end = past.window.end.max(index);
        }
        if !past.moved {
            past.follow(Instant::now());
        }
    }
}

#[cfg(test)]
mod tests;
