//! Une fois après la mise à jour : les longs fichiers déjà indexés qu'une feuille CUE découpe
//! deviennent leurs pistes, sans rescan. Les autres fichiers ne sont ni relus ni réécrits.

use std::path::Path;

use sqlx::SqlitePool;

use crate::core::cue::virtual_path;
use crate::helper::error::app_error::AppError;
use crate::helper::task::Task;
use crate::repository::library::library_dirs_repository::LibraryDirRepository;
use crate::repository::library::library_files_repository::LibraryFilesRepository;
use crate::repository::library::library_repository::LibraryRepository;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::service::library::library_service::{self, LibrarySaveContext, Split, RECHECK_SECONDS};

/// Toutes les bibliothèques locales ; rend le nombre d'albums découpés.
/// `task` n'est prise que le temps d'écrire : un import ou un rescan passe devant.
pub async fn run(ctx: &LibrarySaveContext, task: &'static Task) -> Result<usize, AppError> {
    let remote = LibraryRepository::find_remote_ids(&ctx.pool).await?;
    let mut total = 0;
    for library in LibraryRepository::find_all(&ctx.pool).await?.into_iter().filter(|l| !remote.contains(&l.id)) {
        for dir in LibraryDirRepository::find_active(&ctx.pool, library.id).await? {
            total += check_dir(ctx, task, library.id, &dir.id).await?;
        }
    }
    Ok(total)
}

async fn check_dir(ctx: &LibrarySaveContext, task: &'static Task, library_id: i64, dir_id: &str) -> Result<usize, AppError> {
    let key = library_service::checked_key(dir_id);
    if SettingsRepository::get(&ctx.pool, &key).await?.is_some() {
        return Ok(0);
    }
    let mut files = LibraryFilesRepository::find_long_paths_of_dir(&ctx.pool, library_id, dir_id, RECHECK_SECONDS).await?;
    files.retain(|path| !virtual_path::is_virtual(path));

    let (mut cut, mut reached, mut busy) = (0, files.is_empty(), false);
    for file in &files {
        match library_service::split_indexed(ctx, task, library_id, dir_id, file).await {
            Ok(Split::Done) => (cut, reached) = (cut + 1, true),
            Ok(Split::Whole) => reached = true,
            Ok(Split::Busy) => {
                busy = true;
                break;
            }
            Err(e) => {
                log::warn!("💿 {file} : feuille CUE non vérifiée, {e}");
                reached |= Path::new(file).exists();
            }
        }
    }
    if cut > 0 {
        finish(&ctx.pool, library_id).await?;
        log::info!("💿 {cut} album(s) en un seul fichier découpé(s) en pistes");
    }
    // Disque absent, ou scan en cours : on revérifiera au prochain lancement.
    if reached && !busy {
        SettingsRepository::set(&ctx.pool, &key, "1").await?;
    }
    Ok(cut)
}

/// Compteurs, tris et genres de la bibliothèque, une fois ses morceaux changés.
pub(super) async fn finish(pool: &SqlitePool, library_id: i64) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    super::album_merge::recount_library(&mut tx, library_id).await?;
    tx.commit().await?;
    super::scan_finish::finish_scan(pool, library_id).await;
    Ok(())
}
