use std::path::PathBuf;

use crate::app::platform::app_state::AppState;
use crate::app::platform::runtime;
use crate::app::State;
use crate::core::audio_analyser::loop_tags;
use crate::helper::error::app_error::AppError;
use crate::models::player::LoopPoints;
use crate::repository::playback::track_loop_repository::TrackLoopRepository;

/// Points de la boucle A-B réglés à la main pour ce titre.
pub async fn get_track_loop(state: State<'_, AppState>, path: String) -> Result<LoopPoints, AppError> {
    Ok(TrackLoopRepository::find(&state.pool, &path).await?.unwrap_or_default())
}

/// Garde ces points ; aucun : ceux du titre sont oubliés.
pub async fn save_track_loop(state: State<'_, AppState>, path: String, points: LoopPoints) -> Result<(), AppError> {
    TrackLoopRepository::save(&state.pool, &path, points).await.map_err(AppError::from)
}

/// Points écrits dans les tags du fichier, lus hors du fil de l'interface.
pub async fn read_loop_tags(path: String) -> LoopPoints {
    runtime::spawn_blocking(move || loop_tags::read(&PathBuf::from(path))).await.unwrap_or_default()
}
