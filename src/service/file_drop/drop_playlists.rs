//! Listes déposées dont aucun titre n'est dans la bibliothèque : leurs fichiers présents se lisent
//! comme des morceaux déposés, sans playlist créée (#116).

use std::collections::HashSet;
use std::path::PathBuf;

use sqlx::SqlitePool;

use crate::app::platform::runtime::spawn_blocking;
use crate::helper::files::audio_formats::is_audio_path;
use crate::service::playlist::m3u_service::{self, LocalIndex};

/// Comme pour un dossier, le reste d'une très longue liste n'est pas lu.
const MAX_FILES: usize = 5000;

/// Les fichiers des listes, dans leur ordre ; vide dès qu'une liste a un titre de la bibliothèque.
pub async fn loose_files(pool: &SqlitePool, profile_id: i64, lists: Vec<PathBuf>) -> Vec<PathBuf> {
    let Ok(index) = LocalIndex::load(pool, profile_id).await else { return Vec::new() };
    spawn_blocking(move || on_disk(&index, &lists)).await.unwrap_or_default()
}

fn on_disk(index: &LocalIndex, lists: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for list in lists {
        let Ok(paths) = m3u_service::entries(list).map(|x| x.paths) else { continue };
        if paths.iter().any(|p| index.knows(&p.to_string_lossy())) {
            return Vec::new();
        }
        out.extend(paths.into_iter().filter(|p| is_audio_path(p) && p.is_file() && seen.insert(p.clone())));
    }
    out.truncate(MAX_FILES);
    out
}
