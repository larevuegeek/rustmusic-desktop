//! Une fois après la mise à jour : les MP3 déjà indexés à qui il manque un champ sont relus, leurs
//! blocs de tags étant désormais réunis (#112). Un fichier qui n'apporte rien n'est pas réécrit.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sqlx::SqlitePool;

use crate::entity::library::library_files::IncompleteRow;
use crate::helper::error::app_error::AppError;
use crate::helper::task::Task;
use crate::repository::library::library_files_repository::LibraryFilesRepository;
use crate::repository::library::library_repository::LibraryRepository;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::service::library::cue_check;
use crate::service::library::library_service::{self, FileAnalysisResult, LibrarySaveContext};

#[cfg(test)]
mod tests;

enum Reading {
    Completed,
    Unchanged,
    /// Un import ou un rescan tourne.
    Busy,
}

/// Réglage posé une fois les MP3 d'un dossier (ou ceux importés un par un) vérifiés.
fn checked_key(library_id: i64, dir_id: Option<&str>) -> String {
    format!("mp3_tags_checked:{library_id}:{}", dir_id.unwrap_or_default())
}

/// Premier import d'un dossier : rien à relire ensuite.
pub(super) async fn mark_checked(pool: &SqlitePool, library_id: i64, dir_id: &str) {
    let _ = SettingsRepository::set(pool, &checked_key(library_id, Some(dir_id)), "1").await;
}

/// Toutes les bibliothèques locales ; rend le nombre de morceaux complétés.
/// `task` n'est prise que le temps d'écrire : un import ou un rescan passe devant.
pub async fn run(ctx: &LibrarySaveContext, task: &'static Task) -> Result<usize, AppError> {
    let remote = LibraryRepository::find_remote_ids(&ctx.pool).await?;
    let mut total = 0;
    for library in LibraryRepository::find_all(&ctx.pool).await?.into_iter().filter(|l| !remote.contains(&l.id)) {
        let mut folders: BTreeMap<Option<String>, Vec<IncompleteRow>> = BTreeMap::new();
        for row in LibraryFilesRepository::find_incomplete_mp3(&ctx.pool, library.id).await? {
            folders.entry(row.library_dir_id.clone()).or_default().push(row);
        }
        let mut completed = 0;
        for (dir_id, rows) in &folders {
            completed += check_dir(ctx, task, library.id, dir_id.as_deref(), rows).await?;
        }
        if completed > 0 {
            cue_check::finish(&ctx.pool, library.id).await?;
            log::info!("🏷  {completed} MP3 complété(s) par leurs autres blocs de tags");
        }
        total += completed;
    }
    Ok(total)
}

async fn check_dir(ctx: &LibrarySaveContext, task: &'static Task, library_id: i64, dir_id: Option<&str>, rows: &[IncompleteRow]) -> Result<usize, AppError> {
    let key = checked_key(library_id, dir_id);
    if SettingsRepository::get(&ctx.pool, &key).await?.is_some() {
        return Ok(0);
    }
    let (mut completed, mut reached) = (0, false);
    for row in rows {
        match reread(ctx, task, library_id, row).await {
            Ok(Reading::Completed) => (completed, reached) = (completed + 1, true),
            Ok(Reading::Unchanged) => reached = true,
            Ok(Reading::Busy) => return Ok(completed),
            Err(e) => {
                log::warn!("🏷  {} : tags non relus, {e}", row.path);
                reached |= Path::new(&row.path).exists();
            }
        }
    }
    // Disque absent : on revérifiera au prochain lancement.
    if reached {
        SettingsRepository::set(&ctx.pool, &key, "1").await?;
    }
    Ok(completed)
}

async fn reread(ctx: &LibrarySaveContext, task: &'static Task, library_id: i64, row: &IncompleteRow) -> Result<Reading, AppError> {
    let (path, covers_dir) = (PathBuf::from(&row.path), ctx.covers_dir.clone());
    let mut found = tokio::task::spawn_blocking(move || library_service::analyse_one(&path, &covers_dir))
        .await
        .map_err(|e| AppError::text(e.to_string()))??;
    if !completes(row, &found) {
        return Ok(Reading::Unchanged);
    }
    // Fichier intact : la date connue reste, celle de sa feuille CUE comprise.
    let known = row.modified_at.as_deref();
    if known.map(library_service::audio_stamp) == found.file_modified.as_deref() {
        found.file_modified = known.map(str::to_string);
    }

    let Some(_token) = task.start() else { return Ok(Reading::Busy) };
    let mut tx = ctx.pool.begin_with("BEGIN IMMEDIATE").await?;
    // Sans date connue, l'enregistrement ne passe pas pour inchangé.
    LibraryFilesRepository::forget_date(&mut *tx, library_id, &row.path).await?;
    library_service::save_analysed_to_db(&mut tx, library_id, row.library_dir_id.clone(), found).await?;
    tx.commit().await?;
    Ok(Reading::Completed)
}

/// Le fichier apporte-t-il un champ qui manquait, ou une meilleure année ?
fn completes(row: &IncompleteRow, found: &FileAnalysisResult) -> bool {
    let tags = &found.audio_file.tags;
    let blank = |text: &Option<String>| text.as_deref().is_none_or(|t| t.trim().is_empty());
    let number = |text: &Option<String>| text.as_deref().and_then(|t| t.trim().parse::<i32>().ok()).unwrap_or(0);
    let better_year = number(&row.year) < 1900 && number(&tags.year) >= 1900;
    let filled = [
        (&row.title, &tags.title),
        (&row.artist, &tags.artist),
        (&row.album, &tags.album),
        (&row.year, &tags.year),
        (&row.genre, &tags.genre),
    ]
    .into_iter()
    .any(|(known, now)| blank(known) && !blank(now));
    better_year || filled
}
