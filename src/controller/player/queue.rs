use std::sync::atomic::Ordering;

use crate::app::music_app::MusicApp;
use crate::models::player::QueueMark;
use crate::query::queue::queue_state_row::QueueStateRow;

impl MusicApp {
    /// La file change à l'écran : une relecture de la base déjà demandée est périmée.
    pub(crate) fn queue_touched(&mut self) {
        self.views.queue_writes.profile = self.data.profile_id().unwrap_or(0);
        self.views.queue_writes.turn += 1;
    }

    /// À prendre avant de relire la file dans la base.
    pub(crate) fn queue_mark(&self) -> QueueMark {
        let writes = &self.views.queue_writes;
        QueueMark { turn: writes.turn, pending: writes.pending.load(Ordering::Acquire) > 0 }
    }

    /// Pose la file relue ; faux si celle à l'écran, changée entre-temps, est gardée.
    pub(crate) fn queue_loaded(&mut self, queue: QueueStateRow, mark: QueueMark) -> bool {
        let writes = &self.views.queue_writes;
        if writes.profile == queue.profile_id && (mark.pending || writes.turn != mark.turn) {
            return false;
        }
        self.data.queue = queue;
        true
    }

    pub(crate) fn queue_save(&mut self) {
        for (i, t) in self.data.queue.tracks.iter_mut().enumerate() {
            t.position = i as i32;
        }
        let all = self.data.queue.tracks.clone();
        let profile = self.data.profile_id().unwrap_or(0);
        let app = self.backend.app.clone();
        self.queue_touched();
        let writes = &self.views.queue_writes;
        let (turn, written, pending) = (writes.turn, writes.written.clone(), writes.pending.clone());
        pending.fetch_add(1, Ordering::AcqRel);
        self.backend.fire(async move {
            // Des écritures rapprochées peuvent arriver dans le désordre : la plus récente reste.
            let mut written = written.lock().await;
            if written.get(&profile).is_none_or(|last| *last < turn) {
                written.insert(profile, turn);
                let _ = crate::commands::playback::queue_command::replace_queue_tracks(app.state(), profile, all).await;
            }
            pending.fetch_sub(1, Ordering::AcqRel);
        });
    }

    /// `queueState.clear`.
    pub(crate) fn queue_clear(&mut self) -> bool {
        self.data.queue.tracks.clear();
        self.data.queue.current_index = -1;
        self.queue_save();
        true
    }

    /// `queueState.clearUpcoming` : la suite du morceau en cours est retirée (mini-lecteur).
    pub(crate) fn queue_clear_upcoming(&mut self) -> bool {
        let Ok(keep) = usize::try_from(self.data.queue.current_index + 1) else { return false };
        if keep == 0 || keep >= self.data.queue.tracks.len() {
            return false;
        }
        self.data.queue.tracks.truncate(keep);
        self.queue_save();
        true
    }

    /// `queueState.removeTrack` : le rang du morceau en cours suit.
    pub(crate) fn queue_remove(&mut self, queue_id: &str) -> bool {
        let Some(i) = self.data.queue.tracks.iter().position(|t| t.queue_id == queue_id) else { return false };
        self.data.queue.tracks.remove(i);
        if (i as i32) < self.data.queue.current_index {
            self.data.queue.current_index -= 1;
        }
        self.queue_save();
        true
    }
}

#[cfg(test)]
mod tests;
