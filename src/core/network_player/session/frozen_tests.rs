//! Ce que reçoit un lecteur qui lit nos fichiers, figé avant la conversion en WAV : mêmes
//! commandes, mêmes adresses, mêmes en-têtes, mêmes octets. `RUSTMUSIC_FREEZE=1` réécrit la référence.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use super::fake_renderer::{block_on, Behaviour, Failure, FakeRenderer};
use super::*;
use crate::app::platform::handle::Event;

const REFERENCE: &str = "tests/network/as_is.txt";

pub(super) fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name)
}

/// Un DSF factice : le lecteur le reçoit sans que RustMusic le décode.
fn dsf() -> PathBuf {
    let path = std::env::temp_dir().join("rustmusic-fige.dsf");
    std::fs::write(&path, b"DSD essai").unwrap();
    path
}

/// L'adresse change à chaque publication : seules sa forme et son extension comptent.
fn stable(text: &str) -> String {
    let address = regex::Regex::new(r"http://127\.0\.0\.1:\d+/(stream|art)/[0-9a-f]{32}").unwrap();
    address.replace_all(text, "http://HOTE/$1/JETON").into_owned()
}

/// Prochain événement `name`, dans le délai.
pub(super) async fn event(events: &Receiver<Event>, name: &str, wait: Duration) -> Option<serde_json::Value> {
    let until = Instant::now() + wait;
    while Instant::now() < until {
        while let Ok(e) = events.try_recv() {
            if let Event::Emit { name: n, payload } = e {
                if n == name {
                    return Some(payload);
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    None
}

/// Joue `path` et rend tout ce que le lecteur a reçu.
async fn transcript(path: &Path, sinks: Option<&'static str>) -> String {
    let fake = FakeRenderer::start(Behaviour { sinks, plays: Duration::from_secs(60), ..Behaviour::default() }).await;
    let (app, _events) = AppHandle::new();
    select(Some(fake.renderer())).await;
    let result = play(app, path.to_path_buf()).await;
    let mut out = format!("== {} | {}\n", path.file_name().unwrap().to_string_lossy(), sinks.unwrap_or("(muet)"));
    if let Err(e) = result {
        out.push_str(&format!("refus : {e}\n"));
    } else {
        let got = fake.last_fetched(1).await;
        out.push_str(&format!("HTTP {}, {} octets, md5 {:x}\n", got.status, got.body.len(), md5::compute(&got.body)));
        let mut headers: Vec<_> = got.headers.iter().filter(|(n, _)| !["date", "last-modified", "etag"].contains(&n.as_str())).collect();
        headers.sort_by_key(|(n, _)| n.as_str().to_string());
        for (name, value) in headers {
            out.push_str(&format!("{name}: {}\n", value.to_str().unwrap()));
        }
    }
    select(None).await;
    for (action, body) in fake.calls() {
        out.push_str(&format!("{action} {}\n", stable(&body)));
    }
    out
}

const EVERYTHING: &str = "http-get:*:audio/mpeg:DLNA.ORG_PN=MP3,http-get:*:audio/x-flac:*,http-get:*:audio/wav:*,http-get:*:audio/mp4:*,\
http-get:*:audio/aiff:*,http-get:*:audio/ogg:*,http-get:*:audio/x-dsd:*";

#[test]
fn a_player_that_reads_our_files_gets_exactly_what_it_always_got() {
    let mut files: Vec<PathBuf> = std::fs::read_dir(fixture("")).unwrap().flatten().map(|e| e.path()).collect();
    files.retain(|p| crate::helper::files::audio_formats::is_audio_path(p) && !p.ends_with("alac_long.m4a"));
    files.push(dsf());
    files.sort_by_key(|p| p.file_name().unwrap().to_os_string());
    let cue = PathBuf::from(crate::core::cue::virtual_path::build(fixture("flac16.flac").to_str().unwrap(), 57));
    let passage = crate::core::cue::passage::Passage { start: 3, end: Some(9), title: Some("Piste".into()), ..Default::default() };
    crate::core::cue::passage::register(&cue, passage);

    let seen = block_on(async {
        let mut out = String::new();
        for file in files.iter().chain([&cue]) {
            // Tout annoncé, rien annoncé, service absent, joker.
            for sinks in [Some(EVERYTHING), Some(""), None, Some("http-get:*:*:*")] {
                out.push_str(&transcript(file, sinks).await);
            }
        }
        // Ni le format, ni le WAV : refusé d'emblée, rien n'est envoyé.
        for file in [fixture("alac16.m4a"), fixture("flac16.flac"), dsf()] {
            out.push_str(&transcript(&file, Some("http-get:*:audio/mpeg:*")).await);
        }
        // Le WAV annoncé ne change rien pour le DSD.
        out.push_str(&transcript(&dsf(), Some("http-get:*:audio/wav:*")).await);
        out
    });
    let reference = Path::new(env!("CARGO_MANIFEST_DIR")).join(REFERENCE);
    if std::env::var_os("RUSTMUSIC_FREEZE").is_some() {
        std::fs::create_dir_all(reference.parent().unwrap()).unwrap();
        std::fs::write(&reference, &seen).unwrap();
    }
    let expected = std::fs::read_to_string(&reference).unwrap().replace("\r\n", "\n");
    for (now, before) in seen.lines().zip(expected.lines()) {
        assert_eq!(now, before);
    }
    assert_eq!(seen.len(), expected.len());
}

#[test]
fn the_player_still_chains_and_ends_tracks_itself() {
    block_on(async {
        let fake = FakeRenderer::start(Behaviour { sinks: Some(EVERYTHING), plays: Duration::from_secs(2), ..Behaviour::default() }).await;
        let (app, events) = AppHandle::new();
        select(Some(fake.renderer())).await;
        let (first, second) = (fixture("flac16.flac"), fixture("alac16.m4a"));
        play(app, first).await.unwrap();
        set_next(Some(second.clone())).await;
        assert_eq!(event(&events, "track-advanced", Duration::from_secs(6)).await, Some(second.to_string_lossy().into()));
        assert_eq!(event(&events, "playback-ended", Duration::from_secs(8)).await, Some(second.to_string_lossy().into()));
        select(None).await;
        assert_eq!(fake.loaded_mimes(), ["audio/flac"]);
        assert_eq!(fake.count("SetNextAVTransportURI"), 1);
    });
}

#[test]
fn a_refusal_without_wav_stays_the_same_error() {
    block_on(async {
        let sinks = "http-get:*:audio/mp4:*,http-get:*:audio/mpeg:*";
        let fails = vec![("audio/mp4", Failure::Refuses(714))];
        let fake = FakeRenderer::start(Behaviour { sinks: Some(sinks), fails, plays: Duration::from_secs(60) }).await;
        let (app, _events) = AppHandle::new();
        select(Some(fake.renderer())).await;
        let error = play(app, fixture("alac16.m4a")).await.unwrap_err();
        assert_eq!(error, "SetAVTransportURI refused (500 Internal Server Error): 714 essai");
        // Une fois, puis arrêt et second essai de la même adresse.
        assert_eq!(fake.loaded_mimes(), ["audio/mp4", "audio/mp4"]);
        select(None).await;
    });
}

#[test]
fn a_player_that_never_starts_is_still_reported_after_ten_seconds() {
    block_on(async {
        let fails = vec![("audio/mp4", Failure::NeverStarts)];
        let fake = FakeRenderer::start(Behaviour { sinks: Some("http-get:*:audio/mp4:*"), fails, plays: Duration::from_secs(60) }).await;
        let (app, events) = AppHandle::new();
        select(Some(fake.renderer())).await;
        play(app, fixture("alac16.m4a")).await.unwrap();
        let started = Instant::now();
        let error = event(&events, "network-player-error", Duration::from_secs(20)).await;
        assert_eq!(error, Some(ErrorCode::PlayerDidNotStart.legacy().into()));
        assert!(started.elapsed() > Duration::from_secs(9));
        assert_eq!(fake.loaded_mimes(), ["audio/mp4"]);
        select(None).await;
    });
}

#[test]
fn a_radio_is_handed_over_as_a_stream() {
    block_on(async {
        // Aucun format demandé, aucun fichier publié : l'adresse de la station part telle quelle.
        let fake = FakeRenderer::start(Behaviour { sinks: Some("http-get:*:audio/wav:*"), plays: Duration::from_secs(60), ..Behaviour::default() }).await;
        let (app, _events) = AppHandle::new();
        select(Some(fake.renderer())).await;
        play_stream(app, "http://127.0.0.1:9/fip.mp3", "FIP", Some("MP3"), None).await.unwrap();
        select(None).await;
        let calls = fake.calls();
        assert_eq!(calls.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["SetAVTransportURI", "Play", "Stop"]);
        assert!(calls[0].1.contains("http://127.0.0.1:9/fip.mp3") && calls[0].1.contains("audio/mpeg"));
    });
}
