//! Pause prolongée du moteur partagé, sur des flux factices : aucune carte son n'est ouverte,
//! sauf par le test ignoré du bas.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use ringbuf::traits::Split;

use super::super::cpal_symphonia::render_fn;
use super::super::types::{PlaybackAtomics, SymphoniaSharedState};
use super::*;

/// Flux factice : compte ses fermetures.
struct Fake(Arc<AtomicUsize>);

impl Drop for Fake {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

const DAC: &str = "Fosi K7";

fn config() -> cpal::StreamConfig {
    cpal::StreamConfig { channels: 2, sample_rate: 44_100, buffer_size: cpal::BufferSize::Default }
}

fn key(device: &str) -> EngineKey {
    EngineKey { device: device.into(), config: format!("{:?}", config()) }
}

/// Un moteur à flux factices, et la pause du lecteur.
struct Bench {
    core: Core<Fake>,
    paused: Arc<AtomicBool>,
    opened: AtomicUsize,
    closed: Arc<AtomicUsize>,
}

impl Bench {
    fn new() -> Self {
        Self {
            core: Core::new(),
            paused: Arc::new(AtomicBool::new(false)),
            opened: AtomicUsize::new(0),
            closed: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn stream(&self) -> Opened<Fake> {
        self.opened.fetch_add(1, Ordering::SeqCst);
        (Fake(self.closed.clone()), Arc::new(AtomicBool::new(false)), next_generation())
    }

    /// Ouverture réussie sur `device`.
    fn on(&self, device: &str) -> Attempt<Fake> {
        Some(Ok((self.stream(), device.to_string())))
    }

    fn attach(&self, render: RenderFn) -> u64 {
        self.core.attach(key(DAC), &config(), self.paused.clone(), render, |_| Ok(self.stream())).unwrap()
    }

    fn opened(&self) -> usize {
        self.opened.load(Ordering::SeqCst)
    }

    /// Flux ouverts encore vivants.
    fn live(&self) -> usize {
        self.opened() - self.closed.load(Ordering::SeqCst)
    }

    fn is_open(&self) -> bool {
        self.core.engine().as_ref().is_some_and(|e| e.stream.is_some())
    }

    fn track(&self) -> Option<u64> {
        self.core.engine().as_ref().and_then(|e| e.track())
    }

    fn generation(&self) -> u64 {
        self.core.engine().as_ref().unwrap().generation
    }

    /// Un tampon de `frames` trames tel que la carte le demanderait ; `None` sans flux ouvert.
    fn callback(&self, frames: usize) -> Option<Vec<f32>> {
        let guard = self.core.engine();
        let e = guard.as_ref()?;
        e.stream.as_ref()?;
        let mut out = vec![0.0; frames * 2];
        if let Some((_, render)) = e.slot.lock().unwrap().as_mut() {
            render(&mut out);
        }
        Some(out)
    }

    /// Ce que fait `AudioPlayer::pause` : drapeau, puis numéro du minuteur.
    fn pause(&self) -> u64 {
        self.paused.store(true, Ordering::SeqCst);
        self.core.bump()
    }

    fn resume(&self) -> u64 {
        self.paused.store(false, Ordering::SeqCst);
        self.core.bump()
    }

    /// Le minuteur de la pause `seq` arrive à échéance.
    fn grace_elapsed(&self, seq: u64) -> bool {
        self.core.suspend(seq).is_some()
    }
}

/// Rendu qui numérote ses échantillons et respecte la pause, comme le vrai.
fn counter(paused: Arc<AtomicBool>) -> RenderFn {
    let mut n = 0.0f32;
    Box::new(move |out: &mut [f32]| {
        if paused.load(Ordering::Relaxed) {
            out.fill(0.0);
            return;
        }
        for s in out {
            n += 1.0;
            *s = n;
        }
    })
}

/// La vraie fonction de rendu, en tampon complet, et ses repères.
struct Track {
    cursor: Arc<AtomicUsize>,
    position: Arc<AtomicUsize>,
    seek_flush: Arc<AtomicBool>,
    pending_seek: Arc<AtomicUsize>,
    len: usize,
}

fn track(paused: Arc<AtomicBool>, frames: usize) -> (Track, RenderFn) {
    let (_, consumer) = ringbuf::HeapRb::<f32>::new(16).split();
    let data: Vec<f32> = (0..frames * 2).map(|i| (i % 100) as f32 / 1000.0).collect();
    let atomics = PlaybackAtomics {
        is_paused: paused,
        is_stopped: Arc::new(AtomicBool::new(false)),
        volume: Arc::new(AtomicU8::new(100)),
        current_position_frames: Arc::new(AtomicUsize::new(0)),
    };
    let shared = SymphoniaSharedState {
        full_buffer_data: Arc::new(RwLock::new(data.into())),
        full_buffer_cursor: Arc::new(AtomicUsize::new(0)),
        is_full_buffer_ready: Arc::new(AtomicBool::new(true)),
        current_source: Arc::new(AtomicU8::new(1)),
        seek_flush: Arc::new(AtomicBool::new(false)),
        pending_seek_frames: Arc::new(AtomicUsize::new(usize::MAX)),
        output_channels: 2,
        promotion_armed: Arc::new(AtomicBool::new(false)),
        loops: Arc::new(crate::core::audio_player::track_loop::TrackLoop::new(44_100)),
    };
    let t = Track {
        cursor: shared.full_buffer_cursor.clone(),
        position: atomics.current_position_frames.clone(),
        seek_flush: shared.seek_flush.clone(),
        pending_seek: shared.pending_seek_frames.clone(),
        len: frames * 2,
    };
    (t, Box::new(render_fn(consumer, atomics, shared, 1.0, 44_100)))
}

impl Track {
    /// (curseur en échantillons, position en trames).
    fn at(&self) -> (usize, usize) {
        (self.cursor.load(Ordering::SeqCst), self.position.load(Ordering::SeqCst))
    }

    /// Le saut tel que l'écrit la boucle de fin de lecture (Phase 6).
    fn seek(&self, frames: usize) {
        self.cursor.store(frames * 2, Ordering::Release);
        self.pending_seek.store(frames, Ordering::Release);
        self.position.store(frames, Ordering::Release);
        self.seek_flush.store(true, Ordering::Release);
    }
}

/// Boucle A-B, titre suivant prêt à prendre la main : la boucle tourne, puis, retirée, laisse
/// le titre s'enchaîner sans blanc.
#[test]
fn a_loop_holds_the_next_track_until_it_is_removed() {
    use crate::core::audio_player::preload;
    let (_, consumer) = ringbuf::HeapRb::<f32>::new(16).split();
    let atomics = PlaybackAtomics {
        is_paused: Arc::default(),
        is_stopped: Arc::default(),
        volume: Arc::new(AtomicU8::new(100)),
        current_position_frames: Arc::default(),
    };
    let position = atomics.current_position_frames.clone();
    let shared = SymphoniaSharedState {
        full_buffer_data: Arc::new(RwLock::new(vec![0.25; 88_200 * 2].into())),
        full_buffer_cursor: Arc::default(),
        is_full_buffer_ready: Arc::new(AtomicBool::new(true)),
        current_source: Arc::new(AtomicU8::new(1)),
        seek_flush: Arc::default(),
        pending_seek_frames: Arc::new(AtomicUsize::new(usize::MAX)),
        output_channels: 2,
        promotion_armed: Arc::new(AtomicBool::new(true)),
        loops: Arc::new(crate::core::audio_player::track_loop::TrackLoop::new(44_100)),
    };
    shared.loops.set_ended(true);
    shared.loops.set(Some((0.5, None)));
    preload::test_ready("suivant.flac", vec![0.75; 88_200 * 2]);
    let loops = shared.loops.clone();
    let mut render = render_fn(consumer, atomics, shared, 1.0, 44_100);
    let mut out = vec![0.0; 4_410 * 2];
    for _ in 0..60 {
        render(&mut out);
        assert!(out.iter().all(|s| *s == 0.25), "blanc, ou titre suivant, dans la boucle");
        assert!(position.load(Ordering::SeqCst) <= 88_200);
    }
    assert!(preload::is_ready() && !preload::promotion_pending());
    loops.set(None);
    let mut heard = Vec::new();
    for _ in 0..25 {
        render(&mut out);
        heard.extend_from_slice(&out);
    }
    assert!(heard.iter().all(|s| *s != 0.0), "un blanc à l'enchaînement");
    assert_eq!(heard.last(), Some(&0.75));
    assert!(preload::take_promotion().is_some_and(|p| p.path.ends_with("suivant.flac")));
}

#[test]
fn short_pause_keeps_the_stream_and_resumes_in_place() {
    let b = Bench::new();
    let (t, render) = track(b.paused.clone(), 10_000);
    b.attach(render);
    b.callback(512);
    assert_eq!(t.at(), (1024, 512));

    let s = b.pause();
    assert!(b.callback(512).unwrap().iter().all(|&x| x == 0.0));
    assert_eq!(t.at(), (1024, 512));
    let r = b.resume();
    assert_eq!(b.core.reopen(r, |_| unreachable!("flux encore ouvert")), Reopened::Stale);
    assert!(!b.grace_elapsed(s), "minuteur annulé par la reprise");

    b.callback(512);
    assert_eq!(t.at(), (2048, 1024));
    assert_eq!((b.opened(), b.live()), (1, 1));
}

#[test]
fn long_pause_closes_the_stream_and_resume_restarts_at_the_same_sample() {
    let b = Bench::new();
    let id = b.attach(counter(b.paused.clone()));
    assert_eq!(b.callback(4).unwrap(), (1..=8).map(|n| n as f32).collect::<Vec<_>>());

    let s = b.pause();
    b.callback(4);
    assert!(b.grace_elapsed(s));
    assert!(!b.is_open() && b.live() == 0, "sortie rendue");
    assert!(b.callback(4).is_none());
    assert_eq!(b.track(), Some(id), "la piste reste branchée");

    let r = b.resume();
    let reopened = b.core.reopen(r, |o| {
        assert_eq!((o.device.as_str(), format!("{:?}", o.config)), (DAC, format!("{:?}", config())));
        b.on(DAC)
    });
    assert_eq!(reopened, Reopened::Done);
    assert_eq!(b.live(), 1);
    assert_eq!(b.callback(2).unwrap(), vec![9.0, 10.0, 11.0, 12.0], "ni saut ni répétition");
}

#[test]
fn long_pause_keeps_the_position_of_the_real_render_up_to_the_end() {
    let b = Bench::new();
    let (t, render) = track(b.paused.clone(), 2048);
    b.attach(render);
    b.callback(512);
    let s = b.pause();
    assert!(b.grace_elapsed(s));
    assert_eq!(t.at(), (1024, 512), "rien ne bouge flux fermé");

    let r = b.resume();
    assert_eq!(b.core.reopen(r, |_| b.on(DAC)), Reopened::Done);
    b.callback(512);
    assert_eq!(t.at(), (2048, 1024));
    // Fin de piste juste après : le curseur s'arrête au bout, le reste est du silence.
    b.callback(1024);
    let tail = b.callback(512).unwrap();
    assert_eq!(t.at().0, t.len);
    assert!(tail.iter().all(|&x| x == 0.0));
    assert_eq!(b.live(), 1);
}

#[test]
fn seek_during_a_short_pause_lands_on_the_target() {
    let b = Bench::new();
    let (t, render) = track(b.paused.clone(), 10_000);
    b.attach(render);
    b.callback(512);
    b.pause();
    t.seek(6000);
    b.callback(512);
    assert!(t.seek_flush.load(Ordering::SeqCst), "le saut attend la reprise");
    b.resume();
    b.callback(512);
    assert_eq!(t.at(), (12_000, 6000));
    b.callback(512);
    assert_eq!(t.at(), (13_024, 6512));
}

#[test]
fn seek_during_a_long_pause_lands_on_the_target() {
    let b = Bench::new();
    let (t, render) = track(b.paused.clone(), 10_000);
    b.attach(render);
    b.callback(512);
    let s = b.pause();
    assert!(b.grace_elapsed(s));
    t.seek(6000);
    t.seek(300);
    assert_eq!(t.at(), (600, 300), "position affichée tout de suite");

    let r = b.resume();
    assert_eq!(b.core.reopen(r, |_| b.on(DAC)), Reopened::Done);
    b.callback(512);
    assert_eq!(t.at(), (600, 300));
    b.callback(512);
    assert_eq!(t.at(), (1624, 812));
}

#[test]
fn resume_after_a_new_pause_reopens_nothing() {
    let b = Bench::new();
    b.attach(counter(b.paused.clone()));
    let s = b.pause();
    assert!(b.grace_elapsed(s));
    let r = b.resume();
    b.pause();
    assert_eq!(b.core.reopen(r, |_| unreachable!("reprise périmée")), Reopened::Stale);
    assert!(!b.is_open() && b.live() == 0);
}

#[test]
fn resume_after_stop_or_another_track_reopens_nothing() {
    // Arrêt pendant la pause prolongée : la piste est débranchée.
    let b = Bench::new();
    let id = b.attach(counter(b.paused.clone()));
    let s = b.pause();
    assert!(b.grace_elapsed(s));
    assert!(b.core.detach(id));
    let r = b.resume();
    assert_eq!(b.core.reopen(r, |_| unreachable!("piste arrêtée")), Reopened::Stale);
    assert_eq!(b.live(), 0);

    // Une autre piste a pris la place : la reprise de l'ancienne ne fait rien.
    let b = Bench::new();
    let id = b.attach(counter(b.paused.clone()));
    let s = b.pause();
    assert!(b.grace_elapsed(s));
    let r = b.resume();
    assert!(b.core.detach(id));
    b.attach(counter(b.paused.clone()));
    assert_eq!(b.core.reopen(r, |_| unreachable!("autre piste")), Reopened::Stale);
    assert_eq!(b.live(), 1);
}

#[test]
fn pause_during_the_reopening_throws_the_new_stream_away() {
    let b = Bench::new();
    b.attach(counter(b.paused.clone()));
    let s = b.pause();
    assert!(b.grace_elapsed(s));
    let r = b.resume();
    let reopened = b.core.reopen(r, |_| {
        // Pause pendant l'ouverture bloquante.
        b.pause();
        b.on(DAC)
    });
    assert_eq!(reopened, Reopened::Stale);
    assert_eq!((b.opened(), b.live()), (2, 0), "flux neuf jeté");
    assert!(b.callback(4).is_none());

    let r = b.resume();
    assert_eq!(b.core.reopen(r, |_| b.on(DAC)), Reopened::Done);
    assert_eq!(b.callback(1).unwrap(), vec![1.0, 2.0]);
}

#[test]
fn invalidation_while_paused_reopens_nothing_until_resume() {
    let b = Bench::new();
    let id = b.attach(counter(b.paused.clone()));
    b.callback(1);
    let s = b.pause();
    // DAC débranché pendant une pause courte : fermé, pas rouvert.
    b.core.recover(b.generation(), DAC, Duration::ZERO, |_, _, _| unreachable!("en pause"));
    assert!(!b.is_open() && b.live() == 0);
    assert_eq!(b.track(), Some(id));
    assert!(!b.grace_elapsed(s), "déjà fermé");

    // Reprise sans le DAC : la sortie du système prend le relais.
    let r = b.resume();
    assert_eq!(b.core.reopen(r, |_| b.on("Haut-parleurs")), Reopened::Done);
    assert_eq!(b.core.engine().as_ref().unwrap().key.device, "Haut-parleurs");
    assert_eq!(b.callback(1).unwrap(), vec![3.0, 4.0]);

    // La piste suivante retente le DAC choisi.
    assert!(b.core.detach(id));
    b.attach(counter(b.paused.clone()));
    assert_eq!((b.opened(), b.live()), (3, 1));
}

#[test]
fn resume_cancels_the_pause_timer() {
    let b = Bench::new();
    b.attach(counter(b.paused.clone()));
    let s = b.pause();
    b.resume();
    assert!(!b.grace_elapsed(s));
    assert!(b.is_open());
}

#[test]
fn pause_resume_pause_counts_from_the_last_pause() {
    let b = Bench::new();
    b.attach(counter(b.paused.clone()));
    let first = b.pause();
    b.resume();
    let last = b.pause();
    assert!(!b.grace_elapsed(first), "pas de fermeture trop tôt");
    assert!(b.is_open());
    assert!(b.grace_elapsed(last));
    assert!(!b.is_open());
}

#[test]
fn idle_grace_and_exclusive_close_are_unchanged() {
    // En pause, la piste reste branchée : l'inactivité ne ferme rien.
    let b = Bench::new();
    let id = b.attach(counter(b.paused.clone()));
    b.pause();
    assert!(!b.core.close_if_idle(id));
    assert!(b.core.detach(id));
    assert!(b.core.close_if_idle(id));
    assert!(b.core.engine().is_none());

    // Piste débranchée avant la fin de la pause : c'est l'inactivité qui ferme.
    let b = Bench::new();
    let id = b.attach(counter(b.paused.clone()));
    let s = b.pause();
    assert!(b.core.detach(id));
    assert!(!b.grace_elapsed(s));
    assert!(b.is_open());
    assert!(b.core.close_if_idle(id));

    // Sortie exclusive pendant une pause prolongée : le moteur part, la reprise ne rouvre rien.
    let b = Bench::new();
    b.attach(counter(b.paused.clone()));
    let s = b.pause();
    assert!(b.grace_elapsed(s));
    assert!(b.core.close());
    let r = b.resume();
    assert_eq!(b.core.reopen(r, |_| unreachable!("moteur fermé")), Reopened::Stale);
    assert!(!b.core.close());
}

#[test]
fn next_track_during_a_long_pause_opens_a_single_stream() {
    let b = Bench::new();
    let id = b.attach(counter(b.paused.clone()));
    let s = b.pause();
    assert!(b.grace_elapsed(s));
    // Arrêt (pause levée sans reprise), puis la piste suivante.
    b.paused.store(false, Ordering::SeqCst);
    assert!(b.core.detach(id));
    b.attach(counter(b.paused.clone()));
    assert_eq!((b.opened(), b.live()), (2, 1));
    assert!(!b.grace_elapsed(s), "l'ancien minuteur ne ferme pas la nouvelle piste");
    assert_eq!(b.callback(1).unwrap(), vec![1.0, 2.0]);
}

#[test]
fn next_track_right_after_resume_reuses_the_reopened_stream() {
    let b = Bench::new();
    let id = b.attach(counter(b.paused.clone()));
    let s = b.pause();
    assert!(b.grace_elapsed(s));
    let r = b.resume();
    assert_eq!(b.core.reopen(r, |_| b.on(DAC)), Reopened::Done);
    assert!(b.core.detach(id));
    b.attach(counter(b.paused.clone()));
    assert_eq!((b.opened(), b.live()), (2, 1));
}

#[test]
fn pause_during_the_track_start_keeps_its_timer() {
    let b = Bench::new();
    let mut seq = 0;
    b.core
        .attach(key(DAC), &config(), b.paused.clone(), counter(b.paused.clone()), |_| {
            seq = b.pause();
            Ok(b.stream())
        })
        .unwrap();
    assert!(b.is_open());
    assert!(b.grace_elapsed(seq));
}

#[test]
fn failed_reopening_hands_over_to_the_recovery() {
    let b = Bench::new();
    b.attach(counter(b.paused.clone()));
    let s = b.pause();
    assert!(b.grace_elapsed(s));
    let r = b.resume();
    let Reopened::Retry(generation, device) = b.core.reopen(r, |_| None) else { panic!("relais attendu") };
    assert_eq!((generation, device.as_str()), (b.generation(), DAC));
    b.core.recover(generation, &device, Duration::ZERO, |_, _, _| b.on(DAC));
    assert_eq!(b.callback(1).unwrap(), vec![1.0, 2.0]);
}

#[test]
fn recovery_while_playing_is_unchanged() {
    let b = Bench::new();
    b.attach(counter(b.paused.clone()));
    b.callback(1);
    b.core.recover(b.generation(), DAC, Duration::ZERO, |_, _, _| b.on(DAC));
    assert_eq!((b.opened(), b.live()), (2, 1));
    assert_eq!(b.callback(1).unwrap(), vec![3.0, 4.0]);
}

/// Sur la vraie sortie du système : `cargo test --lib real_long_pause -- --ignored --nocapture`.
#[test]
#[ignore = "joue sur la vraie carte son"]
fn real_long_pause_on_the_sound_card() {
    let core: Core<cpal::Stream> = Core::new();
    let host = cpal::default_host();
    let (device, name) = system_output(&host).expect("sortie du système");
    let supported = device.default_output_config().unwrap();
    let config = cpal::StreamConfig {
        channels: supported.channels(),
        sample_rate: supported.sample_rate(),
        buffer_size: cpal::BufferSize::Default,
    };
    let paused = Arc::new(AtomicBool::new(false));
    let played = Arc::new(AtomicUsize::new(0));
    let (p, n) = (paused.clone(), played.clone());
    let (channels, rate) = (config.channels as usize, config.sample_rate as f32);
    // La 440 Hz, très bas.
    let render: RenderFn = Box::new(move |out: &mut [f32]| {
        if p.load(Ordering::Relaxed) {
            out.fill(0.0);
            return;
        }
        for frame in out.chunks_mut(channels) {
            let i = n.fetch_add(1, Ordering::Relaxed);
            frame.fill((i as f32 * 440.0 * std::f32::consts::TAU / rate).sin() * 0.05);
        }
    });
    let key = EngineKey { device: name.clone(), config: format!("{config:?}") };
    core.attach(key, &config, paused.clone(), render, |slot| open(&device, &config, &name, slot)).unwrap();
    std::thread::sleep(Duration::from_secs(1));

    paused.store(true, Ordering::SeqCst);
    let s = core.bump();
    std::thread::sleep(Duration::from_millis(200));
    drop(core.suspend(s).expect("flux fermé"));
    let frozen = played.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(played.load(Ordering::SeqCst), frozen, "rien ne joue flux fermé");

    paused.store(false, Ordering::SeqCst);
    let r = core.bump();
    let reopened = core.reopen(r, |o| Some(open(&device, &o.config, &name, o.slot.clone()).map(|x| (x, name.clone()))));
    assert_eq!(reopened, Reopened::Done);
    std::thread::sleep(Duration::from_secs(1));
    assert!(played.load(Ordering::SeqCst) > frozen + (rate as usize) / 2, "la tonalité reprend");
    assert!(core.close());
}
