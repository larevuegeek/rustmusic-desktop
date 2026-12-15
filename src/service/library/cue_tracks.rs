//! Un album en un seul fichier audio : ses pistes virtuelles, à l'analyse et en base.

use std::collections::HashSet;
use std::path::Path;

use sqlx::{Connection, SqliteConnection, SqlitePool};

use crate::core::cue::model::{CueTrack, Sheet};
use crate::core::cue::passage::{self, Passage};
use crate::core::cue::{resolve, virtual_path};
use crate::entity::audio::audio_file::AudioFile;
use crate::entity::audio::audio_tags::AudioTags;
use crate::helper::error::app_error::{AppError, ErrorCode};
use crate::helper::string::string::normalize_year;
use crate::query::track::track_list_row::TrackListRow;
use crate::repository::library::library_album_repository::LibraryAlbumRepository;
use crate::repository::library::library_cache_repository::LibraryCacheRepository;
use crate::repository::library::library_files_repository::LibraryFilesRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::repository::playlist::playlist_item_repository::PlaylistItemRepository;
use crate::service::library::library_service::{save_analysed_to_db, FileAnalysisResult};

/// Les pistes que `sheet` découpe dans ce fichier ; `None` si elle ne tient pas.
pub fn split(whole: &FileAnalysisResult, sheet: &Sheet, file: usize) -> Option<Vec<FileAnalysisResult>> {
    let duration = f64::from(whole.audio_file.duration);
    let tracks = resolve::tracks_of(sheet, file, duration)?;
    let total = tracks.len();
    let mut taken = 0;
    Some(
        tracks
            .iter()
            .enumerate()
            .map(|(i, track)| {
                // Part du fichier au prorata du temps : le total de la bibliothèque reste juste.
                let end = track.end.filter(|_| i + 1 < total).map(|f| f as f64 / crate::core::cue::model::FRAMES_PER_SECOND as f64);
                let upto = end.map_or(whole.size, |end| (whole.size as f64 * end / duration) as i64);
                let size = upto - taken;
                taken = upto;
                entry(whole, sheet, track, total, size)
            })
            .collect(),
    )
}

fn entry(whole: &FileAnalysisResult, sheet: &Sheet, track: &CueTrack, total: usize, size: i64) -> FileAnalysisResult {
    let path = virtual_path::build(&whole.path, track.number);
    let audio = &whole.audio_file;
    FileAnalysisResult {
        path: path.clone(),
        filename: whole.filename.clone(),
        extension: whole.extension.clone(),
        size,
        file_modified: whole.file_modified.clone(),
        audio_file: AudioFile {
            path,
            audio_format: audio.audio_format.clone(),
            file_size: size.max(0) as u64,
            duration: track.duration as f32,
            bits_per_sample: audio.bits_per_sample,
            bitrate: audio.bitrate,
            sample_rate: audio.sample_rate,
            channels: audio.channels,
            track_id: audio.track_id,
            tags: tags_of(&audio.tags, sheet, track, total),
            cue_sheet: None,
        },
        thumbnail_url: whole.thumbnail_url.clone(),
        // Bornes dans le fichier, en trames de 1/75 s : ce que la lecture devra découper.
        extra_tags: Some(serde_json::json!({ "cue": { "start": track.start, "end": track.end } }).to_string()),
    }
}

/// La feuille d'abord, les tags du fichier pour ce qu'elle ne dit pas de l'album.
fn tags_of(file: &AudioTags, sheet: &Sheet, track: &CueTrack, total: usize) -> AudioTags {
    let mut tags = AudioTags::new();
    tags.title = track.title.clone().or_else(|| Some(format!("Track {:02}", track.number)));
    tags.artist = track.performer.clone().or_else(|| sheet.performer.clone()).or_else(|| file.artist.clone());
    tags.album = sheet.title.clone().or_else(|| file.album.clone()).or_else(|| file.title.clone());
    tags.album_artist = sheet.performer.clone().or_else(|| file.album_artist.clone()).or_else(|| file.artist.clone());
    tags.composer = track.songwriter.clone().or_else(|| sheet.songwriter.clone()).or_else(|| file.composer.clone());
    tags.year = normalize_year(sheet.date.clone()).or_else(|| file.year.clone());
    tags.genre = sheet.genre.clone().or_else(|| file.genre.clone());
    tags.comment = file.comment.clone().or_else(|| sheet.comment.clone());
    tags.isrc = track.isrc.clone();
    tags.track_number = u16::try_from(track.number).ok();
    tags.total_tracks = u16::try_from(total).ok();
    tags.disc_number = sheet.disc_number.or(file.disc_number);
    tags.total_discs = sheet.total_discs.or(file.total_discs);
    tags.copyright = file.copyright.clone();
    tags.publisher = file.publisher.clone();
    tags
}

