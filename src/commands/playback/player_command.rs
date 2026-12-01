use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::app::{AppHandle, State};

use crate::core::audio_analyser::audio_analyser::AudioAnalyser;
use crate::core::audio_player::audio_player::AudioPlayer;
use crate::commands::playback::playback;
use crate::core::jellyfin::catalog::TICKS_PER_SECOND;
use crate::core::jellyfin::session;
use crate::core::remote::Backend;
use crate::entity::audio::audio_file::AudioFile;
use crate::helper::files::reader::read_dir_deep;
use crate::repository::server::server_repository::ServerRepository;
use crate::service::podcast::podcast_service;
use crate::service::external_server::track_service;
use crate::app::platform::app_state::AppState;

pub static AUDIO_PLAYER: OnceLock<Arc<Mutex<AudioPlayer>>> = OnceLock::new();
/// Dernière demande de lecture : une préparation d'épisode dépassée ne lance plus rien.
static PLAY_REQUEST: AtomicU64 = AtomicU64::new(0);

pub async fn open_file(app: AppHandle, path: String) -> AudioFile {
    log::debug!("Fichier sélectionné : {}", path);

    let pool = &app.state::<AppState>().pool;
    // Morceau d'un serveur : sa fiche vient de la synchronisation.
    if let Some(file) = track_service::audio_file(pool, &path).await {
        return file;
    }

    let path_file: PathBuf = PathBuf::from(path);

    // Épisode de podcast : sa fiche vient de la base, le fichier n'est peut-être pas encore là.
    if let Some(file) = podcast_service::audio_file(pool, &path_file).await {
        return file;
    }

    let result_audio_file: Result<AudioFile, Box<dyn Error>> =
        AudioAnalyser::analyse_audio_file(&path_file);

    match result_audio_file {
        Ok(audio_file) => {
            log::debug!("✅ Analyse réussie : {}", audio_file.path);
            audio_file
        }
        Err(e) => {
            log::error!("❌ Erreur d'analyse : {}", e);
            AudioFile::default()
        }
    }
}

pub async fn open_files(directory: String) -> Vec<AudioFile> {
    
    let mut files: Vec<PathBuf> = Vec::new();
    let mut audio_files: Vec<AudioFile> = Vec::new();

    let _ = read_dir_deep(&directory, &mut files);

    for file in files {

        let result_audio_file: Result<AudioFile, Box<dyn Error>> =
            AudioAnalyser::analyse_audio_file(&file);

        match result_audio_file {
            Ok(audio_file) => {
                log::debug!("✅ Analyse réussie : {}", audio_file.path);
                audio_files.push(audio_file)
            }
            Err(e) => {
                log::error!("❌ Erreur d'analyse : {}", e);
            }
        }

    }

    // Ordre de l'album : dossier, disque, piste. `read_dir` n'a pas d'ordre garanti (APFS).
    audio_files.sort_by(|a, b| {
        let key = |f: &AudioFile| {
            let parent = std::path::Path::new(&f.path).parent().map(|p| p.to_path_buf());
            (parent, f.tags.disc_number.unwrap_or(1), f.tags.track_number.unwrap_or(u16::MAX), f.path.clone())
        };
        key(a).cmp(&key(b))
    });

    audio_files
}

