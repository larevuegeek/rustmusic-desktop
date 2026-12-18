//! Commandes « Séparer cet album » et « Réunir les albums » (#108).

use crate::app::platform::app_state::AppState;
use crate::app::State;
use crate::helper::error::app_error::AppError;
use crate::service::library::album_split::{self, SplitDone};

/// `groups` : les identifiants des pistes de chaque album voulu.
pub async fn split_album(state: State<'_, AppState>, album: String, groups: Vec<Vec<String>>) -> Result<SplitDone, AppError> {
    album_split::split(&state.pool, &album, &groups).await
}

pub async fn undo_split(state: State<'_, AppState>, done: SplitDone) -> Result<(), AppError> {
    album_split::undo(&state.pool, &done).await
}

/// Rend l'album qui reste.
pub async fn reunite_album(state: State<'_, AppState>, album: String) -> Result<String, AppError> {
    album_split::reunite(&state.pool, &album).await
}

/// Les autres albums issus de la même séparation.
pub async fn split_siblings(state: State<'_, AppState>, album: String) -> Result<usize, AppError> {
    album_split::siblings(&state.pool, &album).await
}

pub async fn dismiss_split_hint(state: State<'_, AppState>, album: String) -> Result<(), AppError> {
    album_split::dismiss_hint(&state.pool, &album).await
}
