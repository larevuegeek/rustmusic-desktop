//! Boucle A-B du titre en cours (#129) : points chargés, réglés, gardés, et donnés au moteur.

use crate::app::music_app::MusicApp;
use crate::commands::playback::{loop_command, playback};
use crate::mapper::player::track_loop::{nudged, placed, turned};
use crate::models::app::{Menu, Status};
use crate::models::player::{LoopMsg, LoopPoints, LoopState};

/// Bouton du lecteur, et ancre de son menu.
pub(crate) const PLAYER_LOOP: &str = "player.loop";

impl MusicApp {
    /// Après chaque message et à chaque battement : charge les points du titre quand la boucle
    /// peut servir, puis tient le moteur au courant.
    pub(crate) fn loop_sync(&mut self) {
        if self.data.player.loops.path != self.data.player.path {
            self.data.player.loops = LoopState {
                path: self.data.player.path.clone(),
                sent: self.data.player.loops.sent.take(),
                ..Default::default()
            };
        }
        if self.loop_available() {
            self.loop_load();
        } else if self.popup(PLAYER_LOOP) {
            self.menu = None;
        }
        self.loop_apply();
    }

    fn loop_load(&mut self) {
        let Some(path) = self.data.player.path.clone() else { return };
        let app = self.backend.app.clone();
        if !std::mem::replace(&mut self.data.player.loops.asked, true) {
            let of = path.clone();
            self.backend.call(async move { loop_command::get_track_loop(app.state(), path).await }, move |me, saved| {
                let loops = &mut me.data.player.loops;
                match saved {
                    // Réglé à la main pendant la lecture de la base : rien à reprendre.
                    Ok(saved) if loops.path.as_deref() == Some(of.as_str()) && loops.saved.is_empty() => loops.saved = saved,
                    Ok(_) => return false,
                    Err(e) => log::warn!("🔁 Boucle A-B non lue : {e}"),
                }
                me.loop_apply();
                true
            });
        }
        self.loop_load_tags();
    }

    /// Les tags, une fois le titre prêt : un morceau distant n'a pas de fichier avant sa lecture.
    fn loop_load_tags(&mut self) {
        let player = &mut self.data.player;
        let Some(path) = player.path.clone() else { return };
        let remote = crate::service::external_server::track_service::is_remote(&path);
        let ready = !player.preparing && (!remote || matches!(player.status, Status::Playing | Status::Paused));
        if !ready || std::mem::replace(&mut player.loops.tags_asked, true) {
            return;
        }
        let of = path.clone();
        self.backend.call(async move { loop_command::read_loop_tags(path).await }, move |me, tags| {
            let loops = &mut me.data.player.loops;
            if tags.is_empty() || loops.path.as_deref() != Some(of.as_str()) {
                return false;
            }
            loops.tags = tags;
            me.loop_apply();
            true
        });
    }

    fn loop_apply(&mut self) {
        let wanted = self.loop_range();
        if self.data.player.loops.sent != wanted {
            self.data.player.loops.sent = wanted.clone();
            playback::set_loop(wanted);
        }
    }

    /// Un tour vient de finir : ce qui a été écouté s'ajoute, l'écoute reste la même.
    pub(crate) fn loop_turn(&mut self, before: f64, now: f64) {
        let player = &mut self.data.player;
        let Some(range) = &player.loops.sent else { return };
        let end = range.end.unwrap_or(player.duration);
        if turned(before, now, range.start, end) {
            player.loops.played += end - range.start;
        }
    }

    /// Position exacte : celle du lecteur date du dernier battement.
    fn loop_position(&self) -> f64 {
        let player = &self.data.player;
        if player.status == Status::Playing && !player.preparing { playback::progress().0 } else { player.position }
    }

    pub(crate) fn loop_update(&mut self, msg: LoopMsg) -> bool {
        if !self.loop_available() {
            return false;
        }
        let (points, duration) = (self.loop_points(), self.data.player.duration);
        match msg {
            LoopMsg::Here(_) if duration < crate::models::player::LoopRange::MIN_SECS => return false,
            LoopMsg::Here(edge) => self.loop_save(placed(points, edge, self.loop_position(), duration)),
            LoopMsg::Nudge(edge, delta) => match nudged(points, edge, delta, duration) {
                Some(points) => self.loop_save(points),
                None => return false,
            },
            LoopMsg::Seam => {
                let Some(at) = self.loop_seam() else { return false };
                match self.data.player.status {
                    // Pas encore lancé : une écoute comme une autre, qui part du raccord.
                    Status::Ready | Status::Ended => {
                        self.toggle_play();
                        self.data.player.seek_when_ready = self.data.player.path.clone().map(|path| (path, at));
                    }
                    status => {
                        self.seek(at);
                        if status == Status::Paused {
                            self.toggle_play();
                        }
                    }
                }
            }
            LoopMsg::Clear => self.loop_save(LoopPoints::default()),
        }
        true
    }

    fn loop_save(&mut self, points: LoopPoints) {
        let Some(path) = self.data.player.path.clone() else { return };
        self.data.player.loops.saved = points;
        self.loop_apply();
        let app = self.backend.app.clone();
        self.backend.fire(async move {
            if let Err(e) = loop_command::save_track_loop(app.state(), path, points).await {
                log::warn!("🔁 Boucle A-B non gardée : {e}");
            }
        });
    }

    /// Aperçu hors écran (`--open loop`) : points d'exemple en mémoire, la base reste intacte.
    pub(crate) fn loop_preview(&mut self, case: &str) {
        let player = &mut self.data.player;
        let duration = player.duration;
        self.data.queue.repeat_mode = "one".into();
        let example = LoopPoints { start: Some(duration * 0.22 + 0.312), end: Some(duration * 0.84 + 0.087) };
        let points = if case.contains("empty") { LoopPoints::default() } else { example };
        let tags = case.contains("tags");
        player.position = duration * if points.is_empty() { 0.4 } else { 0.61 };
        player.loops = LoopState {
            path: player.path.clone(),
            asked: true,
            tags_asked: true,
            saved: if tags { LoopPoints::default() } else { points },
            tags: if tags { points } else { LoopPoints::default() },
            ..Default::default()
        };
        if matches!(case, "loop" | "loop:empty" | "loop:tags") {
            self.menu = Some(Menu::Popup(PLAYER_LOOP));
        }
    }
}