/// Dépose les bornes d'une piste CUE pour la lecture ; rien à faire pour un autre chemin.
pub async fn prepare(pool: &SqlitePool, path: &Path) -> Result<(), AppError> {
    let Some(logical) = path.to_str().filter(|p| virtual_path::is_virtual(p)) else { return Ok(()) };
    passage::register(path, find(pool, logical).await?);
    Ok(())
}

/// Les bornes et les tags d'une piste CUE de la bibliothèque.
pub async fn find(pool: &SqlitePool, logical: &str) -> Result<Passage, AppError> {
    let cache = LibraryCacheRepository::find_by_path(pool, logical).await?.ok_or(ErrorCode::CueTrackNotPlayable)?;
    let bounds = cache.extra_tags.as_deref().and_then(Passage::from_extra_tags).ok_or(ErrorCode::CueTrackNotPlayable)?;
    Ok(Passage { title: cache.title, artist: cache.artist, album: cache.album, album_artist: cache.album_artist, ..bounds })
}

pub struct Stored {
    /// Pistes écrites, et si elles sont nouvelles.
    pub tracks: Vec<(TrackListRow, bool)>,
    /// Lignes retirées : le fichier entier ou des pistes que la feuille n'a plus.
    pub removed: usize,
}

/// Écrit toutes les pistes d'un fichier (entier ou découpé) et retire ce qu'elles remplacent,
/// d'un bloc : une erreur laisse la base comme elle était.
pub async fn store(
    conn: &mut SqliteConnection,
    library_id: i64,
    library_dir_id: Option<String>,
    audio_path: &str,
    entries: Vec<FileAnalysisResult>,
) -> Result<Stored, AppError> {
    let mut tx = conn.begin().await?;
    let before = LibraryFilesRepository::find_audio_rows(&mut *tx, library_id, audio_path).await?;
    let wanted: HashSet<String> = entries.iter().map(|e| e.path.clone()).collect();
    let mut tracks = Vec::with_capacity(entries.len());
    for entry in entries {
        tracks.push(save_analysed_to_db(&mut tx, library_id, library_dir_id.clone(), entry).await?);
    }

    let (kept, gone): (Vec<_>, Vec<_>) = before.into_iter().partition(|row| wanted.contains(&row.path));
    if !gone.is_empty() {
        // Rien de gardé : le fichier change de forme, les nouvelles pistes prennent sa place.
        let replacing: Vec<String> = if kept.is_empty() { tracks.iter().map(|(t, _)| t.id.clone()).collect() } else { Vec::new() };
        let old: Vec<String> = gone.iter().filter_map(|row| row.track_id.clone()).collect();
        // Note et J'aime du fichier entier : repris par chaque piste. Pas les écoutes, fausses une à une.
        let whole = gone.iter().find(|row| row.path == audio_path).and_then(|row| row.track_id.as_ref());
        if let Some(whole) = whole {
            for track in &replacing {
                LibraryTrackRepository::inherit_opinion(&mut *tx, whole, track).await?;
            }
        }
        let playlists = PlaylistItemRepository::replace_tracks(&mut tx, &old, &replacing).await?;
        if playlists > 0 && replacing.is_empty() {
            log::warn!("💿 {audio_path} : pistes absentes de la nouvelle feuille CUE, retirées de {playlists} playlist(s)");
        }
        for row in &gone {
            LibraryFilesRepository::delete_by_id(&mut *tx, &row.id).await?;
        }
        for album in gone.iter().filter_map(|row| row.album_id.as_ref()).collect::<HashSet<_>>() {
            LibraryAlbumRepository::delete_if_empty(&mut *tx, album).await?;
        }
    }
    tx.commit().await?;
    Ok(Stored { tracks, removed: gone.len() })
}
