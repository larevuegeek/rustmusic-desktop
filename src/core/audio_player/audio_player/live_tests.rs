//! Sur une vraie sortie, volume à 0 :
//! `RUSTMUSIC_TEST_OUTPUT="Nom de la sortie" cargo test --lib live_pause -- --ignored --nocapture --test-threads=1`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::AudioPlayer;
use crate::app::{AppHandle, Event};
use crate::core::audio_player::audio_output_wasapi::{run_exclusive_engine, try_negotiate_exclusive_format};
use crate::core::audio_player::output::{set_dop_enabled, set_wasapi_exclusive};

const SECONDS: u32 = 30;

fn output() -> String {
    std::env::var("RUSTMUSIC_TEST_OUTPUT").expect("RUSTMUSIC_TEST_OUTPUT : la sortie à utiliser")
}

/// Le DAC s'ouvre en exclusif : personne ne le tient. Le format accepté ne suffit pas, on l'ouvre.
fn dac_is_free() -> bool {
    let format = try_negotiate_exclusive_format(44_100, 2, Some(output())).unwrap();
    let opened_then_closed = Arc::new(AtomicBool::new(true));
    std::thread::spawn(move || run_exclusive_engine(format, Some(output()), Arc::default(), opened_then_closed))
        .join()
        .unwrap()
        .is_ok()
}

fn write_wav(path: &Path) {
    let len = 44_100 * SECONDS * 4;
    let mut v = Vec::with_capacity(44 + len as usize);
    v.extend(b"RIFF");
    v.extend((36 + len).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend([1, 0, 2, 0]);
    v.extend(44_100u32.to_le_bytes());
    v.extend((44_100u32 * 4).to_le_bytes());
    v.extend([4, 0, 16, 0]);
    v.extend(b"data");
    v.extend(len.to_le_bytes());
    v.resize(44 + len as usize, 0);
    std::fs::write(path, v).unwrap();
}

/// DSD64 stéréo, que du silence (0x69).
fn write_dsf(path: &Path) {
    let rate = 2_822_400u32;
    let per_channel = (u64::from(rate) / 8 * u64::from(SECONDS)).div_ceil(4096) * 4096;
    let data = per_channel * 2;
    let mut v = Vec::with_capacity(92 + data as usize);
    v.extend(b"DSD ");
    v.extend(28u64.to_le_bytes());
    v.extend((92 + data).to_le_bytes());
    v.extend(0u64.to_le_bytes());
    v.extend(b"fmt ");
    v.extend(52u64.to_le_bytes());
    for n in [1u32, 0, 2, 2, rate, 1] {
        v.extend(n.to_le_bytes());
    }
    v.extend((u64::from(rate) * u64::from(SECONDS)).to_le_bytes());
    v.extend(4096u32.to_le_bytes());
    v.extend(0u32.to_le_bytes());
    v.extend(b"data");
    v.extend((12 + data).to_le_bytes());
    v.resize(92 + data as usize, 0x69);
    std::fs::write(path, v).unwrap();
}

/// Journal de l'app à l'écran, horodaté : RUSTMUSIC_TEST_LOG=1.
struct Screen(Instant);

impl log::Log for Screen {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.target().starts_with("rustmusic")
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            println!("  [{:>6} ms] {} {}", self.0.elapsed().as_millis(), r.level(), r.args());
        }
    }
    fn flush(&self) {}
}

struct Bench {
    player: AudioPlayer,
    app: AppHandle,
    events: Receiver<Event>,
    file: PathBuf,
}

impl Bench {
    fn new(name: &str, write: fn(&Path)) -> Self {
        if std::env::var_os("RUSTMUSIC_TEST_LOG").is_some() && log::set_boxed_logger(Box::new(Screen(Instant::now()))).is_ok() {
            log::set_max_level(log::LevelFilter::Debug);
        }
        let file = std::env::temp_dir().join(format!("rustmusic-live-{}-{name}", std::process::id()));
        write(&file);
        let (app, events) = AppHandle::new();
        let player = AudioPlayer::new();
        player.set_volume(0);
        player.set_device(Some(output()));
        Self { player, app, events, file }
    }

    fn play(&self, start: Option<f64>) {
        self.player.play_file(self.app.clone(), self.file.clone(), start).unwrap();
    }

    /// Attend l'événement `name` et rend sa charge et le temps écoulé.
    fn wait(&self, name: &str, wanted: Option<bool>) -> (serde_json::Value, Duration) {
        let began = Instant::now();
        while began.elapsed() < Duration::from_secs(20) {
            if let Ok(Event::Emit { name: n, payload }) = self.events.recv_timeout(Duration::from_millis(200)) {
                if n == "playback-pipeline" {
                    println!("  chaîne : {} @ {} Hz", payload["backend"], payload["output_sample_rate"]);
                }
                if n == name && wanted.is_none_or(|w| payload.as_bool() == Some(w)) {
                    return (payload, began.elapsed());
                }
            }
        }
        panic!("événement {name} jamais reçu");
    }

