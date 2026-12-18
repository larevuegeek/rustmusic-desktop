use std::path::PathBuf;

use sqlx::SqlitePool;

use super::*;
use crate::service::file_drop::tests::{library, Folder};

async fn scan(pool: &SqlitePool, folder: &Folder, files: &[&str]) -> Option<(usize, Option<String>)> {
    let listing = Listing { playlists: files.iter().map(|f| folder.0.join(f)).collect(), ..Default::default() };
    record(pool, 5, folder.0.to_str().unwrap(), &listing).await.unwrap();
    announce(pool, 5).await.unwrap()
}

/// Quatre titres : 0 et 1 de l'album « A », 2 et 3 de « B ».
async fn music(folder: &Folder) -> SqlitePool {
    let paths: Vec<PathBuf> = ["A/1.flac", "A/2.flac", "B/1.flac", "B/2.flac"].iter().map(|p| folder.write(p, b"")).collect();
    let pool = library(&paths.iter().map(|p| p.as_path()).collect::<Vec<_>>()).await;
    sqlx::query("INSERT INTO library_dirs (id, library_id, path, name) VALUES ('d', 5, ?, 'm')").bind(folder.0.to_str().unwrap()).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('x', 'X', 'x', 'X')").execute(&pool).await.unwrap();
    for (album, tracks) in [("a", "'t0','t1'"), ("b", "'t2','t3'")] {
        sqlx::query("INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized) VALUES (?1, 5, 'x', ?1, ?1)").bind(album).execute(&pool).await.unwrap();
        sqlx::query(sqlx::AssertSqlSafe(format!("UPDATE library_tracks SET library_album_id = ? WHERE id IN ({tracks})"))).bind(album).execute(&pool).await.unwrap();
    }
    pool
}

#[tokio::test]
async fn a_list_is_announced_once_and_album_lists_never() {
    let f = Folder::new();
    let pool = music(&f).await;
    f.write("Lists/Route.m3u", b"../A/1.flac\n../B/2.flac\nabsent.flac\n");
    f.write("Lists/Vieux.m3u", b"/x/absent.flac\n");
    f.write("A/00.m3u", b"1.flac\n2.flac\n");
    let all = ["Lists/Route.m3u", "Lists/Vieux.m3u", "A/00.m3u"];
    let folder = f.0.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(scan(&pool, &f, &all).await, Some((2, Some(folder.clone()))));
    assert_eq!(scan(&pool, &f, &all).await, None, "déjà annoncées");

    let window = load(&pool, 5).await.unwrap();
    assert_eq!(window.folder, Some(folder));
    let rows: Vec<_> = window.lists.iter().map(|l| (l.name.as_str(), l.found, l.total)).collect();
    assert_eq!(rows, [("Route", 2, 3), ("Vieux", 0, 1)]);
    assert!(window.lists[0].file.starts_with("Lists"));

    // Une nouvelle liste relance le message, pour elle seule ; un fichier disparu est oublié.
    f.write("Soir.m3u", b"B/1.flac\nA/1.flac\n");
    assert_eq!(scan(&pool, &f, &["Lists/Route.m3u", "Soir.m3u"]).await.map(|a| a.0), Some(1));
    assert_eq!(count(&pool, 5).await, 2);
}

#[tokio::test]
async fn chosen_lists_are_imported_and_the_others_stay_in_the_menu() {
    let f = Folder::new();
    let pool = music(&f).await;
    for (name, text) in [("Un.m3u", "A/1.flac\nB/1.flac\n"), ("Deux.m3u", "A/2.flac\nB/2.flac\n")] {
        f.write(name, text.as_bytes());
    }
    scan(&pool, &f, &["Un.m3u", "Deux.m3u"]).await;
    let lists = load(&pool, 5).await.unwrap().lists;
    let id = |name: &str| lists.iter().find(|l| l.name == name).unwrap().id;
    let report = import(&pool, 5, &[id("Un")], &[id("Deux")]).await.unwrap();
    assert_eq!(report.imported.iter().map(|l| (l.name.as_str(), l.added)).collect::<Vec<_>>(), [("Un", 2)]);
    assert_eq!(scan(&pool, &f, &["Un.m3u", "Deux.m3u"]).await, None);
    let left = load(&pool, 5).await.unwrap().lists;
    assert_eq!(left.iter().map(|l| (l.name.as_str(), l.refused)).collect::<Vec<_>>(), [("Deux", true)]);
}

#[tokio::test]
async fn exports_and_lists_already_imported_are_not_offered() {
    let f = Folder::new();
    let pool = music(&f).await;
    let route = f.write("Route.m3u", b"A/1.flac\nB/2.flac\n");
    let export = f.write("Export/Moi.m3u8", b"../A/1.flac\n../B/2.flac\n");
    m3u_service::import(&pool, 1, &[route]).await.unwrap();
    sqlx::query("UPDATE playlists SET export_file = ?").bind(export.to_str().unwrap().to_uppercase()).execute(&pool).await.unwrap();
    assert_eq!(scan(&pool, &f, &["Route.m3u", "Export/Moi.m3u8"]).await, None);
    assert_eq!(count(&pool, 5).await, 0);
}
