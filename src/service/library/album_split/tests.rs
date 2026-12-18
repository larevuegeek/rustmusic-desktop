use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use sqlx::sqlite::SqlitePoolOptions;
use sqlx::SqlitePool;

use super::{dismiss_hint, reunite, siblings, split, undo, SplitDone};
use crate::core::audio_metadata::injector::edit::{FieldEdit, TagEdit};
use crate::core::audio_metadata::injector::injector;
use crate::helper::files::reader::read_dir_deep_with_progress;
use crate::helper::task::Task;
use crate::repository::library::library_album_repository::{LibraryAlbumRepository, INDEX_COMPAT_0_2_4};
use crate::service::library::library_service::{scan_files, Listing};
use crate::service::library::missing_files::{relink_renamed, remove_missing_files};
use crate::service::library::move_service::{apply_moves, undo_batch, MoveOptions};
use crate::service::library::relocate::relocate_prefix;

/// De vrais fichiers FLAC tagués, scannés comme dans l'appli.
struct Bench {
    pool: SqlitePool,
    root: PathBuf,
    covers: PathBuf,
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.root.parent().unwrap());
    }
}

/// Artiste d'album, titres, année.
const QUEEN: (&str, &[&str], &str) = ("Queen", &["Bohemian Rhapsody", "Killer Queen"], "1981");
const EURYTHMICS: (&str, &[&str], &str) = ("Eurythmics", &["Sweet Dreams", "Love Is a Stranger"], "1991");

impl Bench {
    /// Les deux « Greatest Hits » dans un même dossier, déjà scannés.
    async fn new(name: &str) -> Self {
        let base = std::env::temp_dir().join(format!("rustmusic-split-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (root, covers) = (base.join("musique"), base.join("covers"));
        std::fs::create_dir_all(&covers).unwrap();
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        for sql in ["INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')", "INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L')", INDEX_COMPAT_0_2_4] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        sqlx::query("INSERT INTO library_dirs (id, library_id, path, name) VALUES ('d1', 1, ?, 'musique')").bind(root.to_str().unwrap()).execute(&pool).await.unwrap();
        let bench = Self { pool, root, covers };
        let mut day = 0;
        for (artist, titles, year) in [QUEEN, EURYTHMICS] {
            for (i, title) in titles.iter().enumerate() {
                day += 1;
                bench.file(&format!("Hits/{artist} {i}.flac"), artist, title, "Greatest Hits", year, i as u16 + 1, day);
            }
        }
        bench.scan().await;
        bench
    }

    #[allow(clippy::too_many_arguments)]
    fn file(&self, name: &str, artist: &str, title: &str, album: &str, year: &str, number: u16, day: u64) -> PathBuf {
        let path = self.root.join(name.replace('/', std::path::MAIN_SEPARATOR_STR));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        if !path.exists() {
            std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/flac16.flac"), &path).unwrap();
        }
        let set = |v: &str| FieldEdit::Set(v.to_string());
        let edit = TagEdit { title: set(title), artist: set(artist), album: set(album), album_artist: set(artist), year: set(year), track_number: FieldEdit::Set(number), ..Default::default() };
        injector::apply(&path, &edit).unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + day * 86_400)).unwrap();
        path
    }

    async fn scan(&self) {
        let dir = self.root.to_str().unwrap().to_string();
        let mut l = Listing::default();
        assert!(read_dir_deep_with_progress(&dir, &mut l, &mut |_| true));
        relink_renamed(&self.pool, 1, std::slice::from_ref(&dir), &l.files, &l.unreadable).await.unwrap();
        let task: &'static Task = Box::leak(Box::new(Task::new()));
        assert_eq!(scan_files(&self.pool, 1, "d1", &self.covers, &l, &task.start().unwrap(), |_, _, _| {}).await.unwrap().skipped, 0);
        remove_missing_files(&self.pool, 1, &dir, &l.files, &l.unreadable).await.unwrap();
    }

    /// « artiste, année, type : titre, titre… » de chaque album, triés.
    async fn albums(&self) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT a.name || ' ' || COALESCE(la.year, '-') || ' ' || la.album_type || ' : ' || (SELECT GROUP_CONCAT(title, ', ') FROM (SELECT title FROM library_tracks WHERE library_album_id = la.id ORDER BY title))
             FROM library_albums la JOIN artists a ON a.id = la.artist_id ORDER BY 1",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }

    async fn album_of(&self, title: &str) -> String {
        sqlx::query_scalar("SELECT library_album_id FROM library_tracks WHERE title = ?").bind(title).fetch_one(&self.pool).await.unwrap()
    }

