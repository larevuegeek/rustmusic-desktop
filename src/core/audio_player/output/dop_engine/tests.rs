use super::*;
use crate::core::audio_decoder::dsd::dsd_loop::LoopedDsd;
use crate::core::audio_decoder::error::DecodeError;
use crate::core::audio_player::track_loop::TrackLoop;
use ringbuf::traits::Consumer;

const DAC: &str = "YULONG Audio DSD DAC OT";

#[test]
fn keeps_engine_dac_without_choice() {
    assert_eq!(output_to_keep(None, Some(DAC.into())).as_deref(), Some(DAC));
}

#[test]
fn chosen_output_wins_over_engine() {
    assert_eq!(output_to_keep(Some("Fosi Audio K7".into()), Some(DAC.into())).as_deref(), Some("Fosi Audio K7"));
}

#[test]
fn follows_system_output_without_engine() {
    assert_eq!(output_to_keep(None, None), None);
}

/// Lecteur DSD factice : chaque octet vaut la seconde qu'il joue.
struct Seconds(f64);

impl DsdContainerReader for Seconds {
    fn sample_rate(&self) -> u32 {
        2_822_400
    }
    fn channel_count(&self) -> u8 {
        2
    }
    fn duration_seconds(&self) -> f64 {
        60.0
    }
    fn read_next_blocks(&mut self) -> Result<Option<Vec<Vec<u8>>>, DecodeError> {
        let block = vec![self.0 as u8; 4096];
        self.0 += 4096.0 * 8.0 / 2_822_400.0;
        Ok(Some(vec![block.clone(), block]))
    }
    fn seek_to_seconds(&mut self, seconds: f64) -> Result<f64, DecodeError> {
        self.0 = seconds;
        Ok(seconds)
    }
}

fn looped(inner: impl DsdContainerReader + Send + 'static) -> (Box<dyn DsdContainerReader + Send>, Arc<DsdLoopState>) {
    let bounds = Arc::new(TrackLoop::new(inner.sample_rate() / 16));
    let (reader, state) = LoopedDsd::new(Box::new(inner), bounds);
    (Box::new(reader), state)
}

fn engine_without_dac(carrier_rate: u32) -> (DopEngine, ringbuf::HeapCons<i32>) {
    let (producer, consumer) = HeapRb::<i32>::new(carrier_rate as usize * 2).split();
    let ctl = DopRenderCtl {
        is_paused: Arc::default(),
        render_stop: Arc::default(),
        music_frames_played: Arc::default(),
        seek_flush: Arc::default(),
        drain_request: Arc::default(),
        audio_started: Arc::default(),
        started_ok: Arc::default(),
    };
    let engine = DopEngine {
        carrier_rate,
        channels: 2,
        device_name: DAC.into(),
        producer: Arc::new(Mutex::new(producer)),
        ctl,
        render_handle: None,
        decoder_stop: Arc::default(),
        decoder_handle: None,
        decoder_done: Arc::default(),
        generation: next_generation(),
    };
    (engine, consumer)
}

/// Reprise dans les 5 s qui suivent un arrêt : le watchdog de l'ancien moteur laisse le neuf.
#[test]
fn a_new_engine_is_never_mistaken_for_the_old_one() {
    let first_track = || {
        let (mut engine, _consumer) = engine_without_dac(176_400);
        let (track, loops) = looped(Seconds(0.0));
        engine.begin_track(track, true, Arc::new(AtomicU64::new(u64::MAX)), Arc::default(), loops);
        let generation = engine.generation;
        engine.stop();
        generation
    };
    assert_ne!(first_track(), first_track());
}

/// Un DAC factice qui met `opening` à s'ouvrir, puis rend la main sur `render_stop`.
fn slow_dac(ctl: &DopRenderCtl, opening: Duration) -> RenderThread {
    let ctl = ctl.clone();
    std::thread::spawn(move || {
        std::thread::sleep(opening);
        ctl.started_ok.store(true, Ordering::Relaxed);
        while !ctl.render_stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    })
}

#[test]
fn a_slow_dac_is_waited_for() {
    let ctl = engine_without_dac(176_400).0.ctl;
    let abandoned = Mutex::new(None);
    let opened = wait_until_open(slow_dac(&ctl, Duration::from_millis(200)), &ctl, &AtomicBool::new(false), OPEN_TIMEOUT, &abandoned);
    ctl.render_stop.store(true, Ordering::Relaxed);
    assert!(opened.unwrap().join().unwrap().is_ok());
    assert!(abandoned.lock().unwrap().is_none());
}

/// Stop pendant l'ouverture : rendu tout de suite, et la piste suivante attend le DAC.
#[test]
fn stopping_while_opening_returns_at_once_and_the_next_track_waits() {
    let ctl = engine_without_dac(176_400).0.ctl;
    let abandoned = Mutex::new(None);
    let began = Instant::now();
    let opened = wait_until_open(slow_dac(&ctl, Duration::from_millis(400)), &ctl, &AtomicBool::new(true), OPEN_TIMEOUT, &abandoned);
    assert!(opened.is_err());
    assert!(began.elapsed() < Duration::from_millis(200));
    wait_for_abandoned(&abandoned, OPEN_TIMEOUT);
    assert!(began.elapsed() >= Duration::from_millis(400), "le DAC est encore pris");
}

