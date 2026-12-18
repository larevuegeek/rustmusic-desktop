use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use sqlx::sqlite::SqlitePoolOptions;
use sqlx::SqlitePool;

use crate::service::file_drop::drop_listing::{list, DropKind};
use crate::service::file_drop::drop_playlists::loose_files;
use crate::service::file_drop::drop_preview::{preview, DropPreview};
use crate::service::file_drop::drop_reader::{batches, missing, read};
use crate::service::library::cue_sheets::CueSheets;

/// Un dossier à soi, effacé à la fin.
pub(crate) struct Folder(pub PathBuf);

impl Folder {
    pub(crate) fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("rustmusic-drop-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub(crate) fn write(&self, name: &str, content: &[u8]) -> PathBuf {
        let path = self.0.join(name.replace('/', std::path::MAIN_SEPARATOR_STR));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Un WAV muet d'une seconde.
pub(crate) fn wav() -> Vec<u8> {
    let data = 16_000u32;
    let mut out = Vec::new();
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

/// Profil 1, bibliothèque 5 ; les fichiers donnés y sont.
pub(crate) async fn library(paths: &[&Path]) -> SqlitePool {
    fill(SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap(), paths).await
}

/// Même base dans un fichier : l'application en ouvre plusieurs connexions à la fois.
pub(crate) async fn library_file(folder: &Folder) -> SqlitePool {
    let url = format!("sqlite://{}?mode=rwc", folder.0.join("library.db").to_string_lossy().replace('\\', "/"));
    fill(SqlitePoolOptions::new().max_connections(4).connect(&url).await.unwrap(), &[]).await
}

async fn fill(pool: SqlitePool, paths: &[&Path]) -> SqlitePool {
    sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
    sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO library (id, profil_id, name) VALUES (5, 1, 'Ma Musique')").execute(&pool).await.unwrap();
    for (i, path) in paths.iter().enumerate() {
        sqlx::query("INSERT INTO library_files (id, library_id, path, filename) VALUES (?, 5, ?, 'x')").bind(format!("f{i}")).bind(path.to_str().unwrap()).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, title, title_normalized, duration) VALUES (?, 5, ?, 't', 't', 100)")
            .bind(format!("t{i}")).bind(format!("f{i}")).execute(&pool).await.unwrap();
    }
    pool
}

fn names(files: &[PathBuf]) -> Vec<String> {
    files.iter().map(|f| f.file_name().unwrap().to_string_lossy().into_owned()).collect()
}

#[test]
fn folders_come_in_natural_order_and_the_rest_is_ignored() {
    let f = Folder::new();
    for name in ["A/10.flac", "A/2.flac", "A/cover.jpg", "A/CD2/1.flac", "A/liste.m3u"] {
        f.write(name, b"");
    }
    let alone = f.write("seul.mp3", b"");
    let note = f.write("note.txt", b"");
    let dropped = list(&[f.0.join("A"), alone.clone(), alone, note.clone()], &mut |_| true);
    assert_eq!(names(&dropped.listing.files), ["seul.mp3", "2.flac", "10.flac", "1.flac"]);
    assert_eq!((dropped.kind(), dropped.folders), (DropKind::Tracks, vec![f.0.join("A")]));
    assert_eq!(list(&[note], &mut |_| true).kind(), DropKind::Nothing);
}

#[test]
fn playlists_alone_are_playlists() {
    let f = Folder::new();
    let (a, b) = (f.write("a.m3u8", b""), f.write("b.xspf", b""));
    let dropped = list(&[a, b], &mut |_| true);
    assert_eq!((dropped.kind(), dropped.listing.playlists.len()), (DropKind::Playlists, 2));
}

#[test]
fn a_big_drop_starts_with_its_first_folder() {
    let files: Vec<PathBuf> = (0..500).map(|i| PathBuf::from(format!("/m/{}/{i}.flac", i / 12))).collect();
    let lots = batches(&files);
    assert_eq!(lots[0], 0..12);
    assert_eq!((lots.first().unwrap().start, lots.last().unwrap().end), (0, 500));
    assert!(lots.windows(2).all(|w| w[0].end == w[1].start));
    assert!(batches(&[]).is_empty());
}

#[tokio::test]
async fn files_are_read_and_the_unknown_ones_named() {
    let f = Folder::new();
    let files = vec![f.write("01.wav", &wav()), f.write("02.wav", &wav()), f.write("03.wav", b"pas du son")];
    let sheets = CueSheets::new(&files, &[], &[]);
    let found = read(&files, &sheets, &f.0.join("covers"));
    assert_eq!(found.iter().map(|t| t.track.path.clone()).collect::<Vec<_>>(), files[..2].iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>());
    let pool = library(&[&files[0]]).await;
    assert_eq!(missing(&pool, 1, &files).await.len(), 2);
    // La bibliothèque d'un autre profil ne compte pas.
    assert_eq!(missing(&pool, 2, &files).await.len(), 3);
}

async fn peek(pool: &SqlitePool, paths: &[PathBuf]) -> DropPreview {
    preview(pool, 1, paths.to_vec().into(), Arc::new(AtomicBool::new(false))).await.unwrap()
}

#[tokio::test]
async fn the_screen_tells_tracks_from_playlists() {
    let f = Folder::new();
    let song = f.write("Album/01.wav", &wav());
    let list = f.write("Route 66.m3u", b"Album/01.wav\nabsent.flac\n");
    let pool = library(&[&song]).await;
    let DropPreview::Tracks(tracks) = peek(&pool, &[f.0.join("Album")]).await else { panic!() };
    assert_eq!((tracks.count, tracks.more), (1, false));
    let DropPreview::Playlists(lists) = peek(&pool, &[list]).await else { panic!() };
    assert_eq!((lists.name.as_deref(), lists.format.as_str(), lists.total, lists.found), (Some("Route 66"), "M3U", 2, 1));
    assert_eq!(peek(&pool, &[f.write("x.txt", b"")]).await, DropPreview::Nothing);
    // Fichiers repartis avant la fin.
    assert!(preview(&pool, 1, vec![f.0.join("Album")].into(), Arc::new(AtomicBool::new(true))).await.is_none());
}

#[tokio::test]
async fn a_list_unknown_to_the_library_plays_its_files() {
    let f = Folder::new();
    let song = f.write("Album/01.wav", &wav());
    let list = f.write("Vieux disque.m3u", b"Album/01.wav\nabsent.flac\n");
    let pool = library(&[]).await;
    assert_eq!(loose_files(&pool, 1, vec![list.clone()]).await, vec![song.clone()]);
    let DropPreview::Tracks(tracks) = peek(&pool, &[list.clone()]).await else { panic!() };
    assert_eq!(tracks.count, 1);
    // Un titre connu : la liste reste une playlist à importer.
    assert!(loose_files(&library(&[&song]).await, 1, vec![list]).await.is_empty());
    // Aucun fichier sur le disque : le refus reste.
    let lost = f.write("Perdu.m3u", b"absent.flac\n");
    assert!(loose_files(&pool, 1, vec![lost.clone()]).await.is_empty());
    assert!(matches!(peek(&pool, &[lost]).await, DropPreview::Playlists(p) if p.found == 0));
}
