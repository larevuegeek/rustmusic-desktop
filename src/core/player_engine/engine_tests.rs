use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use karbon_audio::decoder::{AudioBlock, AudioSpec, SampleFormat};
use karbon_audio::output::{AudioOutput, HardwareFormat, HardwareSample, OutputOptions, OutputState};
use karbon_audio::player::OutputOpener;
use serde_json::Value;

use karbon_audio::output::airplay::{AirplayDevice, AirplayDisplay, AirplayEncryption, AirplayOptions};

use super::{Backend, Engine};
use crate::core::network_player::airplay::fake_receiver::{self, FakeReceiver};
use crate::core::player_engine::airplay::{AirplayChoice, NetworkOpener, NetworkOutput};
use crate::app::{AppHandle, Event};
use crate::core::cue::{passage, virtual_path};
use crate::core::player_engine::settings::EngineSettings;

const WAIT: Duration = Duration::from_secs(10);

/// Une ouverture de la fausse carte : son format et les trames source reçues depuis le dernier vidage.
#[derive(Debug, Clone)]
struct Opened {
    format: HardwareFormat,
    frames: u64,
    closed: bool,
}

type Recorded = Arc<Mutex<Vec<Opened>>>;

/// Fausse carte : joue 20 fois plus vite que le temps réel ; en DoP, 16 trames DSD par trame.
struct MockOutput {
    format: HardwareFormat,
    state: OutputState,
    played: u64,
    index: usize,
    recorded: Recorded,
}

impl AudioOutput for MockOutput {
    fn format(&self) -> &HardwareFormat {
        &self.format
    }
    fn state(&self) -> OutputState {
        self.state
    }
    fn set_dither(&mut self, _enabled: bool) {}
    fn write(&mut self, block: &AudioBlock<'_>, offset: usize) -> io::Result<usize> {
        let ratio = self.format.source_frames_per_hardware_frame();
        let count = (block.frames - offset).min(1024 * ratio as usize);
        self.recorded.lock().unwrap()[self.index].frames += count as u64;
        self.played += (count as u64).div_ceil(ratio);
        self.state = OutputState::Playing;
        std::thread::sleep(Duration::from_secs_f64(count as f64 / ratio as f64 / f64::from(self.format.sample_rate) / 20.0));
        Ok(count)
    }
    fn drain(&mut self) -> io::Result<()> {
        self.state = OutputState::Stopped;
        Ok(())
    }
    fn pause(&mut self) -> io::Result<()> {
        self.state = OutputState::Paused;
        Ok(())
    }
    fn resume(&mut self) -> io::Result<()> {
        self.state = OutputState::Playing;
        Ok(())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.played = 0;
        self.recorded.lock().unwrap()[self.index].frames = 0;
        Ok(())
    }
    fn played_frames(&self) -> io::Result<u64> {
        Ok(self.played)
    }
    fn latency_frames(&self) -> io::Result<u64> {
        Ok(0)
    }
    fn close(&mut self) -> io::Result<()> {
        self.state = OutputState::Closed;
        self.recorded.lock().unwrap()[self.index].closed = true;
        Ok(())
    }
}

/// `dop` : DSD accepté en DoP ; sinon refusé (converti en PCM par karbon-audio).
fn mock(dop: bool) -> (OutputOpener, Recorded) {
    let recorded: Recorded = Arc::default();
    let shared = Arc::clone(&recorded);
    let opener: OutputOpener = Arc::new(move |spec: AudioSpec, options: &OutputOptions| -> io::Result<Box<dyn AudioOutput>> {
        let is_dsd = spec.format == SampleFormat::Dsd;
        if is_dsd && !dop {
            return Err(io::Error::new(io::ErrorKind::Unsupported, "DSD refused"));
        }
        let format = HardwareFormat {
            sample_rate: if is_dsd { spec.sample_rate / 16 } else { spec.sample_rate },
            channels: spec.channels,
            sample: HardwareSample::S32Le,
            valid_bits: if is_dsd { 24 } else { 32 },
            exclusive: options.exclusive,
            bit_perfect: true,
            dop: is_dsd,
            period_frames: 1024,
            buffer_frames: 4096,
            note: None,
        };
        let mut opened = shared.lock().unwrap();
        opened.push(Opened { format: format.clone(), frames: 0, closed: false });
        let index = opened.len() - 1;
        Ok(Box::new(MockOutput { format, state: OutputState::Stopped, played: 0, index, recorded: Arc::clone(&shared) }))
    });
    (opener, recorded)
}

