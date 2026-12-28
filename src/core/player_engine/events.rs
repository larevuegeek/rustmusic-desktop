//! Les événements de karbon-audio traduits en ceux que l'interface attendait de la 0.5 :
//! `playback-preparing`, `track-advanced`, `playback-ended`, `playback-failed`,
//! `playback-pipeline`, `audio-output-lost`.

use std::sync::atomic::Ordering;
use std::sync::Weak;
use std::time::{Duration, Instant};

use karbon_audio::player::{AudioPlayer, EventSubscription, PlaybackState, PlayerEvent, PlayerStatus, QueueItemId};

use super::engine::{Engine, Shared};
use super::pipeline::{ChainFacts, PipelineInfo};
use super::settings::quality_profile;
use crate::core::track_sources;

/// Une erreur qui suit une sortie perdue d'aussi près dit que la lecture n'a pas pu reprendre.
const LOST_WINDOW: Duration = Duration::from_secs(30);
/// Attente au plus de l'état d'une piste qui vient de démarrer.
const STATUS_WAIT: Duration = Duration::from_millis(500);
/// Attente au plus de la reprise après une sortie perdue.
const RECOVERY_WAIT: Duration = Duration::from_secs(10);

/// Sortie perdue : `fallback` est la sortie qui a pris le relais, `None` si la lecture s'arrête.
#[derive(Clone, serde::Serialize)]
pub(super) struct OutputLost {
    pub device: String,
    pub fallback: Option<String>,
}

/// Fil des événements d'un lecteur ; il s'arrête avec le moteur ou quand le lecteur est remplacé.
pub(super) fn listen(shared: Weak<Shared>, events: EventSubscription, generation: u64) {
    let spawned = std::thread::Builder::new().name("rustmusic-engine-events".into()).spawn(move || loop {
        let event = events.next_timeout(Duration::from_millis(500));
        let Some(shared) = shared.upgrade() else { break };
        if shared.generation.load(Ordering::SeqCst) != generation {
            break;
        }
        if let Some(event) = event {
            Engine { shared }.on_event(event);
        }
    });
    if let Err(e) = spawned {
        log::error!("Fil des événements du lecteur : {e}");
    }
}

impl Engine {
    fn current_generation(&self) -> u64 {
        self.shared.generation.load(Ordering::SeqCst)
    }

    pub(super) fn on_event(&self, event: PlayerEvent) {
        match event {
            PlayerEvent::TrackStarted { item, .. } => self.track_started(item),
            PlayerEvent::QueueFinished => self.queue_finished(),
            PlayerEvent::Error { item, message, .. } => self.track_failed(item, &message),
            PlayerEvent::OutputLost { message } => self.output_lost(&message),
            PlayerEvent::Looped { item, position_seconds, .. } => self.looped(item, position_seconds),
            PlayerEvent::BufferUnderrun { path, position_seconds, silence_seconds, .. } => log::warn!(
                "💤 {silence_seconds:.1} s de silence à {position_seconds:.1} s dans {} : le fichier n'arrive pas assez vite (disque, réseau)",
                path.display()
            ),
            _ => {}
        }
    }

    /// Le morceau en cours s'entend, ou le suivant a pris le relais.
    fn track_started(&self, item: QueueItemId) {
        let (path, previous) = {
            let mut state = self.state();
            if let Some(current) = state.current.as_ref().filter(|c| c.id == item) {
                (current.path.clone(), None)
            } else if state.next.as_ref().is_some_and(|n| n.id == item) {
                let previous = state.current.take();
                state.current = state.next.take();
                let path = state.current.as_ref().map(|c| c.path.clone()).unwrap_or_default();
                // Suite consommée : l'appli annoncera la suivante.
                if state.wanted_next.as_ref() == Some(&path) {
                    state.wanted_next = None;
                }
                (path, Some(previous.map(|p| p.id)))
            } else {
                return;
            }
        };
        self.state().failed = false;
        let advanced = previous.is_some();
        if advanced {
            log::info!("⏭  Enchaîné : {}", path.display());
            self.emit("track-advanced", path.to_string_lossy().to_string());
        } else {
            self.emit("playback-preparing", false);
        }
        let Some(player) = self.player() else { return };
        if let Some(Some(previous)) = previous {
            let _ = player.remove(previous);
        }
        let status = status_of(&player, item);
        let refresh = !advanced || self.state().device.is_empty();
        let device = if refresh { self.device_label() } else { self.state().device.clone() };
        let output_id = {
            let mut state = self.state();
            state.device = device.clone();
            state.duration = status.duration_seconds.or_else(|| track_sources::announced_duration(&path)).unwrap_or(0.0);
            state.output_id.clone()
        };
        // AirPlay : titre, artiste et pochette sur l'écran de l'appareil.
        let mut airplay = "AirPlay";
        if let Some(target) = self.airplay_target() {
            airplay = super::airplay::api_name(&target);
            // AirPlay 2 refusé, AirPlay 1 a pris le relais : le journal dit pourquoi.
            super::airplay::log_report(&target);
            super::airplay::show(target, &path, status.position_seconds);
        }
        let Some(facts) = ChainFacts::from_status(&status) else { return };
        let profile = quality_profile(self.settings().profile).name();
        let heard = status.path.clone().unwrap_or(path);
        let api = if self.airplay_name().is_some() { airplay.to_string() } else { api_name(&facts, output_id.as_deref()) };
        let info = PipelineInfo::new(&facts, &heard, &device, profile, &api);
        self.emit("playback-pipeline", info);
    }

