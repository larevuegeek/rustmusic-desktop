use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use sqlx::sqlite::SqlitePoolOptions;
use sqlx::SqlitePool;

use super::cue_check;
use super::library_service::{import_file, scan_files, LibrarySaveContext, Listing};
use super::missing_files::{relink_renamed, remove_missing_files};
use crate::helper::files::reader::read_dir_deep_with_progress;
use crate::core::playlist::m3u;
use crate::helper::task::Task;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::repository::playlist::playlist_item_repository::PlaylistItemRepository;
use crate::service::playlist::m3u_service;

const THREE: &str = "REM GENRE Ambient\nREM DATE 2019\nPERFORMER \"Orbite\"\nTITLE \"Longue face\"\nFILE \"Album.wav\" WAVE\n  TRACK 01 AUDIO\n    TITLE \"Départ\"\n    INDEX 01 00:00:00\n  TRACK 02 AUDIO\n    TITLE \"Dérive\"\n    PERFORMER \"Nadir\"\n    INDEX 00 00:01:50\n    INDEX 01 00:02:00\n  TRACK 03 AUDIO\n    TITLE \"Retour\"\n    INDEX 01 00:05:00\n";

/// Une bibliothèque vide en mémoire, et son dossier sur le disque.
pub(super) struct Bench {
    pub(super) pool: SqlitePool,
    pub(super) root: PathBuf,
    pub(super) covers: PathBuf,
    unreadable: Vec<PathBuf>,
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.root.parent().unwrap());
    }
}

impl Bench {
    pub(super) async fn new(name: &str) -> Self {
        let base = std::env::temp_dir().join(format!("rustmusic-cue-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (root, covers) = (base.join("musique"), base.join("covers"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&covers).unwrap();
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        for sql in [
            "INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')",
            "INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L')",
            "INSERT INTO playlists (id, profil_id, name, color, icon) VALUES (9, 1, 'P', '#000', 'x')",
        ] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        sqlx::query("INSERT INTO library_dirs (id, library_id, path, name) VALUES ('d1', 1, ?, 'musique')").bind(root.to_str().unwrap()).execute(&pool).await.unwrap();
        Self { pool, root, covers, unreadable: Vec::new() }
    }

    /// Écrit un fichier daté : deux écritures d'un même test ne tombent pas dans la même seconde.
    pub(super) fn write(&self, name: &str, content: &[u8], day: u64) -> PathBuf {
        let path = self.root.join(name.replace('/', std::path::MAIN_SEPARATOR_STR));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + day * 86_400)).unwrap();
        path
    }

    /// Un rescan complet, dans l'ordre de l'appli : listage, renommages, scan, retraits. Rend le nombre de fichiers en erreur.
    pub(super) async fn scan(&self) -> usize {
        let dir = self.root.to_str().unwrap().to_string();
        let mut l = Listing::default();
        assert!(read_dir_deep_with_progress(&dir, &mut l, &mut |_| true));
        l.unreadable.extend(self.unreadable.iter().cloned());
        l.files.retain(|f| !self.unreadable.iter().any(|u| f.starts_with(u)));
        l.sheets.retain(|f| !self.unreadable.iter().any(|u| f.starts_with(u)));
        relink_renamed(&self.pool, 1, std::slice::from_ref(&dir), &l.files, &l.unreadable).await.unwrap();
        let task: &'static Task = Box::leak(Box::new(Task::new()));
        let outcome = scan_files(&self.pool, 1, "d1", &self.covers, &l, &task.start().unwrap(), |_, _, _| {}).await.unwrap();
        remove_missing_files(&self.pool, 1, &dir, &l.files, &l.unreadable).await.unwrap();
        outcome.skipped
    }

    /// (numéro, titre, id) dans l'ordre de la page Dossiers.
    async fn tracks(&self) -> Vec<(i64, String, String)> {
        LibraryTrackRepository::find_tracks_by_dir_id(&self.pool, 1, "d1").await.unwrap().into_iter()
            .map(|t| (t.track_number.map_or(0, |n| n as i64), t.title, t.id)).collect()
    }

    async fn titles(&self) -> Vec<String> {
        self.tracks().await.into_iter().map(|(_, title, _)| title).collect()
    }

