//! La conversion en WAV vue du lecteur : quand elle a lieu, une seule fois, et jamais pour une
//! autre cause que le format.

use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use super::fake_renderer::{block_on, Behaviour, Failure, FakeRenderer};
use super::frozen_tests::{event, fixture};
use super::*;
use crate::app::platform::handle::Event;

const MP4_AND_WAV: &str = "http-get:*:audio/mp4:*,http-get:*:audio/x-wav:*,http-get:*:audio/flac:*";
const LONG: &str = "alac_long.m4a";

async fn select_fake(sinks: &'static str, fails: Vec<(&'static str, Failure)>) -> FakeRenderer {
    let fake = FakeRenderer::start(Behaviour { sinks: Some(sinks), fails, plays: Duration::from_secs(60) }).await;
    select(Some(fake.renderer())).await;
    fake
}

/// Ce qui est arrivé à l'interface jusqu'ici, sans la position.
fn names(events: &Receiver<Event>) -> Vec<String> {
    events.try_iter().filter_map(|e| if let Event::Emit { name, .. } = e { Some(name.to_string()) } else { None }).collect()
}

/// Attend que le lecteur ait été chargé `count` fois.
async fn loaded(fake: &FakeRenderer, count: usize, wait: u64) -> Vec<String> {
    let until = Instant::now() + Duration::from_secs(wait);
    while fake.loaded_mimes().len() < count && Instant::now() < until {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    fake.loaded_mimes()
}

fn is_the_wav_of(body: &[u8], raw: &str) -> bool {
    body.starts_with(b"RIFF") && body[44..] == std::fs::read(fixture(raw)).unwrap()
}

#[test]
fn a_known_format_under_another_name_is_sent_untouched() {
    block_on(async {
        let fake = select_fake("http-get:*:audio/x-m4a:*,http-get:*:audio/wav:*", Vec::new()).await;
        play(AppHandle::new().0, fixture("alac16.m4a")).await.unwrap();
        let got = fake.last_fetched(1).await;
        assert_eq!(got.headers["content-type"], "audio/x-m4a");
        assert_eq!(got.body, std::fs::read(fixture("alac16.m4a")).unwrap());
        assert_eq!(fake.loaded_mimes(), ["audio/x-m4a"]);
        select(None).await;
    });
}

#[test]
fn an_unread_format_is_converted_without_loss() {
    block_on(async {
        let fake = select_fake("http-get:*:audio/x-wav:*,http-get:*:audio/flac:*", Vec::new()).await;
        let (app, events) = AppHandle::new();
        for (count, name, raw, rate, bits) in [(1, "alac16.m4a", "ref16.raw", 44_100, 16), (2, "alac24.m4a", "ref24.raw", 96_000, 24)] {
            play(app.clone(), fixture(name)).await.unwrap();
            let got = fake.last_fetched(count).await;
            assert!(is_the_wav_of(&got.body, raw), "{name}");
            assert_eq!(got.headers["content-type"], "audio/x-wav");
            assert_eq!(got.headers["content-length"], got.body.len().to_string().as_str());
            assert_eq!(got.headers["accept-ranges"], "bytes");
            let didl = fake.calls().iter().rfind(|c| c.0 == "SetAVTransportURI").unwrap().1.clone();
            for part in [format!("size=&quot;{}&quot;", got.body.len()), format!("sampleFrequency=&quot;{rate}&quot;"), format!("bitsPerSample=&quot;{bits}&quot;")] {
                assert!(didl.contains(&part), "{part} dans {didl}");
            }
            let chain = event(&events, "playback-pipeline", Duration::from_secs(1)).await.unwrap();
            assert_eq!((&chain["source_format"], &chain["source_bits"], &chain["output_sample_rate"]), (&"ALAC".into(), &bits.into(), &rate.into()));
        }
        // Plages, `HEAD` et saut hors du morceau, comme pour un fichier.
        let url = state().current.clone().unwrap().url;
        let client = reqwest::Client::new();
        let whole = client.get(&url).send().await.unwrap().bytes().await.unwrap();
        let part = client.get(&url).header("Range", "bytes=50001-50100").send().await.unwrap();
        assert_eq!((part.status().as_u16(), part.headers()["content-range"].to_str().unwrap().to_string()), (206, format!("bytes 50001-50100/{}", whole.len())));
        assert_eq!(part.bytes().await.unwrap(), whole[50_001..=50_100]);
        let end = client.get(&url).header("Range", "bytes=172000-").send().await.unwrap();
        assert_eq!(end.bytes().await.unwrap(), whole[172_000..]);
        let head = client.head(&url).send().await.unwrap();
        assert_eq!(head.headers()["content-length"], whole.len().to_string().as_str());
        assert!(head.headers()["contentfeatures.dlna.org"].to_str().unwrap().contains("DLNA.ORG_OP=01"));
        assert_eq!(client.get(&url).header("Range", "bytes=99999999-").send().await.unwrap().status(), 416);
        // Le morceau suivant part tel quel : la mention disparaît.
        play(app, fixture("flac16.flac")).await.unwrap();
        assert_eq!(event(&events, "playback-pipeline", Duration::from_secs(1)).await, Some(serde_json::Value::Null));
        assert_eq!(fake.loaded_mimes().last().unwrap(), "audio/flac");
        select(None).await;
    });
}

#[test]
fn a_refused_format_is_retried_once_then_remembered() {
    block_on(async {
        for failure in [Failure::Refuses(714), Failure::RefusesPlay(716)] {
            let fake = select_fake(MP4_AND_WAV, vec![("audio/mp4", failure)]).await;
            let (app, _events) = AppHandle::new();
            play(app.clone(), fixture("alac16.m4a")).await.unwrap();
            // Une adresse refusée est d'abord redite après un arrêt, comme toujours.
            let before = if failure == Failure::Refuses(714) { 2 } else { 1 };
            assert_eq!(fake.loaded_mimes().iter().filter(|m| *m == "audio/mp4").count(), before);
            assert!(is_the_wav_of(&fake.last_fetched(1).await.body, "ref16.raw"));
            // Ensuite l'ALAC part d'emblée en WAV, les autres formats toujours tels quels.
            play(app.clone(), fixture("alac24.m4a")).await.unwrap();
            play(app, fixture("flac16.flac")).await.unwrap();
            assert_eq!(fake.loaded_mimes()[before..], ["audio/x-wav", "audio/x-wav", "audio/flac"]);
            select(None).await;
        }
    });
}

#[test]
fn a_refusal_for_another_reason_is_not_retried() {
    block_on(async {
        // Transport verrouillé : le format n'y est pour rien.
        let fake = select_fake(MP4_AND_WAV, vec![("audio/mp4", Failure::Refuses(705))]).await;
        let error = play(AppHandle::new().0, fixture("alac16.m4a")).await.unwrap_err();
        assert_eq!(error, "SetAVTransportURI refused (500 Internal Server Error): 705 essai");
        assert_eq!(fake.loaded_mimes(), ["audio/mp4", "audio/mp4"]);
        // Un DSD refusé n'est pas converti en silence.
        let dsf = std::env::temp_dir().join(format!("rustmusic-refus-{}.dsf", std::process::id()));
        std::fs::write(&dsf, b"DSD essai").unwrap();
        let sinks = "http-get:*:audio/x-dsd:*,http-get:*:audio/dsd:*,http-get:*:audio/wav:*,http-get:*:audio/dsf:*,http-get:*:audio/x-dsf:*";
        let fails = ["audio/x-dsd", "audio/dsd", "audio/dsf", "audio/x-dsf"].map(|m| (m, Failure::Refuses(714)));
        let fake = select_fake(sinks, fails.to_vec()).await;
        assert!(play(AppHandle::new().0, dsf.clone()).await.is_err());
        assert!(!fake.loaded_mimes().contains(&"audio/wav".to_string()));
        select(None).await;
        let _ = std::fs::remove_file(dsf);
    });
}

#[test]
fn a_wav_refused_too_gives_back_the_first_error() {
    block_on(async {
        let fake = select_fake(MP4_AND_WAV, vec![("audio/mp4", Failure::Refuses(714)), ("audio/x-wav", Failure::Refuses(716))]).await;
        let (app, _events) = AppHandle::new();
        let error = play(app.clone(), fixture("alac16.m4a")).await.unwrap_err();
        assert_eq!(error, "SetAVTransportURI refused (500 Internal Server Error): 714 essai");
        // Rien n'est retenu : le prochain ALAC est de nouveau essayé tel quel.
        assert!(!formats::any_failure(&fake.renderer().id));
        select(None).await;
    });
}

#[test]
fn a_track_that_never_starts_is_retried_before_the_error() {
    block_on(async {
        for (failure, wait) in [(Failure::NeverStarts, 14), (Failure::ReportsError, 5)] {
            let fake = select_fake(MP4_AND_WAV, vec![("audio/mp4", failure)]).await;
            let (app, events) = AppHandle::new();
            play(app, fixture(LONG)).await.unwrap();
            assert_eq!(loaded(&fake, 2, wait).await, ["audio/mp4", "audio/x-wav"], "{failure:?}");
            tokio::time::sleep(Duration::from_secs(2)).await;
            assert!(progress().0 > 0.5, "{failure:?} : {:?}", progress());
            assert!((progress().1 - 12.0).abs() < 0.1, "{:?}", progress());
            let seen = names(&events);
            assert!(!seen.contains(&"network-player-error".to_string()) && !seen.contains(&"playback-ended".to_string()), "{seen:?}");
            select(None).await;
        }
    });
}

#[test]
fn a_wav_that_does_not_start_either_is_reported_once() {
    block_on(async {
        let fake = select_fake(MP4_AND_WAV, vec![("audio/mp4", Failure::ReportsError), ("audio/x-wav", Failure::ReportsError)]).await;
        let (app, events) = AppHandle::new();
        play(app, fixture(LONG)).await.unwrap();
        let error = event(&events, "network-player-error", Duration::from_secs(20)).await;
        assert_eq!(error, Some(ErrorCode::PlayerDidNotStart.legacy().into()));
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(fake.loaded_mimes(), ["audio/mp4", "audio/x-wav"]);
        assert!(!formats::any_failure(&fake.renderer().id));
        select(None).await;
    });
}

#[test]
fn a_track_that_stops_at_once_starts_again_in_wav() {
    block_on(async {
        let fake = select_fake(MP4_AND_WAV, vec![("audio/mp4", Failure::StopsAtOnce)]).await;
        let (app, events) = AppHandle::new();
        play(app.clone(), fixture(LONG)).await.unwrap();
        // Saut demandé pendant l'échec : repris par le WAV.
        seek(5.0).await.unwrap();
        assert_eq!(loaded(&fake, 2, 6).await, ["audio/mp4", "audio/x-wav"]);
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert!(progress().0 > 5.0, "{:?}", progress());
        assert_eq!(fake.count("Seek"), 2);
        assert!(!names(&events).contains(&"playback-ended".to_string()));
        select(None).await;

        // Un morceau très court qui s'arrête vite est simplement fini.
        let fake = select_fake(MP4_AND_WAV, vec![("audio/mp4", Failure::StopsAtOnce)]).await;
        play(app, fixture("alac16.m4a")).await.unwrap();
        assert!(event(&events, "playback-ended", Duration::from_secs(5)).await.is_some());
        assert_eq!(fake.loaded_mimes(), ["audio/mp4"]);
        select(None).await;
    });
}

#[test]
fn a_track_skipped_by_the_player_is_played_before_the_next() {
    block_on(async {
        let fake = select_fake(MP4_AND_WAV, vec![("audio/mp4", Failure::SkipsToNext)]).await;
        let (app, events) = AppHandle::new();
        play(app, fixture(LONG)).await.unwrap();
        set_next(Some(fixture("flac16.flac"))).await;
        assert_eq!(loaded(&fake, 2, 6).await, ["audio/mp4", "audio/x-wav"]);
        tokio::time::sleep(Duration::from_secs(1)).await;
        // La suite est de nouveau préparée, et rien n'a été compté comme écouté.
        assert_eq!(fake.count("SetNextAVTransportURI"), 2);
        assert!(!names(&events).contains(&"track-advanced".to_string()));
        select(None).await;
    });
}

#[test]
fn a_stop_or_a_pause_is_never_taken_for_a_failure() {
    block_on(async {
        let fake = select_fake(MP4_AND_WAV, vec![("audio/mp4", Failure::ReportsError)]).await;
        play(AppHandle::new().0, fixture(LONG)).await.unwrap();
        tokio::time::sleep(Duration::from_millis(700)).await;
        stop().await.unwrap();
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert_eq!(fake.loaded_mimes(), ["audio/mp4"]);

        let fake = select_fake(MP4_AND_WAV, vec![("audio/mp4", Failure::StopsAtOnce)]).await;
        play(AppHandle::new().0, fixture(LONG)).await.unwrap();
        tokio::time::sleep(Duration::from_millis(700)).await;
        toggle_pause().await.unwrap();
        tokio::time::sleep(Duration::from_secs(3)).await;
        assert!(!fake.loaded_mimes().contains(&"audio/x-wav".to_string()));
        select(None).await;
    });
}
