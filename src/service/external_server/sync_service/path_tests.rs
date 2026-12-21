use super::*;
use crate::entity::library::library::LibraryCreate;
use crate::service::library::remote_folders::RemoteTree;
use sqlx::sqlite::SqlitePoolOptions;

const SERVER: i64 = 7;

fn song(id: &str, server_path: Option<&str>) -> RemoteSong {
    RemoteSong {
        id: id.into(),
        album_id: Some("a1".into()),
        title: format!("Titre {id}"),
        artist: Some("Artiste".into()),
        album: Some("Album".into()),
        suffix: Some("flac".into()),
        server_path: server_path.map(str::to_string),
        ..Default::default()
    }
}

async fn pool() -> SqlitePool {
    let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
    sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();
    pool
}

/// Bibliothèque déjà synchronisée avant cette version : chemins inconnus, notés une fois sans réécrire les morceaux.
#[tokio::test]
async fn server_paths_are_stored_once_and_build_the_folders() {
    let pool = pool().await;
    let lib = LibraryRepository::insert_library(&pool, &LibraryCreate { profile_id: 1, name: "Serveur".into(), description: None }).await.unwrap().id;
    let songs = [song("s1", Some("Air/Moon Safari/01 La femme d'argent.flac")), song("s2", None), song("s3", Some("Air/Moon Safari/02 Sexy Boy.flac"))];
    for s in &songs {
        let mut conn = pool.acquire().await.unwrap();
        save_analysed_to_db(&mut conn, lib, None, as_analysis(song_path(SERVER, s), s, None)).await.unwrap();
    }
    assert!(LibraryFilesRepository::server_paths(&pool, lib).await.unwrap().values().all(Option::is_none));

    assert_eq!(apply_server_paths(&pool, SERVER, lib, &songs).await.unwrap(), 3);
    let stored = LibraryFilesRepository::server_paths(&pool, lib).await.unwrap();
    assert_eq!(stored["remote://7/a1/s1"].as_deref(), Some("Air/Moon Safari/01 La femme d'argent.flac"));
    // Sans chemin : vide, pour ne pas être relu à chaque synchronisation.
    assert_eq!(stored["remote://7/a1/s2"].as_deref(), Some(""));
    assert_eq!(apply_server_paths(&pool, SERVER, lib, &songs).await.unwrap(), 0);

    let tree = RemoteTree::load(&pool, lib).await.unwrap();
    let root: Vec<String> = tree.list("").into_iter().map(|e| e.name).collect();
    assert_eq!(root, ["Air", "Artiste"]);
    let album = tree.list("Air/Moon Safari");
    assert_eq!(album.iter().map(|e| e.title.as_deref()).collect::<Vec<_>>(), [Some("Titre s1"), Some("Titre s3")]);
    let picked = crate::commands::library::library_command::remote_tracks_under(&pool, lib, "Air").await.unwrap();
    assert_eq!(picked.iter().map(|t| t.path.as_str()).collect::<Vec<_>>(), ["remote://7/a1/s1", "remote://7/a1/s3"]);
}
