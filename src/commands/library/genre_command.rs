use crate::app::platform::app_state::AppState;
use crate::app::State;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::service::library::genre_index;

/// Tags combinés qu'un autre séparateur découperait, si la question n'a pas encore eu de réponse.
pub async fn combined_genres_to_ask(state: State<'_, AppState>, delimiters: String) -> Result<Vec<(String, i64)>, String> {
    if SettingsRepository::get(&state.pool, genre_index::ASKED_KEY).await.map_err(|e| e.to_string())?.is_some() {
        return Ok(Vec::new());
    }
    genre_index::detect_combined(&state.pool, &delimiters).await.map_err(|e| e.to_string())
}

/// Séparateurs choisis : réglage, table des genres, playlists intelligentes.
pub async fn set_genre_delimiters(state: State<'_, AppState>, delimiters: String) -> Result<u64, String> {
    genre_index::apply_delimiters(&state.pool, &delimiters).await.map_err(|e| e.to_string())
}

/// « Garder comme avant » : la question ne revient pas.
pub async fn keep_genres_whole(state: State<'_, AppState>) -> Result<(), String> {
    SettingsRepository::set(&state.pool, genre_index::ASKED_KEY, "1").await.map_err(|e| e.to_string())
}
