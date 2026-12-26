use super::*;
use crate::core::audio_decoder::dsd::dsd_player::run_dsd_playback;
use ringbuf::traits::{Consumer, Split};
use std::time::Duration;

const RATE: u32 = 2_822_400;
/// Images (deux octets par canal) par seconde.
const FRAMES: usize = 176_400;
const BLOCK: usize = 4096;
/// Un titre de 3 s et un peu, qui ne finit pas sur un bloc.
const TOTAL: usize = FRAMES * 3 + 700;

fn byte(channel: usize, at: usize) -> u8 {
    (at.wrapping_mul(31) >> 3) as u8 ^ (channel as u8 * 0x55)
}

/// Deux canaux dont chaque octet dit sa place, en blocs entiers comme un DSF : le dernier est
/// complété par des zéros.
struct Fake {
    block: usize,
    /// Images réellement présentes.
    present: usize,
}

impl DsdContainerReader for Fake {
    fn sample_rate(&self) -> u32 {
        RATE
    }
    fn channel_count(&self) -> u8 {
        2
    }
    fn duration_seconds(&self) -> f64 {
        TOTAL as f64 / FRAMES as f64
    }
    fn read_next_blocks(&mut self) -> Result<Option<Vec<Vec<u8>>>, DecodeError> {
        let from = self.block * BLOCK;
        if from >= self.present * 2 {
            return Ok(None);
        }
        self.block += 1;
        let at = |c, i| if i < self.present * 2 { byte(c, i) } else { 0 };
        Ok(Some((0..2).map(|c| (from..from + BLOCK).map(|i| at(c, i)).collect()).collect()))
    }
    fn seek_to_seconds(&mut self, seconds: f64) -> Result<f64, DecodeError> {
        self.block = (seconds * RATE as f64) as usize / 8 / BLOCK;
        Ok((self.block * BLOCK * 8) as f64 / RATE as f64)
    }
}

fn looped(range: Option<(f64, Option<f64>)>) -> (LoopedDsd, Arc<DsdLoopState>, Arc<TrackLoop>) {
    let bounds = Arc::new(TrackLoop::new(frame_rate(RATE)));
    bounds.set(range);
    let (reader, state) = LoopedDsd::new(Box::new(Fake { block: 0, present: TOTAL }), bounds.clone());
    (reader, state, bounds)
}

/// Lit `frames` images (moins si le titre finit).
fn read(reader: &mut LoopedDsd, frames: usize) -> [Vec<u8>; 2] {
    let mut out = [Vec::new(), Vec::new()];
    while out[0].len() < frames * 2 {
        let Some(blocks) = reader.read_next_blocks().unwrap() else { break };
        assert_eq!(blocks[0].len() % 2, 0, "une trame DoP serait coupée en deux");
        for (all, block) in out.iter_mut().zip(blocks) {
            all.extend(block);
        }
    }
    out.iter_mut().for_each(|c| c.truncate(frames * 2));
    out
}

fn expected(from: usize, a: usize, b: usize, frames: usize) -> [Vec<u8>; 2] {
    [0, 1].map(|c| (from..b).chain((a..b).cycle()).take(frames).flat_map(|f| [byte(c, f * 2), byte(c, f * 2 + 1)]).collect())
}

#[test]
fn b_goes_back_to_a_to_the_exact_byte() {
    let (mut reader, _, _) = looped(Some((0.4, Some(1.7))));
    let (a, b) = (FRAMES * 4 / 10, FRAMES * 17 / 10);
    assert!(read(&mut reader, FRAMES * 6) == expected(0, a, b, FRAMES * 6));
}

/// Le remplissage de fin d'un DSF ne s'entend pas dans la boucle.
#[test]
fn an_open_end_skips_the_padding() {
    let (mut reader, _, _) = looped(Some((1.0, None)));
    assert!(read(&mut reader, FRAMES * 9) == expected(0, FRAMES, TOTAL, FRAMES * 9));
}

#[test]
fn without_a_loop_the_track_is_untouched() {
    let (mut reader, _, _) = looped(None);
    let all = read(&mut reader, usize::MAX / 4);
    assert_eq!(all[0].len(), (TOTAL * 2).div_ceil(BLOCK) * BLOCK);
    assert!(all[0][..TOTAL * 2] == expected(0, 0, TOTAL, TOTAL)[0]);
}

#[test]
fn a_file_shorter_than_announced_loops_from_its_real_end() {
    let bounds = Arc::new(TrackLoop::new(frame_rate(RATE)));
    bounds.set(Some((0.5, None)));
    let present = BLOCK / 2 * 100;
    let (mut reader, _) = LoopedDsd::new(Box::new(Fake { block: 0, present }), bounds);
    assert!(read(&mut reader, FRAMES * 4) == expected(0, FRAMES / 2, present, FRAMES * 4));
}