    async fn ids(&self, titles: &[&str]) -> Vec<String> {
        let mut out = Vec::new();
        for t in titles {
            out.push(sqlx::query_scalar("SELECT id FROM library_tracks WHERE title = ?").bind(t).fetch_one(&self.pool).await.unwrap());
        }
        out
    }

    async fn split(&self) -> SplitDone {
        let album = self.album_of(QUEEN.1[0]).await;
        split(&self.pool, &album, &[self.ids(QUEEN.1).await, self.ids(EURYTHMICS.1).await]).await.unwrap()
    }

    async fn dirs(&self) -> Vec<String> {
        sqlx::query_scalar("SELECT album_dir FROM library_albums ORDER BY LENGTH(album_dir), album_dir").fetch_all(&self.pool).await.unwrap()
    }

    fn hits(&self) -> String {
        self.root.join("Hits").to_str().unwrap().to_string()
    }

    async fn int(&self, sql: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&self.pool).await.unwrap()
    }
}

const APART: [&str; 2] = ["Eurythmics 1991 album : Love Is a Stranger, Sweet Dreams", "Queen 1981 album : Bohemian Rhapsody, Killer Queen"];

#[tokio::test]
async fn splitting_keeps_ratings_and_counts() {
    let b = Bench::new("split").await;
    assert_eq!(b.int("SELECT COUNT(*) FROM library_albums").await, 1, "réunis par le scan");
    sqlx::query("UPDATE library_tracks SET rating = 4.5 WHERE title = 'Sweet Dreams'").execute(&b.pool).await.unwrap();
    let done = b.split().await;

    assert_eq!(b.albums().await, APART);
    assert_eq!(b.dirs().await, [b.hits(), format!("{}#split/2", b.hits())]);
    assert_eq!((done.created.len(), siblings(&b.pool, &done.kept).await.unwrap(), siblings(&b.pool, &done.created[0]).await.unwrap()), (1, 1, 1));
    assert_eq!(b.int("SELECT COUNT(*) FROM library_tracks WHERE title = 'Sweet Dreams' AND rating = 4.5").await, 1);
    assert_eq!(b.int("SELECT total_albums FROM library").await, 2);
    assert_eq!(b.int("SELECT COUNT(*) FROM library_albums WHERE total_tracks = 2").await, 2);
    assert_eq!(b.int("SELECT COUNT(*) FROM library_artists WHERE total_albums = 1").await, 2);
}

#[tokio::test]
async fn a_rescan_keeps_the_split() {
    let b = Bench::new("rescan").await;
    b.split().await;
    b.scan().await;
    assert_eq!(b.albums().await, APART, "fichiers inchangés");

    // Les quatre fichiers sont relus en entier, l'un avec un titre corrigé.
    let mut day = 50;
    for (artist, titles, year) in [EURYTHMICS, QUEEN] {
        for (i, title) in titles.iter().enumerate() {
            day += 1;
            let title = if i == 0 { format!("{title} (Live)") } else { title.to_string() };
            b.file(&format!("Hits/{artist} {i}.flac"), artist, &title, "Greatest Hits", year, i as u16 + 1, day);
        }
    }
    b.scan().await;
    assert_eq!(
        b.albums().await,
        ["Eurythmics 1991 album : Love Is a Stranger, Sweet Dreams (Live)", "Queen 1981 album : Bohemian Rhapsody (Live), Killer Queen"]
    );
    assert_eq!(b.dirs().await.len(), 2);
}

#[tokio::test]
async fn a_new_file_joins_the_album_of_its_artist() {
    let b = Bench::new("nouveau").await;
    b.split().await;
    b.file("Hits/e9.flac", "Eurythmics", "Who's That Girl", "Greatest Hits", "1991", 9, 60);
    b.file("Hits/q9.flac", "Queen", "Save Me", "Greatest Hits", "1981", 9, 61);
    b.scan().await;
    assert_eq!(
        b.albums().await,
        ["Eurythmics 1991 album : Love Is a Stranger, Sweet Dreams, Who's That Girl", "Queen 1981 album : Bohemian Rhapsody, Killer Queen, Save Me"]
    );
    // Un artiste inconnu des deux : l'album d'origine.
    b.file("Hits/t9.flac", "Toto", "Africa", "Greatest Hits", "1982", 10, 62);
    b.scan().await;
    assert_eq!(b.album_of("Africa").await, b.album_of("Killer Queen").await);
}

