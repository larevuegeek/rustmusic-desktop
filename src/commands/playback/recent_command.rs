use std::path::Path;

use crate::app::State;

use crate::{query::recent::recent_file_list_row::RecentFileListRow, repository::recent::recent_file_repository::RecentFileRepository, app::platform::app_state::AppState};
use crate::helper::error::app_error::AppError;

/// L'historique du profil (chaque profil a le sien).
pub async fn get_recent_files(
    state: State<'_, AppState>,
    profile_id: i64,
    source_id: Option<i64>,
) -> Result<Vec<RecentFileListRow>, AppError> {

    let recent_files: Vec<RecentFileListRow> = match RecentFileRepository::get_recent_files(&state.pool, profile_id, source_id).await {
        Ok(recent_files) => recent_files,
        Err(e) => return Err(format!("Failed to get recent files : {}", e).into())
    };

    Ok(recent_files)
}


pub async fn insert_recent_file(
    state: State<'_, AppState>,
    profile_id: i64,
    path: String,
) -> Result<(), AppError> {
    // Les épisodes ont leur propre suivi : l'historique reste musical.
    if crate::core::podcast::download::is_episode_path(Path::new(&path)) {
        return Ok(());
    }

    let _ = match RecentFileRepository::insert_recent_file(&state.pool, profile_id, path).await {
        Ok(library) => library,
        Err(e) => return Err(format!("Failed to insert recent file : {}", e).into())
    };

    Ok(())
}

pub async fn remove_recent_file(
    state: State<'_, AppState>,
    profile_id: i64,
    path: String,
) -> Result<(), AppError> {

    let _ = match RecentFileRepository::remove_recent_file(&state.pool, profile_id, path).await {
        Ok(r) => r,
        Err(e) => return Err(format!("Failed to remove recent file : {}", e).into())
    };

    Ok(())
}

pub async fn clear_recent_files(
    state: State<'_, AppState>,
    profile_id: i64,
    source_id: Option<i64>,
) -> Result<(), AppError> {

    let _ = match RecentFileRepository::clear_recent_files(&state.pool, profile_id, source_id).await {
        Ok(r) => r,
        Err(e) => return Err(format!("Failed to clear recent files : {}", e).into())
    };

    Ok(())
}

/// Mémorise où l'on en est dans le morceau en cours, pour pouvoir reprendre.
pub async fn save_playback_position(
    state: State<'_, AppState>,
    profile_id: i64,
    path: String,
    position: f64,
    duration: Option<f64>,
) -> Result<(), AppError> {
    if crate::service::podcast::podcast_service::save_position(&state.pool, Path::new(&path), position, duration).await {
        return Ok(());
    }
    RecentFileRepository::save_position(&state.pool, profile_id, &path, position)
        .await
        .map_err(AppError::from)
}