    /// Retour à A : l'écran de l'appareil AirPlay suit ; l'interface lit la position.
    fn looped(&self, item: QueueItemId, position: f64) {
        let current = self.state().current.as_ref().is_some_and(|c| c.id == item);
        if let Some(target) = self.airplay_target().filter(|_| current) {
            target.set_position(position);
        }
    }

    /// Plus rien à jouer : la fin du morceau, sauf s'il a échoué.
    fn queue_finished(&self) {
        // Annonce en retard sur une nouvelle lecture : karbon-audio a déjà un morceau en cours.
        if self.player().is_some_and(|player| player.queue().current.is_some()) {
            return;
        }
        let path = {
            let mut state = self.state();
            if !state.active {
                return;
            }
            state.active = false;
            state.paused = false;
            state.next = None;
            let path = state.current.take().map(|c| c.path);
            if state.failed {
                return;
            }
            path
        };
        if let Some(path) = path {
            self.emit("playback-ended", path.to_string_lossy().to_string());
        }
    }

    /// Erreur de lecture : la suite qui ne s'ouvre pas est oubliée (l'appli la relancera elle-même) ;
    /// le morceau en cours s'arrête, comme en 0.5.
    fn track_failed(&self, item: Option<QueueItemId>, message: &str) {
        log::error!("❌ Lecteur : {message}");
        let mut state = self.state();
        if let Some(next) = state.next.as_ref().filter(|n| Some(n.id) == item) {
            let id = next.id;
            state.next = None;
            drop(state);
            if let Some(player) = self.player() {
                let _ = player.remove(id);
            }
            return;
        }
        let current = item.is_none() || state.current.as_ref().is_some_and(|c| Some(c.id) == item);
        if !current || !state.active {
            return;
        }
        let path = state.current.take().map(|c| c.path).unwrap_or_default();
        state.failed = true;
        state.active = false;
        state.paused = false;
        state.next = None;
        state.restart_at = None;
        let lost = state.lost.take().filter(|(_, at)| at.elapsed() < LOST_WINDOW);
        drop(state);
        if let Some(player) = self.player() {
            let _ = player.stop();
        }
        self.emit("playback-preparing", false);
        match lost {
            // AirPlay : appareil injoignable ou perdu, dit par `network-player-error`.
            Some((device, _)) if self.airplay_name().is_none() => self.emit("audio-output-lost", OutputLost { device, fallback: None }),
            _ => self.report_failure(&path, message),
        }
    }

    /// Sortie perdue : karbon-audio reprend sur la même sortie ou celle du système ; l'interface
    /// n'est prévenue que si une autre a pris le relais (ou, par `track_failed`, si rien ne reprend).
    fn output_lost(&self, message: &str) {
        let device = self.state().device.clone();
        log::warn!("🔌 Sortie « {device} » perdue : {message}");
        self.state().lost = Some((device.clone(), Instant::now()));
        let Some(player) = self.player() else { return };
        let engine = self.clone();
        let generation = self.current_generation();
        let _ = std::thread::Builder::new().name("rustmusic-engine-recovery".into()).spawn(move || {
            let before = player.status().position_seconds;
            let until = Instant::now() + RECOVERY_WAIT;
            while Instant::now() < until {
                std::thread::sleep(Duration::from_millis(250));
                if engine.current_generation() != generation || !engine.is_active() {
                    return;
                }
                let status = player.status();
                if status.state == PlaybackState::Playing && status.hardware.is_some() && status.position_seconds > before + 0.2 {
                    let now = engine.device_label();
                    engine.state().device = now.clone();
                    if now != device {
                        log::warn!("🔁 Lecture reprise sur « {now} »");
                        engine.emit("audio-output-lost", OutputLost { device, fallback: Some(now) });
                    }
                    return;
                }
            }
        });
    }
}

/// L'état du lecteur une fois la piste `item` publiée (il suit l'annonce de près).
fn status_of(player: &AudioPlayer, item: QueueItemId) -> PlayerStatus {
    let until = Instant::now() + STATUS_WAIT;
    loop {
        let status = player.status();
        let ready = status.item == Some(item) && status.chain.is_some() && status.hardware.is_some();
        if ready || Instant::now() >= until {
            return status;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// « WASAPI », « ALSA », « CoreAudio » ; sous Linux, « PulseAudio » pour une sortie partagée du serveur son.
fn api_name(facts: &ChainFacts, output_id: Option<&str>) -> String {
    let direct = facts.hardware.exclusive || facts.hardware.dop;
    if cfg!(target_os = "linux") && !direct && output_id.is_some_and(|id| id.starts_with("sink:")) {
        return "PulseAudio".into();
    }
    karbon_audio::output::output_backend_name().into()
}
