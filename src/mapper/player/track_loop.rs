//! Boucle A-B : règles des points, et ce que le lecteur en montre.

use std::path::{Path, PathBuf};

use karbon_ui::intl::t;

use crate::app::music_app::MusicApp;
use crate::commands::playback::playback::{self, Target};
use crate::core::podcast::download::is_episode_path;
use crate::models::app::SleepTimer;
use crate::models::player::{LoopEdge, LoopPoints, LoopRange, LoopSource};

/// Déplacement des boutons − et +, en secondes.
pub const LOOP_STEP: f64 = 0.01;
/// « Écouter le raccord » part d'autant de secondes avant B.
const SEAM_SECS: f64 = 3.;
/// Écart admis avec la fin du titre : un MP3 n'annonce pas sa durée à l'échantillon près.
const END_SLACK: f64 = 0.1;
/// Plus long écart entre deux relevés de la position.
const SAMPLING: f64 = 1.5;

/// Pose le point à `at` ; l'autre s'efface s'il reste moins d'une seconde entre les deux.
pub fn placed(points: LoopPoints, edge: LoopEdge, at: f64, duration: f64) -> LoopPoints {
    let min = LoopRange::MIN_SECS;
    match edge {
        LoopEdge::A => {
            let start = at.min(duration - min).max(0.);
            LoopPoints { start: Some(start), end: points.end.filter(|end| end - start >= min) }
        }
        LoopEdge::B => {
            let end = at.min(duration).max(min);
            LoopPoints { start: points.start.filter(|start| end - start >= min), end: Some(end) }
        }
    }
}

/// Déplace un point déjà posé ; `None` : il sortirait du titre, ou la boucle deviendrait trop courte.
pub fn nudged(points: LoopPoints, edge: LoopEdge, delta: f64, duration: f64) -> Option<LoopPoints> {
    let at = (points.get(edge)? + delta).clamp(0., duration);
    let moved = match edge {
        LoopEdge::A => LoopPoints { start: Some(at), ..points },
        LoopEdge::B => LoopPoints { end: Some(at), ..points },
    };
    let long_enough = moved.end.unwrap_or(duration) - moved.start.unwrap_or(0.) >= LoopRange::MIN_SECS;
    (moved != points && long_enough).then_some(moved)
}

/// Les points à appliquer : ceux de la base, sinon ceux des tags s'ils tiennent dans le titre.
pub fn chosen(saved: LoopPoints, tags: LoopPoints, duration: f64) -> (LoopPoints, LoopSource) {
    if !saved.is_empty() {
        return (saved, LoopSource::Library);
    }
    let fits = tags.end.is_none_or(|end| end <= duration + END_SLACK);
    if fits && bounds(tags, duration).is_some() { (tags, LoopSource::Tags) } else { (LoopPoints::default(), LoopSource::Unset) }
}

/// Bornes de la boucle (`None` à droite : la fin du titre) ; rien sans point, ou sous une seconde.
pub fn bounds(points: LoopPoints, duration: f64) -> Option<(f64, Option<f64>)> {
    if points.is_empty() || duration <= 0. {
        return None;
    }
    let start = points.start.unwrap_or(0.);
    let end = points.end.filter(|end| *end < duration);
    (end.unwrap_or(duration) - start >= LoopRange::MIN_SECS).then_some((start, end))
}

/// La position est passée de B à A entre deux relevés : un tour, pas un saut de l'utilisateur.
pub fn turned(before: f64, now: f64, start: f64, end: f64) -> bool {
    now < before && before >= start && end - before <= SAMPLING && now >= start - 0.05 && now - start <= SAMPLING
}

/// « 1:14.312 » ; « 1:02:03.004 » au-delà d'une heure.
fn precise(secs: f64) -> String {
    let ms = (secs.max(0.) * 1000.).round() as u64;
    let (h, m, s, ms) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000);
    if h > 0 { format!("{h}:{m:02}:{s:02}.{ms:03}") } else { format!("{m}:{s:02}.{ms:03}") }
}

impl MusicApp {
    /// « Répéter le titre » sur un morceau que ce poste décode : la boucle a un sens.
    pub fn loop_available(&self) -> bool {
        let player = &self.data.player;
        self.data.queue.repeat_mode == "one"
            && self.visible("show_player_loop")
            && player.path.is_some()
            && player.radio.is_none()
            && !player.path.as_ref().is_some_and(|p| is_episode_path(Path::new(p)))
            && playback::target() != Target::Upnp
    }

    fn loop_chosen(&self) -> (LoopPoints, LoopSource) {
        let player = &self.data.player;
        if player.loops.path != player.path {
            return (LoopPoints::default(), LoopSource::Unset);
        }
        chosen(player.loops.saved, player.loops.tags, player.duration)
    }

    pub fn loop_points(&self) -> LoopPoints {
        self.loop_chosen().0
    }

    pub fn loop_bounds(&self) -> Option<(f64, Option<f64>)> {
        if !self.loop_available() {
            return None;
        }
        bounds(self.loop_points(), self.data.player.duration)
    }

    /// La boucle demandée au moteur ; aucune si la lecture doit s'arrêter à la fin du morceau.
    pub(crate) fn loop_range(&self) -> Option<LoopRange> {
        if self.sleep_timer == Some(SleepTimer::TrackEnd) {
            return None;
        }
        let (start, end) = self.loop_bounds()?;
        Some(LoopRange { path: PathBuf::from(self.data.player.path.as_ref()?), start, end })
    }

    /// Où sauter pour entendre le passage de B à A.
    pub(crate) fn loop_seam(&self) -> Option<f64> {
        let (start, end) = self.loop_bounds()?;
        Some((end.unwrap_or(self.data.player.duration) - SEAM_SECS).max(start))
    }

    /// Place de A et de B sur la barre, en pour cent.
    pub fn loop_marks(&self) -> Option<(f32, f32)> {
        let (start, end) = self.loop_bounds()?;
        let duration = self.data.player.duration;
        let percent = |at: f64| (at / duration * 100.).clamp(0., 100.) as f32;
        Some((percent(start), percent(end.unwrap_or(duration))))
    }

    /// « 1:14.312 », ou rien si le point n'est pas posé.
    pub fn loop_time(&self, edge: LoopEdge) -> Option<String> {
        self.loop_points().get(edge).map(precise)
    }

    /// Le bouton − ou + peut encore déplacer ce point.
    pub fn loop_can_nudge(&self, edge: LoopEdge, delta: f64) -> bool {
        nudged(self.loop_points(), edge, delta, self.data.player.duration).is_some()
    }

    pub fn loop_source_label(&self) -> String {
        t(match self.loop_chosen().1 {
            LoopSource::Library => "loop.saved",
            LoopSource::Tags => "loop.from_tags",
            LoopSource::Unset => "loop.unset",
        })
    }

    /// Des points réglés à la main : eux seuls s'effacent.
    pub fn loop_can_clear(&self) -> bool {
        self.loop_chosen().1 == LoopSource::Library
    }
}

#[cfg(test)]
mod tests;
