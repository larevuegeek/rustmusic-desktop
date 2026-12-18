use crate::core::audio_metadata::test_mp3::{apev2, audio_frames, id3v1, id3v2};
use crate::helper::task::Task;
use crate::service::library::cue_tests::Bench;
use crate::service::library::library_service::LibrarySaveContext;
use crate::service::library::tag_check;

const CHECKED: &str = "SELECT COUNT(*) FROM settings WHERE key = 'mp3_tags_checked:1:d1'";

/// Ce qu'une version d'avant avait lu : ces champs manquaient.
async fn blank(b: &Bench, name: &str) {
    let file = format!("%{name}");
    for sql in [
        "UPDATE library_cache SET artist = NULL, album = NULL, year = NULL, genre = NULL WHERE path LIKE ?",
        "UPDATE library_tracks SET title = 'avant', library_album_id = (SELECT id FROM library_albums WHERE title = 'Unknown') WHERE file_id IN (SELECT id FROM library_files WHERE path LIKE ?)",
    ] {
        sqlx::query(sql).bind(&file).execute(&b.pool).await.unwrap();
    }
}

#[tokio::test]
async fn mp3_indexed_without_their_tags_are_completed_once() {
    let b = Bench::new("tags").await;
    let gain = apev2(&[("MP3GAIN_MINMAX", "100,200")]);
    b.write("gain.mp3", &[id3v2(&[("TIT2", "Titre"), ("TPE1", "Artiste"), ("TALB", "Album")]), audio_frames(), gain].concat(), 1);
    b.write("vieux.mp3", &[id3v2(&[("TIT2", "Ancien")]), audio_frames(), id3v1("Ancien", "Artiste", "Album", "1999", 3, 24)].concat(), 1);
    b.write("nu.mp3", &[id3v2(&[("TIT2", "Sans rien")]), audio_frames()].concat(), 1);
    assert_eq!(b.scan().await, 0);
    assert_eq!(b.count(CHECKED).await, 1, "premier import : rien à relire ensuite");

    blank(&b, "gain.mp3").await;
    blank(&b, "vieux.mp3").await;
    sqlx::query("UPDATE library_cache SET year = '1305' WHERE path LIKE '%vieux.mp3'").execute(&b.pool).await.unwrap();
    sqlx::query("UPDATE library_tracks SET rating = 4.5, favorite = 1, play_count = 7").execute(&b.pool).await.unwrap();
    sqlx::query("UPDATE library_files SET filename = 'intact' WHERE path LIKE '%nu.mp3'").execute(&b.pool).await.unwrap();
    sqlx::query("DELETE FROM settings").execute(&b.pool).await.unwrap();
    let dates = "SELECT COUNT(*) FROM library_files WHERE modified_at = '1700086400'";
    assert_eq!(b.count(dates).await, 3);

    let ctx = LibrarySaveContext { pool: b.pool.clone(), covers_dir: b.covers.clone() };
    let task: &'static Task = Box::leak(Box::new(Task::new()));

    // Disque absent, puis rescan en cours : rien ne bouge, à refaire.
    let away = b.root.with_extension("away");
    std::fs::rename(&b.root, &away).unwrap();
    assert_eq!((tag_check::run(&ctx, task).await.unwrap(), b.count(CHECKED).await), (0, 0));
    std::fs::rename(&away, &b.root).unwrap();
    let token = task.start().unwrap();
    assert_eq!((tag_check::run(&ctx, task).await.unwrap(), b.count(CHECKED).await), (0, 0));
    drop(token);

    assert_eq!(tag_check::run(&ctx, task).await.unwrap(), 2);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_tracks t JOIN library_albums a ON a.id = t.library_album_id WHERE a.title = 'Album' AND t.title IN ('Titre', 'Ancien')").await, 2);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_cache WHERE year = '1999' AND genre = 'Soundtrack'").await, 1);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_albums WHERE title = 'Album' AND year = 1999 AND genre = 'Soundtrack'").await, 1);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_tracks WHERE rating = 4.5 AND favorite = 1 AND play_count = 7").await, 3);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_files WHERE filename = 'intact'").await, 1, "un fichier sans rien de plus n'est pas réécrit");
    assert_eq!(b.count(dates).await, 3, "le prochain rescan ne relit rien");
    assert_eq!(b.count(CHECKED).await, 1);
    assert_eq!(tag_check::run(&ctx, task).await.unwrap(), 0);
}