/// Les événements émis vers l'interface, lus à la demande.
struct Seen {
    events: Receiver<Event>,
    log: Vec<(String, Value)>,
    cursor: usize,
}

impl Seen {
    /// Prochain `name` (après le dernier attendu) dont le contenu convient.
    fn wait(&mut self, name: &str, matches: impl Fn(&Value) -> bool) -> Option<Value> {
        let until = Instant::now() + WAIT;
        loop {
            if let Some(index) = self.log[self.cursor..].iter().position(|(n, v)| n == name && matches(v)) {
                self.cursor += index + 1;
                return Some(self.log[self.cursor - 1].1.clone());
            }
            let left = until.checked_duration_since(Instant::now())?;
            if let Ok(Event::Emit { name, payload }) = self.events.recv_timeout(left) {
                self.log.push((name, payload));
            }
        }
    }

    fn wait_path(&mut self, name: &str, path: &Path) -> Option<Value> {
        let path = path.to_string_lossy().to_string();
        self.wait(name, |v| v.as_str() == Some(path.as_str()))
    }

    /// Tout ce qui arrive pendant `duration`.
    fn settle(&mut self, duration: Duration) {
        let until = Instant::now() + duration;
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            if let Ok(Event::Emit { name, payload }) = self.events.recv_timeout(left) {
                self.log.push((name, payload));
            }
        }
    }

    fn count(&self, name: &str) -> usize {
        self.log.iter().filter(|(n, _)| n == name).count()
    }

    fn payloads(&self, name: &str) -> Vec<Value> {
        self.log.iter().filter(|(n, _)| n == name).map(|(_, v)| v.clone()).collect()
    }
}

