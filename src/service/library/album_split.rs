//! Séparer un album qui en contient plusieurs, et les réunir (#108).
//!
//! Un album séparé garde son titre et reçoit un dossier suffixé, `<dossier>#split/2` : l'identité
//! (titre + dossier) ne change pas, et un rescan laisse chaque piste dans l'album où elle est.

use std::collections::{BTreeMap, HashMap, HashSet};

use sqlx::{Sqlite, SqliteConnection, SqlitePool, Transaction};
use uuid::Uuid;

use crate::core::album_split::proposal::year_of;
use crate::entity::library::library_album::{AlbumFamilyRow, AlbumSplitCreate, LibraryAlbum, SplitTrackRow};
use crate::helper::error::app_error::{AppError, ErrorCode};
use crate::helper::string::string::{normalize_name, split_artists};
use crate::repository::artist::artist_repository::ArtistRepository;
use crate::repository::library::library_album_artist_repository::LibraryAlbumArtistRepository;
use crate::repository::library::library_album_repository::LibraryAlbumRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::service::library::album_folder::{album_root, split_dir, SPLIT_MARKER};
use crate::service::library::album_merge::{merge_into, recount_album, recount_library, resolve_artist, VARIOUS_ARTISTS};

#[cfg(test)]
mod tests;

/// L'album d'origine (il garde son identifiant) et les nouveaux.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitDone {
    pub kept: String,
    pub created: Vec<String>,
    /// L'album d'avant, pour « Annuler ».
    before: AlbumSplitCreate,
}

async fn family(conn: &mut SqliteConnection, album: &AlbumFamilyRow) -> Result<Vec<AlbumFamilyRow>, sqlx::Error> {
    LibraryAlbumRepository::find_family(conn, album.library_id, &album.title_normalized, split_dir(&album.album_dir).0).await
}

async fn identity(conn: &mut SqliteConnection, album_id: &str) -> Result<AlbumFamilyRow, AppError> {
    LibraryAlbumRepository::find_identity(conn, album_id).await?.ok_or(ErrorCode::NotInLibrary.into())
}

/// Les autres albums issus de la même séparation.
pub async fn siblings(pool: &SqlitePool, album_id: &str) -> Result<usize, AppError> {
    let mut conn = pool.acquire().await?;
    let album = identity(&mut conn, album_id).await?;
    Ok(family(&mut conn, &album).await?.len().saturating_sub(1))
}

/// Scan : l'album de ce fichier quand celui de son dossier a été séparé. Une piste déjà rangée y
/// reste ; une nouvelle rejoint l'album de son artiste. `None` : l'album ordinaire du dossier.
pub async fn place(
    conn: &mut SqliteConnection,
    library_id: i64,
    title_normalized: &str,
    folder: &str,
    file_id: &str,
    owner: &str,
    year: Option<i32>,
) -> Result<Option<LibraryAlbum>, AppError> {
    let family = LibraryAlbumRepository::find_family(&mut *conn, library_id, title_normalized, folder).await?;
    let is_split = |a: &AlbumFamilyRow| !split_dir(&a.album_dir).1.is_empty();
    if !family.iter().any(is_split) {
        return Ok(None);
    }
    let previous = LibraryTrackRepository::album_of_file(&mut *conn, library_id, file_id).await?;
    let chosen = match family.iter().find(|a| Some(&a.id) == previous.as_ref()) {
        Some(known) => Some(known),
        None => {
            let mut same: Vec<&AlbumFamilyRow> = family.iter().filter(|a| a.artist_id == owner).collect();
            if same.len() > 1 {
                same.retain(|a| a.year == year);
            }
            match same.as_slice() {
                [one] => Some(*one),
                _ => None,
            }
        }
    };
    match chosen {
        Some(album) if is_split(album) => Ok(LibraryAlbumRepository::find_by_id(conn, &album.id).await?),
        _ => Ok(None),
    }
}

/// Le premier artiste du tag « artiste de l'album ».
fn tagged_owner(track: &SplitTrackRow) -> Option<String> {
    track.album_artist.as_deref().and_then(|t| split_artists(t).into_iter().next())
}

