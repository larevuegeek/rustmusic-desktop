//! Moteur partagé persistant : un seul flux CPAL reste ouvert d'une piste à l'autre.
//!
//! Ouvrir un flux coûte jusqu'à 1,6 s sur certains DAC USB (Fosi K7). Chaque piste
//! branche ici sa fonction de rendu ; entre deux pistes, le flux joue du silence.
//! Il est rouvert si la sortie ou le format change, et fermé après un temps
//! d'inactivité, après une pause prolongée (la piste reste branchée et reprend au même
//! point) ou avant une sortie exclusive. Invalidé en pleine lecture (DAC USB
//! réinitialisé…), il est rouvert et la piste reprend où elle était : sur la même
//! sortie si elle revient, sinon sur celle du système, sinon la lecture s'arrête.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crate::app::AppHandle;

use super::traits::AudioOutputError;

/// Rendu d'une piste : remplit le tampon demandé par la carte.
pub type RenderFn = Box<dyn FnMut(&mut [f32]) + Send>;

/// Sans piste branchée pendant ce délai, la sortie est rendue.
const IDLE_GRACE: Duration = Duration::from_secs(30);
/// En pause plus longtemps, la sortie est rendue ; la reprise la rouvre.
pub const PAUSE_GRACE: Duration = Duration::from_secs(15);
/// Flux invalidé : un essai de réouverture toutes les 500 ms, pendant 15 s au plus.
const RECOVER_EVERY: Duration = Duration::from_millis(500);
const RECOVER_TRIES: u32 = 30;
/// Essais réservés à la même sortie (5 s) avant d'accepter celle du système.
const SAME_DEVICE_TRIES: u32 = 10;

static APP: OnceLock<AppHandle> = OnceLock::new();
/// Réglage « Libérer la carte son en pause » (désactivé par défaut).
static RELEASE_ON_PAUSE: AtomicBool = AtomicBool::new(false);

/// Suit le réglage : désactivé, une pause garde la sortie ouverte comme avant.
pub fn set_release_on_pause(enabled: bool) {
    RELEASE_ON_PAUSE.store(enabled, Ordering::Relaxed);
}

pub fn release_on_pause() -> bool {
    RELEASE_ON_PAUSE.load(Ordering::Relaxed)
}

/// Une piste joue par la sortie partagée : elle se rend elle-même en pause ([`pause`]).
pub fn has_track() -> bool {
    CORE.engine().as_ref().is_some_and(|e| e.track().is_some())
}

/// Pour prévenir l'interface d'une sortie perdue.
pub fn set_app(app: AppHandle) {
    let _ = APP.set(app);
}

/// Sortie perdue : `fallback` est la sortie qui a pris le relais, `None` si la lecture s'arrête.
#[derive(Clone, serde::Serialize)]
struct OutputLost {
    device: String,
    fallback: Option<String>,
}

fn notify(device: &str, fallback: Option<String>) {
    if let Some(app) = APP.get() {
        let _ = app.emit("audio-output-lost", OutputLost { device: device.to_string(), fallback });
    }
}

#[derive(Debug, Clone, PartialEq)]
struct EngineKey {
    device: String,
    config: String,
}

type Slot = Arc<Mutex<Option<(u64, RenderFn)>>>;
/// Flux ouvert : le flux, son drapeau d'invalidation, sa génération.
type Opened<S> = (S, Arc<AtomicBool>, u64);
/// Essai d'ouverture : `None` sans sortie disponible, sinon le flux et la sortie réellement ouverte.
type Attempt<S> = Option<Result<(Opened<S>, String), AudioOutputError>>;

struct Engine<S> {
    key: EngineKey,
    config: cpal::StreamConfig,
    slot: Slot,
    /// Pause du lecteur dont la piste est branchée.
    paused: Arc<AtomicBool>,
    broken: Arc<AtomicBool>,
    /// Change à chaque flux ouvert ou fermé : une reprise visant un flux remplacé s'arrête.
    generation: u64,
    /// `None` : fermé par une pause prolongée, la piste reste branchée.
    stream: Option<S>,
}

impl<S> Engine<S> {
    fn track(&self) -> Option<u64> {
        self.slot.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|(id, _)| *id)
    }

    /// Ferme le flux en gardant la piste ; le flux est rendu pour être détruit hors du verrou.
    fn suspend(&mut self) -> Option<S> {
        let stream = self.stream.take()?;
        self.generation = next_generation();
        Some(stream)
    }
}

