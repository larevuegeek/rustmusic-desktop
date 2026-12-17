//! Import et export de playlists .m3u / .m3u8 (foobar2000, VLC, Winamp…), pour « Cet ordinateur ».

use crate::helper::error::app_error::AppError;
use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;
use sqlx::SqlitePool;

use crate::core::cue::model::frames_to_seconds;
use crate::core::cue::virtual_path;
use crate::core::playlist::m3u::{self, CuePart, M3uEntry};
use crate::core::playlist::xspf;
use crate::query::playlist::playlist_track_row::PlaylistTrackRow;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::repository::playlist::playlist_item_repository::PlaylistItemRepository;
use crate::repository::playlist::playlist_repository::PlaylistRepository;
use crate::service::library::cue_tracks;

#[derive(Debug, Serialize)]
pub struct M3uImport {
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
async fn local_index(pool: &SqlitePool, profile_id: i64) -> Result<(HashMap<String, String>, HashMap<String, Option<String>>), sqlx::Error> {
    let rows = LibraryTrackRepository::find_local_paths_by_profile(pool, profile_id).await?;
    let mut exact = HashMap::new();
    // Une fin de chemin partagée par deux morceaux est ambiguë : écartée.
    let mut tails: HashMap<String, Option<String>> = HashMap::new();
    for (path, id) in rows {
        tails.entry(m3u::tail_key(&path)).and_modify(|v| *v = None).or_insert_with(|| Some(id.clone()));
        exact.insert(path.to_lowercase(), id);
    }
    Ok((exact, tails))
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

/// Une liste devient une playlist de « Cet ordinateur » ; les morceaux absents de la bibliothèque sont comptés.
/// Accepte `.m3u`, `.m3u8` et `.xspf` (VLC).
pub async fn import(pool: &SqlitePool, profile_id: i64, file: &Path) -> Result<M3uImport, AppError> {
    import_inner(pool, profile_id, file, false).await
}

/// Importe une liste découverte lors d'un scan de dossier si aucune playlist du même nom n'existe déjà.
/// Ne crée pas de playlist vide si aucun morceau ne correspond.
pub async fn import_if_new(pool: &SqlitePool, profile_id: i64, file: &Path) -> Result<Option<M3uImport>, AppError> {
    let stem = file_stem_name(file);
    if PlaylistRepository::find_id_by_name(pool, profile_id, &stem).await?.is_some() {
        return Ok(None);
    }
    let res = import_inner(pool, profile_id, file, true).await?;
    Ok((res.added > 0).then_some(res))
}

fn file_stem_name(file: &Path) -> String {
    file.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Playlist".into())
}

async fn import_inner(pool: &SqlitePool, profile_id: i64, file: &Path, skip_empty: bool) -> Result<M3uImport, AppError> {
    let text = read_text(file)?;
    let base = file.parent().unwrap_or(Path::new(""));
    let is_xspf = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("xspf"));
    let paths = if is_xspf { xspf::parse(&text, base) } else { m3u::parse(&text, base) };
    let (exact, tails) = local_index(pool, profile_id).await?;

    let mut ids: Vec<String> = Vec::new();
    let mut missing = 0;
    for p in &paths {
        let s = p.to_string_lossy();
        let found = exact.get(&s.to_lowercase()).cloned().or_else(|| tails.get(&m3u::tail_key(&s)).cloned().flatten());
        match found {
            Some(id) if !ids.contains(&id) => ids.push(id),
            Some(_) => {}
            None => missing += 1,
        }
    }

    let stem = file_stem_name(file);
    if skip_empty && ids.is_empty() {
        return Ok(M3uImport { name: stem, playlist_id: 0, added: 0, missing });
    }
    let name = free_name(pool, profile_id, &stem).await?;
    let playlist = PlaylistRepository::insert_playlist(pool, profile_id, None, name.clone(), None, "#8b5cf6".into(), "mynaui:music".into(), None, 0, 0)
        .await
        ?;
    let mut tx = pool.begin().await?;
    for (i, id) in ids.iter().enumerate() {
        PlaylistItemRepository::insert_playlist_item(&mut *tx, playlist.id, id.clone(), i as i64).await?;
    }
    PlaylistRepository::recalculate_stats(&mut *tx, playlist.id).await?;
    tx.commit().await?;
    Ok(M3uImport { name, playlist_id: playlist.id, added: ids.len(), missing })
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
        let r = import(&pool, 1, &file).await.unwrap();
        assert_eq!((r.name.as_str(), r.added, r.missing), ("Soirée", 2, 1));
        // Même nom : suffixé.
        assert_eq!(import(&pool, 1, &file).await.unwrap().name, "Soirée (2)");
        let count: i64 = sqlx::query_scalar("SELECT track_count FROM playlists WHERE id = ?").bind(r.playlist_id).fetch_one(&pool).await.unwrap();
        assert_eq!(count, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
