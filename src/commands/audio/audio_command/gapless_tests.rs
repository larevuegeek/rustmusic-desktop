use super::prepare_next_track;
use crate::core::audio_player::preload;
use crate::core::podcast::download;
use crate::core::subsonic::stream;
use crate::helper::error::app_error::AppError;
use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};
use std::path::PathBuf;
use std::sync::{atomic::AtomicBool, Arc};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

// Ces essais exercent la même annonce globale que le lecteur.
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
const FORMAT: preload::StreamFormat = preload::StreamFormat {
    source_rate: 44100,
    source_channels: 2,
    output_rate: 44100,
    output_channels: 2,
};
const FRAMES: usize = 44100 * 4;

/// WAV assez long pour que la préparation rende la main avant la fin du transfert.
fn wav() -> Vec<u8> {
    let data_len = (FRAMES * 2 * 2) as u32;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes());
    bytes.extend_from_slice(&44100_u32.to_le_bytes());
    bytes.extend_from_slice(&(44100_u32 * 4).to_le_bytes());
    bytes.extend_from_slice(&4_u16.to_le_bytes());
    bytes.extend_from_slice(&16_u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for _ in 0..FRAMES {
        bytes.extend_from_slice(&8192_i16.to_le_bytes());
        bytes.extend_from_slice(&(-8192_i16).to_le_bytes());
    }
    bytes
}

/// Vrai HTTP local, avec en-têtes et fin du fichier libérés séparément par le test.
struct RemoteTrack {
    pool: SqlitePool,
    path: PathBuf,
    file: PathBuf,
    url: String,
    requested: oneshot::Receiver<()>,
    headers: oneshot::Sender<()>,
    tail: oneshot::Sender<bool>,
    server: JoinHandle<()>,
}

impl RemoteTrack {
    async fn new() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let (requested_tx, requested) = oneshot::channel();
        let (headers, headers_rx) = oneshot::channel();
        let (tail, tail_rx) = oneshot::channel();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            requested_tx.send(()).unwrap();
            if headers_rx.await.is_err() {
                return;
            }
            let bytes = wav();
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                bytes.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
            let split = 300 * 1024;
            if socket.write_all(&bytes[..split]).await.is_err() {
                return;
            }
            if tail_rx.await.unwrap_or(false) {
                // L'annulation du client peut déjà avoir fermé la connexion.
                let _ = socket.write_all(&bytes[split..]).await;
            }
        });
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT INTO media_servers (id, profil_id, name, url, username, token, salt) VALUES (1, 1, 'Test', ?, 'test', 'token', 'salt')")
            .bind(&base).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library (id, profil_id, name) VALUES (1, 1, 'Test')")
            .execute(&pool)
            .await
            .unwrap();
        let song = uuid::Uuid::new_v4().simple().to_string();
        let path = PathBuf::from(format!("remote://1/album/{song}"));
        sqlx::query("INSERT INTO library_files (library_id, path, filename, extension) VALUES (1, ?, 'track.wav', 'wav')")
            .bind(path.to_str().unwrap()).execute(&pool).await.unwrap();
        Self {
            pool,
            path,
            file: stream::cache_dir().join("1").join(format!("{song}.wav")),
            url: base,
            requested,
            headers,
            tail,
            server,
        }
    }

    fn prepare(&self) -> JoinHandle<Result<(), AppError>> {
        let pool = self.pool.clone();
        let path = self.path.clone();
        tokio::spawn(async move { prepare_next_track(&pool, Some(path)).await })
    }
}

async fn bounded<F: std::future::Future>(future: F) -> F::Output {
    tokio::time::timeout(Duration::from_secs(10), future)
        .await
        .expect("opération bloquée")
}

fn decode_next() -> JoinHandle<()> {
    tokio::task::spawn_blocking(|| preload::run_preload(FORMAT, Arc::new(AtomicBool::new(false))))
}