/// Le moteur et son état : un seul en service (`CORE`), d'autres, factices, dans les tests.
struct Core<S> {
    engine: Mutex<Option<Engine<S>>>,
    /// Une ouverture à la fois : ALSA en direct refuse un second flux.
    opening: Mutex<()>,
    /// Change à chaque pause ou reprise : un minuteur ou une reprise dépassés ne font rien.
    pause_seq: AtomicU64,
    next_id: AtomicU64,
}

/// Reprise d'un flux fermé en pause : de quoi le rouvrir hors du verrou.
struct Reopen {
    seq: u64,
    id: u64,
    device: String,
    config: cpal::StreamConfig,
    slot: Slot,
}

#[derive(Debug, PartialEq)]
enum Reopened {
    /// Rien à rouvrir, ou reprise dépassée (nouvelle pause, piste arrêtée ou remplacée).
    Stale,
    Done,
    /// Aucune sortie ouverte : la génération et la sortie passent aux essais de [`recover`].
    Retry(u64, String),
}

impl<S> Core<S> {
    const fn new() -> Self {
        Self {
            engine: Mutex::new(None),
            opening: Mutex::new(()),
            pause_seq: AtomicU64::new(0),
            next_id: AtomicU64::new(1),
        }
    }

    fn engine(&self) -> MutexGuard<'_, Option<Engine<S>>> {
        self.engine.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn opening(&self) -> MutexGuard<'_, ()> {
        self.opening.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn attach(
        &self,
        key: EngineKey,
        config: &cpal::StreamConfig,
        paused: Arc<AtomicBool>,
        render: RenderFn,
        open: impl FnOnce(Slot) -> Result<Opened<S>, AudioOutputError>,
    ) -> Result<u64, AudioOutputError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let _opening = self.opening();
        let mut guard = self.engine();

        if let Some(e) = guard.as_mut() {
            if e.key == key && e.stream.is_some() && !e.broken.load(Ordering::Acquire) {
                // L'ancienne piste est libérée hors du verrou du callback.
                let old = e.slot.lock().unwrap_or_else(|p| p.into_inner()).replace((id, render));
                e.paused = paused;
                drop(old);
                log::debug!("▶️  Sortie partagée réutilisée ({})", key.device);
                return Ok(id);
            }
        }
        // Sortie ou format différents, flux invalidé ou fermé en pause : on repart d'un flux neuf.
        *guard = None;

