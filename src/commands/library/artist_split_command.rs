//! Commandes des artistes multiples : vérification (toute la bibliothèque ou un artiste), bilan, décisions.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::app::{AppHandle, State};

use crate::service::library::artist_split::{self, CheckReport};
use crate::app::platform::app_state::AppState;
use crate::helper::error::app_error::{AppError, ErrorCode};

/// Une seule vérification complète à la fois.
static RUNNING: AtomicBool = AtomicBool::new(false);

pub fn artist_check_running() -> bool {
    RUNNING.load(Ordering::SeqCst)
}

/// Lance la vérification et rend la main aussitôt. Événements : `artist-check-progress`
/// ({ done, total, name, decision, parts, images } ; `decision` vide = nom en cours), puis `artist-check-done` ({ run_id, error }).
pub async fn artist_check_start(app: AppHandle, state: State<'_, AppState>) -> Result<(), AppError> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err(ErrorCode::Busy.into());
    }
    let pool = state.pool.clone();
    crate::app::platform::runtime::spawn(async move {
        let result = match artist_split::candidates(&pool, false).await {
            Ok(names) => {
                let _ = app.emit("artist-check-progress", serde_json::json!({ "done": 0, "total": names.len(), "name": "", "decision": "", "parts": [] }));
                let progress_app = app.clone();
                let photos = artist_split::photos(&pool).await;
                artist_split::check(&pool, &names, |s| {
                    let (decision, parts) = s.result.unwrap_or(("", &[]));
                    let images = artist_split::photos_of(&photos, parts);
                    let _ = progress_app.emit(
                        "artist-check-progress",
                        serde_json::json!({ "done": s.done, "total": s.total, "name": s.name, "decision": decision, "parts": parts, "images": images }),
                    );
                })
                .await
            }
            Err(e) => Err(AppError::from(e)),
        };
        RUNNING.store(false, Ordering::SeqCst);
        let payload = match result {
            Ok(run) => serde_json::json!({ "run_id": run, "error": null }),
            Err(e) => serde_json::json!({ "run_id": null, "error": e.to_string() }),
        };
        let _ = app.emit("artist-check-done", payload);
    });
    Ok(())
}

/// Vérifie un seul nom (menu « … » d'un artiste), même déjà décidé ; rend l'identifiant du bilan.
pub async fn artist_check_name(state: State<'_, AppState>, name: String) -> Result<i64, AppError> {
    if !artist_split::doubtful(&name) {
        return Err(ErrorCode::NotDoubtful.into());
    }
    artist_split::check(&state.pool, &[name], |_| {}).await.map_err(AppError::from)
}

pub async fn artist_check_report(state: State<'_, AppState>, run_id: Option<i64>) -> Result<CheckReport, AppError> {
    artist_split::report(&state.pool, run_id).await.map_err(AppError::from)
}

/// `decision` : « whole » (un seul artiste, annule une séparation) ou « split » avec `parts`.
pub async fn artist_rule_set(state: State<'_, AppState>, name: String, decision: String, parts: Vec<String>) -> Result<(), AppError> {
    if decision != artist_split::WHOLE && decision != artist_split::SPLIT {
        return Err(AppError::text(format!("unknown decision: {decision}")));
    }
    artist_split::set_rule(&state.pool, &name, &decision, &parts).await.map_err(AppError::from)
}

/// Le nom est-il douteux (le menu « … » ne propose la vérification que dans ce cas) ?
pub fn artist_is_doubtful(name: String) -> bool {
    artist_split::doubtful(&name)
}

/// Au lancement : les règles en mémoire, pour le scan.
pub async fn init(state: &AppState) {
    artist_split::reload_rules(&state.pool).await;
}
