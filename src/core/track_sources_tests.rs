use std::path::{Path, PathBuf};
use std::time::Duration;

use karbon_audio::decoder::{open_audio_decoder, open_stream_decoder, AudioDecoder, AudioPlanes, DecoderOptions, StreamKind};

use super::{announced_duration, open};
use crate::core::podcast::download;
use crate::core::radio::live;
use crate::core::subsonic::stream;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name)
}

/// Tout le décodage, entrelacé ; les entiers restent exacts dans un `f64`.
fn decode_all(mut decoder: Box<dyn AudioDecoder>) -> Vec<f64> {
    let mut out = Vec::new();
    while let Some(block) = decoder.next_block().unwrap() {
        for i in 0..block.frames {
            for c in 0..usize::from(block.spec.channels) {
                out.push(match block.planes {
                    AudioPlanes::Int(p) => f64::from(p[c][i]),
                    AudioPlanes::Float(p) => f64::from(p[c][i]),
                    AudioPlanes::Dsd(p) => f64::from(p[c][i / 8]),
                });
            }
        }
    }
    out
}

/// Serveur HTTP local qui envoie `bytes` par morceaux de 1 Ko, lentement, taille annoncée.
async fn slow_server(bytes: Vec<u8>) -> u16 {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let bytes = bytes.clone();
            tokio::spawn(async move {
                let mut request = vec![0u8; 4096];
                let _ = sock.read(&mut request).await;
                let head = format!("HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n\r\n", bytes.len());
                if sock.write_all(head.as_bytes()).await.is_err() {
                    return;
                }
                for chunk in bytes.chunks(1024) {
                    if sock.write_all(chunk).await.is_err() {
                        return;
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            });
        }
    });
    port
}

/// Le téléchargement vers `file` est-il fini (cinq secondes au plus) ?
async fn finished(file: &Path) -> bool {
    for _ in 0..250 {
        if download::get(file).is_none() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    false
}

/// Décode la source de `path` hors du runtime (lectures bloquantes).
async fn decode_source(path: &Path, expected_len: u64) -> Vec<f64> {
    let input = open(path).expect("source attendue").expect("source ouverte");
    assert_eq!(input.kind, StreamKind::Progressive { len: Some(expected_len) });
    tokio::task::spawn_blocking(move || decode_all(open_stream_decoder(input, DecoderOptions::default()).unwrap())).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_remote_track_decodes_while_arriving_then_from_the_cache() {
    // Hors du cache : `play_only` d'un test voisin y arrête les téléchargements.
    let dir = std::env::temp_dir().join(format!("rustmusic-sources-remote-{}", std::process::id()));
    for (number, name) in [(1, "flac16.flac"), (2, "opus.opus"), (3, "alac16.m4a")] {
        let bytes = std::fs::read(fixture(name)).unwrap();
        let whole = decode_all(open_audio_decoder(fixture(name), DecoderOptions::default()).unwrap());
        let port = slow_server(bytes.clone()).await;
        let file = dir.join(name);
        let _ = std::fs::remove_file(&file);
        let logical = PathBuf::from(format!("remote://990301/al/{number}"));
        let dl = download::start(&format!("http://127.0.0.1:{port}/{name}"), file.clone(), Some(42.5), |_| {});
        stream::register(&logical, file.clone());
        tokio::task::spawn_blocking(move || dl.wait_for(1, Duration::from_secs(5))).await.unwrap().unwrap();
        assert!(download::get(&file).is_some(), "{name} : déjà reçu, l'essai ne prouve rien");

        assert_eq!(announced_duration(&logical), Some(42.5));
        // Pendant le téléchargement : le fichier qui grandit, taille annoncée par le serveur.
        let heard = decode_source(&logical, bytes.len() as u64).await;
        assert!(heard == whole, "{name} : décodage différent pendant l'arrivée");

        // Reçu en entier : le fichier du cache.
        assert!(finished(&file).await, "{name} : téléchargement sans fin");
        let heard = decode_source(&logical, bytes.len() as u64).await;
        assert!(heard == whole, "{name} : décodage différent depuis le cache");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_episode_decodes_while_downloading() {
    let bytes = std::fs::read(fixture("flac24.flac")).unwrap();
    let whole = decode_all(open_audio_decoder(fixture("flac24.flac"), DecoderOptions::default()).unwrap());
    let port = slow_server(bytes.clone()).await;
    let dir = std::env::temp_dir().join(format!("rustmusic-sources-episode-{}", std::process::id()));
    let file = dir.join("episode.flac");
    let _ = std::fs::remove_file(&file);
    let dl = download::start(&format!("http://127.0.0.1:{port}/episode.flac"), file.clone(), Some(12.0), |_| {});
    tokio::task::spawn_blocking(move || dl.wait_for(1, Duration::from_secs(5))).await.unwrap().unwrap();

    assert_eq!(announced_duration(&file), Some(12.0));
    let heard = decode_source(&file, bytes.len() as u64).await;
    assert!(heard == whole, "décodage différent pendant l'arrivée");
    // Téléchargé : un fichier ordinaire, lu par le lecteur lui-même.
    assert!(finished(&file).await);
    assert!(open(&file).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ordinary_paths_have_no_source() {
    assert!(open(&fixture("flac16.flac")).is_none());
    assert!(open(Path::new("/m/album.flac#cue/2")).is_none());
    assert!(open(Path::new("remote://990302/al/unknown")).is_some_and(|r| r.is_err()));
    // La radio : la source en cours, ou une erreur, jamais le disque.
    assert!(open(Path::new(live::LIVE_PATH)).is_some());
}
