//! Une fois après la mise à jour : les notes lues sur 100 au lieu de 5 (« 5 » donnait une
//! demi-étoile, moins donnait zéro) sont relues dans leurs fichiers. Une note donnée dans
//! RustMusic n'est jamais touchée.

use std::collections::BTreeMap;
use std::path::PathBuf;

use sqlx::SqlitePool;

use crate::core::audio_analyser::audio_analyser::AudioAnalyser;
use crate::entity::library::library_files::RatedFile;
use crate::helper::error::app_error::AppError;
use crate::repository::library::library_files_repository::LibraryFilesRepository;
use crate::repository::library::library_repository::LibraryRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::repository::settings::settings_repository::SettingsRepository;

#[cfg(test)]
mod tests;

/// Fichiers lus avant d'écrire leurs notes ensemble.
const BATCH: usize = 50;

enum Reading {
    Rating(Option<f64>),
    Unreadable,
    /// Le dossier du fichier ne répond pas : disque débranché, partage absent.
    Away,
}

/// Réglage posé une fois les notes d'un dossier (ou des fichiers importés un par un) relues.
fn checked_key(library_id: i64, dir_id: Option<&str>) -> String {
    format!("rating_scale_checked:{library_id}:{}", dir_id.unwrap_or_default())
}

/// Toutes les bibliothèques locales ; rend le nombre de notes corrigées.
pub async fn run(pool: &SqlitePool) -> Result<usize, AppError> {
    let remote = LibraryRepository::find_remote_ids(pool).await?;
    let mut total = 0;
    for library in LibraryRepository::find_all(pool).await?.into_iter().filter(|l| !remote.contains(&l.id)) {
        let mut folders: BTreeMap<Option<String>, Vec<RatedFile>> = BTreeMap::new();
        for file in LibraryFilesRepository::find_lowest_rated(pool, library.id).await? {
            folders.entry(file.library_dir_id.clone()).or_default().push(file);
        }
        for (dir_id, files) in folders {
            total += check_dir(pool, &checked_key(library.id, dir_id.as_deref()), files).await?;
        }
    }
    if total > 0 {
        log::info!("⭐ {total} note(s) relue(s) dans leurs fichiers");
    }
    Ok(total)
}

async fn check_dir(pool: &SqlitePool, key: &str, files: Vec<RatedFile>) -> Result<usize, AppError> {
    if SettingsRepository::get(pool, key).await?.is_some() {
        return Ok(0);
    }
    let (mut corrected, mut away) = (0, false);
    for batch in files.chunks(BATCH) {
        let batch = batch.to_vec();
        let readings = tokio::task::spawn_blocking(move || batch.into_iter().map(|f| (read(&f.path), f)).collect::<Vec<_>>())
            .await
            .map_err(|e| AppError::text(e.to_string()))?;
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        for (reading, file) in readings {
            match reading {
                Reading::Rating(rating) if rating != Some(file.rating) => {
                    corrected += LibraryTrackRepository::correct_file_rating(&mut *tx, &file.id, file.rating, rating).await? as usize;
                }
                Reading::Rating(_) => {}
                Reading::Unreadable => log::warn!("⭐ {} : note non relue", file.path),
                Reading::Away => away = true,
            }
        }
        tx.commit().await?;
    }
    // Disque absent : on y reviendra au prochain lancement.
    if !away {
        SettingsRepository::set(pool, key, "1").await?;
    }
    Ok(corrected)
}

fn read(path: &str) -> Reading {
    let path = PathBuf::from(path);
    let found = std::panic::catch_unwind(|| AudioAnalyser::analyse_for_import(&path).map(|audio| audio.tags.rating).map_err(|e| e.to_string()));
    match found {
        Ok(Ok(rating)) => Reading::Rating(rating),
        _ if path.parent().is_some_and(|dir| !dir.is_dir()) => Reading::Away,
        _ => Reading::Unreadable,
    }
}
