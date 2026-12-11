use crate::app::State;
use crate::entity::search::search_result::SearchResult;
use crate::entity::search::recent_search::RecentSearch;
use crate::repository::recent::search_recent_repository::SearchRecentRepository;
use crate::repository::artist::artist_repository::ArtistRepository;
use crate::repository::library::library_album_repository::LibraryAlbumRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::service::library::composer;
use crate::app::platform::app_state::AppState;
use crate::helper::error::app_error::AppError;

pub async fn search(
    state: State<'_, AppState>,
    query: String,
    limit: Option<i64>,
    // Le profil (chacun ne voit que ses bibliothèques), puis la source ; `None` : toutes.
    profile_id: i64,
    source_id: Option<i64>,
) -> Result<Vec<SearchResult>, AppError> {
    let limit = limit.unwrap_or(10);
    let search_term = crate::helper::string::string::search_like(&query);

    let track_limit = (limit + 1) / 2;
    let album_limit = (limit * 3 / 10).max(1);
    let artist_limit = (limit * 2 / 10).max(1);

    let tracks = LibraryTrackRepository::search(&state.pool, &search_term, track_limit, profile_id, source_id)
        .await
        .map_err(AppError::from)?;

    let albums = LibraryAlbumRepository::search(&state.pool, &search_term, album_limit, profile_id, source_id)
        .await
        .map_err(AppError::from)?;

    let artists = ArtistRepository::search(&state.pool, &search_term, artist_limit, profile_id, source_id)
        .await
        .map_err(AppError::from)?;

    let composers = composer::search(&state.pool, &query, artist_limit as usize, profile_id, source_id)
        .await
        .map_err(AppError::from)?;

    let mut results: Vec<SearchResult> = Vec::new();
    results.extend(tracks);
    results.extend(albums);
    results.extend(artists);
    results.extend(composers);

    Ok(results)
}

/// La source d'un historique : `None` (toutes) devient -1.
fn source_key(source: Option<i64>) -> i64 {
    source.unwrap_or(-1)
}

pub async fn recent_searches(state: State<'_, AppState>, profile_id: i64, source_id: Option<i64>) -> Result<Vec<RecentSearch>, AppError> {
    SearchRecentRepository::list(&state.pool, profile_id, source_key(source_id)).await.map_err(AppError::from)
}

pub async fn recent_search_add(
    state: State<'_, AppState>,
    profile_id: i64,
    source_id: Option<i64>,
    kind: String,
    item: String,
    cover: Option<String>,
) -> Result<(), AppError> {
    SearchRecentRepository::add(&state.pool, profile_id, source_key(source_id), &kind, &item, cover.as_deref()).await.map_err(AppError::from)
}

pub async fn recent_search_remove(state: State<'_, AppState>, profile_id: i64, source_id: Option<i64>, kind: String, item: String) -> Result<(), AppError> {
    SearchRecentRepository::remove(&state.pool, profile_id, source_key(source_id), &kind, &item).await.map_err(AppError::from)
}

/// `all` : toutes les sources du profil (réglages), sinon la source ouverte.
pub async fn recent_search_clear(state: State<'_, AppState>, profile_id: i64, source_id: Option<i64>, all: bool) -> Result<(), AppError> {
    let source = (!all).then(|| source_key(source_id));
    SearchRecentRepository::clear(&state.pool, profile_id, source).await.map_err(AppError::from)
}
