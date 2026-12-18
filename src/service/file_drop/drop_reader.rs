//! Lecture des morceaux déposés, par lots : le premier part en lecture sans attendre les suivants.

use std::collections::HashSet;
use std::ops::Range;
use std::path::PathBuf;

use sqlx::SqlitePool;

use crate::core::cue::virtual_path;
use crate::core::playlist::m3u::exact_key;
use crate::entity::library::library_cache::LibraryCacheCreate;
use crate::entity::queue::queue_track::QueueTrack;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::service::library::cue_sheets::CueSheets;
use crate::service::library::library_service::{analyse_dropped, FileAnalysisResult};

/// Taille du premier lot ; les suivants doublent.
const FIRST_BATCH: usize = 100;

/// Des lots qui finissent à la fin d'un dossier quand c'est possible.
pub fn batches(files: &[PathBuf]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let (mut start, mut size) = (0, FIRST_BATCH);
    while start < files.len() {
        let mut end = (start + size).min(files.len());
        // Le premier lot s'arrête au premier dossier : un album, le plus souvent.
        let same = |a: usize, b: usize| files[a].parent() == files[b].parent();
        let cut = if start == 0 { (1..end).find(|i| !same(0, *i)) } else if end < files.len() { (start + 1..=end).rev().find(|i| !same(i - 1, *i)) } else { None };
        end = cut.unwrap_or(end);
        out.push(start..end);
        start = end;
        if out.len() > 1 {
            size *= 2;
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct DroppedTrack {
    pub track: QueueTrack,
    pub cache: LibraryCacheCreate,
}

/// Les morceaux d'un lot, dans l'ordre des disques et des pistes quand les tags le disent.
pub fn read(files: &[PathBuf], sheets: &CueSheets, covers_dir: &PathBuf) -> Vec<DroppedTrack> {
    let mut out: Vec<FileAnalysisResult> = Vec::new();
    let mut read = analyse_dropped(files, sheets, covers_dir).into_iter();
    for folder in files.chunk_by(|a, b| a.parent() == b.parent()) {
        let mut tracks: Vec<FileAnalysisResult> = read.by_ref().take(folder.len()).flatten().collect();
        album_order(&mut tracks);
        out.append(&mut tracks);
    }
    out.iter().map(|a| DroppedTrack { track: queue_track(a), cache: a.into() }).collect()
}

/// Un dossier à un seul album, numéroté sans doublon ; sinon l'ordre des noms de fichiers reste.
fn album_order(tracks: &mut [FileAnalysisResult]) {
    let key = |a: &FileAnalysisResult| Some((a.audio_file.tags.disc_number.unwrap_or(1), a.audio_file.tags.track_number?));
    let album = |a: &FileAnalysisResult| a.audio_file.tags.album.clone();
    let mut seen = HashSet::new();
    let numbered = tracks.iter().all(|a| key(a).is_some_and(|k| seen.insert(k)));
    if numbered && tracks.iter().all(|a| album(a) == album(&tracks[0])) {
        tracks.sort_by_key(key);
    }
}

fn queue_track(a: &FileAnalysisResult) -> QueueTrack {
    let tags = &a.audio_file.tags;
    let name = std::path::Path::new(&a.filename).file_stem().map(|s| s.to_string_lossy().into_owned());
    QueueTrack {
        queue_id: String::new(),
        profile_id: 0,
        position: 0,
        path: a.path.clone(),
        title: tags.title.clone().filter(|t| !t.trim().is_empty()).or(name).unwrap_or_else(|| a.filename.clone()),
        artist: tags.artist.clone(),
        duration: Some(f64::from(a.audio_file.duration)),
        cover: a.thumbnail_url.clone(),
    }
}

/// Les fichiers absents des bibliothèques locales du profil.
pub async fn missing(pool: &SqlitePool, profile_id: i64, files: &[PathBuf]) -> Vec<String> {
    let known = LibraryTrackRepository::find_local_paths_by_profile(pool, profile_id).await.unwrap_or_default();
    let known: HashSet<String> = known.iter().map(|(path, _)| exact_key(virtual_path::real_path(path))).collect();
    files.iter().map(|f| f.to_string_lossy().into_owned()).filter(|f| !known.contains(&exact_key(f))).collect()
}
