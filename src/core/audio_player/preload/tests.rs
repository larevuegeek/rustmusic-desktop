use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::{decode_track, PreloadedTrack, StreamFormat, GENERATION};
use crate::core::podcast::download;
use crate::core::subsonic::stream;

const RATE: u32 = 44_100;
const FMT: StreamFormat = StreamFormat { source_rate: RATE, source_channels: 2, output_rate: RATE, output_channels: 2 };

/// WAV 16 bits stéréo annonçant `declared` trames et n'en contenant que `present`.
fn wav(declared: u32, present: u32) -> Vec<u8> {
    let data_len = declared * 4;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..present * 2 {
        out.extend_from_slice(&(((i % 200) as i16 - 100) * 100).to_le_bytes());
    }
    out
}

fn dir_of(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rustmusic-preload-{name}-{}", std::process::id()))
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = dir_of(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn decode(path: &Path) -> Result<Option<PreloadedTrack>, String> {
    decode_track(path, FMT, &AtomicBool::new(false), GENERATION.load(Ordering::Relaxed))
}

/// Serveur HTTP local d'un seul fichier : une moitié, une pause, puis la suite, ou une coupure
/// (longueur inconnue, comme un flux transcodé).
async fn serve(body: Vec<u8>, cut: bool) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let Ok((mut sock, _)) = listener.accept().await else { return };
        let mut buf = vec![0u8; 4096];
        let _ = sock.read(&mut buf).await;
        let half = body.len() / 2;
        if cut {
            let head = "HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nTransfer-Encoding: chunked\r\n\r\n";
            let _ = sock.write_all(head.as_bytes()).await;
            let _ = sock.write_all(format!("{half:x}\r\n").as_bytes()).await;
            let _ = sock.write_all(&body[..half]).await;
            let _ = sock.write_all(b"\r\n").await;
            let _ = sock.flush().await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            // Coupure : la connexion tombe sans le bloc final.
        } else {
            let head = format!("HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = sock.write_all(head.as_bytes()).await;
            let _ = sock.write_all(&body[..half]).await;
            let _ = sock.flush().await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            let _ = sock.write_all(&body[half..]).await;
            let _ = sock.flush().await;
        }
    });
    format!("http://127.0.0.1:{port}/song.wav")
}

/// Morceau distant en cours de téléchargement, puis décodé comme par le préchargement.
async fn preload_remote(name: &str, logical: &str, body: Vec<u8>, cut: bool) -> Result<Option<PreloadedTrack>, String> {
    let url = serve(body, cut).await;
    let file = temp_dir(name).join("song.wav");
    let dl = download::start(&url, file.clone(), None, |_| {});
    stream::register(Path::new(logical), file);
    // Le décodage commence pendant le téléchargement, comme quand le suivant arrive encore.
    tokio::task::spawn_blocking(move || dl.wait_for(1024, Duration::from_secs(5))).await.unwrap().unwrap();
    let logical = PathBuf::from(logical);
    tokio::task::spawn_blocking(move || decode(&logical)).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_remote_track_cut_off_is_not_promoted() {
    let logical = "remote://990101/al/cut";
    let result = preload_remote("cut", logical, wav(22_050, 22_050), true).await;
    assert!(matches!(result, Ok(None)), "piste tronquée promue : {:?}", result.map(|t| t.map(|t| t.samples.len())));
    // L'échec n'est tranché qu'une fois le téléchargement retiré.
    let mut state = None;
    for _ in 0..50 {
        state = stream::complete(Path::new(logical), Duration::from_millis(100));
        if state.is_some() {
            break;
        }
    }
    assert_eq!(state, Some(false));
    let _ = std::fs::remove_dir_all(dir_of("cut"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_complete_remote_track_is_promoted() {
    let logical = "remote://990102/al/full";
    let track = preload_remote("full", logical, wav(22_050, 22_050), false).await.unwrap().expect("piste complète");
    assert_eq!(track.samples.len(), 22_050 * 2);
    assert_eq!(track.path, PathBuf::from(logical));
    assert_eq!(stream::complete(Path::new(logical), Duration::ZERO), Some(true));
    let _ = std::fs::remove_dir_all(dir_of("full"));
}

#[test]
fn a_local_file_with_a_bad_packet_keeps_what_was_decoded() {
    // Fichier local tronqué : le dernier paquet échoue, le début décodé reste enchaînable.
    let file = temp_dir("local").join("short.wav");
    std::fs::write(&file, wav(22_050, 10_001)).unwrap();
    let track = decode(&file).unwrap().expect("début gardé");
    assert_eq!(track.samples.len(), 10_001 * 2);
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_remote_track_with_a_bad_packet_is_not_promoted() {
    // Même fichier tronqué, mais distant (téléchargement complet) : l'erreur de lecture suffit.
    let result = preload_remote("short", "remote://990103/al/short", wav(22_050, 10_001), false).await;
    assert!(matches!(result, Ok(None)), "{:?}", result.map(|t| t.map(|t| t.samples.len())));
    let _ = std::fs::remove_dir_all(dir_of("short"));
}

#[test]
fn a_cue_track_is_preloaded_alone() {
    use crate::core::cue::passage::{self, Passage};
    let file = temp_dir("cue").join("album.wav");
    std::fs::write(&file, wav(RATE * 4, RATE * 4)).unwrap();
    let whole = decode(&file).unwrap().unwrap().samples.to_vec();
    let track = PathBuf::from(crate::core::cue::virtual_path::build(file.to_str().unwrap(), 2));
    assert!(decode(&track).is_err(), "bornes inconnues : rien à enchaîner");
    passage::register(&track, Passage { start: 100, end: Some(251), ..Passage::default() });
    let part = decode(&track).unwrap().unwrap();
    assert!(part.samples.to_vec() == whole[100 * 588 * 2..251 * 588 * 2]);
    assert_eq!(part.path, track);
    assert!((part.duration_secs - 151.0 / 75.0).abs() < 1e-9);
    let _ = std::fs::remove_dir_all(dir_of("cue"));
}
