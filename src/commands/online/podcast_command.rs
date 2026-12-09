//! Commandes des podcasts : recherche, abonnements, épisodes, progression d'écoute.

use crate::app::{AppHandle, State};

use crate::core::podcast::directory::{self, DirectoryResult};
use crate::entity::podcast::podcast::{DownloadView, EpisodeView, LatestEpisode, PodcastPreview, PodcastView};
use crate::repository::podcast::podcast_repository::PodcastRepository;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::service::podcast::podcast_service::{self, ENABLED_KEY};
use crate::app::platform::app_state::AppState;
use crate::helper::error::app_error::{AppError, ErrorCode};

/// Active ou coupe les podcasts ; les abonnements sont gardés.
pub fn set_podcasts_enabled(enabled: bool) {
    podcast_service::set_enabled(enabled);
}

pub async fn podcast_search(term: String, country: String) -> Result<Vec<DirectoryResult>, AppError> {
    podcast_service::ensure_enabled()?;
    directory::search(&term, &country).await.map_err(AppError::from)
}

/// Les plus écoutés du moment ; `genre` : identifiant de catégorie Apple.
pub async fn podcast_top(country: String, genre: Option<u32>) -> Result<Vec<DirectoryResult>, AppError> {
    podcast_service::ensure_enabled()?;
    directory::top(&country, genre).await.map_err(AppError::from)
}

/// Épisodes à écouter du profil : commencés, puis nouveaux.
pub async fn get_podcast_latest(state: State<'_, AppState>, profile_id: i64, limit: Option<i64>) -> Result<Vec<LatestEpisode>, AppError> {
    PodcastRepository::latest(&state.pool, profile_id, limit.unwrap_or(20)).await.map_err(AppError::from)
}

/// Aperçu d'un flux avant l'abonnement.
pub async fn podcast_preview(url: String) -> Result<PodcastPreview, AppError> {
    podcast_service::preview(&url).await.map_err(AppError::from)
}

/// Favori : épinglé dans la barre latérale.
/// Abonnements depuis un fichier OPML (exporté d'une autre appli de podcasts).
pub async fn podcast_import_opml(state: State<'_, AppState>, profile_id: i64, path: String) -> Result<podcast_service::OpmlImport, AppError> {
    let xml = tokio::fs::read_to_string(&path).await.map_err(AppError::from)?;
    podcast_service::import_opml(&state.pool, profile_id, &xml).await.map_err(AppError::from)
}

/// Abonnements du profil écrits en OPML à `path` ; rend leur nombre.
pub async fn podcast_export_opml(state: State<'_, AppState>, profile_id: i64, path: String) -> Result<usize, AppError> {
    let (xml, count) = podcast_service::export_opml(&state.pool, profile_id).await?;
    tokio::fs::write(&path, xml).await.map_err(AppError::from)?;
    Ok(count)
}

/// Télécharge automatiquement les nouveaux épisodes de ce podcast (ceux qui paraîtront).
pub async fn set_podcast_auto_download(state: State<'_, AppState>, podcast_id: i64, on: bool) -> Result<(), AppError> {
    PodcastRepository::set_auto_download(&state.pool, podcast_id, on).await.map_err(AppError::from)
}

pub async fn set_podcast_pinned(state: State<'_, AppState>, podcast_id: i64, pinned: bool) -> Result<(), AppError> {
    PodcastRepository::set_pinned(&state.pool, podcast_id, pinned).await.map_err(AppError::from)
}

pub async fn podcast_subscribe(state: State<'_, AppState>, profile_id: i64, url: String) -> Result<PodcastView, AppError> {
    let id = podcast_service::subscribe(&state.pool, profile_id, &url).await?;
    PodcastRepository::find_one(&state.pool, id).await.map_err(AppError::from)?.ok_or(ErrorCode::PodcastNotFound.into())
}

pub async fn podcast_unsubscribe(state: State<'_, AppState>, podcast_id: i64) -> Result<(), AppError> {
    let files = podcast_service::files_of(&state.pool, podcast_id).await;
    PodcastRepository::delete(&state.pool, podcast_id).await.map_err(AppError::from)?;
    podcast_service::remove_cover(podcast_id);
    podcast_service::remove_files(&files);
    Ok(())
}

pub async fn get_podcasts(state: State<'_, AppState>, profile_id: i64) -> Result<Vec<PodcastView>, AppError> {
    PodcastRepository::find_by_profile(&state.pool, profile_id).await.map_err(AppError::from)
}

pub async fn get_podcast(state: State<'_, AppState>, podcast_id: i64) -> Result<Option<PodcastView>, AppError> {
    PodcastRepository::find_one(&state.pool, podcast_id).await.map_err(AppError::from)
}

pub async fn get_podcast_episodes(state: State<'_, AppState>, podcast_id: i64) -> Result<Vec<EpisodeView>, AppError> {
    PodcastRepository::episodes(&state.pool, podcast_id).await.map_err(AppError::from)
}

pub async fn get_podcast_episode(state: State<'_, AppState>, episode_id: i64) -> Result<Option<EpisodeView>, AppError> {
    PodcastRepository::episode(&state.pool, episode_id).await.map_err(AppError::from)
}

