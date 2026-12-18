//! Import de playlists .m3u / .m3u8 / .xspf (foobar2000, VLC, Winamp…) et export en .m3u, pour « Cet ordinateur ».

use crate::helper::error::app_error::AppError;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use sqlx::SqlitePool;

use crate::core::cue::model::frames_to_seconds;
use crate::core::cue::virtual_path;
use crate::core::playlist::m3u::{self, CuePart, M3uEntry};
use crate::core::playlist::xspf::{self, Xspf};
use crate::query::playlist::playlist_track_row::PlaylistTrackRow;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::repository::playlist::playlist_item_repository::PlaylistItemRepository;
use crate::repository::playlist::playlist_repository::PlaylistRepository;
use crate::service::library::cue_tracks;

/// Le bilan d'un import : les fichiers sans playlist sont nommés.
#[derive(Debug, Default)]
pub struct ImportReport {
    pub imported: Vec<M3uImport>,
    /// Aucun titre dans la bibliothèque.
    pub unmatched: Vec<String>,
    pub unreadable: Vec<String>,
    /// Pochette de la première playlist créée.
    pub cover: Option<String>,
}

#[derive(Debug)]
pub struct M3uImport {
    pub file: PathBuf,
    pub name: String,
    pub playlist_id: i64,
    /// Morceaux retrouvés dans la bibliothèque.
    pub added: usize,
    /// Lignes de la liste sans morceau correspondant.
    pub missing: usize,
}

/// Texte d'une liste : UTF-8, sinon Latin-1 (vieilles .m3u de Winamp).
fn read_text(path: &Path) -> Result<String, AppError> {
    let bytes = std::fs::read(path).map_err(|e| AppError::File(e.kind(), format!("{}: {e}", path.display())))?;
    Ok(String::from_utf8(bytes).unwrap_or_else(|e| e.into_bytes().iter().map(|&b| b as char).collect()))
}

/// Les morceaux locaux du profil : par chemin exact (sans la casse) et par dossier/fichier.
pub struct LocalIndex {
    exact: HashMap<String, String>,
    /// Une fin de chemin partagée par deux morceaux est ambiguë : écartée.
    tails: HashMap<String, Option<String>>,
}

impl LocalIndex {
    pub async fn load(pool: &SqlitePool, profile_id: i64) -> Result<Self, sqlx::Error> {
        let rows = LibraryTrackRepository::find_local_paths_by_profile(pool, profile_id).await?;
        let mut index = Self { exact: HashMap::new(), tails: HashMap::new() };
        for (path, id) in rows {
            index.tails.entry(m3u::tail_key(&path)).and_modify(|v| *v = None).or_insert_with(|| Some(id.clone()));
            index.exact.insert(m3u::exact_key(&path), id);
        }
        Ok(index)
    }

    /// Ce chemin désigne un morceau de la bibliothèque.
    pub fn knows(&self, path: &str) -> bool {
        self.find(path).is_some()
    }

    fn find(&self, path: &str) -> Option<&String> {
        self.exact.get(&m3u::exact_key(path)).or_else(|| self.tails.get(&m3u::tail_key(path))?.as_ref())
    }
}

/// Une liste lue et ses morceaux retrouvés ; rien n'est écrit.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadList {
    pub name: String,
    /// Morceaux de la bibliothèque, dans l'ordre et sans doublon.
    pub ids: Vec<String>,
    pub missing: usize,
}

impl ReadList {
    pub fn total(&self) -> usize {
        self.ids.len() + self.missing
    }
}

/// Les chemins d'une liste dans son ordre, et son titre si elle en a un.
pub fn entries(file: &Path) -> Result<Xspf, AppError> {
    let text = read_text(file)?;
    let base = file.parent().unwrap_or(Path::new(""));
    Ok(if xspf::is_xspf(&text) { xspf::parse(&text, base) } else { Xspf { title: None, paths: m3u::parse(&text, base) } })
}

pub fn read(index: &LocalIndex, file: &Path) -> Result<ReadList, AppError> {
    let Xspf { title, paths } = entries(file)?;
    let mut ids: Vec<String> = Vec::new();
    let mut seen: HashSet<&String> = HashSet::new();
    let mut missing = 0;
    for p in &paths {
        match index.find(&p.to_string_lossy()) {
            Some(id) if seen.insert(id) => ids.push(id.clone()),
            Some(_) => {}
            None => missing += 1,
        }
    }
    let stem = title.or_else(|| file.file_stem().map(|s| s.to_string_lossy().into_owned())).filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "Playlist".into());
    Ok(ReadList { name: stem.trim().to_string(), ids, missing })
}

