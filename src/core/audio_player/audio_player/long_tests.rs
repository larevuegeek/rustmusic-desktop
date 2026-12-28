//! Longs morceaux (#132) : une fenêtre de quelques pages suit la lecture d'un fichier d'une minute.

use super::*;
use std::time::{Duration, Instant};

const RATE: u32 = 44_100;
const SECONDS: usize = 60;
const WINDOW: usize = 8 * PAGE;

/// Échantillon attendu à cet indice : un compteur, pour reconnaître chaque instant.
fn expected(index: usize) -> f32 {
    ((index as u32).wrapping_mul(40_503) >> 8) as i16 as f32 / 32_768.0
}

fn wav(data_len: u32) -> Vec<u8> {
    let mut v = b"RIFF\xff\xff\xff\xffWAVEfmt \x10\0\0\0\x01\0\x02\0".to_vec();
    v.extend(RATE.to_le_bytes());
    v.extend((RATE * 4).to_le_bytes());
    v.extend(b"\x04\0\x10\0data");
    v.extend(data_len.to_le_bytes());
    v.extend((0..SECONDS * RATE as usize * 2).flat_map(|i| ((expected(i) * 32_768.0) as i16).to_le_bytes()));
    v
}

/// Un décodeur et la sortie qui le lit.
struct Deck {
    store: Arc<RwLock<SampleStore>>,
    cursor: Arc<AtomicUsize>,
    position: Arc<AtomicUsize>,
    seek: Arc<AtomicU64>,
    flush: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    source: Arc<AtomicU8>,
    total: Arc<AtomicU64>,
    loops: Arc<TrackLoop>,
    decoder: JoinHandle<Result<(), String>>,
    /// Plus grande mémoire vue.
    held: usize,
}

impl Deck {
    /// `announced` : durée donnée au décodeur ; 0, inconnue.
    fn start(announced: f64) -> Self {
        let mut hint = Hint::new();
        hint.with_extension("wav");
        let format = audio_format::open::probe(Box::new(std::io::Cursor::new(wav((SECONDS * RATE as usize * 4) as u32))), &hint).unwrap();
        let params = format.tracks()[0].codec_params.as_ref().unwrap().audio().unwrap().clone();
        let store = Arc::new(RwLock::new(SampleStore::owned_by(7)));
        let (cursor, position) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (seek, total) = (Arc::new(AtomicU64::new(u64::MAX)), Arc::new(AtomicU64::new(announced.to_bits())));
        let (flush, stop) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let source = Arc::new(AtomicU8::new(0));
        let loops = Arc::new(TrackLoop::new(RATE));
        // Anneau plus grand que le quart de seconde qui précède la bascule : personne ne le vide.
        let (producer, _) = ringbuf::HeapRb::<f32>::new(1 << 17).split();
        let decoder = {
            let (store, cursor, position, seek, total) = (store.clone(), cursor.clone(), position.clone(), seek.clone(), total.clone());
            let (flush, stop, source, loops) = (flush.clone(), stop.clone(), source.clone(), loops.clone());
            let ready = Arc::new(AtomicBool::new(false));
            std::thread::spawn(move || {
                decode_thread(
                    format, params, 0, RATE, RATE, 2, 2, producer, store, ready, source, position, cursor, stop, seek, RATE, flush, total, false,
                    false, false, loops, WINDOW,
                )
            })
        };
        Self { store, cursor, position, seek, flush, stop, source, total, loops, decoder, held: 0 }
    }

    /// Un bloc de la sortie ; vide quand il n'y a rien à jouer.
    fn read(&mut self) -> Vec<f32> {
        let mut out = vec![0.0; 8192];
        if self.source.load(Ordering::Acquire) == 0 {
            return Vec::new();
        }
        if self.flush.swap(false, Ordering::AcqRel) {
            self.loops.sought();
            self.cursor.store(self.position.load(Ordering::Relaxed) * 2, Ordering::Release);
        }
        let fb = self.store.read().unwrap();
        self.held = self.held.max(fb.held());
        let n = self.loops.read(&*fb, &self.cursor, &mut out, 2);
        if !self.flush.load(Ordering::Relaxed) {
            self.position.store(self.cursor.load(Ordering::Relaxed) / 2, Ordering::Relaxed);
        }
        out.truncate(n);
        out
    }

    fn at(&self) -> usize {
        self.cursor.load(Ordering::Relaxed)
    }

    fn complete(&self) -> bool {
        self.store.read().unwrap().is_complete()
    }