    pub(super) async fn count(&self, sql: &str) -> i64 {
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_string())).fetch_one(&self.pool).await.unwrap()
    }

    async fn playlist(&self) -> Vec<String> {
        sqlx::query_scalar("SELECT lt.title FROM playlist_items pi JOIN library_tracks lt ON lt.id = pi.library_track_id WHERE pi.playlist_id = 9 ORDER BY pi.sort_index")
            .fetch_all(&self.pool).await.unwrap()
    }

    async fn add_to_playlist(&self, track: &str, index: i64) {
        sqlx::query("INSERT INTO playlist_items (playlist_id, library_track_id, sort_index) VALUES (9, ?, ?)").bind(track).bind(index).execute(&self.pool).await.unwrap();
    }
}

/// WAV mono 16 bits à 8 kHz.
fn wav(seconds: u32) -> Vec<u8> {
    let data = seconds * 16_000;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend(b"RIFF");
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(8_000u32.to_le_bytes());
    out.extend(16_000u32.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    out.resize(44 + data as usize, 0);
    out
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)).unwrap()
}

#[tokio::test]
async fn an_album_in_one_file_shows_its_tracks() {
    let b = Bench::new("first").await;
    let audio = b.write("Orbite/Album.wav", &wav(10), 1);
    b.write("Orbite/Album.cue", THREE.as_bytes(), 1);
    assert_eq!(b.scan().await, 0);

    let rows = LibraryTrackRepository::find_tracks_by_dir_id(&b.pool, 1, "d1").await.unwrap();
    let seen: Vec<_> = rows.iter().map(|t| (t.title.as_str(), t.artist.as_deref().unwrap_or_default(), t.duration.unwrap_or_default().round() as i64, t.path.clone())).collect();
    let path = |n| format!("{}#cue/{n}", audio.display());
    assert_eq!(seen, [("Départ", "Orbite", 2, path(1)), ("Dérive", "Nadir", 3, path(2)), ("Retour", "Orbite", 5, path(3))]);
    assert!(rows.iter().all(|t| t.filename == "Album.wav" && t.extension == "wav"));
    assert_eq!(rows.iter().map(|t| t.size).sum::<i64>(), std::fs::metadata(&audio).unwrap().len() as i64, "la taille du fichier, une seule fois");
    assert_eq!(rows[1].extra_tags.as_deref(), Some(r#"{"cue":{"end":375,"start":150}}"#));

    let album: (String, String, i64) = sqlx::query_as("SELECT la.title, a.name, la.year FROM library_albums la JOIN artists a ON a.id = la.artist_id").fetch_one(&b.pool).await.unwrap();
    assert_eq!(album, ("Longue face".into(), "Orbite".into(), 2019), "un seul album, à l'artiste de la feuille");
    assert_eq!(b.count("SELECT total_tracks FROM library WHERE id = 1").await, 3);
}

#[tokio::test]
async fn a_rescan_keeps_the_same_tracks() {
    let b = Bench::new("ids").await;
    b.write("Album.wav", &wav(10), 1);
    b.write("Album.cue", THREE.as_bytes(), 1);
    b.scan().await;
    let before = b.tracks().await;
    sqlx::query("UPDATE library_tracks SET play_count = 7, rating = 4 WHERE title = 'Dérive'").execute(&b.pool).await.unwrap();
    b.add_to_playlist(&before[1].2, 0).await;
    let updated = "SELECT COUNT(*) FROM library_tracks WHERE updated_at = '2001-01-01 00:00:00'";
    sqlx::query("UPDATE library_tracks SET updated_at = '2001-01-01 00:00:00'").execute(&b.pool).await.unwrap();

    b.scan().await;
    assert_eq!(b.tracks().await, before);
    assert_eq!(b.count(updated).await, 3, "rien n'a changé : rien n'est réécrit");

    // L'audio relu (nouvelle date) : mêmes pistes encore.
    b.write("Album.wav", &wav(11), 2);
    b.scan().await;
    assert_eq!(b.tracks().await, before);
    assert_eq!(b.count(updated).await, 0);
    assert_eq!(b.count("SELECT play_count FROM library_tracks WHERE title = 'Dérive'").await, 7);
    assert_eq!(b.playlist().await, ["Dérive"]);
}

#[tokio::test]
async fn a_sheet_added_later_replaces_the_whole_file_in_playlists() {
    let b = Bench::new("added").await;
    let audio = b.write("Album.wav", &wav(10), 1);
    b.write("autre.wav", &wav(1), 1);
    b.write("zut.wav", &wav(1), 1);
    b.scan().await;
    let whole = b.tracks().await;
    assert_eq!(whole.len(), 3);
    for (index, (_, _, id)) in [&whole[1], &whole[0], &whole[2]].into_iter().enumerate() {
        b.add_to_playlist(id, index as i64).await;
    }
    sqlx::query("INSERT INTO track_liked (path, profil_id) VALUES (?, 1)").bind(audio.to_str().unwrap()).execute(&b.pool).await.unwrap();
    let names = b.playlist().await;

    b.write("Album.cue", THREE.as_bytes(), 2);
    b.scan().await;
    assert_eq!(b.titles().await.len(), 5);
    assert_eq!(b.playlist().await, [names[0].as_str(), "Départ", "Dérive", "Retour", names[2].as_str()], "à la place du fichier, dans l'ordre");
    assert_eq!(b.count("SELECT COUNT(*) FROM track_liked").await, 1, "le J'aime du fichier entier reste");
    assert_eq!(b.count("SELECT COUNT(*) FROM library_files WHERE path NOT LIKE '%#cue/%'").await, 2);

    // Feuille retirée : le fichier entier revient, à sa place.
    std::fs::remove_file(b.root.join("Album.cue")).unwrap();
    b.scan().await;
    assert_eq!(b.playlist().await, names);
    assert_eq!(b.count("SELECT total_tracks FROM library WHERE id = 1").await, 3);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_albums WHERE title = 'Longue face'").await, 0, "l'album de la feuille est parti");
}

#[tokio::test]
async fn an_edited_sheet_is_picked_up_without_touching_the_audio() {
    let b = Bench::new("edited").await;
    b.write("Album.wav", &wav(10), 1);
    b.write("Album.cue", THREE.as_bytes(), 1);
    b.scan().await;
    let before = b.tracks().await;

    b.write("Album.cue", THREE.replace("Dérive", "Dérive (live)").as_bytes(), 2);
    b.scan().await;
    let after = b.tracks().await;
    assert_eq!(after[1].1, "Dérive (live)");
    assert_eq!(after.iter().map(|t| &t.2).collect::<Vec<_>>(), before.iter().map(|t| &t.2).collect::<Vec<_>>());

    // Une piste de moins : elle seule part, la précédente va au bout.
    for (index, track) in after.iter().enumerate() {
        b.add_to_playlist(&track.2, index as i64).await;
    }
    let two = THREE.split("  TRACK 03").next().unwrap();
    b.write("Album.cue", two.as_bytes(), 3);
    b.scan().await;
    assert_eq!(b.tracks().await.iter().map(|t| &t.2).collect::<Vec<_>>(), [&before[0].2, &before[1].2]);
    assert_eq!(b.playlist().await, ["Départ", "Dérive"]);

    // Feuille cassée : le fichier redevient un morceau, une seule fois relu.
    b.write("Album.cue", b"FILE \"Album.wav\" WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:00\n", 4);
    b.scan().await;
    let whole = b.tracks().await;
    assert_eq!(whole.len(), 1);
    sqlx::query("UPDATE library_tracks SET updated_at = '2001-01-01 00:00:00'").execute(&b.pool).await.unwrap();
    b.scan().await;
    assert_eq!(b.tracks().await, whole);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_tracks WHERE updated_at = '2001-01-01 00:00:00'").await, 1);
}

#[tokio::test]
async fn tracks_stay_while_the_audio_is_there_and_go_with_it() {
    let mut b = Bench::new("missing").await;
    let audio = b.write("Orbite/Album.wav", &wav(10), 1);
    b.write("Orbite/Album.cue", THREE.as_bytes(), 1);
    b.write("autre.wav", &wav(1), 1);
    b.scan().await;
    b.scan().await;
    assert_eq!(b.titles().await.len(), 4);

    // Dossier illisible pendant un scan : ses pistes restent.
    b.unreadable = vec![b.root.join("Orbite")];
    b.scan().await;
    assert_eq!(b.titles().await.len(), 4);
    b.unreadable.clear();

    std::fs::remove_file(audio).unwrap();
    b.scan().await;
    assert_eq!(b.titles().await.len(), 1);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_files").await, 1);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_albums WHERE title = 'Longue face'").await, 0);
}