/// Relit un flux (`podcast_id`) ou tous ; renvoie le nombre d'épisodes parus.
pub async fn podcast_refresh(state: State<'_, AppState>, podcast_id: Option<i64>) -> Result<usize, AppError> {
    match podcast_id {
        Some(id) => podcast_service::refresh_one(&state.pool, id).await.map_err(AppError::from),
        None => {
            podcast_service::ensure_enabled()?;
            Ok(podcast_service::refresh_all(&state.pool).await)
        }
    }
}

pub async fn podcast_set_position(state: State<'_, AppState>, episode_id: i64, position: f64) -> Result<(), AppError> {
    PodcastRepository::set_position(&state.pool, episode_id, position).await.map_err(AppError::from)
}

pub async fn podcast_set_played(state: State<'_, AppState>, episode_id: i64, played: bool) -> Result<(), AppError> {
    PodcastRepository::set_played(&state.pool, episode_id, played).await.map_err(AppError::from)
}

/// Vitesse de l'épisode en cours (retenue pour son émission).
pub async fn podcast_set_speed(state: State<'_, AppState>, path: String, speed: f32) -> Result<(), AppError> {
    podcast_service::set_speed(&state.pool, std::path::Path::new(&path), speed).await.map_err(AppError::from)
}

/// Chapitres de l'épisode `path` (vide s'il n'en a pas).
pub async fn podcast_chapters(state: State<'_, AppState>, path: String) -> Result<Vec<crate::core::podcast::chapters::Chapter>, AppError> {
    Ok(podcast_service::chapters(&state.pool, std::path::Path::new(&path)).await)
}

/// Vitesse retenue pour l'émission de l'épisode `path` (sinon la vitesse par défaut).
pub async fn podcast_speed(state: State<'_, AppState>, path: String) -> Option<f32> {
    podcast_service::speed_for(&state.pool, std::path::Path::new(&path)).await
}

/// Retire une émission de « À écouter » jusqu'à son prochain épisode.
pub async fn podcast_hide_from_listen(state: State<'_, AppState>, podcast_id: i64) -> Result<(), AppError> {
    PodcastRepository::hide_from_listen(&state.pool, podcast_id).await.map_err(AppError::from)
}

/// Vide « À écouter » (les émissions reviennent avec leur prochain épisode).
pub async fn podcast_empty_listen(state: State<'_, AppState>, profile_id: i64) -> Result<(), AppError> {
    PodcastRepository::hide_all_from_listen(&state.pool, profile_id).await.map_err(AppError::from)
}

/// Efface l'historique d'écoute des podcasts du profil.
pub async fn podcast_clear_history(state: State<'_, AppState>, profile_id: i64) -> Result<(), AppError> {
    PodcastRepository::clear_history(&state.pool, profile_id).await.map_err(AppError::from)
}

pub async fn podcast_set_all_played(state: State<'_, AppState>, podcast_id: i64) -> Result<(), AppError> {
    PodcastRepository::set_all_played(&state.pool, podcast_id).await.map_err(AppError::from)
}

/// Télécharge un épisode sans l'écouter.
pub async fn podcast_download(state: State<'_, AppState>, episode_id: i64) -> Result<(), AppError> {
    podcast_service::download_episode(&state.pool, episode_id).await.map_err(AppError::from)
}

/// Efface le fichier téléchargé d'un épisode ; renvoie les octets libérés.
pub async fn podcast_delete_download(state: State<'_, AppState>, episode_id: i64) -> Result<u64, AppError> {
    podcast_service::delete_download(&state.pool, episode_id).await.map(Option::unwrap_or_default).map_err(AppError::from)
}

/// Vide les téléchargements (d'un podcast, ou de tous) ; renvoie (fichiers, octets).
pub async fn podcast_delete_downloads(
    state: State<'_, AppState>,
    profile_id: i64,
    podcast_id: Option<i64>,
    played_only: bool,
) -> Result<(usize, u64), AppError> {
    podcast_service::delete_downloads(&state.pool, profile_id, podcast_id, played_only).await.map_err(AppError::from)
}

pub async fn get_podcast_downloads(state: State<'_, AppState>, profile_id: i64) -> Result<Vec<DownloadView>, AppError> {
    podcast_service::downloads(&state.pool, profile_id).await.map_err(AppError::from)
}

/// Où reprendre un épisode ; `None` si `path` n'en est pas un.
pub async fn podcast_resume_position(state: State<'_, AppState>, path: String) -> Result<Option<f64>, AppError> {
    Ok(podcast_service::resume_position(&state.pool, std::path::Path::new(&path)).await)
}

/// Au lancement : lit le réglage et démarre la vérification de fond.
pub async fn init(state: &AppState, app: AppHandle) {
    let on = SettingsRepository::get(&state.pool, ENABLED_KEY).await.ok().flatten().as_deref() == Some("true");
    podcast_service::set_enabled(on);
    podcast_service::set_app(app.clone());
    podcast_service::start_background(app, state.pool.clone());
}