#[test]
fn a_frozen_driver_does_not_block_forever() {
    let ctl = engine_without_dac(176_400).0.ctl;
    let abandoned = Mutex::new(None);
    let dac = slow_dac(&ctl, Duration::from_secs(2));
    let began = Instant::now();
    let opened = wait_until_open(dac, &ctl, &AtomicBool::new(false), Duration::from_millis(50), &abandoned);
    assert!(opened.unwrap_err().contains("timeout"));
    wait_for_abandoned(&abandoned, Duration::from_millis(50));
    assert!(began.elapsed() < Duration::from_secs(1));
}

/// Reprise après une pause prolongée : le moteur neuf part de la position demandée, et le
/// début du morceau n'arrive jamais au DAC.
#[test]
fn a_track_starts_at_the_requested_position() {
    let carrier = 176_400;
    let (mut engine, mut consumer) = engine_without_dac(carrier);
    let ctl = engine.ctl.clone();
    let render = ctl.clone();
    // Un DAC factice : vide l'anneau sur demande, puis écoute.
    let dac = std::thread::spawn(move || {
        let mut heard = Vec::new();
        while !render.render_stop.load(Ordering::Relaxed) {
            for flush in [&render.drain_request, &render.seek_flush] {
                if flush.load(Ordering::Acquire) {
                    consumer.clear();
                    flush.store(false, Ordering::Release);
                }
            }
            if render.audio_started.load(Ordering::Relaxed) {
                heard.extend(consumer.pop_iter());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        heard
    });
    let start = Arc::new(AtomicU64::new(42f64.to_bits()));
    let (track, loops) = looped(Seconds(0.0));
    engine.begin_track(track, true, start, Arc::new(AtomicU64::new(60f64.to_bits())), loops);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(ctl.music_frames_played.load(Ordering::Relaxed), 42 * carrier as usize);
    ctl.audio_started.store(true, Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(100));
    engine.end_current_track(false);
    engine.stop();
    let heard = dac.join().unwrap();
    assert!(!heard.is_empty());
    let first = (heard[0] >> 16) as u8;
    let expected = DopEncoder::new(2, true).encode_blocks(&[vec![42; 4], vec![42; 4]])[0];
    assert_eq!(first, (expected >> 16) as u8, "le son part de 42 s");
}

/// Disque lent : le morceau suivant tarde à s'ouvrir, le DAC n'est pas rendu.
#[test]
fn a_track_being_prepared_keeps_the_dac() {
    assert_eq!(watch_verdict(true, 1, Duration::from_secs(30)), Watch::Wait);
}

#[test]
fn an_idle_engine_is_closed_after_five_seconds() {
    assert_eq!(watch_verdict(true, 0, Duration::from_secs(4)), Watch::Wait);
    assert_eq!(watch_verdict(true, 0, IDLE_CLOSE), Watch::Close);
}

#[test]
fn the_watchdog_leaves_a_newer_track() {
    assert_eq!(watch_verdict(false, 0, Duration::from_secs(60)), Watch::Leave);
}

#[test]
fn the_ring_holds_twenty_seconds_of_dsd64_in_whole_frames() {
    let capacity = ring_capacity(176_400, 2);
    assert_eq!(capacity, 176_400 * 2 * 20);
    assert_eq!(ring_capacity(1_411_200, 6) % 6, 0);
    assert!(ring_capacity(1_411_200, 2) <= RING_MAX_SAMPLES);
}

#[test]
fn a_frozen_position_is_reported_once_it_moves_again() {
    let t0 = Instant::now();
    let mut watch = StallWatch::new();
    assert_eq!(watch.observe(100, true, t0), None);
    assert_eq!(watch.observe(100, true, t0 + Duration::from_millis(50)), None);
    assert_eq!(watch.observe(100, true, t0 + Duration::from_secs(5)), None);
    let gap = watch.observe(200, true, t0 + Duration::from_millis(5050)).unwrap();
    assert_eq!(gap, Duration::from_secs(5));
}

#[test]
fn pauses_and_short_refills_are_not_gaps() {
    let t0 = Instant::now();
    let mut watch = StallWatch::new();
    watch.observe(100, true, t0);
    watch.observe(100, true, t0 + Duration::from_millis(50));
    assert_eq!(watch.observe(200, true, t0 + Duration::from_millis(150)), None);
    watch.observe(200, true, t0 + Duration::from_millis(200));
    watch.observe(200, false, t0 + Duration::from_secs(10));
    assert_eq!(watch.observe(300, true, t0 + Duration::from_secs(11)), None);
}