        let slot: Slot = Arc::new(Mutex::new(Some((id, render))));
        let (stream, broken, generation) = open(slot.clone())?;
        log::debug!("▶️  Sortie partagée ouverte ({})", key.device);
        *guard = Some(Engine { key, config: *config, slot, paused, broken, generation, stream: Some(stream) });
        Ok(id)
    }

    /// Débranche la piste si c'est encore elle ; rend `false` sinon.
    fn detach(&self, id: u64) -> bool {
        let old = {
            let guard = self.engine();
            let Some(e) = guard.as_ref() else { return false };
            let mut slot = e.slot.lock().unwrap_or_else(|p| p.into_inner());
            if slot.as_ref().map(|(i, _)| *i) != Some(id) {
                return false;
            }
            slot.take()
        };
        drop(old);
        true
    }

    /// Aucune piste branchée depuis `id` : la sortie est rendue.
    fn close_if_idle(&self, id: u64) -> bool {
        let mut guard = self.engine();
        let idle = guard.as_ref().is_some_and(|e| {
            e.track().is_none() && self.next_id.load(Ordering::Relaxed) == id + 1
        });
        if idle {
            *guard = None;
        }
        idle
    }

    /// Pause ou reprise : rend son numéro, qui périme les précédents.
    fn bump(&self) -> u64 {
        self.pause_seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Délai de la pause `seq` écoulé : si elle dure encore, ferme le flux et le rend.
    fn suspend(&self, seq: u64) -> Option<S> {
        let mut guard = self.engine();
        let e = guard.as_mut()?;
        if self.pause_seq.load(Ordering::SeqCst) != seq
            || !e.paused.load(Ordering::SeqCst)
            || e.track().is_none()
        {
            return None;
        }
        e.suspend()
    }

    /// La reprise vaut encore : ni pause ni reprise depuis, même piste, flux toujours fermé.
    fn current(&self, e: &Engine<S>, r: &Reopen) -> bool {
        self.pause_seq.load(Ordering::SeqCst) == r.seq
            && !e.paused.load(Ordering::SeqCst)
            && e.stream.is_none()
            && Arc::ptr_eq(&e.slot, &r.slot)
            && e.track() == Some(r.id)
    }

    /// Reprise `seq` : rouvre hors du verrou le flux fermé en pause, s'il le faut encore.
    fn reopen(&self, seq: u64, try_open: impl FnOnce(&Reopen) -> Attempt<S>) -> Reopened {
        let _opening = self.opening();
        let r = {
            let guard = self.engine();
            let Some(e) = guard.as_ref() else { return Reopened::Stale };
            if self.pause_seq.load(Ordering::SeqCst) != seq || e.paused.load(Ordering::SeqCst) || e.stream.is_some() {
                return Reopened::Stale;
            }
            let Some(id) = e.track() else { return Reopened::Stale };
            Reopen { seq, id, device: e.key.device.clone(), config: e.config, slot: e.slot.clone() }
        };

        let attempt = try_open(&r);
        let mut guard = self.engine();
        let Some(e) = guard.as_mut().filter(|e| self.current(e, &r)) else {
            // Pause, arrêt ou autre piste pendant l'ouverture : le flux neuf est jeté, hors du verrou.
            drop(guard);
            drop(attempt);
            return Reopened::Stale;
        };
        match attempt {
            Some(Ok(((stream, broken, generation), name))) => {
                (e.stream, e.broken, e.generation) = (Some(stream), broken, generation);
                if name == r.device {
                    log::debug!("▶️  Sortie partagée rouverte à la reprise ({name})");
                } else {
                    // La clé suit la sortie réelle : la piste suivante retentera la sortie choisie.
                    e.key.device = name.clone();
                    log::warn!("🔁 Sortie '{}' absente à la reprise : lecture sur la sortie système '{name}'", r.device);
                    notify(&r.device, Some(name));
                }
                Reopened::Done
            }
            failed => {
                if let Some(Err(err)) = failed {
                    log::debug!("Réouverture de la sortie à la reprise : {err:?}");
                }
                Reopened::Retry(e.generation, r.device)
            }
        }
    }

    /// Rouvre un flux invalidé en gardant la piste branchée, un essai toutes les `every`.
    /// En pause, le flux est seulement fermé : la reprise le rouvrira.
    fn recover(
        &self,
        generation: u64,
        device_name: &str,
        every: Duration,
        mut try_open: impl FnMut(u32, &Slot, &cpal::StreamConfig) -> Attempt<S>,
    ) {
        for attempt in 1..=RECOVER_TRIES {
            std::thread::sleep(every);
            let _opening = self.opening();
            let mut guard = self.engine();
            // Fermé, ou déjà rouvert par une nouvelle piste : plus rien à faire.
            let Some(e) = guard.as_mut().filter(|e| e.generation == generation) else { return };
            if e.track().is_none() {
                *guard = None;
                return;
            }
            if e.paused.load(Ordering::SeqCst) {
                let stream = e.suspend();
                drop(guard);
                drop(stream);
                log::debug!("⏸  Sortie partagée invalidée en pause : rouverte à la reprise");
                return;
            }
            let Some(result) = try_open(attempt, &e.slot, &e.config) else { continue };
            match result {
                Ok(((stream, broken, generation), name)) => {
                    (e.stream, e.broken, e.generation) = (Some(stream), broken, generation);
                    if name == device_name {
                        log::warn!("🔁 Sortie partagée rouverte après invalidation ({name}, essai {attempt})");
                    } else {
                        // La clé suit la sortie réelle : la piste suivante retentera la sortie choisie.
                        e.key.device = name.clone();
                        log::warn!("🔁 Sortie '{device_name}' perdue : lecture sur la sortie système '{name}'");
                        notify(device_name, Some(name));
                    }
                    return;
                }
                Err(err) => log::debug!("Réouverture de la sortie, essai {attempt} : {err:?}"),
            }
        }
        log::error!("❌ Sortie '{device_name}' perdue, aucune sortie de relais : lecture arrêtée");
        notify(device_name, None);
    }

    /// Rend la sortie tout de suite, après une ouverture en cours.
    fn close(&self) -> bool {
        let _opening = self.opening();
        self.engine().take().is_some()
    }
}

static CORE: Core<cpal::Stream> = Core::new();
static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

fn next_generation() -> u64 {
    NEXT_GENERATION.fetch_add(1, Ordering::Relaxed)
}

/// Branche une piste ; ne rouvre le flux que si la sortie ou le format a changé, ou s'il était
/// fermé. `paused` est la pause du lecteur. Rend l'identifiant de la piste, à passer à [`detach`].
pub fn attach(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    device_name: &str,
    paused: Arc<AtomicBool>,
    render: RenderFn,
) -> Result<u64, AudioOutputError> {
    let key = EngineKey { device: device_name.to_string(), config: format!("{config:?}") };
    CORE.attach(key, config, paused, render, |slot| open(device, config, device_name, slot))
}