#[tokio::test]
async fn uncached_next_survives_play_start_and_promotes_all_samples() {
    let _serial = SERIAL.lock().await;
    let track = RemoteTrack::new().await;
    let preparation = track.prepare();
    bounded(track.requested).await.unwrap();
    // La requête existe, mais le serveur n'a encore envoyé aucun en-tête.
    assert!(!track.file.exists());
    assert!(!preparation.is_finished());
    assert!(preload::announced_next().is_none());
    stream::play_only(std::path::Path::new("remote://1/album/current"));
    track.headers.send(()).unwrap();
    bounded(preparation).await.unwrap().unwrap();
    assert_eq!(preload::announced_next().as_ref(), Some(&track.path));
    assert!(
        !track.file.exists(),
        "le transfert doit encore être en cours"
    );
    let decoder = decode_next();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        !decoder.is_finished(),
        "le préchargement doit attendre la fin du fichier"
    );
    track.tail.send(true).unwrap();
    bounded(track.server).await.unwrap();
    bounded(decoder).await.unwrap();
    let next = preload::take_ready().expect("piste distante préchargée");
    assert_eq!(next.path, track.path);
    assert_eq!(next.samples.len(), FRAMES * 2);
    assert_eq!(next.duration_secs, 4.0);
    assert_eq!(&next.samples[..2], &[0.25, -0.25]);
    assert_eq!(&next.samples[next.samples.len() - 2..], &[0.25, -0.25]);

    // Le même morceau, désormais en cache, n'a besoin d'aucun serveur.
    prepare_next_track(&track.pool, Some(track.path.clone()))
        .await
        .unwrap();
    bounded(decode_next()).await.unwrap();
    assert_eq!(preload::take_ready().unwrap().samples, next.samples);
    prepare_next_track(&track.pool, None).await.unwrap();
    std::fs::remove_file(track.file).unwrap();
}

#[tokio::test]
async fn delayed_preparation_cannot_restore_a_replaced_or_cleared_next_track() {
    let _serial = SERIAL.lock().await;
    for replacement in [Some(PathBuf::from("replacement.flac")), None] {
        let track = RemoteTrack::new().await;
        let preparation = track.prepare();
        bounded(track.requested).await.unwrap();
        prepare_next_track(&track.pool, replacement.clone())
            .await
            .unwrap();
        assert_eq!(preload::announced_next(), replacement);
        track.headers.send(()).unwrap();
        track.tail.send(true).unwrap();
        bounded(track.server).await.unwrap();
        bounded(preparation).await.unwrap().unwrap();
        assert_eq!(preload::announced_next(), replacement);
        let dl = download::get(&track.file);
        if let Some(dl) = dl {
            bounded(tokio::task::spawn_blocking(move || {
                dl.wait_for(u64::MAX, Duration::from_secs(5))
            }))
            .await
            .unwrap()
            .unwrap();
        }
        std::fs::remove_file(track.file).unwrap();
    }
}

#[tokio::test]
async fn interrupted_download_is_not_promoted_as_a_short_track() {
    let _serial = SERIAL.lock().await;
    let track = RemoteTrack::new().await;
    let preparation = track.prepare();
    bounded(track.requested).await.unwrap();
    track.headers.send(()).unwrap();
    bounded(preparation).await.unwrap().unwrap();
    let decoder = decode_next();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!decoder.is_finished());
    track.tail.send(false).unwrap();
    bounded(track.server).await.unwrap();
    bounded(decoder).await.unwrap();
    assert!(
        preload::take_ready().is_none(),
        "un début de piste n'est pas une piste complète"
    );
    prepare_next_track(&track.pool, None).await.unwrap();
}

#[tokio::test]
async fn play_start_still_cancels_unrelated_downloads() {
    let _serial = SERIAL.lock().await;
    let track = RemoteTrack::new().await;
    let (done_tx, done) = oneshot::channel();
    download::start(&track.url, track.file.clone(), None, move |result| {
        let _ = done_tx.send(result);
    });
    stream::register(&track.path, track.file.clone());
    bounded(track.requested).await.unwrap();
    prepare_next_track(&track.pool, None).await.unwrap();
    stream::play_only(std::path::Path::new("remote://1/album/current"));
    track.headers.send(()).unwrap();
    track.tail.send(true).unwrap();
    bounded(track.server).await.unwrap();
    assert!(bounded(done).await.unwrap().unwrap_err().contains("annulé"));
    assert!(!track.file.exists());
}