#[tokio::test]
async fn an_unreadable_sheet_changes_nothing() {
    let b = Bench::new("unread").await;
    b.write("Album.wav", &wav(10), 1);
    let cue = b.write("Album.cue", THREE.as_bytes(), 1);
    b.scan().await;
    let before = b.tracks().await;

    // Listée, mais disparue à la lecture : comme un partage qui décroche.
    let dir = b.root.to_str().unwrap().to_string();
    let mut l = Listing::default();
    read_dir_deep_with_progress(&dir, &mut l, &mut |_| true);
    std::fs::remove_file(cue).unwrap();
    let task: &'static Task = Box::leak(Box::new(Task::new()));
    scan_files(&b.pool, 1, "d1", &b.covers, &l, &task.start().unwrap(), |_, _, _| {}).await.unwrap();
    assert_eq!(b.tracks().await, before);
}

#[tokio::test]
async fn an_embedded_sheet_cuts_opus_and_flac() {
    for (name, file) in [("embedded-opus", "opus_cuesheet.opus"), ("embedded-flac", "flac_cuesheet.flac")] {
        let b = Bench::new(name).await;
        let ext = file.rsplit('.').next().unwrap();
        b.write(&format!("Album.{ext}"), &fixture(file), 1);
        b.scan().await;
        let rows = LibraryTrackRepository::find_tracks_by_dir_id(&b.pool, 1, "d1").await.unwrap();
        assert_eq!(rows.iter().map(|t| (t.title.as_str(), t.artist.as_deref().unwrap_or_default())).collect::<Vec<_>>(), [("Départ", "Orbite"), ("Dérive", "Nadir"), ("Retour", "Orbite")], "{file}");
        assert_eq!(b.count("SELECT year FROM library_albums").await, 2019, "ce que la feuille tait vient des tags du fichier");
        let before = b.tracks().await;
        b.scan().await;
        assert_eq!(b.tracks().await, before);

        // Une feuille à côté passe avant celle du fichier ; retirée, l'intégrée reprend.
        b.write("Album.cue", THREE.replace("Départ", "Décollage").as_bytes(), 2);
        b.scan().await;
        assert_eq!(b.titles().await[0], "Décollage");
        std::fs::remove_file(b.root.join("Album.cue")).unwrap();
        b.scan().await;
        assert_eq!(b.tracks().await, before);
    }
}