/// Nom libre parmi les playlists du profil : « Nom », sinon « Nom (2) »…
async fn free_name(pool: &SqlitePool, profile_id: i64, wanted: &str) -> Result<String, sqlx::Error> {
    let taken = PlaylistRepository::names_lowercase(pool, profile_id).await?;
    let mut name = wanted.to_string();
    let mut n = 1;
    while taken.contains(&name.to_lowercase()) {
        n += 1;
        name = format!("{wanted} ({n})");
    }
    Ok(name)
}

/// Une playlist de « Cet ordinateur » par liste. Une liste dont aucun titre n'est dans la
/// bibliothèque n'en crée pas, une liste illisible n'arrête pas les autres.
pub async fn import(pool: &SqlitePool, profile_id: i64, files: &[PathBuf]) -> Result<ImportReport, AppError> {
    let index = LocalIndex::load(pool, profile_id).await?;
    let mut report = ImportReport::default();
    for file in files {
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match read(&index, file) {
            Ok(list) if list.ids.is_empty() => report.unmatched.push(name),
            Ok(list) => {
                report.cover = report.cover.or(LibraryTrackRepository::covers_of(pool, &list.ids, 1).await.pop());
                report.imported.push(create(pool, profile_id, file, list).await?);
            }
            Err(e) if files.len() == 1 => return Err(e),
            Err(e) => {
                log::warn!("Playlist illisible : {e}");
                report.unreadable.push(name);
            }
        }
    }
    Ok(report)
}

/// Crée la playlist d'une liste lue.
async fn create(pool: &SqlitePool, profile_id: i64, file: &Path, list: ReadList) -> Result<M3uImport, AppError> {
    let ReadList { name, ids, missing } = list;
    let name = free_name(pool, profile_id, &name).await?;
    let playlist = PlaylistRepository::insert_playlist(pool, profile_id, None, name.clone(), None, "#8b5cf6".into(), "mynaui:music".into(), None, 0, 0)
        .await
        ?;
    let mut tx = pool.begin().await?;
    for (i, id) in ids.iter().enumerate() {
        PlaylistItemRepository::insert_playlist_item(&mut *tx, playlist.id, id.clone(), i as i64).await?;
    }
    PlaylistRepository::recalculate_stats(&mut *tx, playlist.id).await?;
    tx.commit().await?;
    Ok(M3uImport { file: file.to_path_buf(), name, playlist_id: playlist.id, added: ids.len(), missing })
}

/// Un morceau tel qu'il s'écrit, chemin complet ; `None` s'il vient d'un serveur.
pub(super) async fn entry(pool: &SqlitePool, t: &PlaylistTrackRow) -> Option<M3uEntry> {
    let path = t.path.clone().filter(|p| !p.starts_with(crate::core::remote::SCHEME))?;
    let label = match (&t.artist_name, &t.title) {
        (Some(a), Some(ti)) => format!("{a} - {ti}"),
        (None, Some(ti)) => ti.clone(),
        _ => Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
    };
    let Some((audio, number)) = virtual_path::parse(&path) else {
        return Some(M3uEntry { path, duration: t.duration, label, part: None });
    };
    // Piste CUE : le fichier de l'album, et le passage à y lire.
    let part = cue_tracks::find(pool, &path).await.ok().map(|p| CuePart {
        number,
        start: frames_to_seconds(p.start),
        end: p.end.map(frames_to_seconds),
    });
    Some(M3uEntry { path: audio.to_string(), duration: t.duration, label, part })
}

