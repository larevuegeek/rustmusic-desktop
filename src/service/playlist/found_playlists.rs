//! Listes .m3u, .m3u8 et .xspf vues pendant l'analyse des dossiers (#116) : proposées une fois,
//! puis rangées dans le menu « Gérer ».

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use sqlx::SqlitePool;

use crate::app::platform::runtime::spawn_blocking;
use crate::core::playlist::m3u::exact_key;
use crate::helper::error::app_error::AppError;
use crate::helper::files::reader::Listing;
use crate::repository::library::library_dirs_repository::LibraryDirRepository;
use crate::repository::library::library_repository::LibraryRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::repository::playlist::found_playlist_repository::{FoundPlaylistRepository, FoundPlaylistRow};
use crate::repository::playlist::playlist_item_repository::PlaylistItemRepository;
use crate::repository::playlist::playlist_repository::PlaylistRepository;
use crate::service::playlist::m3u_service::{self, ImportReport, LocalIndex, ReadList};

/// Une liste à proposer.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundList {
    pub id: i64,
    pub name: String,
    /// Chemin depuis le dossier de la bibliothèque.
    pub file: String,
    pub total: usize,
    pub found: usize,
    pub covers: Vec<String>,
    /// Laissée de côté lors d'un import précédent.
    pub refused: bool,
}

/// Les listes d'une bibliothèque, et son dossier s'il n'y en a qu'un en cause.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FoundLists {
    pub folder: Option<String>,
    pub lists: Vec<FoundList>,
}

/// Note les listes d'un dossier entièrement parcouru ; celles qui n'y sont plus sont oubliées.
pub async fn record(pool: &SqlitePool, library_id: i64, directory: &str, listing: &Listing) -> Result<(), sqlx::Error> {
    let known = FoundPlaylistRepository::all(pool, library_id).await?;
    if known.is_empty() && listing.playlists.is_empty() {
        return Ok(());
    }
    let exported: HashSet<String> = FoundPlaylistRepository::exported_files(pool).await?.iter().map(|p| exact_key(p)).collect();
    let present: HashMap<String, String> = listing.playlists.iter().map(|p| p.to_string_lossy().into_owned()).map(|p| (exact_key(&p), p)).filter(|(k, _)| !exported.contains(k)).collect();
    let seen: HashSet<String> = known.iter().map(|r| exact_key(&r.path)).collect();
    for (key, path) in &present {
        if !seen.contains(key) {
            FoundPlaylistRepository::add(pool, library_id, path).await?;
        }
    }
    for row in known {
        let path = Path::new(&row.path);
        let unread = listing.unreadable.iter().any(|d| path.starts_with(d));
        if path.starts_with(directory) && !unread && !present.contains_key(&exact_key(&row.path)) {
            FoundPlaylistRepository::remove(pool, row.id).await?;
        }
    }
    Ok(())
}

/// Fin d'analyse : combien de listes nouvelles à proposer ; le message ne revient pas pour elles.
pub async fn announce(pool: &SqlitePool, library_id: i64) -> Result<Option<(usize, Option<String>)>, AppError> {
    if !FoundPlaylistRepository::open(pool, library_id).await?.iter().any(|r| r.status == "new") {
        return Ok(None);
    }
    let fresh: Vec<_> = review(pool, library_id).await?.into_iter().filter(|(row, _)| row.status == "new").collect();
    // Sans un seul titre connu, rien à proposer : relues à la prochaine analyse.
    if fresh.iter().all(|(_, list)| list.ids.is_empty()) {
        return Ok(None);
    }
    for (row, _) in &fresh {
        FoundPlaylistRepository::set_status(pool, row.id, "later").await?;
    }
    let folder = common_folder(pool, library_id, fresh.iter().map(|(row, _)| row.path.as_str())).await.map(|d| folder_name(&d));
    Ok(Some((fresh.len(), folder)))
}

pub async fn count(pool: &SqlitePool, library_id: i64) -> i64 {
    FoundPlaylistRepository::count(pool, library_id).await.unwrap_or(0)
}