/// Bibliothèque d'avant les feuilles intégrées : un long fichier, daté pareil, est relu une fois.
#[tokio::test]
async fn a_long_file_indexed_before_is_checked_once() {
    let b = Bench::new("recheck").await;
    b.write("Album.flac", &fixture("flac16.flac"), 1);
    b.scan().await;
    b.write("Album.flac", &fixture("flac_cuesheet.flac"), 1);
    b.scan().await;
    assert_eq!(b.titles().await.len(), 1, "même date : pas relu");

    sqlx::query("UPDATE library_tracks SET duration = 2400").execute(&b.pool).await.unwrap();
    b.scan().await;
    assert_eq!(b.titles().await.len(), 1, "déjà vérifié");
    sqlx::query("DELETE FROM settings WHERE key = 'cue_embedded_checked:d1'").execute(&b.pool).await.unwrap();
    b.scan().await;
    assert_eq!(b.titles().await, ["Départ", "Dérive", "Retour"]);
}

#[tokio::test]
async fn albums_indexed_before_are_cut_once_without_a_rescan() {
    let b = Bench::new("check").await;
    b.write("Album.flac", &fixture("flac16.flac"), 1);
    b.write("Mix.flac", &fixture("flac24.flac"), 1);
    b.scan().await;
    let whole = LibraryTrackRepository::find_tracks_by_dir_id(&b.pool, 1, "d1").await.unwrap();
    let id = whole.iter().find(|t| t.path.ends_with("Album.flac")).unwrap().id.clone();
    b.add_to_playlist(&id, 0).await;
    sqlx::query("UPDATE library_tracks SET duration = 2400, rating = 4.5, favorite = 1").execute(&b.pool).await.unwrap();
    sqlx::query("DELETE FROM settings").execute(&b.pool).await.unwrap();
    sqlx::query("UPDATE library_files SET filename = 'intact' WHERE path LIKE '%Mix.flac'").execute(&b.pool).await.unwrap();
    let ctx = LibrarySaveContext { pool: b.pool.clone(), covers_dir: b.covers.clone() };
    let task: &'static Task = Box::leak(Box::new(Task::new()));
    let checked = "SELECT COUNT(*) FROM settings WHERE key = 'cue_embedded_checked:d1'";

    // Disque absent : rien ne bouge, à refaire.
    let away = b.root.with_extension("away");
    std::fs::rename(&b.root, &away).unwrap();
    assert_eq!(cue_check::run(&ctx, task).await.unwrap(), 0);
    assert_eq!((b.titles().await.len(), b.count(checked).await), (2, 0));
    std::fs::rename(&away, &b.root).unwrap();

    // Un rescan en cours passe devant.
    b.write("Album.flac", &fixture("flac_cuesheet.flac"), 1);
    let token = task.start().unwrap();
    assert_eq!(cue_check::run(&ctx, task).await.unwrap(), 0);
    assert_eq!((b.titles().await.len(), b.count(checked).await), (2, 0));
    drop(token);

    assert_eq!(cue_check::run(&ctx, task).await.unwrap(), 1);
    assert_eq!(b.titles().await.iter().filter(|t| ["Départ", "Dérive", "Retour"].contains(&t.as_str())).count(), 3, "toujours dans la page Dossiers");
    assert_eq!(b.playlist().await.len(), 3);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_tracks WHERE rating = 4.5 AND favorite = 1").await, 4);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_files WHERE filename = 'intact'").await, 1, "un fichier sans feuille n'est pas réécrit");
    assert_eq!(b.count(checked).await, 1);
    assert_eq!(cue_check::run(&ctx, task).await.unwrap(), 0);
}