#[tokio::test]
async fn a_renamed_folder_keeps_the_split() {
    let b = Bench::new("dossier").await;
    b.split().await;
    let moved = b.root.join("Best of");
    std::fs::rename(b.root.join("Hits"), &moved).unwrap();
    b.scan().await;
    let best = moved.to_str().unwrap();
    assert_eq!(b.dirs().await, [best.to_string(), format!("{best}#split/2")]);
    // Relus à leur nouvelle place : toujours deux albums.
    b.file("Best of/Queen 0.flac", "Queen", "Bohemian Rhapsody", "Greatest Hits", "1981", 1, 70);
    b.file("Best of/Eurythmics 0.flac", "Eurythmics", "Sweet Dreams", "Greatest Hits", "1991", 1, 71);
    b.scan().await;
    assert_eq!(b.albums().await, APART);
}

#[tokio::test]
async fn a_batch_rename_and_its_undo_keep_the_split() {
    let b = Bench::new("lot").await;
    b.split().await;
    let moves = std::fs::read_dir(b.root.join("Hits")).unwrap()
        .map(|f| f.unwrap().path())
        .map(|p| (p.to_str().unwrap().to_string(), b.root.join("Rangé").join(p.file_name().unwrap()).to_str().unwrap().to_string()))
        .collect();
    let outcome = apply_moves(&b.pool, Some(1), "rename", "x", moves, MoveOptions::default()).await.unwrap();
    assert_eq!(outcome.succeeded, 4);
    let new = b.root.join("Rangé").to_str().unwrap().to_string();
    assert_eq!(b.dirs().await, [new.clone(), format!("{new}#split/2")]);
    undo_batch(&b.pool, &outcome.batch_id).await.unwrap();
    assert_eq!(b.dirs().await, [b.hits(), format!("{}#split/2", b.hits())]);
}

#[tokio::test]
async fn a_relocated_library_keeps_the_suffix() {
    let b = Bench::new("racine").await;
    sqlx::query("INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('z', 'Z', 'z', 'Z')").execute(&b.pool).await.unwrap();
    for (id, dir) in [("x1", "/mnt/a/Hits"), ("x2", "/mnt/a/Hits#split/2"), ("x3", "/mnt/a/Hits 2")] {
        sqlx::query("INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized, album_dir) VALUES (?1, 1, 'z', ?1, ?1, ?2)").bind(id).bind(dir).execute(&b.pool).await.unwrap();
    }
    relocate_prefix(&b.pool, "/mnt/a/Hits", "/mnt/b/Hits").await.unwrap();
    let dirs: Vec<String> = sqlx::query_scalar("SELECT album_dir FROM library_albums WHERE id LIKE 'x%' ORDER BY id").fetch_all(&b.pool).await.unwrap();
    assert_eq!(dirs, ["/mnt/b/Hits", "/mnt/b/Hits#split/2", "/mnt/a/Hits 2"]);
}

#[tokio::test]
async fn a_new_album_title_wins_over_the_split() {
    let b = Bench::new("titre").await;
    b.split().await;
    for (i, title) in EURYTHMICS.1.iter().enumerate() {
        b.file(&format!("Hits/Eurythmics {i}.flac"), "Eurythmics", title, "Ultimate Collection", "1991", i as u16 + 1, 80 + i as u64);
    }
    b.scan().await;
    assert_eq!(b.albums().await, APART);
    assert_eq!(b.int("SELECT COUNT(*) FROM library_albums WHERE title = 'Ultimate Collection' AND album_dir NOT LIKE '%#split/%'").await, 1);
    assert_eq!(b.dirs().await.len(), 2, "l'album séparé, vidé, disparaît");
}

#[tokio::test]
async fn undo_gives_the_album_back() {
    let b = Bench::new("annuler").await;
    let before = (b.albums().await, b.dirs().await, b.album_of("Killer Queen").await);
    let done = b.split().await;
    undo(&b.pool, &done).await.unwrap();
    assert_eq!((b.albums().await, b.dirs().await, b.album_of("Sweet Dreams").await), before);
    assert_eq!(b.int("SELECT split_hint_off FROM library_albums").await, 0, "la proposition peut revenir");
    assert_eq!(b.int("SELECT total_albums FROM library").await, 1);
}

#[tokio::test]
async fn reuniting_survives_a_rescan_and_silences_the_hint() {
    let b = Bench::new("reunir").await;
    let done = b.split().await;
    let keep = reunite(&b.pool, &done.created[0]).await.unwrap();
    assert_eq!(keep, done.kept, "l'album d'origine reste");
    b.file("Hits/Eurythmics 0.flac", "Eurythmics", "Sweet Dreams", "Greatest Hits", "1991", 1, 90);
    b.scan().await;
    assert_eq!(b.dirs().await, [b.hits()]);
    assert_eq!(b.albums().await, ["Various Artists 1981 compilation : Bohemian Rhapsody, Killer Queen, Love Is a Stranger, Sweet Dreams"]);
    assert_eq!(b.int("SELECT split_hint_off FROM library_albums").await, 1);
    assert!(reunite(&b.pool, &keep).await.is_err(), "plus rien à réunir");
}

