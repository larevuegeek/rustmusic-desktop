//! Moteur partagé persistant : un seul flux CPAL reste ouvert d'une piste à l'autre.
//!
//! Ouvrir un flux coûte jusqu'à 1,6 s sur certains DAC USB (Fosi K7). Chaque piste
//! branche ici sa fonction de rendu ; entre deux pistes, le flux joue du silence.
//! Il est rouvert si la sortie ou le format change, et fermé après un temps
//! d'inactivité, dès la pause ou avant une sortie exclusive. Invalidé en pleine
//! lecture (DAC USB réinitialisé…), il est rouvert et la piste reprend où elle était : sur la même
//! sortie si elle revient, sinon sur celle du système, sinon la lecture s'arrête.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crate::app::AppHandle;

use super::traits::AudioOutputError;
use super::types::PlaybackAtomics;

/// Rendu d'une piste : remplit le tampon demandé par la carte.
pub type RenderFn = Box<dyn FnMut(&mut [f32]) + Send>;

/// Sans piste branchée pendant ce délai, la sortie est rendue.
const IDLE_GRACE: Duration = Duration::from_secs(30);
/// Flux invalidé : un essai de réouverture toutes les 500 ms, pendant 15 s au plus.
const RECOVER_EVERY: Duration = Duration::from_millis(500);
const RECOVER_TRIES: u32 = 30;
/// Essais réservés à la même sortie (5 s) avant d'accepter celle du système.
const SAME_DEVICE_TRIES: u32 = 10;

static APP: OnceLock<AppHandle> = OnceLock::new();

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

struct Engine<S = cpal::Stream> {
    key: EngineKey,
    config: cpal::StreamConfig,
    slot: Slot,
    playback: PlaybackAtomics,
    broken: Arc<AtomicBool>,
    /// Change à chaque flux ouvert : une reprise visant un flux remplacé s'arrête.
    generation: u64,
    stream: Option<S>,
    recovering: bool,
}

impl<S> Engine<S> {
    fn wants_audio(&self) -> bool {
        !self.playback.is_paused.load(Ordering::SeqCst)
            && !self.playback.is_stopped.load(Ordering::SeqCst)
            && self
                .slot
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .is_some()
    }

    /// Garde le rendu et son curseur, mais invalide aussi toute reprise en attente.
    /// Le flux retourné est détruit hors du verrou global.
    fn suspend(&mut self) -> Option<S> {
        self.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        self.recovering = false;
        self.stream.take()
    }