/// Artiste et type d'un album, d'après ses pistes : le tag majoritaire, sinon leur artiste commun.
async fn owner_of(
    tx: &mut Transaction<'_, Sqlite>,
    known: &mut HashMap<String, String>,
    library_id: i64,
    tracks: &[&SplitTrackRow],
) -> Result<Option<(String, &'static str)>, AppError> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for name in tracks.iter().filter_map(|t| tagged_owner(t)) {
        *counts.entry(name).or_default() += 1;
    }
    if let Some((name, _)) = counts.iter().max_by_key(|(name, n)| (**n, std::cmp::Reverse(*name))) {
        return Ok(Some((resolve_artist(tx, known, name, library_id).await?, "album")));
    }
    let artists: HashSet<&String> = tracks.iter().filter_map(|t| t.artist_id.as_ref()).collect();
    Ok(match artists.len() {
        0 => None,
        1 => artists.into_iter().next().map(|a| (a.clone(), "album")),
        _ => Some((resolve_artist(tx, known, VARIOUS_ARTISTS, library_id).await?, "compilation")),
    })
}

/// La valeur la plus fréquente, la plus petite en cas d'égalité.
fn most_common<T: Ord + Clone>(values: impl Iterator<Item = T>) -> Option<T> {
    let mut counts: BTreeMap<T, usize> = BTreeMap::new();
    for v in values {
        *counts.entry(v).or_default() += 1;
    }
    counts.into_iter().rev().max_by_key(|(_, n)| *n).map(|(v, _)| v)
}

/// L'index de la 0.2.4 refuse deux albums du même titre chez un artiste : il cède.
async fn allow_title(tx: &mut Transaction<'_, Sqlite>, album: &AlbumFamilyRow, artist_id: &str) -> Result<(), AppError> {
    if LibraryAlbumRepository::artist_has_title(&mut **tx, album, artist_id).await? || album.artist_id == artist_id {
        LibraryAlbumRepository::drop_compat_index(&mut **tx).await?;
    }
    Ok(())
}

/// Les artistes d'album que nomment ces pistes : les seuls liens gardés.
async fn keep_links(tx: &mut Transaction<'_, Sqlite>, known: &HashMap<String, String>, album_id: &str, tracks: &[&SplitTrackRow]) -> Result<(), AppError> {
    let names = tracks.iter().filter_map(|t| t.album_artist.as_deref()).flat_map(split_artists);
    let artists: HashSet<String> = names.filter_map(|n| known.get(&normalize_name(&n)).cloned()).collect();
    Ok(LibraryAlbumArtistRepository::keep_only(&mut **tx, album_id, &artists.into_iter().collect::<Vec<_>>()).await?)
}