#[tokio::test]
async fn a_cue_playlist_goes_out_and_comes_back() {
    let b = Bench::new("m3u").await;
    b.write("Album.wav", &wav(9), 1);
    b.write("Album.cue", THREE.as_bytes(), 1);
    b.scan().await;
    for (i, (_, _, id)) in b.tracks().await.into_iter().enumerate() {
        b.add_to_playlist(&id, i as i64).await;
    }
    let rows = PlaylistItemRepository::find_all_tracks_by_playlist_id(&b.pool, 9).await.unwrap();
    let dest = b.root.join("liste.m3u8");
    assert_eq!(m3u_service::export(&b.pool, &rows, &dest).await.unwrap(), (3, 0));
    let text = std::fs::read_to_string(&dest).unwrap();
    let audio = b.root.join("Album.wav").to_string_lossy().into_owned();
    assert!(text.contains(&format!("#EXTVLCOPT:start-time=2.000\n#EXTVLCOPT:stop-time=5.000\n#RUSTMUSIC-CUE:2\n{audio}\n")), "{text}");
    assert!(!text.contains("#cue/"));
    let paths: Vec<String> = m3u::parse(&text, &b.root).iter().map(|p| p.to_string_lossy().into_owned()).collect();
    assert_eq!(paths, rows.iter().map(|r| r.path.clone().unwrap()).collect::<Vec<_>>());
}

#[tokio::test]
async fn one_file_per_track_changes_nothing() {
    let b = Bench::new("separate").await;
    b.write("01.wav", &wav(3), 1);
    b.write("02.wav", &wav(3), 1);
    b.write("Album.cue", b"FILE \"01.wav\" WAVE\nTRACK 01 AUDIO\nTITLE \"A\"\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nTITLE \"B\"\nINDEX 00 00:02:50\nFILE \"02.wav\" WAVE\nINDEX 01 00:00:00\n", 1);
    b.scan().await;
    assert_eq!(b.count("SELECT COUNT(*) FROM library_files WHERE path LIKE '%#cue/%'").await, 0);
    assert_eq!(b.tracks().await.len(), 2);
}

#[tokio::test]
async fn a_moved_album_keeps_its_tracks() {
    let b = Bench::new("moved").await;
    b.write("avant/Album.wav", &wav(10), 1);
    b.write("avant/Album.cue", THREE.as_bytes(), 1);
    b.write("autre.wav", &wav(1), 1);
    b.scan().await;
    let before = b.tracks().await;
    let ids = |t: &[(i64, String, String)]| { let mut v: Vec<String> = t.iter().map(|x| x.2.clone()).collect(); v.sort(); v };

    std::fs::rename(b.root.join("avant"), b.root.join("après")).unwrap();
    b.scan().await;
    assert_eq!(ids(&b.tracks().await), ids(&before));
    assert_eq!(b.count("SELECT COUNT(*) FROM library_files WHERE path LIKE '%avant%'").await, 0);
}

