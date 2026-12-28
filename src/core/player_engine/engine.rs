//! Le lecteur karbon-audio piloté par l'appli. La file reste à l'appli (modèle 1) : le moteur
//! ne reçoit que le morceau en cours et celui qui suit.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use karbon_audio::library::TrackRef;
use karbon_audio::output::airplay::AirplayTarget;
use karbon_audio::player::{self, AudioPlayer, OutputOpener, PlaybackState, QueueItemId, SourceProvider};

use super::airplay::{AirplayChoice, NetworkOpener, NetworkOutput};
use super::settings::{volume_gain, EngineSettings, RELEASE_AFTER_PAUSE};
use crate::app::AppHandle;
use crate::core::cue::{passage, virtual_path};
use crate::helper::error::app_error::ErrorCode;
use crate::models::player::LoopRange;

/// Attente au plus de l'arrêt du morceau précédent, avant une lecture qui part d'une position.
const SETTLE: Duration = Duration::from_secs(1);

/// Fin de boucle dépassée d'aussi peu : on vient de la poser, retour à A (comme karbon-audio).
const JUST_PASSED: f64 = 1.0;

/// Nom de la sortie ouverte, d'après celle demandée.
pub type OutputLabel = Arc<dyn Fn(Option<&str>) -> String + Send + Sync>;

/// Ce que le moteur ouvre : la carte du système, ou une sortie fournie (essais).
#[derive(Clone, Default)]
pub struct Backend {
    /// `None` : la sortie du système (réservée sous Linux).
    pub opener: Option<OutputOpener>,
    pub sources: Option<SourceProvider>,
    /// `None` : lu dans la liste des sorties du système.
    pub label: Option<OutputLabel>,
    /// Sortie d'un appareil AirPlay choisi ; `None` : une session `AirplayTarget`.
    pub airplay: Option<NetworkOpener>,
}

/// Un morceau confié à karbon-audio : son entrée dans la file, le chemin de l'appli, ce qui est lu.
#[derive(Clone)]
pub(super) struct Entry {
    pub id: QueueItemId,
    pub path: PathBuf,
    pub track: TrackRef,
}

pub(super) struct PlayState {
    pub current: Option<Entry>,
    pub next: Option<Entry>,
    /// Suite annoncée par l'appli, gardée même sans lecture sans blanc.
    pub wanted_next: Option<PathBuf>,
    /// En lecture ou en pause.
    pub active: bool,
    pub paused: bool,
    /// Début de la pause et position entendue alors.
    pub paused_at: Option<(Instant, f64)>,
    /// Lecteur recréé pendant une pause : la reprise relance le morceau ici.
    pub restart_at: Option<f64>,
    pub duration: f64,
    pub speed: f32,
    /// Boucle A-B demandée par l'appli ; ne vaut que pour son titre, gardée d'un lecteur à l'autre.
    pub loop_range: Option<LoopRange>,
    /// Le morceau en cours a échoué : sa fin n'est pas annoncée.
    pub failed: bool,
    /// Sortie perdue : son nom et l'instant.
    pub lost: Option<(String, Instant)>,
    /// Nom de la sortie ouverte.
    pub device: String,
    /// Sortie telle que karbon-audio la désigne.
    pub output_id: Option<String>,
}

impl Default for PlayState {
    fn default() -> Self {
        Self {
            current: None,
            next: None,
            wanted_next: None,
            active: false,
            paused: false,
            paused_at: None,
            restart_at: None,
            duration: 0.0,
            speed: 1.0,
            loop_range: None,
            failed: false,
            lost: None,
            device: String::new(),
            output_id: None,
        }
    }
}