    /// Joue jusqu'à `end` en vérifiant chaque échantillon.
    fn play_to(&mut self, end: usize) {
        let since = Instant::now();
        while self.at() < end {
            assert!(since.elapsed() < Duration::from_secs(30), "bloqué à {}", self.at());
            let part = self.read();
            let from = self.at() - part.len();
            assert!(part.iter().enumerate().all(|(i, s)| *s == expected(from + i)), "son faux vers {from}");
            if part.is_empty() {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    fn seek_to(&mut self, seconds: f64) {
        self.seek.store(seconds.to_bits(), Ordering::Relaxed);
        let (since, wanted) = (Instant::now(), (seconds * RATE as f64) as usize * 2);
        while self.at().abs_diff(wanted) > RATE as usize * 2 || self.seek.load(Ordering::Relaxed) != u64::MAX {
            assert!(since.elapsed() < Duration::from_secs(10), "saut à {seconds} s resté à {}", self.at());
            self.read();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn close(self) {
        self.stop.store(true, Ordering::Relaxed);
        self.decoder.join().unwrap().unwrap();
    }
}

const END: usize = SECONDS * RATE as usize * 2;

#[test]
fn a_long_track_plays_whole_within_its_window() {
    let mut deck = Deck::start(SECONDS as f64);
    deck.play_to(END);
    assert!(deck.held <= WINDOW, "{} échantillons gardés pour {WINDOW}", deck.held);
    assert!(deck.store.read().unwrap().start() > 0, "rien n'a été rendu");
    let since = Instant::now();
    while !deck.complete() {
        assert!(since.elapsed() < Duration::from_secs(5), "fin du morceau jamais signalée");
    }
    // Fini, mais un saut hors de la fenêtre marche encore.
    deck.seek_to(5.0);
    assert!(!deck.complete(), "la fin n'est plus décodée");
    deck.play_to(20 * RATE as usize * 2);
    // Saut dans ce qui est gardé, puis loin devant.
    deck.seek_to(18.0);
    deck.play_to(19 * RATE as usize * 2);
    deck.seek_to(55.0);
    deck.play_to(END);
    // Tout au bout : le morceau finit, il ne repart pas d'ailleurs.
    deck.seek_to(10.0);
    deck.seek_to(SECONDS as f64);
    assert!(deck.held <= WINDOW);
    deck.close();
}

#[test]
fn a_track_without_duration_seeks_and_finds_its_end() {
    let mut deck = Deck::start(0.0);
    deck.play_to(RATE as usize);
    // Plus loin que tout ce qui est décodé.
    deck.seek_to(50.0);
    deck.play_to(END);
    let since = Instant::now();
    while !deck.complete() {
        assert!(since.elapsed() < Duration::from_secs(5));
    }
    let total = f64::from_bits(deck.total.load(Ordering::Relaxed));
    assert!((total - SECONDS as f64).abs() < 1.1, "durée trouvée : {total}");
    deck.close();
}

/// Annoncé pour une seconde : le reste s'entend, et la durée suit.
#[test]
fn a_track_longer_than_announced_corrects_its_duration() {
    let mut deck = Deck::start(1.0);
    deck.play_to(END);
    let total = f64::from_bits(deck.total.load(Ordering::Relaxed));
    assert!((total - SECONDS as f64).abs() < 1.1, "durée trouvée : {total}");
    deck.close();
}

/// Boucle A-B plus longue que la fenêtre : le décodeur retourne chercher A.
#[test]
fn a_loop_longer_than_the_window_comes_back_to_its_start() {
    let mut deck = Deck::start(SECONDS as f64);
    let (a, b) = (3 * RATE as usize * 2, 40 * RATE as usize * 2);
    deck.loops.set(Some((3.0, Some(40.0))));
    for _ in 0..2 {
        deck.play_to(b - 8192);
        let since = Instant::now();
        while deck.at() > b - 9000 {
            assert!(since.elapsed() < Duration::from_secs(10), "jamais revenu à A");
            deck.read();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(deck.at() >= a && deck.at() < a + RATE as usize, "revenu à {}", deck.at());
    }
    assert!(deck.held <= WINDOW);
    deck.close();
}

/// Boucle plus courte que la fenêtre, passée la moitié du morceau : A reste gardée, sans trou.
#[test]
fn a_loop_within_the_window_stays_instant() {
    let mut deck = Deck::start(SECONDS as f64);
    deck.play_to(30 * RATE as usize * 2);
    deck.loops.set(Some((30.0, Some(33.0))));
    let (a, b) = (30 * RATE as usize * 2, 33 * RATE as usize * 2);
    let mut heard = deck.at();
    let mut turns = 0;
    let since = Instant::now();
    while turns < 4 {
        assert!(since.elapsed() < Duration::from_secs(10));
        for sample in deck.read() {
            if heard == b {
                (heard, turns) = (a, turns + 1);
            }
            assert_eq!(sample, expected(heard), "à {heard}, tour {turns}");
            heard += 1;
        }
    }
    deck.close();
}

/// Titre suivant enchaîné : le décodeur du titre fini s'arrête sans toucher au nouveau tampon.
#[test]
fn a_waiting_decoder_leaves_once_its_buffer_is_taken() {
    let mut deck = Deck::start(SECONDS as f64);
    deck.play_to(END);
    while !deck.complete() {}
    *deck.store.write().unwrap() = vec![0.5; 100].into();
    let since = Instant::now();
    while !deck.decoder.is_finished() {
        assert!(since.elapsed() < Duration::from_secs(5), "décodeur toujours là");
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(deck.store.read().unwrap().to_vec() == vec![0.5; 100]);
}

#[test]
fn an_ordinary_track_is_always_kept_whole() {
    assert_eq!(store_window(300.0, 44_100, 2), MAX_SAMPLES);
    assert!(store_window(900.0, 192_000, 2) > 900 * 192_000 * 2);
    assert_eq!(store_window(10_800.0, 192_000, 2), MAX_SAMPLES);
    assert_eq!(store_window(0.0, 44_100, 2), MAX_SAMPLES);
}

#[test]
fn a_seek_is_only_bounded_by_a_known_duration() {
    assert_eq!(seek_target(5940.0, 0.0), 5940.0);
    assert_eq!(seek_target(5940.0, 3600.0), 3600.0);
    assert_eq!(seek_target(-3.0, 0.0), 0.0);
}