/// Un bloc coupé à B, puis la boucle retirée : la suite reprend là où il a été coupé.
#[test]
fn removing_the_loop_loses_nothing() {
    let (mut reader, state, bounds) = looped(Some((0.4, Some(1.7))));
    let b = FRAMES * 17 / 10;
    let mut heard = Vec::new();
    while state.read_at.load(Ordering::Relaxed) < b {
        heard.extend(reader.read_next_blocks().unwrap().unwrap().remove(0));
    }
    bounds.set(None);
    heard.extend(&read(&mut reader, FRAMES)[0]);
    assert!(heard == expected(0, 0, TOTAL, b + FRAMES)[0]);
}

/// La position recule quand le retour s'ENTEND, pas quand il est décodé.
#[test]
fn the_position_follows_what_is_heard() {
    for out_rate in [FRAMES as u32, 88_200, 48_000] {
        let (mut reader, state, _) = looped(Some((0.4, Some(1.7))));
        // Tout est décodé d'avance.
        read(&mut reader, FRAMES * 40);
        let position = AtomicUsize::new(0);
        let (rate, mut played) = (f64::from(out_rate), 0usize);
        for _ in 0..3_000 {
            position.fetch_add(441, Ordering::Relaxed);
            played += 441;
            let t = played as f64 / rate;
            let want = if t < 1.7 { t } else { 0.4 + (t - 1.7) % 1.3 };
            let got = state.settle(&position, out_rate) as f64 / rate;
            let gap = (got - want).abs();
            assert!(gap < 0.001 || (1.3 - gap) < 0.001, "{out_rate} Hz, {t:.3} s : {got:.4} au lieu de {want:.4}");
        }
    }
}

#[test]
fn a_moved_loop_restarts_from_what_is_heard() {
    let at = |secs: f64| AtomicUsize::new((secs * FRAMES as f64) as usize);
    let rate = FRAMES as u32;
    let (mut reader, state, bounds) = looped(None);
    read(&mut reader, FRAMES * 5 / 2);
    assert_eq!(state.resync(&at(1.0), rate), None, "rien n'a changé");
    // B dans la réserve : on repart de ce qu'on entend.
    bounds.set(Some((0.2, Some(2.0))));
    assert!((state.resync(&at(1.0), rate).unwrap() - 1.0).abs() < 1e-4);
    assert_eq!(state.resync(&at(1.0), rate), None);
    // B après la réserve : elle reste juste.
    bounds.set(Some((0.2, Some(2.9))));
    assert_eq!(state.resync(&at(1.0), rate), None);
    // « B ici » : la lecture l'a dépassé de peu, retour à A.
    bounds.set(Some((0.2, Some(1.5))));
    assert!((state.resync(&at(1.55), rate).unwrap() - 0.2).abs() < 1e-4);
    // Retours déjà en réserve : retirer la boucle les jette.
    let (mut reader, state, bounds) = looped(Some((0.4, Some(1.7))));
    read(&mut reader, FRAMES * 3);
    bounds.take_changed();
    bounds.set(None);
    assert!((state.resync(&at(1.0), rate).unwrap() - 1.0).abs() < 1e-4);
    reader.seek_to_seconds(1.0).unwrap();
    let position = at(2.0);
    assert_eq!(state.settle(&position, rate), FRAMES * 2, "les anciens retours ne comptent plus");
}

/// DSD converti en PCM : le titre fini attend dans la réserve, une boucle le relance.
#[test]
fn a_loop_set_during_the_last_seconds_still_works() {
    let (reader, state, bounds) = looped(None);
    let (producer, mut consumer) = ringbuf::HeapRb::<f32>::new(88_200 * 2 * 5).split();
    let (stop, position) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)));
    let decoder = {
        let (stop, position, state) = (stop.clone(), position.clone(), state.clone());
        let seek = Arc::new(AtomicU64::new(u64::MAX));
        let total = Arc::new(AtomicU64::new(3f64.to_bits()));
        std::thread::spawn(move || run_dsd_playback(Box::new(reader), 88_200, 2, producer, stop, seek, position, total, Arc::default(), Some(state)).unwrap())
    };
    let wait = |what: &str, done: &dyn Fn() -> bool| {
        for _ in 0..4_000 {
            if done() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("{what}");
    };
    wait("fin du fichier jamais atteinte", &|| state.ended());
    assert!(!decoder.is_finished(), "le décodeur doit attendre");
    // Entendu : 1 s ; la réserve tient encore 2 s.
    let mut heard = vec![0.0; 88_200 * 2];
    assert_eq!(consumer.pop_slice(&mut heard), heard.len());
    position.store(88_200, Ordering::Relaxed);
    bounds.set(Some((0.5, None)));
    wait("la boucle n'a rien relancé", &|| !state.ended() && !state.returns().queue.is_empty());
    state.close();
    decoder.join().unwrap();
}
