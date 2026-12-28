use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::app::AppHandle;

use crate::core::audio_analyser::audio_analyser::AudioAnalyser;
use crate::core::audio_player::audio_player::AudioPlayer;
use crate::commands::playback::playback;
use crate::entity::audio::audio_file::AudioFile;
use crate::helper::error::app_error::ErrorCode;
use crate::helper::files::reader::read_dir_deep;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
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

    let path_file: PathBuf = PathBuf::from(&path);

    // Épisode de podcast : sa fiche vient de la base, le fichier n'est peut-être pas encore là.
    if let Some(file) = podcast_service::audio_file(pool, &path_file).await {
        return file;
    }

    let result_audio_file = AudioAnalyser::analyse_audio_file(&path_file).map_err(|e| e.to_string());

    match result_audio_file {
        Ok(audio_file) => {
            log::debug!("✅ Analyse réussie : {}", audio_file.path);
            // Durée fausse gardée par un ancien scan : corrigée sans attendre le prochain.
            let seconds = f64::from(audio_file.duration);
            if seconds > 0.0 {
                match LibraryTrackRepository::correct_duration(pool, &path, seconds).await {
                    Ok(true) => log::info!("⏱  Durée corrigée : {seconds:.0} s pour {path}"),
                    Ok(false) => {}
                    Err(e) => log::warn!("⏱  Durée non corrigée pour {path} : {e}"),
                }
            }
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
    play_file_from(app_handle, path, None).await;
}

/// Lit `path` depuis `start` secondes (lecteur local seulement).
pub async fn play_file_from(app_handle: AppHandle, path: String, start: Option<f64>) {
    let path_file = PathBuf::from(path);
    log::debug!("File selected {:?}", path_file);
    let request = PLAY_REQUEST.fetch_add(1, Ordering::SeqCst) + 1;
    // Épisode : téléchargement lancé d'abord ; un lecteur réseau attend le fichier complet.
    let whole = playback::target() == playback::Target::Upnp;
    let pool = app_handle.state::<AppState>().pool.clone();
    // Piste d'une feuille CUE : ses bornes, pour que le moteur n'en lise que le passage.
    if let Err(e) = crate::service::library::cue_tracks::prepare(&pool, &path_file).await {
        log::warn!("💿 Piste CUE illisible : {e}");
        let _ = app_handle.emit("playback-preparing", false);
        let _ = app_handle.emit("cue-play-error", e.to_string());
        return;
    }
    if let Err(e) = podcast_service::prepare(&pool, &path_file, whole).await {
        log::warn!("🎙️  Épisode illisible : {e}");
        let _ = app_handle.emit("playback-preparing", false);
        let _ = app_handle.emit("podcast-error", e.to_string());
        return;
    }
    // Morceau d'un serveur : pris dans le cache ou téléchargé pendant l'écoute ; le suivant continue d'arriver.
    let next = crate::commands::audio::audio_command::wanted_next();
    crate::core::subsonic::stream::play_only(&path_file, next.as_deref());
    let wait = if whole { track_service::Wait::Whole } else { track_service::Wait::Start };
    if let Err(e) = track_service::prepare(&pool, &path_file, wait).await {
        // Un autre morceau a été lancé entre-temps : son échec (souvent une annulation) ne compte plus.
        if PLAY_REQUEST.load(Ordering::SeqCst) != request {
            return;
        }
        log::warn!("☁️  Morceau distant illisible : {e}");
        let _ = app_handle.emit("playback-preparing", false);
        let _ = app_handle.emit("server-play-error", e.to_string());
        return;
    }
    if PLAY_REQUEST.load(Ordering::SeqCst) != request {
        return;
    }
    // Le « en cours » des serveurs part au début de l'écoute (`listen_started`), qui voit
    // aussi les morceaux enchaînés sans blanc.
    // Vitesse : celle de l'émission pour un épisode (en sortie partagée), normale sinon ou vers un lecteur réseau.
    let speed = if whole { None } else { podcast_service::speed_for(&pool, &path_file).await };
    crate::core::audio_player::output::set_shared_only(speed.is_some());
    crate::core::audio_player::time_stretch::set_speed(speed.unwrap_or(1.0));
    playback::play(app_handle, path_file, start).await;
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