/// Ouvre et démarre un flux qui joue ce que contient `slot`.
fn open(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    device_name: &str,
    slot: Slot,
) -> Result<Opened<cpal::Stream>, AudioOutputError> {
    let generation = next_generation();
    let broken = Arc::new(AtomicBool::new(false));
    let cb_broken = broken.clone();
    let errors = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let name = device_name.to_string();

    let stream = device
        .build_output_stream(
            *config,
            move |output: &mut [f32], _| {
                // `try_lock` : le callback n'attend jamais ; au pire un tampon de silence au changement de piste.
                match slot.try_lock() {
                    Ok(mut g) => match g.as_mut() {
                        Some((_, render)) => render(output),
                        None => output.fill(0.0),
                    },
                    Err(_) => output.fill(0.0),
                }
            },
            move |err: cpal::Error| {
                use cpal::ErrorKind;
                // Flux perdu (0x88890004…) : rouvert à côté, une seule fois par flux.
                if !matches!(err.kind(), ErrorKind::Xrun | ErrorKind::DeviceChanged)
                    && !cb_broken.swap(true, Ordering::AcqRel)
                {
                    let name = name.clone();
                    std::thread::spawn(move || recover(generation, &name));
                }
                // 1re erreur, puis 1 sur 100, puis 1 sur 1000 (rafales de sous-débits sur VM).
                let n = errors.fetch_add(1, Ordering::Relaxed);
                if n == 0 || (n < 1000 && n.is_multiple_of(100)) || n.is_multiple_of(1000) {
                    log::error!("❌ Erreur audio (#{}): {:?}", n + 1, err);
                }
            },
            None,
        )
        .map_err(|e| AudioOutputError::BuildFailed(format!("build_output_stream: {e}")))?;
    stream
        .play()
        .map_err(|e| AudioOutputError::StartFailed(format!("stream.play: {e}")))?;
    Ok((stream, broken, generation))
}

/// La sortie du système et son nom complet.
fn system_output(host: &cpal::Host) -> Option<(cpal::Device, String)> {
    host.default_output_device()
        .and_then(|d| super::device_lookup::full_name(&d).map(|n| (d, n)))
}

/// Rouvre un flux invalidé en gardant la piste branchée : même sortie d'abord,
/// celle du système après 5 s ; rien après 15 s, l'interface arrête la lecture.
fn recover(generation: u64, device_name: &str) {
    CORE.recover(generation, device_name, RECOVER_EVERY, |attempt, slot, config| {
        // Le DAC peut mettre quelques secondes à réapparaître (câble, réinitialisation USB).
        let host = cpal::default_host();
        let (device, name) = match super::device_lookup::find(&host, device_name) {
            Some(device) => (device, device_name.to_string()),
            None if attempt > SAME_DEVICE_TRIES => system_output(&host)?,
            None => return None,
        };
        Some(open(&device, config, &name, slot.clone()).map(|o| (o, name)))
    });
}

/// Débranche la piste si c'est encore elle ; la sortie se ferme après [`IDLE_GRACE`] sans relève.
pub fn detach(id: u64) {
    if !CORE.detach(id) {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(IDLE_GRACE);
        if CORE.close_if_idle(id) {
            log::debug!("⏹  Sortie partagée rendue après inactivité");
        }
    });
}

/// Pause du lecteur : passé [`PAUSE_GRACE`], le flux est fermé et la sortie rendue.
pub fn pause() {
    let seq = CORE.bump();
    if !RELEASE_ON_PAUSE.load(Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(PAUSE_GRACE);
        // Réglage coupé pendant la pause : la sortie reste ouverte.
        if !RELEASE_ON_PAUSE.load(Ordering::Relaxed) {
            return;
        }
        if let Some(stream) = CORE.suspend(seq) {
            drop(stream);
            log::debug!("⏸  Sortie partagée rendue après une pause prolongée");
        }
    });
}

/// Reprise du lecteur : un flux fermé pendant la pause est rouvert, hors du fil appelant.
pub fn resume() {
    let seq = CORE.bump();
    std::thread::spawn(move || {
        let reopened = CORE.reopen(seq, |r| {
            // Même sortie si elle est là, sinon celle du système.
            let host = cpal::default_host();
            let (device, name) = match super::device_lookup::find(&host, &r.device) {
                Some(device) => (device, r.device.clone()),
                None => system_output(&host)?,
            };
            Some(open(&device, &r.config, &name, r.slot.clone()).map(|o| (o, name)))
        });
        if let Reopened::Retry(generation, device) = reopened {
            recover(generation, &device);
        }
    });
}

/// Rend la sortie tout de suite : avant une sortie exclusive ou DSD sur le même DAC.
pub fn close() {
    if CORE.close() {
        log::debug!("⏹  Sortie partagée fermée");
    }
}

#[cfg(test)]
mod tests;
