use super::*;
use crate::entity::library::library::LibraryCreate;
use sqlx::sqlite::SqlitePoolOptions;

const SERVER: i64 = 7;

fn song(id: &str, album: &str, added_at: Option<&str>) -> RemoteSong {
    RemoteSong {
        id: id.into(),
        album_id: Some(album.into()),
        title: format!("Titre {id}"),
        artist: Some("Artiste".into()),
        album: Some(format!("Album {album}")),
        suffix: Some("flac".into()),
        added_at: added_at.map(str::to_string),
        ..Default::default()
    }
}

async fn pool() -> SqlitePool {
    let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
    sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();
    pool
}

async fn library(pool: &SqlitePool, name: &str) -> i64 {
    LibraryRepository::insert_library(pool, &LibraryCreate { profile_id: 1, name: name.into(), description: None }).await.unwrap().id
}

async fn save(pool: &SqlitePool, library_id: i64, analysis: FileAnalysisResult) {
    let mut conn = pool.acquire().await.unwrap();
    save_analysed_to_db(&mut conn, library_id, None, analysis).await.unwrap();
}

async fn album_dates(pool: &SqlitePool, library_id: i64) -> Vec<(String, String)> {
    sqlx::query_as("SELECT title, CAST(created_at AS TEXT) FROM library_albums WHERE library_id = ? ORDER BY title")
        .bind(library_id)
        .fetch_all(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn tracks_and_albums_take_the_server_dates() {
    let pool = pool().await;
    let remote = library(&pool, "Serveur").await;
    let songs = [
        song("s1", "a1", Some("2020-01-01 08:00:00")),
        song("s2", "a1", Some("2021-06-01 10:00:00")),
        song("s3", "a2", Some("2019-03-03 12:00:00")),
    ];
    for s in &songs {
        save(&pool, remote, as_analysis(song_path(SERVER, s), s, None)).await;
    }

    assert_eq!(apply_added_dates(&pool, SERVER, remote, &songs).await.unwrap(), 3);
    let tracks = LibraryTrackRepository::added_dates(&pool, remote).await.unwrap();
    assert_eq!(tracks.get("remote://7/a1/s2").map(String::as_str), Some("2021-06-01 10:00:00"));
    // Chaque album prend la date de son morceau le plus récent.
    assert_eq!(
        album_dates(&pool, remote).await,
        [("Album a1".to_string(), "2021-06-01 10:00:00".to_string()), ("Album a2".to_string(), "2019-03-03 12:00:00".to_string())]
    );

    // Rien n'a changé : rien n'est réécrit.
    assert_eq!(apply_added_dates(&pool, SERVER, remote, &songs).await.unwrap(), 0);
    assert_eq!(LibraryAlbumRepository::follow_newest_track(&pool, remote).await.unwrap(), 0);
}

#[tokio::test]
async fn a_server_without_dates_and_a_local_library_keep_theirs() {
    let pool = pool().await;
    let remote = library(&pool, "DLNA").await;
    let local = library(&pool, "Disque").await;
    let undated = [song("s1", "a1", None)];
    save(&pool, remote, as_analysis(song_path(SERVER, &undated[0]), &undated[0], None)).await;
    let mut file = as_analysis("C:/Musique/Album a9/01.flac".into(), &song("l1", "a9", None), None);
    file.file_modified = None;
    save(&pool, local, file).await;
    let (remote_before, local_before) = (album_dates(&pool, remote).await, album_dates(&pool, local).await);

    assert_eq!(apply_added_dates(&pool, SERVER, remote, &undated).await.unwrap(), 0);
    assert_eq!(album_dates(&pool, remote).await, remote_before);
    // Une date d'un autre serveur ne touche pas la bibliothèque locale.
    let dated = [song("s1", "a1", Some("2020-01-01 08:00:00"))];
    apply_added_dates(&pool, SERVER, remote, &dated).await.unwrap();
    assert_eq!(album_dates(&pool, local).await, local_before);
}