pub(super) struct Shared {
    pub app: AppHandle,
    pub backend: Backend,
    player: RwLock<Option<AudioPlayer>>,
    /// Une création ou une recréation à la fois.
    creating: Mutex<()>,
    settings: Mutex<EngineSettings>,
    state: Mutex<PlayState>,
    /// Sortie AirPlay du lecteur en service, gardée d'un lecteur à l'autre pour le même appareil.
    airplay: Mutex<Option<(AirplayChoice, NetworkOutput)>>,
    /// Lecteur en service : les événements d'un ancien lecteur sont ignorés.
    pub generation: AtomicU64,
}

/// Poignée du moteur, partagée.
#[derive(Clone)]
pub struct Engine {
    pub(super) shared: Arc<Shared>,
}

fn guard<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Engine {
    pub fn new(app: AppHandle, backend: Backend, settings: EngineSettings) -> Self {
        Self {
            shared: Arc::new(Shared {
                app,
                backend,
                player: RwLock::new(None),
                creating: Mutex::new(()),
                settings: Mutex::new(settings),
                state: Mutex::new(PlayState::default()),
                airplay: Mutex::new(None),
                generation: AtomicU64::new(0),
            }),
        }
    }

    pub fn settings(&self) -> EngineSettings {
        guard(&self.shared.settings).clone()
    }

    pub(super) fn state(&self) -> MutexGuard<'_, PlayState> {
        guard(&self.shared.state)
    }

    pub(super) fn player(&self) -> Option<AudioPlayer> {
        self.shared.player.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub(super) fn emit<S: serde::Serialize>(&self, name: &str, payload: S) {
        let _ = self.shared.app.emit(name, payload);
    }

    /// Le lecteur, créé au besoin avec les réglages du moment.
    fn ensure_player(&self) -> io::Result<AudioPlayer> {
        if let Some(player) = self.player() {
            return Ok(player);
        }
        let _creating = guard(&self.shared.creating);
        if let Some(player) = self.player() {
            return Ok(player);
        }
        let settings = self.settings();
        let backend = &self.shared.backend;
        let (output_id, opener) = match (&settings.airplay, &backend.opener) {
            (Some(device), _) => (None, self.airplay_output(device).opener),
            (None, Some(opener)) => (settings.device.clone(), opener.clone()),
            (None, None) => system_output(settings.device.as_deref()),
        };
        let speed = self.state().speed;
        let player = AudioPlayer::with_output(settings.player_options(output_id.clone(), speed), opener, backend.sources.clone())?;
        let generation = self.shared.generation.fetch_add(1, Ordering::SeqCst) + 1;
        super::events::listen(Arc::downgrade(&self.shared), player.subscribe(), generation);
        self.state().output_id = output_id;
        *self.shared.player.write().unwrap_or_else(PoisonError::into_inner) = Some(player.clone());
        log::info!("🎛  Lecteur karbon-audio prêt : {:?}", settings.output_key());
        Ok(player)
    }

    /// La sortie de l'appareil AirPlay : celle déjà ouverte pour lui, ou une nouvelle session.
    fn airplay_output(&self, device: &AirplayChoice) -> NetworkOutput {
        let mut slot = guard(&self.shared.airplay);
        if let Some((_, output)) = slot.as_ref().filter(|(open, _)| open == device) {
            return output.clone();
        }
        if let Some(target) = slot.take().and_then(|(_, old)| old.target) {
            target.close();
        }
        let output = match &self.shared.backend.airplay {
            Some(open) => open(device),
            None => super::airplay::open(device),
        };
        *slot = Some((device.clone(), output.clone()));
        output
    }

    /// Ferme la session d'un appareil AirPlay qui n'est plus la sortie choisie.
    fn close_stale_airplay(&self) {
        let wanted = self.settings().airplay;
        let mut slot = guard(&self.shared.airplay);
        if slot.as_ref().is_some_and(|(open, _)| Some(open) != wanted.as_ref()) {
            if let Some(target) = slot.take().and_then(|(_, old)| old.target) {
                log::info!("📡 AirPlay : session fermée ({})", target.device().name);
                target.close();
            }
        }
    }

    /// La session AirPlay du lecteur en service, s'il joue sur un appareil.
    pub(super) fn airplay_target(&self) -> Option<AirplayTarget> {
        guard(&self.shared.airplay).as_ref().and_then(|(_, output)| output.target.clone())
    }

    /// Nom de l'appareil AirPlay choisi comme sortie.
    pub(super) fn airplay_name(&self) -> Option<String> {
        self.settings().airplay.map(|d| d.name().to_string())
    }

    /// Une lecture n'a pas pu partir : AirPlay le dit par `network-player-error`, comme la 0.5.
    pub(super) fn report_failure(&self, path: &Path, message: &str) {
        match self.airplay_name() {
            Some(device) => {
                if let Some(target) = self.airplay_target() {
                    super::airplay::log_report(&target);
                }
                let text = match self.airplay_target() {
                    // L'appareil est en cause, ou bien le fichier : le détail est au journal.
                    Some(target) => target.failure().map(super::airplay::failure_code).map_or_else(
                        || super::airplay::error_text(&device, &path.file_name().unwrap_or(path.as_os_str()).to_string_lossy()),
                        |code| code.legacy().to_string(),
                    ),
                    None => super::airplay::error_text(&device, message),
                };
                self.emit("network-player-error", text);
            }
            None => self.emit("playback-failed", path.to_string_lossy().to_string()),
        }
    }

    // ----- Lecture -----

    /// En lecture ou en pause.
    pub fn is_active(&self) -> bool {
        self.state().active
    }

    pub fn is_paused(&self) -> bool {
        let state = self.state();
        state.active && state.paused
    }

    /// Lance `path` (chemin de l'appli, piste CUE comprise), depuis `start` secondes.
    pub fn play(&self, path: PathBuf, start: Option<f64>) -> Result<(), String> {
        self.emit("playback-preparing", true);
        let result = track_ref(&path).map_err(String::from).and_then(|track| self.start(path.clone(), track, start));
        if let Err(e) = &result {
            log::error!("❌ Lecture impossible ({}) : {e}", path.display());
            self.emit("playback-preparing", false);
            self.report_failure(&path, e);
        }
        result
    }

    fn start(&self, path: PathBuf, track: TrackRef, start: Option<f64>) -> Result<(), String> {
        let player = self.ensure_player().map_err(|e| e.to_string())?;
        let start = start.filter(|s| *s > 0.0);
        if start.is_some() {
            settle(&player);
        }
        let gapless = self.settings().gapless;
        let mut state = self.state();
        let next = state.wanted_next.clone().filter(|_| gapless).and_then(|p| track_ref(&p).ok().map(|t| (p, t)));
        let mut tracks = vec![track.clone()];
        tracks.extend(next.as_ref().map(|(_, t)| t.clone()));
        let ids = player.play_all(tracks, 0).map_err(|e| e.to_string())?;
        let Some(&first) = ids.first() else { return Err("empty queue".into()) };
        state.current = Some(Entry { id: first, path, track });
        state.next = next.zip(ids.get(1)).map(|((path, track), &id)| Entry { id, path, track });
        state.active = true;
        state.paused = false;
        state.paused_at = None;
        state.restart_at = None;
        state.failed = false;
        state.duration = 0.0;
        apply_loop(&player, &state);
        drop(state);
        if let Some(seconds) = start {
            let _ = player.seek(seconds);
        }
        Ok(())
    }

    pub fn pause(&self) {
        let mut state = self.state();
        if !state.active || state.paused {
            return;
        }
        state.paused = true;
        drop(state);
        let heard = self.player().map(|player| {
            let _ = player.pause();
            player.status().position_seconds
        });
        self.state().paused_at = Some((Instant::now(), heard.unwrap_or(0.0)));
    }

    pub fn resume(&self) {
        let mut state = self.state();
        if !state.active || !state.paused {
            return;
        }
        state.paused = false;
        let paused_at = state.paused_at.take();
        let restart = state.restart_at.take().zip(state.current.clone());
        let live = state.current.as_ref().is_some_and(|c| crate::core::radio::live::is_live_path(&c.path));
        drop(state);
        if let Some((at, entry)) = restart {
            log::info!("▶️  Reprise sur la nouvelle sortie à {at:.1} s");
            self.emit("playback-preparing", true);
            if let Err(e) = self.start(entry.path.clone(), entry.track, Some(at)) {
                self.start_failed(&entry.path, &e);
            }
            return;
        }
        // Radio dont la sortie a été rendue : elle repart de ce qu'on entendait, pas du début du différé.
        if let Some((since, heard)) = paused_at.filter(|(since, _)| live && self.settings().release_on_pause && since.elapsed() >= RELEASE_AFTER_PAUSE) {
            log::debug!("📻 Reprise après {:.0} s de pause, à {heard:.1} s", since.elapsed().as_secs_f64());
            crate::core::radio::live::resume_at_heard(heard);
        }
        if let Some(player) = self.player() {
            let _ = player.resume();
            if let Some(target) = self.airplay_target() {
                target.set_position(player.status().position_seconds);
            }
        }
    }

    /// Arrêt sans attente : karbon-audio garde la sortie quelques secondes.
    pub fn stop(&self) {
        {
            let mut state = self.state();
            state.active = false;
            state.paused = false;
            state.paused_at = None;
            state.restart_at = None;
            state.current = None;
            state.next = None;
        }
        if let Some(player) = self.player() {
            let _ = player.stop();
        }
    }

    /// Arrêt qui rend la sortie tout de suite, sans la garder pour le morceau suivant.
    pub fn stop_and_release(&self) {
        self.stop();
        if let Some(player) = self.player() {
            let _ = player.release_output();
        }
    }

    pub fn seek(&self, position: f64) {
        let position = position.max(0.0);
        {
            let mut state = self.state();
            if let Some(at) = state.restart_at.as_mut() {
                *at = position;
                return;
            }
            if let Some((_, heard)) = state.paused_at.as_mut() {
                *heard = position;
            }
        }
        if let Some(player) = self.player() {
            let _ = player.seek(position);
            if let Some(target) = self.airplay_target() {
                target.set_position(position);
            }
        }
    }

    /// (position entendue, durée) en secondes.
    pub fn progress(&self) -> (f64, f64) {
        let known = {
            let state = self.state();
            if let Some(at) = state.restart_at {
                return (at, state.duration);
            }
            state.duration
        };
        // Sans copie du lecteur : la dernière copie ne doit jamais tomber sur le fil de l'interface.
        let player = self.shared.player.read().unwrap_or_else(PoisonError::into_inner);
        player.as_ref().map_or((0.0, 0.0), |player| {
            let status = player.status();
            (status.position_seconds, status.duration_seconds.unwrap_or(known))
        })
    }

    // ----- Suite -----

    /// Morceau qui suivra (`None` : rien après) ; enchaîné sans blanc si le réglage le permet.
    pub fn set_next(&self, path: Option<PathBuf>) {
        self.state().wanted_next = path;
        self.sync_next();
    }

    /// La suite du lecteur suit celle de l'appli.
    fn sync_next(&self) {
        let gapless = self.settings().gapless;
        let Some(player) = self.player() else { return };
        let mut state = self.state();
        if !state.active || state.restart_at.is_some() {
            return;
        }
        let wanted = state.wanted_next.clone().filter(|_| gapless);
        if state.next.as_ref().map(|n| &n.path) == wanted.as_ref() {
            return;
        }
        if let Some(next) = state.next.take() {
            // Déjà entendue : l'appli l'apprendra par `track-advanced` et annoncera la suivante.
            if player.queue().current == Some(next.id) {
                state.next = Some(next);
                return;
            }
            let _ = player.remove(next.id);
        }
        let Some(path) = wanted else { return };
        match track_ref(&path) {
            Ok(track) => match player.enqueue_next(track.clone()) {
                Ok(id) => {
                    state.next = Some(Entry { id, path, track });
                    apply_loop(&player, &state);
                }
                Err(e) => log::warn!("⏭  Suite non confiée au lecteur : {e}"),
            },
            Err(e) => log::warn!("⏭  Suite illisible ({}) : {e}", path.display()),
        }
    }

    pub fn gapless(&self) -> bool {
        self.settings().gapless
    }

    /// Boucle A-B (`None` : aucune), entendue tout de suite si son titre joue ; sinon elle
    /// attend qu'il soit ouvert.
    pub fn set_loop(&self, range: Option<LoopRange>) {
        // Sans copie du lecteur, comme `progress` : l'interface appelle d'ici.
        let player = self.shared.player.read().unwrap_or_else(PoisonError::into_inner);
        let mut state = self.state();
        state.loop_range = range;
        if let Some(player) = player.as_ref() {
            apply_loop(player, &state);
        }
        // Lecteur recréé pendant une pause : « B = maintenant » fait repartir de A.
        let range = state.current.as_ref().and_then(|current| loop_of(state.loop_range.as_ref(), &current.path));
        if let (Some(at), Some(range)) = (state.restart_at.as_mut(), range) {
            if range.end.is_some_and(|end| (0.0..=JUST_PASSED).contains(&(*at - end))) {
                *at = range.start;
            }
        }
    }

    // ----- Réglages -----

    pub fn volume(&self) -> u8 {
        self.settings().volume
    }

    /// Vitesse de lecture (podcasts), de 0,5 à 3 ; sans effet sur le DSD.
    pub fn set_speed(&self, speed: f32) {
        let speed = if speed.is_finite() { speed.clamp(0.5, 3.0) } else { 1.0 };
        self.state().speed = speed;
        if let Some(player) = self.player() {
            let _ = player.set_speed(speed);
        }
    }

    pub fn speed(&self) -> f32 {
        self.state().speed
    }

    /// Change les réglages : appliqués à chaud, ou par un nouveau lecteur (sortie, exclusif,
    /// DSD, profil, pause prolongée). Rend le fil de la recréation, s'il y en a une.
    pub fn update(&self, change: impl FnOnce(&mut EngineSettings)) -> Option<JoinHandle<()>> {
        let (before, after) = {
            let mut settings = guard(&self.shared.settings);
            let before = settings.clone();
            change(&mut settings);
            (before, settings.clone())
        };
        if before == after {
            return None;
        }
        if before.output_key() != after.output_key() {
            if self.player().is_none() {
                self.close_stale_airplay();
                return None;
            }
            let engine = self.clone();
            return std::thread::Builder::new().name("rustmusic-engine-rebuild".into()).spawn(move || engine.rebuild()).ok();
        }
        if let Some(player) = self.player() {
            if before.volume != after.volume {
                let _ = player.set_volume(volume_gain(after.volume));
            }
            if before.replay_gain_settings() != after.replay_gain_settings() {
                let _ = player.set_replay_gain(after.replay_gain_settings());
            }
        }
        if before.gapless != after.gapless {
            self.sync_next();
        }
        None
    }

    /// Nouveau lecteur pour de nouveaux réglages de sortie ; le morceau repart à la position
    /// entendue, ou y repartira à la reprise s'il était en pause.
    fn rebuild(&self) {
        let creating = guard(&self.shared.creating);
        let old = self.shared.player.write().unwrap_or_else(PoisonError::into_inner).take();
        self.shared.generation.fetch_add(1, Ordering::SeqCst);
        let Some(old) = old else {
            self.close_stale_airplay();
            return;
        };
        let position = old.status().position_seconds;
        let resume = {
            let state = self.state();
            state.current.clone().filter(|_| state.active).map(|entry| (entry, state.paused, state.restart_at))
        };
        // Fermée avant d'ouvrir la nouvelle : un DAC exclusif n'a qu'un maître.
        let _ = old.release_output();
        drop(old);
        self.close_stale_airplay();
        drop(creating);
        let Some((entry, paused, pending)) = resume else { return };
        let at = pending.unwrap_or(position);
        if paused {
            let mut state = self.state();
            state.restart_at = Some(at);
            state.next = None;
            return;
        }
        log::info!("🔁 Nouvelle sortie : reprise à {at:.1} s");
        self.emit("playback-preparing", true);
        if let Err(e) = self.start(entry.path.clone(), entry.track, Some(at)) {
            self.start_failed(&entry.path, &e);
        }
    }

    fn start_failed(&self, path: &Path, error: &str) {
        log::error!("❌ Lecture impossible ({}) : {error}", path.display());
        self.state().active = false;
        self.emit("playback-preparing", false);
        self.report_failure(path, error);
    }

    /// Nom de la sortie ouverte : l'appareil AirPlay, celle demandée si elle existe, sinon celle du système.
    pub(super) fn device_label(&self) -> String {
        if let Some(name) = self.airplay_name() {
            return name;
        }
        let wanted = self.settings().device;
        match &self.shared.backend.label {
            Some(label) => label(wanted.as_deref()),
            None => system_label(wanted.as_deref()),
        }
    }
}