    fn reopen_with(
        &mut self,
        current_format: Option<(u32, u16)>,
        open: impl FnOnce(Slot) -> Result<(S, Arc<AtomicBool>, u64), AudioOutputError>,
    ) -> Result<bool, AudioOutputError> {
        if !self.wants_audio() {
            return Ok(false);
        }
        // Le rendu est déjà au format de l'ancien flux. Le rouvrir tel quel
        // sous CoreAudio forcerait le casque à quitter son format d'appel.
        if let Some((rate, channels)) = current_format {
            if rate != self.config.sample_rate || channels != self.config.channels {
                return Err(AudioOutputError::NegotiationFailed(format!(
                    "output format changed from {} Hz / {} channels to {rate} Hz / {channels} channels",
                    self.config.sample_rate, self.config.channels
                )));
            }
        }
        let (stream, broken, generation) = open(self.slot.clone())?;
        // Une pause peut arriver pendant l'ouverture bloquante.
        if !self.wants_audio() {
            drop(stream);
            return Ok(false);
        }
        self.stream = Some(stream);
        self.broken = broken;
        self.generation = generation;
        self.recovering = false;
        Ok(true)
    }
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

fn engine() -> std::sync::MutexGuard<'static, Option<Engine>> {
    ENGINE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Branche une piste ; ne rouvre le flux que si la sortie ou le format a changé.
/// Rend l'identifiant de la piste, à passer à [`detach`].
pub fn attach(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    device_name: &str,
    render: RenderFn,
    playback: PlaybackAtomics,
) -> Result<u64, AudioOutputError> {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let key = EngineKey { device: device_name.to_string(), config: format!("{config:?}") };
    let mut guard = engine();

    if let Some(e) = guard.as_mut() {
        if e.key == key && e.stream.is_some() && !e.broken.load(Ordering::Acquire) {
            // L'ancienne piste est libérée hors du verrou du callback.
            let old = e.slot.lock().unwrap_or_else(|p| p.into_inner()).replace((id, render));
            e.playback = playback;
            drop(old);
            if !e.wants_audio() {
                let stream = e.suspend();
                drop(guard);
                drop(stream);
            }
            log::debug!("▶️  Sortie partagée réutilisée ({device_name})");
            return Ok(id);
        }
    }
    // Sortie ou format différents, ou flux invalidé : on repart d'un flux neuf.
    *guard = None;

    let slot: Slot = Arc::new(Mutex::new(Some((id, render))));
    let mut e = Engine {
        key,
        config: *config,
        slot,
        playback,
        broken: Arc::new(AtomicBool::new(false)),
        generation: NEXT_GENERATION.fetch_add(1, Ordering::Relaxed),
        stream: None,
        recovering: false,
    };
    e.reopen_with(None, |slot| open(device, config, device_name, slot))?;
    log::debug!("▶️  Sortie partagée ouverte ({device_name})");
    *guard = Some(e);
    Ok(id)
}

/// La pause rend le périphérique, sans perdre le tampon ni la position.
pub fn pause(paused: &Arc<AtomicBool>) {
    let stream = {
        let mut guard = engine();
        let Some(e) = guard
            .as_mut()
            .filter(|e| Arc::ptr_eq(&e.playback.is_paused, paused))
        else {
            return;
        };
        e.suspend()
    };
    drop(stream);
}

/// Seule une reprise explicite peut rouvrir le flux d'une piste mise en pause.
pub fn resume(paused: &Arc<AtomicBool>) {
    let request = {
        let mut guard = engine();
        let Some(e) = guard
            .as_mut()
            .filter(|e| Arc::ptr_eq(&e.playback.is_paused, paused))
        else {
            return;
        };
        if !e.wants_audio() || e.stream.is_some() || e.recovering {
            return;
        }
        e.recovering = true;
        (e.generation, e.key.device.clone(), e.config)
    };
    std::thread::spawn(move || recover(request.0, &request.1, &request.2));
}

/// Ouvre et démarre un flux qui joue ce que contient `slot`.
fn open(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    device_name: &str,
    slot: Slot,
) -> Result<(cpal::Stream, Arc<AtomicBool>, u64), AudioOutputError> {
    let generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
    let broken = Arc::new(AtomicBool::new(false));
    let cb_broken = broken.clone();
    let errors = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (name, cfg) = (device_name.to_string(), config.clone());

    let stream = device
        .build_output_stream(
            config.clone(),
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
                    let (name, cfg) = (name.clone(), cfg.clone());
                    std::thread::spawn(move || recover(generation, &name, &cfg));
                }
                // 1re erreur, puis 1 sur 100, puis 1 sur 1000 (rafales de sous-débits sur VM).
                let n = errors.fetch_add(1, Ordering::Relaxed);
                if n == 0 || (n < 1000 && n % 100 == 0) || n % 1000 == 0 {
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

/// Rouvre un flux invalidé en gardant la piste branchée : même sortie d'abord,
/// celle du système après 5 s ; rien après 15 s, l'interface arrête la lecture.
fn recover(generation: u64, device_name: &str, config: &cpal::StreamConfig) {
    // Libérer le flux invalidé avant toute recherche/réouverture. Une piste
    // en pause garde son rendu, mais ne sonde et ne rouvre aucun périphérique.
    let old = {
        let mut guard = engine();
        let Some(e) = guard.as_mut().filter(|e| e.generation == generation) else {
            return;
        };
        if !e.wants_audio() {
            let old = e.suspend();
            drop(guard);
            drop(old);
            return;
        }
        e.recovering = true;
        e.stream.take()
    };
    drop(old);
    for attempt in 1..=RECOVER_TRIES {
        std::thread::sleep(RECOVER_EVERY);
        let mut guard = engine();
        // Fermé, ou déjà rouvert par une nouvelle piste : plus rien à faire.
        let Some(e) = guard.as_mut().filter(|e| e.generation == generation) else { return };
        if !e.wants_audio() {
            e.suspend();
            return;
        }
        // Le DAC peut mettre quelques secondes à réapparaître (câble, réinitialisation USB).
        let host = cpal::default_host();
        let target = match super::device_lookup::find(&host, device_name) {
            Some(device) => Some((device, device_name.to_string())),
            None if attempt > SAME_DEVICE_TRIES => host
                .default_output_device()
                .and_then(|d| super::device_lookup::full_name(&d).map(|n| (d, n))),
            None => None,
        };
        let Some((device, name)) = target else { continue };
        // Lire le format courant ne touche pas au matériel. CPAL, à l'ouverture,
        // essaierait au contraire de restaurer l'ancien format physique.
        #[cfg(target_os = "macos")]
        let current_format = match device.default_output_config() {
            Ok(current) => Some((current.sample_rate(), current.channels())),
            Err(err) => {
                log::debug!("Format de sortie indisponible, essai {attempt} : {err}");
                continue;
            }
        };
        #[cfg(not(target_os = "macos"))]
        let current_format = None;
        match e.reopen_with(current_format, |slot| open(&device, config, &name, slot)) {
            Ok(true) => {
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
            Ok(false) => {
                e.suspend();
                return;
            }
            Err(AudioOutputError::NegotiationFailed(err)) => {
                e.recovering = false;
                drop(guard);
                log::warn!("Format de sortie modifié ({name:?}) : {err} ; reprise abandonnée");
                notify(device_name, None);
                return;
            }
            Err(err) => log::debug!("Réouverture de la sortie, essai {attempt} : {err:?}"),
        }
    }
    let mut guard = engine();
    let Some(e) = guard
        .as_mut()
        .filter(|e| e.generation == generation && e.wants_audio())
    else {
        return;
    };
    e.recovering = false;
    drop(guard);
    log::error!("❌ Sortie '{device_name}' perdue, aucune sortie de relais : lecture arrêtée");
    notify(device_name, None);
}

/// Débranche la piste si c'est encore elle ; la sortie se ferme après [`IDLE_GRACE`] sans relève.
pub fn detach(id: u64) {
    let old = {
        let guard = engine();
        let Some(e) = guard.as_ref() else { return };
        let mut slot = e.slot.lock().unwrap_or_else(|p| p.into_inner());
        if slot.as_ref().map(|(i, _)| *i) != Some(id) {
            return;
        }
        slot.take()
    };
    drop(old);

    std::thread::spawn(move || {
        std::thread::sleep(IDLE_GRACE);
        let mut guard = engine();
        let idle = guard.as_ref().is_some_and(|e| {
            e.slot.lock().unwrap_or_else(|p| p.into_inner()).is_none()
                && NEXT_ID.load(Ordering::Relaxed) == id + 1
        });
        if idle {
            *guard = None;
            log::debug!("⏹  Sortie partagée rendue après inactivité");
        }
    });
}

/// Rend la sortie tout de suite : avant une sortie exclusive ou DSD sur le même DAC.
pub fn close() {
    if engine().take().is_some() {
        log::debug!("⏹  Sortie partagée fermée");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU8, AtomicUsize};

    struct TestStream(Arc<AtomicUsize>);

    impl TestStream {
        fn open(live: &Arc<AtomicUsize>) -> Self {
            live.fetch_add(1, Ordering::SeqCst);
            Self(live.clone())
        }
    }

    impl Drop for TestStream {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }

    fn fixture() -> (Engine<TestStream>, Arc<AtomicUsize>) {
        let live = Arc::new(AtomicUsize::new(0));
        let config = cpal::StreamConfig {
            channels: 2,
            sample_rate: 44_100,
            buffer_size: cpal::BufferSize::Default,
        };
        let mut cursor = 0;
        let render: RenderFn = Box::new(move |out| {
            for sample in out {
                cursor += 1;
                *sample = cursor as f32;
            }
        });
        let engine = Engine {
            key: EngineKey {
                device: "headphones".into(),
                config: format!("{config:?}"),
            },
            config,
            slot: Arc::new(Mutex::new(Some((1, render)))),
            playback: PlaybackAtomics {
                is_paused: Arc::new(AtomicBool::new(false)),
                is_stopped: Arc::new(AtomicBool::new(false)),
                volume: Arc::new(AtomicU8::new(80)),
                current_position_frames: Arc::new(AtomicUsize::new(0)),
            },
            broken: Arc::new(AtomicBool::new(false)),
            generation: NEXT_GENERATION.fetch_add(1, Ordering::Relaxed),
            stream: Some(TestStream::open(&live)),
            recovering: false,
        };
        (engine, live)
    }

    fn next_sample(engine: &Engine<TestStream>) -> f32 {
        let mut out = [0.0];
        let mut slot = engine.slot.lock().unwrap();
        (slot.as_mut().unwrap().1)(&mut out);
        out[0]
    }

    #[test]
    fn pause_releases_device_and_resume_preserves_render_position() {
        let (mut e, live) = fixture();
        assert_eq!(next_sample(&e), 1.0);
        assert_eq!(next_sample(&e), 2.0);
        let old_generation = e.generation;
        e.playback.is_paused.store(true, Ordering::SeqCst);
        drop(e.suspend());
        assert_eq!(live.load(Ordering::SeqCst), 0);
        assert_ne!(e.generation, old_generation, "cancel old recovery workers");

        // Pendant l'appel, même des invalidations répétées ne doivent pas ouvrir
        // de flux ni tenter de restaurer le format musique sur le casque.
        for _ in 0..RECOVER_TRIES {
            assert!(!e
                .reopen_with(Some((16_000, 1)), |_| {
                    panic!("paused player must not reopen the device")
                })
                .unwrap());
        }
        e.playback.is_paused.store(false, Ordering::SeqCst);
        assert!(e
            .reopen_with(Some((44_100, 2)), |_| Ok((
                TestStream::open(&live),
                Arc::new(AtomicBool::new(false)),
                NEXT_GENERATION.fetch_add(1, Ordering::Relaxed),
            )))
            .unwrap());
        assert_eq!(live.load(Ordering::SeqCst), 1);
        assert_eq!(
            next_sample(&e),
            3.0,
            "resume uses the existing render state"
        );
    }

    #[test]
    fn recovery_does_not_force_music_format_over_call_format() {
        let (mut e, live) = fixture();
        drop(e.suspend());
        let result = e.reopen_with(Some((16_000, 1)), |_| {
            panic!("must not ask CPAL to restore 44.1 kHz over an active call")
        });
        assert!(matches!(
            result,
            Err(AudioOutputError::NegotiationFailed(_))
        ));
        assert_eq!(live.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn pause_during_open_discards_the_new_stream() {
        let (mut e, live) = fixture();
        drop(e.suspend());
        let paused = e.playback.is_paused.clone();
        assert!(!e
            .reopen_with(None, |_| {
                let stream = TestStream::open(&live);
                paused.store(true, Ordering::SeqCst);
                Ok((stream, Arc::new(AtomicBool::new(false)), 0))
            })
            .unwrap());
        assert!(e.stream.is_none());
        assert_eq!(live.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn stopped_or_detached_tracks_do_not_recover() {
        let (mut e, live) = fixture();
        drop(e.suspend());
        e.playback.is_stopped.store(true, Ordering::SeqCst);
        assert!(!e.reopen_with(None, |_| panic!("stopped track")).unwrap());
        e.playback.is_stopped.store(false, Ordering::SeqCst);
        e.slot.lock().unwrap().take();
        assert!(!e.reopen_with(None, |_| panic!("detached track")).unwrap());
        assert_eq!(live.load(Ordering::SeqCst), 0);
    }
}