/// Écrit les morceaux dans `dest` ; ceux d'un serveur (sans fichier sur le disque) sont laissés de côté.
/// Rend (écrits, laissés de côté).
pub async fn export(pool: &SqlitePool, tracks: &[PlaylistTrackRow], dest: &Path) -> Result<(usize, usize), AppError> {
    let mut entries: Vec<M3uEntry> = Vec::with_capacity(tracks.len());
    for track in tracks {
        entries.extend(entry(pool, track).await);
    }
    std::fs::write(dest, m3u::build(&entries)).map_err(|e| AppError::File(e.kind(), format!("{}: {e}", dest.display())))?;
    Ok((entries.len(), tracks.len() - entries.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn one(pool: &SqlitePool, file: &Path) -> M3uImport {
        import(pool, 1, &[file.to_path_buf()]).await.unwrap().imported.remove(0)
    }

    #[tokio::test]
    async fn an_m3u_from_another_machine_finds_the_tracks() {
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library (id, profil_id, name) VALUES (5, 1, 'L')").execute(&pool).await.unwrap();
        for (i, p) in ["S:/Musique/Queen/01 Bohemian.flac", "S:/Musique/Queen/02 Love.flac"].iter().enumerate() {
            sqlx::query("INSERT INTO library_files (id, library_id, path, filename) VALUES (?, 5, ?, 'x')").bind(format!("f{i}")).bind(p).execute(&pool).await.unwrap();
            sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, title, title_normalized, duration) VALUES (?, 5, ?, 't', 't', 100)")
                .bind(format!("t{i}")).bind(format!("f{i}")).execute(&pool).await.unwrap();
        }
        let dir = std::env::temp_dir().join(format!("rm-m3u-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Soirée.m3u8");
        // Exacte (autre casse), même fin de chemin sur un autre disque, absente, doublon.
        std::fs::write(&file, "#EXTM3U\ns:/musique/queen/01 bohemian.flac\nD:\\Old\\Queen\\02 Love.flac\n/x/absent.mp3\nS:/Musique/Queen/01 Bohemian.flac\n").unwrap();
        let r = one(&pool, &file).await;
        assert_eq!((r.name.as_str(), r.added, r.missing), ("Soirée", 2, 1));
        // Même nom : suffixé.
        assert_eq!(one(&pool, &file).await.name, "Soirée (2)");
        // Sans un titre connu : signalée, pas créée ; les autres s'importent.
        let (unknown, gone) = (dir.join("Ailleurs.m3u"), dir.join("absente.xspf"));
        std::fs::write(&unknown, "/x/absent.mp3\n").unwrap();
        let report = import(&pool, 1, &[unknown.clone(), gone.clone(), file.clone()]).await.unwrap();
        assert_eq!((report.imported.len(), report.unmatched, report.unreadable), (1, vec!["Ailleurs.m3u".to_string()], vec!["absente.xspf".to_string()]));
        assert!(import(&pool, 1, &[unknown]).await.unwrap().imported.is_empty());
        assert!(import(&pool, 1, &[gone]).await.is_err());
        let playlists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM playlists").fetch_one(&pool).await.unwrap();
        assert_eq!(playlists, 3);
        let count: i64 = sqlx::query_scalar("SELECT track_count FROM playlists WHERE id = ?").bind(r.playlist_id).fetch_one(&pool).await.unwrap();
        assert_eq!(count, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// VLC nomme toutes ses listes « Playlist » : c'est le nom du fichier qui compte.
    #[tokio::test]
    async fn an_xspf_gives_its_tracks_in_order_and_its_name() {
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library (id, profil_id, name) VALUES (5, 1, 'L')").execute(&pool).await.unwrap();
        // Deux albums aux mêmes « CD1/01.flac » : seul le chemin complet les départage.
        for (i, p) in ["S:/Musique/A/CD1/01.flac", "S:/Musique/B/CD1/01.flac", "S:/Musique/B/CD1/02 été.flac"].iter().enumerate() {
            sqlx::query("INSERT INTO library_files (id, library_id, path, filename) VALUES (?, 5, ?, 'x')").bind(format!("f{i}")).bind(p).execute(&pool).await.unwrap();
            sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, title, title_normalized, duration) VALUES (?, 5, ?, 't', 't', 100)")
                .bind(format!("t{i}")).bind(format!("f{i}")).execute(&pool).await.unwrap();
        }
        let list = |vlc: &str, title: &str| {
            let tracks: String = ["file:///D:/Vieux/CD1/02%20%C3%A9t%C3%A9.flac", "file:///S:/Musique/B/CD1/01.flac", "file:///S:/absent.flac", "https://x.example/r.mp3"]
                .iter()
                .map(|l| format!("<track><location>{l}</location></track>"))
                .collect();
            format!("<?xml version=\"1.0\"?><playlist version=\"1\"{vlc}><title>{title}</title><trackList>{tracks}</trackList></playlist>")
        };
        let dir = std::env::temp_dir().join(format!("rm-xspf-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Route.xspf");
        std::fs::write(&file, list(" xmlns:vlc=\"http://www.videolan.org/vlc/playlist/ns/0/\"", "Playlist")).unwrap();
        let r = one(&pool, &file).await;
        assert_eq!((r.name.as_str(), r.added, r.missing), ("Route", 2, 1));
        let ids: Vec<String> = sqlx::query_scalar("SELECT library_track_id FROM playlist_items WHERE playlist_id = ? ORDER BY sort_index").bind(r.playlist_id).fetch_all(&pool).await.unwrap();
        assert_eq!(ids, ["t2", "t1"]);
        std::fs::write(&file, list("", "Soirée d'été")).unwrap();
        let named = one(&pool, &file).await;
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(named.name, "Soirée d'été");
    }
}