/// Ce que karbon-audio lit pour un chemin de l'appli : une piste CUE devient son fichier et sa plage.
pub(super) fn track_ref(path: &Path) -> Result<TrackRef, &'static str> {
    if virtual_path::is_virtual_path(path) {
        let passage = passage::of(path).ok_or(ErrorCode::CueTrackNotPlayable.legacy())?;
        return Ok(TrackRef::with_range(virtual_path::real_file(path), passage.range()));
    }
    Ok(TrackRef::from(path))
}

/// La boucle demandée, si elle est pour `path`.
fn loop_of(range: Option<&LoopRange>, path: &Path) -> Option<player::LoopRange> {
    range.filter(|range| range.path == path).map(|range| player::LoopRange::new(range.start, range.end))
}

/// Donne sa boucle au morceau en cours et à celui qui suit, la retire aux autres titres.
fn apply_loop(player: &AudioPlayer, state: &PlayState) {
    for entry in state.current.iter().chain(&state.next) {
        if let Err(e) = player.set_loop(entry.id, loop_of(state.loop_range.as_ref(), &entry.path)) {
            log::warn!("🔁 Boucle refusée ({}) : {e}", entry.path.display());
        }
    }
}

/// Le morceau précédent s'est tu : une position demandée ne vise pas un ancien morceau en fondu.
fn settle(player: &AudioPlayer) {
    if player.status().state == PlaybackState::Idle {
        return;
    }
    let _ = player.stop();
    let until = Instant::now() + SETTLE;
    while player.status().state != PlaybackState::Idle && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// La sortie du système et son identifiant karbon-audio.
fn system_output(device: Option<&str>) -> (Option<String>, OutputOpener) {
    #[cfg(target_os = "linux")]
    {
        let (id, direct) = super::linux::output::resolve(device);
        (id, super::linux::output::opener(device.map(str::to_string), direct))
    }
    #[cfg(not(target_os = "linux"))]
    {
        // Nom enregistré par la 0.5 : l'identifiant de la sortie qu'il désigne, sinon tel quel.
        let id = device.map(|name| super::outputs::find_saved(&super::outputs::list(), name).map_or_else(|| name.to_string(), |o| o.id.clone()));
        (id, karbon_audio::player::system_opener())
    }
}

fn system_label(wanted: Option<&str>) -> String {
    super::outputs::label(&super::outputs::list(), wanted)
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