/// Range les pistes de chaque groupe dans son album. Le groupe de la pochette actuelle (sinon le
/// plus fourni) garde l'album d'origine ; une piste oubliée y reste aussi.
pub async fn split(pool: &SqlitePool, album_id: &str, groups: &[Vec<String>]) -> Result<SplitDone, AppError> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let identity = identity(&mut tx, album_id).await?;
    let before = LibraryAlbumRepository::find_by_id(&mut *tx, album_id).await?.ok_or(ErrorCode::NotInLibrary)?;
    let tracks = LibraryAlbumRepository::find_split_tracks(&mut *tx, album_id).await?;

    let mut taken: HashSet<&str> = HashSet::new();
    let mut parts: Vec<Vec<&SplitTrackRow>> = Vec::new();
    for group in groups {
        let wanted: HashSet<&str> = group.iter().map(String::as_str).filter(|id| taken.insert(id)).collect();
        let part: Vec<&SplitTrackRow> = tracks.iter().filter(|t| wanted.contains(t.id.as_str())).collect();
        if !part.is_empty() {
            parts.push(part);
        }
    }
    if parts.len() < 2 {
        return Err(ErrorCode::NotInLibrary.into());
    }
    let cover = before.cover_url.as_ref();
    let home = parts
        .iter()
        .position(|p| cover.is_some() && p.iter().any(|t| t.cover.as_ref() == cover))
        .unwrap_or_else(|| (0..parts.len()).rev().max_by_key(|i| parts[*i].len()).unwrap_or(0));
    let mut kept = parts.remove(home);
    kept.extend(tracks.iter().filter(|t| !taken.contains(t.id.as_str())));

    let (folder, _) = split_dir(&identity.album_dir);
    let used = family(&mut tx, &identity).await?;
    let mut next = used.iter().filter_map(|a| split_dir(&a.album_dir).1.strip_prefix(SPLIT_MARKER)?.parse::<u32>().ok()).max().unwrap_or(1) + 1;
    let mut known: HashMap<String, String> = ArtistRepository::find_ids_by_normalized_name(&mut *tx).await?.into_iter().collect();
    // Une pochette choisie à la main n'est celle d'aucune piste : elle reste à l'album d'origine.
    let custom_cover = cover.is_some() && !tracks.iter().any(|t| t.cover.as_ref() == cover);

    let years = |part: &[&SplitTrackRow]| part.iter().filter_map(|t| year_of(t.year.as_deref())).collect::<Vec<_>>();
    let genres = |part: &[&SplitTrackRow]| part.iter().filter_map(|t| t.genre.clone()).collect::<Vec<_>>();
    let covers = |part: &[&SplitTrackRow]| part.iter().filter_map(|t| t.cover.clone()).collect::<Vec<_>>();

    let mut created = Vec::new();
    for part in &parts {
        let (artist_id, kind) = owner_of(&mut tx, &mut known, identity.library_id, part).await?.unwrap_or((identity.artist_id.clone(), "album"));
        let data = AlbumSplitCreate {
            id: Uuid::new_v4().to_string(),
            artist_id,
            album_type: kind.into(),
            album_dir: format!("{folder}{SPLIT_MARKER}{next}"),
            year: most_common(years(part).into_iter()),
            genre: genres(part).into_iter().next(),
            cover_url: covers(part).into_iter().next(),
        };
        next += 1;
        allow_title(&mut tx, &identity, &data.artist_id).await?;
        LibraryAlbumRepository::insert_split(&mut *tx, album_id, &data).await?;
        for track in part {
            LibraryTrackRepository::set_album(&mut *tx, &track.id, &data.id).await?;
        }
        LibraryAlbumArtistRepository::copy_to_album(&mut *tx, album_id, &data.id).await?;
        keep_links(&mut tx, &known, &data.id, part).await?;
        recount_album(&mut tx, &data.id).await?;
        created.push(data.id);
    }

    let (artist_id, kind) = owner_of(&mut tx, &mut known, identity.library_id, &kept).await?.unwrap_or((identity.artist_id.clone(), "album"));
    allow_title(&mut tx, &identity, &artist_id).await?;
    let (years, genres, covers) = (years(&kept), genres(&kept), covers(&kept));
    LibraryAlbumRepository::update_after_split(
        &mut *tx,
        &AlbumSplitCreate {
            id: album_id.into(),
            artist_id,
            // Un single ou un EP le reste ; seule une compilation peut redevenir un album.
            album_type: if before.album_type == "compilation" || kind == "compilation" { kind.into() } else { before.album_type.clone() },
            album_dir: identity.album_dir.clone(),
            year: before.year.filter(|y| years.is_empty() || years.contains(y)).or_else(|| most_common(years.into_iter())),
            genre: before.genre.clone().filter(|g| genres.contains(g)).or_else(|| genres.into_iter().next()),
            cover_url: before.cover_url.clone().filter(|c| custom_cover || covers.contains(c)).or_else(|| covers.into_iter().next()),
        },
    )
    .await?;
    keep_links(&mut tx, &known, album_id, &kept).await?;
    recount_album(&mut tx, album_id).await?;
    recount_library(&mut tx, identity.library_id).await?;
    tx.commit().await?;
    log::info!("💿 « {} » séparé en {} albums", before.title, created.len() + 1);
    let before = AlbumSplitCreate {
        id: album_id.into(),
        artist_id: before.artist_id,
        album_type: before.album_type,
        album_dir: identity.album_dir,
        year: before.year,
        genre: before.genre,
        cover_url: before.cover_url,
    };
    Ok(SplitDone { kept: album_id.into(), created, before })
}