#[tokio::test]
async fn reuniting_still_works_when_the_original_is_gone() {
    let b = Bench::new("orphelin").await;
    let eurythmics = b.album_of("Sweet Dreams").await;
    let groups = [b.ids(&["Bohemian Rhapsody", "Killer Queen"]).await, b.ids(&["Sweet Dreams"]).await, b.ids(&["Love Is a Stranger"]).await];
    let done = split(&b.pool, &eurythmics, &groups).await.unwrap();
    assert_eq!(done.created.len(), 2);
    assert_eq!(b.int("SELECT COUNT(*) FROM library_albums WHERE artist_id = (SELECT id FROM artists WHERE name = 'Eurythmics')").await, 2, "deux albums du même artiste et du même titre");
    for f in ["Queen 0", "Queen 1"] {
        std::fs::remove_file(b.root.join(format!("Hits/{f}.flac"))).unwrap();
    }
    b.scan().await;
    assert_eq!(b.dirs().await, [format!("{}#split/2", b.hits()), format!("{}#split/3", b.hits())]);
    reunite(&b.pool, &done.created[1]).await.unwrap();
    assert_eq!(b.dirs().await, [b.hits()]);
    assert_eq!(b.albums().await, [APART[0]]);
}

#[tokio::test]
async fn a_split_album_can_be_split_again() {
    let b = Bench::new("encore").await;
    let done = b.split().await;
    let again = split(&b.pool, &done.created[0], &[b.ids(&["Sweet Dreams"]).await, b.ids(&["Love Is a Stranger"]).await]).await.unwrap();
    assert_eq!(b.dirs().await, [b.hits(), format!("{}#split/2", b.hits()), format!("{}#split/3", b.hits())]);
    undo(&b.pool, &again).await.unwrap();
    assert_eq!(b.albums().await, APART, "seule la dernière séparation est défaite");
}

#[tokio::test]
async fn a_chosen_cover_stays_and_the_other_album_takes_its_own() {
    let b = Bench::new("pochette").await;
    for (title, cover) in [("Bohemian Rhapsody", "q.webp"), ("Killer Queen", "q.webp"), ("Sweet Dreams", "e.webp"), ("Love Is a Stranger", "e.webp")] {
        sqlx::query("UPDATE library_cache SET thumbnail_path = ? WHERE title = ?").bind(cover).bind(title).execute(&b.pool).await.unwrap();
    }
    let cover = async |album: &str| LibraryAlbumRepository::find_by_id(&b.pool, album).await.unwrap().unwrap().cover_url;
    // La pochette de l'album est celle d'Eurythmics : c'est ce groupe qui garde l'album d'origine.
    sqlx::query("UPDATE library_albums SET cover_url = 'e.webp'").execute(&b.pool).await.unwrap();
    let done = b.split().await;
    assert_eq!(done.kept, b.album_of("Sweet Dreams").await);
    assert_eq!((cover(&done.kept).await.as_deref(), cover(&done.created[0]).await.as_deref()), (Some("e.webp"), Some("q.webp")));
    undo(&b.pool, &done).await.unwrap();

    sqlx::query("UPDATE library_albums SET cover_url = 'choisie.webp'").execute(&b.pool).await.unwrap();
    let done = b.split().await;
    assert_eq!(cover(&done.kept).await.as_deref(), Some("choisie.webp"));
}

#[tokio::test]
async fn an_incomplete_request_changes_nothing() {
    let b = Bench::new("vide").await;
    let album = b.album_of("Killer Queen").await;
    let all = b.ids(&["Bohemian Rhapsody", "Killer Queen", "Sweet Dreams", "Love Is a Stranger"]).await;
    assert!(split(&b.pool, &album, &[all.clone(), vec!["inconnu".into()]]).await.is_err());
    assert!(split(&b.pool, "absent", &[vec![all[0].clone()], vec![all[1].clone()]]).await.is_err());
    assert_eq!(b.dirs().await, [b.hits()]);
    dismiss_hint(&b.pool, &album).await.unwrap();
    assert!(LibraryAlbumRepository::find_album_by_id(&b.pool, album).await.unwrap().split_hint_off);
}
