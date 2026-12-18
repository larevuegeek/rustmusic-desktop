//! L'aperçu d'un dépôt pendant le survol : borné, sans rien écrire.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sqlx::SqlitePool;

use crate::app::platform::runtime::spawn_blocking;
use crate::entity::audio::audio_file::AudioFile;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::helper::files::reader::Listing;
use crate::service::file_drop::drop_listing::{list, DropKind, Dropped};
use crate::service::file_drop::drop_playlists;
use crate::service::library::cue_sheets::CueSheets;
use crate::service::library::library_service::peek_dropped;
use crate::service::playlist::m3u_service::{self, LocalIndex};

/// Un disque entier n'est pas compté jusqu'au bout.
const MAX_FILES: usize = 5000;
const MAX_LISTING: Duration = Duration::from_secs(2);
const MAX_LISTS: usize = 50;

#[derive(Debug, Clone, PartialEq)]
pub enum DropPreview {
    Tracks(TracksPreview),
    Playlists(PlaylistsPreview),
    Nothing,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TracksPreview {
    /// Album commun, ou titre d'un morceau seul.
    pub title: Option<String>,
    pub artist: Option<String>,
    pub count: usize,
    /// Le compte a été arrêté avant la fin.
    pub more: bool,
    pub cover: Option<String>,
    pub sound: Option<DropSound>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DropSound {
    pub format: String,
    pub bits: i64,
    pub rate: i64,
    pub kbps: i64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaylistsPreview {
    pub lists: usize,
    /// Le nom et l'extension d'une liste seule.
    pub name: Option<String>,
    pub format: String,
    pub total: usize,
    pub found: usize,
    pub covers: Vec<String>,
}

/// `None` si les fichiers ont quitté la fenêtre entre-temps.
pub async fn preview(pool: &SqlitePool, profile_id: i64, paths: Arc<[PathBuf]>, cancelled: Arc<AtomicBool>) -> Option<DropPreview> {
    let stop = Arc::clone(&cancelled);
    let (dropped, tracks) = spawn_blocking(move || {
        let started = Instant::now();
        let mut more = false;
        let dropped = list(&paths, &mut |found| {
            more = found >= MAX_FILES || started.elapsed() > MAX_LISTING;
            !more && !stop.load(Ordering::Relaxed)
        });
        let tracks = (dropped.kind() == DropKind::Tracks && !stop.load(Ordering::Relaxed)).then(|| peek(&dropped, more));
        (dropped, tracks)
    })
    .await
    .ok()?;
    if cancelled.load(Ordering::Relaxed) {
        return None;
    }
    Some(match (dropped.kind(), tracks) {
        (DropKind::Tracks, Some(tracks)) if tracks.count > 0 => DropPreview::Tracks(tracks),
        (DropKind::Playlists, _) => {
            let lists = dropped.listing.playlists;
            let found = peek_playlists(pool, profile_id, lists.clone()).await;
            match found.found {
                0 => loose_tracks(pool, profile_id, lists).await.map_or(DropPreview::Playlists(found), DropPreview::Tracks),
                _ => DropPreview::Playlists(found),
            }
        }
        _ => DropPreview::Nothing,
    })
}

/// Une liste sans titre de la bibliothèque, dont des fichiers sont sur le disque : ses morceaux.
async fn loose_tracks(pool: &SqlitePool, profile_id: i64, lists: Vec<PathBuf>) -> Option<TracksPreview> {
    let files = drop_playlists::loose_files(pool, profile_id, lists).await;
    if files.is_empty() {
        return None;
    }
    let dropped = Dropped { listing: Listing { files, ..Default::default() }, folders: Vec::new() };
    spawn_blocking(move || peek(&dropped, false)).await.ok().filter(|t| t.count > 0)
}

/// Le premier, celui du milieu et le dernier suffisent à dire s'ils sont d'un même album.
fn peek(dropped: &Dropped, more: bool) -> TracksPreview {
    let files = &dropped.listing.files;
    let sheets = CueSheets::new(files, &dropped.listing.sheets, &[]);
    let mut picked = vec![0, 1, files.len() / 2, files.len().saturating_sub(1)];
    picked.sort_unstable();
    picked.dedup();
    picked.retain(|i| *i < files.len());
    let mut cover = None;
    let mut read: Vec<AudioFile> = Vec::new();
    let mut count = files.len() - picked.len();
    for i in picked {
        let (tracks, image) = peek_dropped(&files[i], &sheets);
        count += tracks.len();
        read.extend(tracks);
        cover = cover.or(image);
    }
    let artist = |f: &AudioFile| f.tags.album_artist.clone().or_else(|| f.tags.artist.clone()).filter(|a| !a.trim().is_empty());
    let title = match read.as_slice() {
        [only] if count == 1 => only.tags.title.clone(),
        _ => common(&read, |f| f.tags.album.clone()),
    };
    TracksPreview {
        title: title.filter(|t| !t.trim().is_empty()),
        artist: if count == 1 { read.first().and_then(|f| f.tags.artist.clone()) } else { common(&read, artist) },
        count,
        more,
        cover,
        sound: read.first().map(|f| DropSound { format: format!("{:?}", f.audio_format).to_uppercase(), bits: f.bits_per_sample.into(), rate: f.sample_rate.into(), kbps: f.bitrate.into() }),
    }
}

fn common(files: &[AudioFile], of: impl Fn(&AudioFile) -> Option<String>) -> Option<String> {
    let first = of(files.first()?)?;
    files.iter().all(|f| of(f).as_ref() == Some(&first)).then_some(first)
}

async fn peek_playlists(pool: &SqlitePool, profile_id: i64, files: Vec<PathBuf>) -> PlaylistsPreview {
    let mut out = PlaylistsPreview { lists: files.len(), ..Default::default() };
    let Ok(index) = LocalIndex::load(pool, profile_id).await else { return out };
    let alone = files.len() == 1;
    let lists = spawn_blocking(move || files.iter().take(MAX_LISTS).filter_map(|f| Some((m3u_service::read(&index, f).ok()?, f.clone()))).collect::<Vec<_>>()).await.unwrap_or_default();
    let mut ids: Vec<String> = Vec::new();
    for (list, file) in lists {
        if alone {
            out.name = Some(list.name.clone());
            out.format = file.extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default();
        }
        out.total += list.total();
        out.found += list.ids.len();
        ids.extend(list.ids);
    }
    out.covers = LibraryTrackRepository::covers_of(pool, &ids, 4).await;
    out
}
