use super::*;
use crate::repository::library::track_path_repository::TrackPathRepository;
use crate::repository::server::server_repository::ServerRepository;

async fn base() -> SqlitePool {
    let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
    pool
}

const AB: LoopPoints = LoopPoints { start: Some(12.5), end: Some(98.765) };

async fn paths(pool: &SqlitePool) -> Vec<String> {
    sqlx::query_scalar("SELECT path FROM track_loops ORDER BY path").fetch_all(pool).await.unwrap()
}

#[tokio::test]
async fn points_are_kept_replaced_and_forgotten() {
    let pool = base().await;
    assert_eq!(TrackLoopRepository::find(&pool, "/m/a.flac").await.unwrap(), None);
    TrackLoopRepository::save(&pool, "/m/a.flac", AB).await.unwrap();
    assert_eq!(TrackLoopRepository::find(&pool, "/m/a.flac").await.unwrap(), Some(AB));

    let only_a = LoopPoints { start: Some(3.), end: None };
    TrackLoopRepository::save(&pool, "/m/a.flac", only_a).await.unwrap();
    assert_eq!(TrackLoopRepository::find(&pool, "/m/a.flac").await.unwrap(), Some(only_a));

    TrackLoopRepository::save(&pool, "/m/a.flac", LoopPoints::default()).await.unwrap();
    assert!(paths(&pool).await.is_empty());
}

#[tokio::test]
async fn points_follow_a_moved_file_its_cue_tracks_and_a_renamed_folder() {
    let pool = base().await;
    for path in ["/m/a.flac", "/m/album.flac#cue/3", "/autre/b.flac"] {
        TrackLoopRepository::save(&pool, path, AB).await.unwrap();
    }
    // Trace d'un fichier disparu à la nouvelle place : les points du fichier déplacé l'emportent.
    TrackLoopRepository::save(&pool, "/m/b.flac", LoopPoints { start: Some(1.), end: None }).await.unwrap();
    let mut tx = pool.begin().await.unwrap();
    TrackPathRepository::repoint(&mut tx, "/m/a.flac", "/m/b.flac").await.unwrap();
    TrackPathRepository::replace_prefix(&mut tx, "/m", "/nas/music").await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(paths(&pool).await, ["/autre/b.flac", "/nas/music/album.flac#cue/3", "/nas/music/b.flac"]);
    assert_eq!(TrackLoopRepository::find(&pool, "/nas/music/b.flac").await.unwrap(), Some(AB));
}

#[tokio::test]
async fn points_of_a_removed_server_leave_with_it() {
    let pool = base().await;
    sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO media_servers (id, profil_id, name, url, username) VALUES (7, 1, 'NAS', 'http://nas', '')").execute(&pool).await.unwrap();
    for path in ["remote://7/al/s1", "remote://7/al/s2", "remote://8/al/s1", "/m/a.flac"] {
        TrackLoopRepository::save(&pool, path, AB).await.unwrap();
    }
    let mut conn = pool.acquire().await.unwrap();
    ServerRepository::purge_paths(&mut conn, &["remote://7/al/s2".to_string()]).await.unwrap();
    drop(conn);
    assert_eq!(paths(&pool).await, ["/m/a.flac", "remote://7/al/s1", "remote://8/al/s1"]);
    ServerRepository::delete(&pool, 7).await.unwrap();
    assert_eq!(paths(&pool).await, ["/m/a.flac", "remote://8/al/s1"]);
}