async fn merge_all(tx: &mut Transaction<'_, Sqlite>, keep: &AlbumFamilyRow, lost: &[String]) -> Result<(), AppError> {
    for id in lost.iter().filter(|id| **id != keep.id) {
        if LibraryAlbumRepository::find_identity(&mut **tx, id).await?.is_some() {
            merge_into(tx, &keep.id, id).await?;
        }
    }
    recount_album(tx, &keep.id).await?;
    recount_library(tx, keep.library_id).await
}

/// Défait la séparation qui vient d'être faite : l'album redevient ce qu'il était.
pub async fn undo(pool: &SqlitePool, done: &SplitDone) -> Result<(), AppError> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let keep = identity(&mut tx, &done.kept).await?;
    LibraryAlbumRepository::update_after_split(&mut *tx, &done.before).await?;
    merge_all(&mut tx, &keep, &done.created).await?;
    tx.commit().await?;
    Ok(())
}

/// Réunit tous les albums issus du même dossier ; rend celui qui reste. Le bandeau ne revient pas.
pub async fn reunite(pool: &SqlitePool, album_id: &str) -> Result<String, AppError> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let album = identity(&mut tx, album_id).await?;
    let mut family = family(&mut tx, &album).await?;
    if family.len() < 2 {
        return Err(ErrorCode::NotInLibrary.into());
    }
    let keep = family.remove(0);
    let (folder, suffix) = split_dir(&keep.album_dir);
    if !suffix.is_empty() {
        LibraryAlbumRepository::set_album_dir(&mut *tx, &keep.id, folder).await?;
    }
    LibraryAlbumRepository::set_split_hint_off(&mut *tx, &keep.id).await?;
    // Plusieurs artistes sous un même titre : une compilation, comme au scan.
    if family.iter().any(|a| a.artist_id != keep.artist_id) {
        let mut known: HashMap<String, String> = ArtistRepository::find_ids_by_normalized_name(&mut *tx).await?.into_iter().collect();
        let various = resolve_artist(&mut tx, &mut known, VARIOUS_ARTISTS, keep.library_id).await?;
        allow_title(&mut tx, &keep, &various).await?;
        LibraryAlbumRepository::set_owner(&mut *tx, &keep.id, &various, "compilation").await?;
    }
    merge_all(&mut tx, &keep, &family.into_iter().map(|a| a.id).collect::<Vec<_>>()).await?;
    tx.commit().await?;
    Ok(keep.id)
}

/// Le bandeau « semble en contenir deux » ne s'affiche plus pour cet album.
pub async fn dismiss_hint(pool: &SqlitePool, album_id: &str) -> Result<(), AppError> {
    Ok(LibraryAlbumRepository::set_split_hint_off(pool, album_id).await?)
}

/// L'album a déménagé dans `folder` : son suffixe de séparation le suit.
pub async fn set_folder(pool: &SqlitePool, album_id: &str, folder: &str) -> Result<(), sqlx::Error> {
    let current = LibraryAlbumRepository::find_identity(pool, album_id).await?.map(|a| a.album_dir).unwrap_or_default();
    LibraryAlbumRepository::set_album_dir(pool, album_id, &format!("{folder}{}", split_dir(&current).1)).await
}

/// Après un renommage par lot : un album séparé dont toutes les pistes sont dans un autre dossier le suit.
pub async fn follow_moves(pool: &SqlitePool, paths: impl Iterator<Item = &str>) {
    let mut albums: HashSet<String> = HashSet::new();
    for path in paths {
        albums.extend(LibraryAlbumRepository::split_album_of_path(pool, path).await.unwrap_or_default());
    }
    for album in albums {
        let paths = LibraryAlbumRepository::track_paths(pool, &album).await.unwrap_or_default();
        let folders: HashSet<String> = paths.iter().map(|p| album_root(p)).collect();
        if let [folder] = folders.into_iter().collect::<Vec<_>>().as_slice() {
            if let Err(e) = set_folder(pool, &album, folder).await {
                log::warn!("📁 Dossier de l'album séparé {album} non mis à jour : {e}");
            }
        }
    }
}
