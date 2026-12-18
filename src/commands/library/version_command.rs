//! Commandes des albums présents en plusieurs qualités.

use crate::app::platform::app_state::AppState;
use crate::app::State;
use crate::helper::error::app_error::AppError;
use crate::query::track::version_row::VersionRow;
use crate::repository::library::library_version_repository::LibraryVersionRepository;

pub async fn get_version_rows(state: State<'_, AppState>, library_id: i64) -> Result<Vec<VersionRow>, AppError> {
    LibraryVersionRepository::find_rows(&state.pool, library_id).await.map_err(AppError::from)
}

/// La qualité d'un album ; les choix faits titre par titre s'effacent.
pub async fn set_album_version(state: State<'_, AppState>, albums: Vec<String>, sound: Option<String>) -> Result<(), AppError> {
    let mut tx = state.pool.begin().await?;
    LibraryVersionRepository::set_album_sound(&mut *tx, &albums, sound.as_deref()).await?;
    LibraryVersionRepository::clear_picks(&mut *tx, &albums).await?;
    tx.commit().await.map_err(AppError::from)
}

/// Le fichier choisi parmi ceux d'un titre ; `None` : celui de l'album.
pub async fn set_song_version(state: State<'_, AppState>, files: Vec<String>, picked: Option<String>) -> Result<(), AppError> {
    LibraryVersionRepository::set_pick(&state.pool, &files, picked.as_deref()).await.map_err(AppError::from)
}
