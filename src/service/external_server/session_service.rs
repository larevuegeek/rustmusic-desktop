//! L'écoute d'un morceau de serveur, telle que le serveur la suit : « en cours » au début,
//! position en route, fin à l'arrêt ou au morceau suivant. Jellyfin et Emby relient ces trois
//! moments par un même identifiant de session ; Subsonic ne connaît que le « en cours ».

use sqlx::SqlitePool;

use crate::core::jellyfin::client::Server as MediaBrowser;
use crate::core::jellyfin::playback_session::{self, Session};
use crate::core::remote::Backend;
use crate::repository::server::server_repository::ServerRepository;
use crate::service::external_server::feedback_service::{self, Feedback};
use crate::service::external_server::track_service::parse;

/// Le serveur Jellyfin ou Emby, actif, de ce serveur.
async fn media_browser(pool: &SqlitePool, server_id: i64) -> Option<MediaBrowser> {
    if !ServerRepository::find_one(pool, server_id).await.ok().flatten()?.enabled {
        return None;
    }
    match ServerRepository::server(pool, server_id).await.ok()? {
        Backend::Jellyfin(j) => Some(j),
        _ => None,
    }
}

/// Clôt une écoute côté serveur, à sa dernière position connue.
async fn finish(pool: &SqlitePool, session: Session) {
    let Some(server) = media_browser(pool, session.server_id).await else { return };
    if let Err(e) = server.report_playback("/Stopped", &session.song_id, &session.id, session.position, false).await {
        log::debug!("☁️  fin d'écoute non transmise ({}) : {e}", session.song_id);
    }
}

/// Un morceau commence (lancé ou enchaîné sans blanc) : l'écoute précédente se clôt, celle-ci
/// s'ouvre. Rien pour un fichier local.
pub async fn started(pool: &SqlitePool, path: &str) {
    let Some((server_id, song_id)) = parse(path) else {
        if let Some(previous) = playback_session::close() {
            finish(pool, previous).await;
        }
        return;
    };
    let Some(server) = media_browser(pool, server_id).await else {
        if let Some(previous) = playback_session::close() {
            finish(pool, previous).await;
        }
        // Subsonic : le seul « en cours » qu'il connaisse.
        feedback_service::send(pool, path, Feedback::NowPlaying).await;
        return;
    };
    let (session, previous) = playback_session::open(server_id, song_id);
    if let Some(previous) = previous {
        finish(pool, previous).await;
    }
    if let Err(e) = server.report_playback("", song_id, &session.id, 0., false).await {
        log::debug!("☁️  « en cours » non transmis ({song_id}) : {e}");
    }
}

/// Position en route (toutes les 5 s), pour le morceau dont l'écoute est ouverte.
pub async fn progress(pool: &SqlitePool, path: &str, position: f64) {
    let Some((server_id, song_id)) = parse(path) else { return };
    let Some(session) = playback_session::advance(server_id, song_id, position) else { return };
    let Some(server) = media_browser(pool, server_id).await else { return };
    if let Err(e) = server.report_playback("/Progress", song_id, &session.id, position, false).await {
        log::debug!("☁️  position d'écoute non transmise ({song_id}) : {e}");
    }
}

/// La lecture s'arrête : l'écoute ouverte se clôt.
pub async fn stopped(pool: &SqlitePool) {
    if let Some(session) = playback_session::close() {
        finish(pool, session).await;
    }
}