    /// Lit, pause, rend le DAC, reprend : même position, début du morceau jamais rejoué.
    fn pause_releases_then_resumes(&self, holds_dac: bool) {
        self.play(Some(8.0));
        self.wait("playback-pipeline", None);
        std::thread::sleep(Duration::from_secs(5));
        self.player.pause();
        std::thread::sleep(Duration::from_millis(400));
        let at = self.player.get_current_position();
        assert!((8.5..14.0).contains(&at), "parti de 8 s, position {at:.2}");
        assert_eq!(dac_is_free(), !holds_dac, "DAC pendant la pause");

        let began = Instant::now();
        assert!(self.player.release_if_paused());
        println!("  DAC rendu en {} ms", began.elapsed().as_millis());
        assert!(dac_is_free(), "DAC rendu");
        assert!(!self.player.release_if_paused(), "rien à rendre deux fois");
        while self.events.try_recv().is_ok() {}

        self.play(Some(at));
        let mut lowest = f64::MAX;
        let began = Instant::now();
        let mut moved = None;
        // Un DAC lent met 4 à 5 s à s'ouvrir, plus 2,5 s de verrouillage DSD.
        while moved.map_or(began.elapsed() < Duration::from_secs(14), |m: Duration| began.elapsed() < m + Duration::from_secs(2)) {
            let now = self.player.get_current_position();
            lowest = lowest.min(now);
            if moved.is_none() && now > at + 0.1 {
                moved = Some(began.elapsed());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        println!("  reprise à {at:.2} s : le son avance après {:?}, position la plus basse {lowest:.2}", moved);
        if moved.is_none() {
            while let Ok(Event::Emit { name, payload }) = self.events.try_recv() {
                println!("  événement {name} : {payload}");
            }
        }
        assert!(moved.is_some(), "la lecture n'a pas repris");
        assert!(lowest >= at - 0.05, "le début du morceau a été rejoué ({lowest:.2} < {at:.2})");
        let last = self.player.get_current_position();
        std::thread::sleep(Duration::from_millis(300));
        assert!(self.player.get_current_position() > last, "la lecture s'est arrêtée après la reprise");
        self.player.stop();
        crate::core::audio_player::output::close_engine();
        crate::core::audio_player::output::dop_engine::teardown_engine();
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

#[test]
#[ignore = "ouvre une vraie sortie"]
fn live_pause_exclusive_pcm() {
    set_wasapi_exclusive(true);
    Bench::new("pcm.wav", write_wav).pause_releases_then_resumes(true);
}

#[test]
#[ignore = "ouvre une vraie sortie"]
fn live_pause_native_dsd() {
    set_wasapi_exclusive(true);
    set_dop_enabled(true);
    assert!(
        crate::core::audio_player::audio_output_wasapi::dop_format_supported(176_400, 2, Some(output())),
        "cette sortie n'accepte pas le DSD natif"
    );
    Bench::new("dop.dsf", write_dsf).pause_releases_then_resumes(true);
}

#[test]
#[ignore = "ouvre une vraie sortie"]
fn live_pause_converted_dsd() {
    set_dop_enabled(false);
    Bench::new("pcm.dsf", write_dsf).pause_releases_then_resumes(false);
}

#[test]
#[ignore = "ouvre une vraie sortie"]
fn live_pause_dac_taken_on_resume() {
    set_wasapi_exclusive(true);
    let bench = Bench::new("pris.wav", write_wav);
    let format = try_negotiate_exclusive_format(44_100, 2, Some(output())).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let other = {
        let (stop, name) = (stop.clone(), output());
        std::thread::spawn(move || run_exclusive_engine(format, Some(name), Arc::default(), stop))
    };
    std::thread::sleep(Duration::from_secs(2));
    assert!(!dac_is_free());
    bench.play(Some(5.0));
    let (path, after) = bench.wait("playback-failed", None);
    println!("  échec signalé après {after:?}");
    assert_eq!(path.as_str(), bench.file.to_str());
    stop.store(true, Ordering::SeqCst);
    other.join().unwrap().unwrap();

    // Le DAC est revenu : la même reprise passe.
    bench.play(Some(5.0));
    bench.wait("playback-pipeline", None);
    std::thread::sleep(Duration::from_secs(1));
    assert!(bench.player.get_current_position() > 5.0);
    bench.player.stop();
    crate::core::audio_player::output::close_engine();
}