pub async fn play_file(app_handle: AppHandle, path: String) {
    let path_file = PathBuf::from(path);
    log::debug!("File selected {:?}", path_file);
    let request = PLAY_REQUEST.fetch_add(1, Ordering::SeqCst) + 1;
    // Épisode : téléchargement lancé d'abord ; un lecteur réseau attend le fichier complet.
    let whole = playback::target() == playback::Target::Upnp;
    let pool = app_handle.state::<AppState>().pool.clone();
    if let Err(e) = podcast_service::prepare(&pool, &path_file, whole).await {
        log::warn!("🎙️  Épisode illisible : {e}");
        let _ = app_handle.emit("playback-preparing", false);
        let _ = app_handle.emit("podcast-error", e);
        return;
    }
    // Morceau d'un serveur : pris dans le cache ou téléchargé pendant l'écoute.
    crate::core::subsonic::stream::play_only(&path_file);
    let wait = if whole { track_service::Wait::Whole } else { track_service::Wait::Start };
    if let Err(e) = track_service::prepare(&pool, &path_file, wait).await {
        // Un autre morceau a été lancé entre-temps : son échec (souvent une annulation) ne compte plus.
        if PLAY_REQUEST.load(Ordering::SeqCst) != request {
            return;
        }
        log::warn!("☁️  Morceau distant illisible : {e}");
        let _ = app_handle.emit("playback-preparing", false);
        let _ = app_handle.emit("server-play-error", e);
        return;
    }
    if PLAY_REQUEST.load(Ordering::SeqCst) != request {
        return;
    }
    // « En cours » envoyé par `listen_started()` : couvre aussi l'enchaînement sans blanc,
    // où `play_file` n'est pas rappelé.
    // Vitesse : celle de l'émission pour un épisode (en sortie partagée), normale sinon ou vers un lecteur réseau.
    let speed = if whole { None } else { podcast_service::speed_for(&pool, &path_file).await };
    crate::core::audio_player::output::set_shared_only(speed.is_some());
    crate::core::audio_player::time_stretch::set_speed(speed.unwrap_or(1.0));
    playback::play(app_handle, path_file).await;
}

/// Empêche la mise en veille automatique tant que la musique joue (l'écran peut s'éteindre).
pub fn set_sleep_blocked(block_on: bool) {
    crate::core::system::sleep::set_blocked(block_on);
}

pub async fn pause_play() {
    log::debug!("Demande de pause");
    playback::toggle_pause().await;
}

pub async fn stop_play() {
    playback::stop().await;
}

pub async fn get_progress() -> (f64, f64) {
    playback::progress()
}

pub async fn seek_to(position: f64) {
    playback::seek(position).await;
}

/// Serveur Jellyfin/Emby du morceau, s'il y en a un et qu'il est actif.
async fn jellyfin_of(state: &AppState, path: &str) -> Option<(i64, String, crate::core::jellyfin::client::Server)> {
    let (server_id, song_id) = track_service::parse(path)?;
    let song_id = song_id.to_string();
    let enabled = ServerRepository::find_one(&state.pool, server_id).await.ok().flatten()?.enabled;
    if !enabled {
        return None;
    }
    match ServerRepository::server(&state.pool, server_id).await.ok()? {
        Backend::Jellyfin(j) => Some((server_id, song_id, j)),
        _ => None,
    }
}

/// Position envoyée au serveur pendant la lecture. Muette pour les fichiers locaux
/// et les serveurs sans session ouverte.
pub async fn report_playback_progress(state: State<'_, AppState>, path: String, position: f64) -> Result<(), String> {
    let Some((server_id, song_id, server)) = jellyfin_of(&state, &path).await else { return Ok(()) };
    let Some(play_session_id) = session::current(server_id, &song_id) else { return Ok(()) };
    let ticks = (position.max(0.0) * TICKS_PER_SECOND) as i64;
    if let Err(e) = server.report_progress(&song_id, &play_session_id, ticks).await {
        log::debug!("☁️  progression de lecture non envoyée ({song_id}) : {e}");
    }
    Ok(())
}

/// Fin de lecture : la position transmise devient la durée comptée par le plugin
/// Playback Reporting. La session est fermée, même si l'envoi échoue.
pub async fn report_playback_stopped(state: State<'_, AppState>, path: String, position: f64) -> Result<(), String> {
    let Some((server_id, song_id, server)) = jellyfin_of(&state, &path).await else { return Ok(()) };
    let Some(play_session_id) = session::finish(server_id, &song_id) else { return Ok(()) };
    let ticks = (position.max(0.0) * TICKS_PER_SECOND) as i64;
    if let Err(e) = server.report_stopped(&song_id, &play_session_id, ticks).await {
        log::debug!("☁️  fin de lecture non envoyée ({song_id}) : {e}");
    }
    Ok(())
}
