//! Réordonner les titres à venir : glisser-déposer et menu d'une ligne.

use karbon_ui::ui::drag_drop::DropPosition;

use crate::app::music_app::MusicApp;
use crate::mapper::player::queue_order::{dropped, move_track, shifted};
use crate::models::app::Msg;
use crate::models::library::CollectionSource;
use crate::models::player::{QueueMenu, QueueMsg};
use crate::models::tracks::TrackMenuAt;

impl MusicApp {
    pub(crate) fn queue_update(&mut self, message: QueueMsg) -> bool {
        match message {
            QueueMsg::Grab(queue_id) => {
                self.views.queue_grab = Some(queue_id);
                return false;
            }
            QueueMsg::Drop(e) => {
                self.views.queue_grab = None;
                return self.queue_move(dropped(&self.data.queue, e.source, e.target, e.position == DropPosition::After));
            }
            QueueMsg::Menu(at, queue_id) => self.views.queue_menu = Some(QueueMenu { at, queue_id }),
            QueueMsg::CloseMenu => self.views.queue_menu = None,
            // Le menu reste ouvert : monter de trois rangs, c'est trois appuis.
            QueueMsg::Shift(shift) => {
                let Some(menu) = &self.views.queue_menu else { return false };
                return self.queue_move(shifted(&self.data.queue, &menu.queue_id, shift));
            }
            QueueMsg::Remove => {
                let Some(menu) = self.views.queue_menu.take() else { return false };
                self.queue_remove(&menu.queue_id);
            }
        }
        true
    }

    /// Export : le menu du troisième titre à venir, ou du premier dossier à l'écran.
    pub(crate) fn row_menu_preview(&mut self, kind: &str, at: (f32, f32)) {
        let at = TrackMenuAt::Point(at.0, at.1);
        let message = if kind == "queue" {
            self.queue_upcoming().get(2).map(|(_, t)| Msg::Queue(QueueMsg::Menu(at, t.queue_id.clone())))
        } else {
            let dir = self.folders_visible().first().map(|e| (e.path.clone(), e.name.clone()));
            let dir = dir.or_else(|| self.folders_root_dirs().first().map(|d| (d.path.clone(), d.name.clone())));
            dir.map(|(path, name)| Msg::CollOpen(at, name, CollectionSource::Folder(path)))
        };
        if let Some(message) = message {
            self.handle(message);
        }
    }

    /// L'ordre d'avant l'aléatoire reste tel quel : le quitter rend l'album ou la playlist.
    fn queue_move(&mut self, ranks: Option<(usize, usize)>) -> bool {
        let Some((from, to)) = ranks else { return false };
        move_track(&mut self.data.queue, from, to);
        self.queue_save();
        true
    }
}

#[cfg(test)]
mod tests;