/// Les listes en attente, avec leurs titres retrouvés et leurs pochettes.
pub async fn load(pool: &SqlitePool, library_id: i64) -> Result<FoundLists, AppError> {
    let rows = review(pool, library_id).await?;
    let dirs = LibraryDirRepository::active_paths(pool, library_id).await?;
    let folder = common_folder(pool, library_id, rows.iter().map(|(row, _)| row.path.as_str())).await.map(|d| folder_name(&d));
    let mut lists = Vec::with_capacity(rows.len());
    for (row, list) in rows {
        let file = dirs.iter().find_map(|d| Path::new(&row.path).strip_prefix(d).ok()).map_or_else(|| row.path.clone(), |p| p.to_string_lossy().into_owned());
        lists.push(FoundList {
            id: row.id,
            file,
            total: list.total(),
            found: list.ids.len(),
            covers: LibraryTrackRepository::covers_of(pool, &list.ids, 4).await,
            refused: row.status == "refused",
            name: list.name,
        });
    }
    Ok(FoundLists { folder, lists })
}

/// Importe les listes choisies ; les autres ne sont plus proposées d'office.
pub async fn import(pool: &SqlitePool, library_id: i64, chosen: &[i64], refused: &[i64]) -> Result<ImportReport, AppError> {
    let profile = LibraryRepository::find_library_by_id(pool, library_id).await?.profile_id;
    let rows: Vec<FoundPlaylistRow> = FoundPlaylistRepository::open(pool, library_id).await?.into_iter().filter(|r| chosen.contains(&r.id)).collect();
    let files: Vec<PathBuf> = rows.iter().map(|r| PathBuf::from(&r.path)).collect();
    let report = m3u_service::import(pool, profile, &files).await?;
    for row in rows {
        let done = report.imported.iter().any(|i| i.file == Path::new(&row.path));
        FoundPlaylistRepository::set_status(pool, row.id, if done { "imported" } else { "later" }).await?;
    }
    for id in refused {
        FoundPlaylistRepository::set_status(pool, *id, "refused").await?;
    }
    Ok(report)
}

/// Relit les listes en attente ; celles déjà importées, ou qui ne listent que leur album, sont rangées.
async fn review(pool: &SqlitePool, library_id: i64) -> Result<Vec<(FoundPlaylistRow, ReadList)>, AppError> {
    let rows = FoundPlaylistRepository::open(pool, library_id).await?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let profile = LibraryRepository::find_library_by_id(pool, library_id).await?.profile_id;
    let index = LocalIndex::load(pool, profile).await?;
    let read = spawn_blocking(move || rows.into_iter().filter_map(|row| Some((m3u_service::read(&index, Path::new(&row.path)).ok()?, row))).collect::<Vec<_>>()).await.unwrap_or_default();
    let mut out = Vec::with_capacity(read.len());
    for (list, row) in read {
        let status = if list.ids.is_empty() {
            None
        } else if already_there(pool, profile, &list).await? {
            Some("imported")
        } else if is_album_list(Path::new(&row.path), &FoundPlaylistRepository::places(pool, &list.ids).await?) {
            Some("album")
        } else {
            None
        };
        match status {
            Some(status) => FoundPlaylistRepository::set_status(pool, row.id, status).await?,
            None => out.push((row, list)),
        }
    }
    Ok(out)
}

/// Une playlist du profil porte ce nom et ces titres.
async fn already_there(pool: &SqlitePool, profile: i64, list: &ReadList) -> Result<bool, sqlx::Error> {
    match PlaylistRepository::find_id_by_name(pool, profile, &list.name).await? {
        Some(id) => Ok(PlaylistItemRepository::track_ids(pool, id).await? == list.ids),
        None => Ok(false),
    }
}

/// « 00-album.m3u » : tous ses titres sont d'un même album, rangé dans le dossier de la liste.
fn is_album_list(list: &Path, places: &[(Option<String>, String)]) -> bool {
    let (Some(dir), Some((Some(album), _))) = (list.parent(), places.first()) else { return false };
    places.iter().all(|(a, path)| a.as_ref() == Some(album) && Path::new(path).starts_with(dir))
}

/// Le dossier suivi qui contient toutes ces listes.
async fn common_folder(pool: &SqlitePool, library_id: i64, files: impl Iterator<Item = &str>) -> Option<String> {
    let dirs = LibraryDirRepository::active_paths(pool, library_id).await.ok()?;
    let files: Vec<&str> = files.collect();
    dirs.into_iter().find(|d| files.iter().all(|f| Path::new(f).starts_with(d)))
}

fn folder_name(dir: &str) -> String {
    Path::new(dir).file_name().map_or_else(|| dir.to_string(), |n| n.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests;