fn engine(settings: EngineSettings, dop: bool) -> (Engine, Seen, Recorded) {
    let (app, events) = AppHandle::new();
    let (opener, recorded) = mock(dop);
    let backend = Backend { opener: Some(opener), sources: None, label: Some(Arc::new(|_| "Fake DAC".to_string())), airplay: None };
    (Engine::new(app, backend, settings), Seen { events, log: Vec::new(), cursor: 0 }, recorded)
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("rustmusic-engine-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// WAV 16 bits stéréo à 44,1 kHz, jamais silencieux.
fn wav(directory: &Path, name: &str, frames: usize) -> PathBuf {
    let mut data = Vec::with_capacity(frames * 4);
    for index in 0..frames as i32 {
        for channel in 0..2 {
            let value = ((index * 37 + channel * 5000) % 30_000 - 15_000) as i16;
            data.extend_from_slice(&(if value == 0 { 1 } else { value }).to_le_bytes());
        }
    }
    let mut file = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0\x44\xac\0\0\x10\xb1\x02\0\x04\0\x10\0data".to_vec();
    file.extend_from_slice(&(data.len() as u32).to_le_bytes());
    file.extend(data);
    let size = (file.len() - 8) as u32;
    file[4..8].copy_from_slice(&size.to_le_bytes());
    let path = directory.join(name);
    std::fs::write(&path, file).unwrap();
    path
}

/// DSF stéréo DSD64 de `blocks` blocs de 4096 octets par canal.
fn dsf(directory: &Path, name: &str, blocks: usize) -> PathBuf {
    let data_len = blocks * 2 * 4096;
    let mut file = b"DSD ".to_vec();
    file.extend_from_slice(&28u64.to_le_bytes());
    file.extend_from_slice(&((28 + 52 + 12 + data_len) as u64).to_le_bytes());
    file.extend_from_slice(&0u64.to_le_bytes());
    file.extend_from_slice(b"fmt ");
    file.extend_from_slice(&52u64.to_le_bytes());
    for value in [1u32, 0, 2, 2, 2_822_400, 1] {
        file.extend_from_slice(&value.to_le_bytes());
    }
    file.extend_from_slice(&((blocks * 4096 * 8) as u64).to_le_bytes());
    file.extend_from_slice(&4096u32.to_le_bytes());
    file.extend_from_slice(&0u32.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&((12 + data_len) as u64).to_le_bytes());
    file.extend(std::iter::repeat_n(0x0Fu8, data_len));
    let path = directory.join(name);
    std::fs::write(&path, file).unwrap();
    path
}

const SECOND: usize = 44_100;

#[test]
fn gapless_chain_advances_then_ends_once() {
    let directory = TempDir::new("gapless");
    let first = wav(&directory.0, "a.wav", SECOND / 2);
    let second = wav(&directory.0, "b.wav", SECOND / 2);
    let (engine, mut seen, recorded) = engine(EngineSettings::default(), false);
    engine.set_next(Some(second.clone()));
    engine.play(first.clone(), None).unwrap();
    assert!(seen.wait_path("track-advanced", &second).is_some(), "suite enchaînée");
    assert!(seen.wait_path("playback-ended", &second).is_some(), "fin annoncée pour le dernier morceau");
    seen.settle(Duration::from_millis(100));
    assert_eq!(seen.payloads("playback-ended").len(), 1, "pas de fin pour le morceau enchaîné : {:?}", seen.log);
    assert_eq!(seen.count("playback-failed"), 0);
    let opened = recorded.lock().unwrap();
    assert_eq!(opened.len(), 1, "sortie ouverte une seule fois");
    assert_eq!(opened[0].frames, SECOND as u64, "les deux morceaux bout à bout");
    assert!(!engine.is_active());
}

#[test]
fn a_new_next_replaces_the_announced_one() {
    let directory = TempDir::new("replace");
    let first = wav(&directory.0, "a.wav", 10 * SECOND);
    let second = wav(&directory.0, "b.wav", SECOND / 2);
    let third = wav(&directory.0, "c.wav", SECOND / 4);
    let (engine, mut seen, recorded) = engine(EngineSettings::default(), false);
    engine.set_next(Some(second.clone()));
    engine.play(first.clone(), None).unwrap();
    seen.wait("playback-preparing", |v| v == &Value::Bool(false)).unwrap();
    engine.set_next(Some(third.clone()));
    assert_eq!(engine.player().unwrap().queue().items.len(), 2);
    assert!(seen.wait_path("track-advanced", &third).is_some());
    assert!(seen.wait_path("playback-ended", &third).is_some());
    let advanced = seen.payloads("track-advanced");
    assert_eq!(advanced.len(), 1, "seule la nouvelle suite est jouée : {advanced:?}");
    assert_eq!(recorded.lock().unwrap()[0].frames, (10 * SECOND + SECOND / 4) as u64);
}

#[test]
fn without_gapless_nothing_is_enqueued() {
    let directory = TempDir::new("no-gapless");
    let first = wav(&directory.0, "a.wav", SECOND / 2);
    let second = wav(&directory.0, "b.wav", SECOND / 2);
    let settings = EngineSettings { gapless: false, ..EngineSettings::default() };
    let (engine, mut seen, recorded) = engine(settings, false);
    engine.set_next(Some(second));
    engine.play(first.clone(), None).unwrap();
    assert_eq!(engine.player().unwrap().queue().items.len(), 1);
    assert!(seen.wait_path("playback-ended", &first).is_some(), "fin du morceau : l'appli lance la suite");
    assert_eq!(seen.count("track-advanced"), 0);
    assert_eq!(recorded.lock().unwrap()[0].frames, (SECOND / 2) as u64);
}

#[test]
fn a_cue_track_plays_only_its_range() {
    let directory = TempDir::new("cue");
    let album = wav(&directory.0, "album.wav", 3 * SECOND);
    let track = PathBuf::from(virtual_path::build(&album.to_string_lossy(), 2));
    passage::register(&track, passage::Passage { start: 75, end: Some(150), ..Default::default() });
    let (engine, mut seen, recorded) = engine(EngineSettings::default(), false);
    engine.play(track.clone(), None).unwrap();
    assert!(seen.wait_path("playback-ended", &track).is_some(), "fin annoncée sous le chemin de l'appli");
    assert_eq!(recorded.lock().unwrap()[0].frames, SECOND as u64, "de 1 s à 2 s");
}

#[test]
fn an_unknown_cue_track_fails_at_once() {
    let directory = TempDir::new("cue-unknown");
    let album = wav(&directory.0, "album.wav", SECOND);
    let track = PathBuf::from(virtual_path::build(&album.to_string_lossy(), 9));
    let (engine, mut seen, _recorded) = engine(EngineSettings::default(), false);
    assert!(engine.play(track.clone(), None).is_err());
    assert!(seen.wait_path("playback-failed", &track).is_some());
}

/// Trames attendues après un départ à `at` secondes d'un morceau de 10 s (± 0,1 s).
fn assert_rest_from(frames: u64, at: f64) {
    let expected = 10.0 * SECOND as f64 - at * SECOND as f64;
    assert!((frames as f64 - expected).abs() < SECOND as f64 / 10.0, "{frames} trames, {expected} attendues après {at:.2} s");
}

#[test]
fn a_new_output_restarts_the_playing_track_where_it_was_heard() {
    let directory = TempDir::new("rebuild-playing");
    let path = wav(&directory.0, "a.wav", 10 * SECOND);
    let (engine, mut seen, recorded) = engine(EngineSettings::default(), false);
    engine.play(path.clone(), None).unwrap();
    seen.wait("playback-preparing", |v| v == &Value::Bool(false)).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let before = engine.progress().0;
    assert!(before > 0.5, "position {before}");
    engine.update(|s| s.exclusive = true).expect("lecteur recréé").join().unwrap();
    assert!(seen.wait_path("playback-ended", &path).is_some());
    let opened = recorded.lock().unwrap();
    assert_eq!(opened.len(), 2);
    assert!(opened[0].closed, "ancienne sortie rendue");
    assert!(!opened[0].format.exclusive && opened[1].format.exclusive);
    let rest = opened[1].frames as f64;
    assert!(rest < (10.0 - before) * SECOND as f64 + 2048.0, "reprise à {before:.2} s au moins : {rest} trames");
    assert!(rest > 0.0);
}

/// La sortie tenue en exclusif est choisie dans le système (#123) : rendue, puis reprise en partagé.
#[test]
fn a_yielded_output_goes_on_shared_where_it_was_heard() {
    let directory = TempDir::new("yielded");
    let path = wav(&directory.0, "a.wav", 10 * SECOND);
    let (engine, mut seen, recorded) = engine(EngineSettings { exclusive: true, ..EngineSettings::default() }, false);
    engine.play(path.clone(), None).unwrap();
    seen.wait("playback-preparing", |v| v == &Value::Bool(false)).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let before = engine.progress().0;
    engine.update(|s| s.output_yielded = true).expect("lecteur recréé").join().unwrap();
    assert!(seen.wait_path("playback-ended", &path).is_some());
    let opened = recorded.lock().unwrap();
    assert_eq!(opened.len(), 2);
    assert!(opened[0].closed, "carte lâchée avant la reprise");
    assert!(opened[0].format.exclusive && !opened[1].format.exclusive);
    let rest = opened[1].frames as f64;
    assert!(rest > 0.0 && rest < (10.0 - before) * SECOND as f64 + 2048.0, "reprise à {before:.2} s au moins : {rest} trames");
}

#[test]
fn a_new_output_during_a_pause_restarts_at_the_resume() {
    let directory = TempDir::new("rebuild-paused");
    let path = wav(&directory.0, "a.wav", 10 * SECOND);
    let (engine, mut seen, recorded) = engine(EngineSettings::default(), false);
    engine.play(path.clone(), None).unwrap();
    seen.wait("playback-preparing", |v| v == &Value::Bool(false)).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    engine.pause();
    std::thread::sleep(Duration::from_millis(100));
    let at = engine.progress().0;
    engine.update(|s| s.exclusive = true).expect("lecteur recréé").join().unwrap();
    assert!(engine.is_paused());
    assert_eq!(engine.progress().0, at, "position gardée pendant la pause");
    assert_eq!(recorded.lock().unwrap().len(), 1, "rien n'est rouvert avant la reprise");
    engine.resume();
    assert!(seen.wait_path("playback-ended", &path).is_some());
    let opened = recorded.lock().unwrap();
    assert_eq!(opened.len(), 2);
    assert!(opened[1].format.exclusive);
    assert_rest_from(opened[1].frames, at);
}

#[test]
fn the_pipeline_of_a_pcm_track_is_bit_perfect() {
    let directory = TempDir::new("pipeline-pcm");
    let path = wav(&directory.0, "a.wav", SECOND / 2);
    let (engine, mut seen, _recorded) = engine(EngineSettings::default(), false);
    engine.play(path, None).unwrap();
    let info = seen.wait("playback-pipeline", |_| true).unwrap();
    assert_eq!(info["source_format"], "WAV (PCM)");
    assert_eq!(info["source_bits"], 16);
    assert_eq!(info["output_sample_rate"], 44_100);
    assert_eq!(info["device_name"], "Fake DAC");
    assert_eq!(info["bit_perfect"], true);
    assert_eq!(info["dop"], false);
    assert_eq!(info["resampler_active"], false);
    assert!(info["fallback"].is_null());
}

#[test]
fn the_pipeline_of_a_dsd_track_says_dop_or_conversion() {
    let directory = TempDir::new("pipeline-dsd");
    let path = dsf(&directory.0, "a.dsf", 4);
    // DSD natif : DoP, rien de converti.
    let (engine, mut seen, _recorded) = self::engine(native_settings(), true);
    engine.play(path.clone(), None).unwrap();
    let info = seen.wait("playback-pipeline", |_| true).unwrap();
    assert_eq!((info["dop"].clone(), info["source_format"].clone()), (Value::Bool(true), Value::from("DSD64")));
    assert!(info["dsd_to_pcm"].is_null() && info["fallback"].is_null());
    // DSD natif désactivé : converti exprès, sans raison affichée.
    let (engine, mut seen, _recorded) = self::engine(EngineSettings::default(), true);
    engine.play(path.clone(), None).unwrap();
    let info = seen.wait("playback-pipeline", |_| true).unwrap();
    assert_eq!(info["dop"], false);
    assert_eq!(info["dsd_to_pcm"], 176_400);
    assert!(info["fallback"].is_null(), "conversion voulue : {info}");
    assert_eq!(info["bit_perfect"], false);
    assert_eq!(info["dsd_filter_taps"], 128);
    // DAC qui refuse le DoP : la raison, en anglais.
    let (engine, mut seen, _recorded) = self::engine(native_settings(), false);
    engine.play(path, None).unwrap();
    let info = seen.wait("playback-pipeline", |_| true).unwrap();
    assert_eq!(info["fallback"], "dop_refused");
}

fn native_settings() -> EngineSettings {
    EngineSettings { dsd_native: true, ..EngineSettings::default() }
}

fn salon() -> AirplayChoice {
    AirplayChoice::First(AirplayDevice {
        id: "airplay:0011223344@Salon".into(),
        name: "Salon".into(),
        model: String::new(),
        ip: std::net::Ipv4Addr::new(192, 168, 1, 30),
        port: 7000,
        encryption: AirplayEncryption::None,
        display: AirplayDisplay::default(),
    })
}

/// Moteur avec une fausse carte et un faux appareil AirPlay ; compte les sessions ouvertes.
fn with_airplay(airplay: OutputOpener) -> (Engine, Seen, Recorded, Arc<Mutex<Vec<String>>>) {
    let (app, events) = AppHandle::new();
    let (opener, recorded) = mock(false);
    let sessions: Arc<Mutex<Vec<String>>> = Arc::default();
    let opened = Arc::clone(&sessions);
    let network: NetworkOpener = Arc::new(move |device: &AirplayChoice| {
        opened.lock().unwrap().push(device.name().to_string());
        NetworkOutput { opener: airplay.clone(), target: None }
    });
    let backend = Backend { opener: Some(opener), sources: None, label: Some(Arc::new(|_| "Fake DAC".to_string())), airplay: Some(network) };
    (Engine::new(app, backend, EngineSettings::default()), Seen { events, log: Vec::new(), cursor: 0 }, recorded, sessions)
}

#[test]
fn airplay_rebuilds_the_player_on_its_own_output_and_back() {
    let directory = TempDir::new("airplay-switch");
    let path = wav(&directory.0, "a.wav", 10 * SECOND);
    let (air, sent) = mock(false);
    let (engine, mut seen, local, sessions) = with_airplay(air);
    engine.play(path.clone(), None).unwrap();
    assert_eq!(seen.wait("playback-pipeline", |_| true).unwrap()["api"], karbon_audio::output::output_backend_name());
    std::thread::sleep(Duration::from_millis(100));
    // Vers AirPlay : la carte est rendue, le morceau repart sur l'appareil.
    engine.update(|s| s.airplay = Some(salon())).expect("lecteur recréé").join().unwrap();
    let info = seen.wait("playback-pipeline", |_| true).unwrap();
    assert_eq!((info["api"].as_str(), info["device_name"].as_str()), (Some("AirPlay"), Some("Salon")));
    assert!(local.lock().unwrap()[0].closed, "carte rendue");
    assert_eq!(sent.lock().unwrap().len(), 1);
    // Un autre réglage de sortie garde la session de l'appareil.
    engine.update(|s| s.exclusive = true).expect("lecteur recréé").join().unwrap();
    seen.wait("playback-pipeline", |_| true).unwrap();
    assert_eq!(*sessions.lock().unwrap(), vec!["Salon".to_string()]);
    assert!(!sent.lock().unwrap().last().unwrap().format.exclusive, "jamais d'exclusif en AirPlay");
    // Retour à la carte son.
    engine.update(|s| s.airplay = None).expect("lecteur recréé").join().unwrap();
    let info = seen.wait("playback-pipeline", |_| true).unwrap();
    assert_eq!(info["device_name"], "Fake DAC");
    assert_eq!(local.lock().unwrap().len(), 2, "carte rouverte");
    assert!(seen.wait_path("playback-ended", &path).is_some());
}

#[test]
fn airplay_converts_dsd_without_any_fallback_reason() {
    let directory = TempDir::new("airplay-dsd");
    let path = dsf(&directory.0, "a.dsf", 4);
    let (air, _sent) = mock(false);
    let (engine, mut seen, _local, _sessions) = with_airplay(air);
    engine.update(|s| {
        s.dsd_native = true;
        s.airplay = Some(salon());
    });
    engine.play(path, None).unwrap();
    let info = seen.wait("playback-pipeline", |_| true).unwrap();
    assert_eq!(info["dop"], false);
    assert_eq!(info["dsd_to_pcm"], 176_400);
    assert!(info["fallback"].is_null(), "conversion voulue : {info}");
}

#[test]
fn an_unreachable_airplay_device_is_reported_as_a_network_error() {
    let directory = TempDir::new("airplay-down");
    let path = wav(&directory.0, "a.wav", SECOND);
    let refused: OutputOpener = Arc::new(|_spec: AudioSpec, _options: &OutputOptions| -> io::Result<Box<dyn AudioOutput>> {
        Err(io::Error::new(io::ErrorKind::ConnectionRefused, "connection refused"))
    });
    let (engine, mut seen, _local, _sessions) = with_airplay(refused);
    engine.update(|s| s.airplay = Some(salon()));
    engine.play(path, None).unwrap();
    let error = seen.wait("network-player-error", |_| true).expect("erreur réseau");
    let error = error.as_str().unwrap_or_default();
    assert!(error.starts_with("AirPlay — Salon: ") && error.contains("connection refused"), "{error}");
    seen.settle(Duration::from_millis(100));
    assert_eq!(seen.count("playback-failed"), 0);
    assert!(!engine.is_active());
}

#[path = "engine_loop_tests.rs"]
mod loops;

/// Vraie sortie AirPlay 2 contre un faux appareil de 127.0.0.1 qui veut être associé.
#[test]
fn an_airplay_2_device_that_wants_a_code_is_told_by_its_own_message() {
    let directory = TempDir::new("airplay2-code");
    let path = wav(&directory.0, "a.wav", SECOND);
    let (app, events) = AppHandle::new();
    let (opener, _local) = mock(false);
    let backend = Backend { opener: Some(opener), sources: None, label: Some(Arc::new(|_| "Fake DAC".to_string())), airplay: None };
    let engine = Engine::new(app, backend, EngineSettings::default());
    let mut seen = Seen { events, log: Vec::new(), cursor: 0 };
    let receiver = FakeReceiver::start();
    let endpoint = fake_receiver::endpoint("airplay:C1@Bureau", receiver.device(0), true);
    let options = AirplayOptions { airplay2: true, ..AirplayOptions::default() };
    engine.update(|s| s.airplay = Some(AirplayChoice::Both(Box::new(endpoint), options)));
    engine.play(path, None).unwrap();
    let error = seen.wait("network-player-error", |_| true).expect("erreur réseau");
    assert_eq!(error, "airplay_pairing_required");
    assert!(receiver.count("/pair-setup") >= 1 && receiver.count("ANNOUNCE") == 0);
}