#[tokio::test]
async fn ten_tracks_and_more_stay_in_order() {
    let b = Bench::new("order").await;
    b.write("Album.wav", &wav(13), 1);
    let sheet: String = (1..=12).map(|n| format!("TRACK {n:02} AUDIO\nTITLE \"T{n}\"\nINDEX 01 00:{:02}:00\n", n - 1)).collect();
    b.write("Album.cue", format!("FILE \"Album.wav\" WAVE\n{sheet}").as_bytes(), 1);
    b.scan().await;
    assert_eq!(b.tracks().await.iter().map(|t| t.0).collect::<Vec<_>>(), (1..=12).collect::<Vec<_>>());
    let audio = b.root.join("Album.wav").to_str().unwrap().to_string();
    let cut = LibraryTrackRepository::find_cue_entries(&b.pool, 1, std::slice::from_ref(&audio)).await;
    assert_eq!(cut[&audio].iter().filter_map(|t| t.title.clone()).collect::<Vec<_>>(), (1..=12).map(|n| format!("T{n}")).collect::<Vec<_>>());
}

#[tokio::test]
async fn a_file_picked_by_hand_is_cut_too() {
    let b = Bench::new("import").await;
    let audio = b.write("Album.wav", &wav(10), 1);
    b.write("Album.cue", THREE.as_bytes(), 1);
    let ctx = LibrarySaveContext { pool: b.pool.clone(), covers_dir: b.covers.clone() };
    let first = import_file(&ctx, 1, audio.to_str().unwrap()).await.unwrap();
    assert_eq!(first.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Départ", "Dérive", "Retour"]);
    let again = import_file(&ctx, 1, audio.to_str().unwrap()).await.unwrap();
    assert_eq!(again.iter().map(|t| &t.id).collect::<Vec<_>>(), first.iter().map(|t| &t.id).collect::<Vec<_>>());
    assert_eq!(b.count("SELECT COUNT(*) FROM library_files").await, 3);
}

/// Aucune écriture ne doit remonter au fichier de l'album.
#[tokio::test]
async fn a_cue_track_is_never_written_nor_moved() {
    use crate::core::audio_metadata::injector::{edit::{FieldEdit, TagEdit}, injector};
    let b = Bench::new("readonly").await;
    let audio = b.write("Album.flac", &fixture("flac_cuesheet.flac"), 1);
    let before = std::fs::read(&audio).unwrap();
    let track = format!("{}#cue/2", audio.display());

    assert!(!injector::is_writable(Path::new(&track)));
    assert!(injector::is_writable(&audio), "le fichier entier, lui, l'est");
    let edit = TagEdit { title: FieldEdit::Set("Autre".into()), ..Default::default() };
    assert!(matches!(injector::apply(Path::new(&track), &edit), Err(injector::InjectError::CueTrack)));

    let target = b.root.join("Autre.flac").to_str().unwrap().to_string();
    let moves = vec![(track.clone(), target.clone()), (audio.to_str().unwrap().to_string(), format!("{target}#cue/1"))];
    let outcome = super::move_service::apply_moves(&b.pool, Some(1), "rename", "", moves, super::move_service::MoveOptions::default()).await.unwrap();
    assert_eq!((outcome.succeeded, outcome.failed.len()), (0, 2));
    assert_eq!(std::fs::read(&audio).unwrap(), before);
    assert!(!Path::new(&target).exists());
}

/// Ce que la lecture reçoit pour une piste : ses bornes, ses tags ; rien pour une piste disparue.
#[tokio::test]
async fn playing_a_cue_track_finds_its_bounds() {
    use crate::core::cue::{passage, virtual_path};
    let b = Bench::new("lecture").await;
    let audio = b.write("Album.wav", &wav(8), 1);
    b.write("Album.cue", THREE.as_bytes(), 1);
    assert_eq!(b.scan().await, 0);

    let track = |n| PathBuf::from(virtual_path::build(audio.to_str().unwrap(), n));
    super::cue_tracks::prepare(&b.pool, &track(2)).await.unwrap();
    let second = passage::of(&track(2)).unwrap();
    assert_eq!((second.start, second.end), (150, Some(375)));
    assert_eq!((second.title.as_deref(), second.artist.as_deref(), second.album.as_deref()), (Some("Dérive"), Some("Nadir"), Some("Longue face")));
    super::cue_tracks::prepare(&b.pool, &track(3)).await.unwrap();
    assert_eq!(passage::of(&track(3)).unwrap().end, None);

    let gone = super::cue_tracks::prepare(&b.pool, &track(9)).await.unwrap_err();
    assert_eq!(gone.to_string(), "cue_track_not_playable");
    assert!(passage::of(&track(9)).is_none());
    super::cue_tracks::prepare(&b.pool, &audio).await.unwrap();
}

/// Un lecteur du réseau voit les pistes et reçoit chacune dans son propre fichier.
#[tokio::test]
async fn the_dlna_server_hands_out_each_track_alone() {
    use crate::core::dlna_server::library::provider::LibraryProvider;
    let b = Bench::new("dlna").await;
    let album = wav(8);
    b.write("Album.wav", &album, 1);
    b.write("Album.cue", THREE.as_bytes(), 1);
    assert_eq!(b.scan().await, 0);

    let provider = crate::core::dlna_server::library::sqlite_provider::SqliteLibraryProvider::new(std::sync::Arc::new(b.pool.clone()));
    let listed = provider.list_folder_entries(1, b.root.to_str().unwrap()).await.unwrap().tracks;
    assert_eq!(listed.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Départ", "Dérive", "Retour"]);
    assert!(listed.iter().all(|t| t.mime_type == "audio/wav" && t.file_size.is_none()));

    let mut joined = Vec::new();
    for track in &listed {
        let file = provider.track_path(&track.id).await.unwrap();
        assert_eq!(file.extension().unwrap(), "wav");
        joined.extend_from_slice(&std::fs::read(&file).unwrap()[44..]);
    }
    assert!(joined == album[44..], "les extraits ne redonnent pas l'album");
}

/// Formats de la 0.6 : importés, classés, envoyés en WAV par le serveur DLNA ; un APE se découpe aussi.
#[tokio::test]
async fn formats_added_in_0_6_are_imported_and_served() {
    use crate::core::dlna_server::library::provider::LibraryProvider;
    let b = Bench::new("v06").await;
    let names = ["ac3_51.ac3", "ape16.ape", "dts51.dts", "eac3.eac3", "musepack.mpc", "tta16.tta", "wavpack32.wv", "wma.wma"];
    for name in names {
        b.write(name, &fixture(name), 1);
    }
    b.write("disque.iso", b"image", 1);
    assert_eq!(b.scan().await, 0);
    let formats: Vec<String> = sqlx::query_scalar("SELECT audio_format FROM library_cache ORDER BY path").fetch_all(&b.pool).await.unwrap();
    assert_eq!(formats, ["AC3", "APE", "DTS", "EAC3", "Musepack", "TTA", "WavPack", "WMA"]);

    let provider = crate::core::dlna_server::library::sqlite_provider::SqliteLibraryProvider::new(std::sync::Arc::new(b.pool.clone()));
    let listed = provider.list_folder_entries(1, b.root.to_str().unwrap()).await.unwrap().tracks;
    assert_eq!(listed.len(), names.len());
    for track in &listed {
        assert_eq!((track.mime_type.as_str(), track.channels, track.file_size), ("audio/wav", Some(2), None), "{}", track.title);
        assert_eq!(provider.track_path(&track.id).await.unwrap().extension().unwrap(), "wav");
    }
}

#[tokio::test]
async fn an_ape_album_is_cut_by_its_sheet() {
    let b = Bench::new("ape").await;
    b.write("Album.ape", &fixture("ape16.ape"), 1);
    let sheet = "TITLE \"Album\"\nFILE \"Album.wav\" WAVE\n  TRACK 01 AUDIO\n    TITLE \"Un\"\n    INDEX 01 00:00:00\n  TRACK 02 AUDIO\n    TITLE \"Deux\"\n    INDEX 01 00:00:10\n";
    b.write("Album.cue", sheet.as_bytes(), 1);
    assert_eq!(b.scan().await, 0);
    let titles: Vec<String> = sqlx::query_scalar("SELECT title FROM library_tracks ORDER BY track_number").fetch_all(&b.pool).await.unwrap();
    assert_eq!(titles, ["Un", "Deux"]);
}
