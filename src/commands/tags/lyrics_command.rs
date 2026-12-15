use crate::app::State;
use crate::repository::library::library_files_repository::LibraryFilesRepository;

use crate::core::audio_lyrics::{local_lyrics, lrclib_client, sidecar};
use crate::entity::audio_lyrics::lyrics::{Lyrics, LyricsSource, LyricsUpsert};
use crate::repository::audio_lyrics::lyrics_repository::LyricsRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::app::platform::app_state::AppState;
use crate::helper::error::app_error::{AppError, ErrorCode};
use crate::helper::lyricsfile::parse_lyricsfile;
use crate::query::track::track_list_row::TrackListRow;

/// Récupère le `library_files.id` d'un chemin sans décoder l'entité LibraryFile
/// complète (qui a un champ `modified_at` parfois stocké en INTEGER mais déclaré
/// en `Option<String>` dans l'entity → conflit de décodage).
async fn find_file_id_by_path(
    pool: &sqlx::SqlitePool,
    path: &str,
) -> Result<Option<String>, sqlx::Error> {
    LibraryFilesRepository::find_id_by_path(pool, path).await
}

/// Récupère les paroles d'un morceau via son chemin de fichier audio.
///
/// On accepte le `path` plutôt qu'un track_id parce que le player garde
/// le `path` en référence stable, alors que l'identifiant d'une piste de la file
/// n'est pas `library_tracks.id`.
///
/// Cascade :
/// 1. Lookup library_files via path → file_id
/// 2. Lookup library_tracks via file_id → métadonnées + library_track_id
/// 3. Cache DB, s'il vient du fichier, d'une saisie ou du serveur
/// 4. Paroles du fichier : tags, puis `.lrc` et `.lyricsfile.yaml` à côté (elles remplacent
///    un cache LRCLIB)
/// 5. Sinon, cache LRCLIB (complété une fois du Lyricsfile mot à mot) ou « none » tel quel
/// 6. Morceau d'un serveur : ses paroles
/// 7. LRCLIB en ligne
/// 8. Sinon → marque `source=none` pour ne pas re-spammer
///
/// Des paroles du fichier sans mots prennent ceux déjà trouvés sur LRCLIB (`lookup_words`),
/// sinon le signalent.
pub async fn get_lyrics(
    state: State<'_, AppState>,
    path: String,
) -> Result<Option<Lyrics>, AppError> {
    Ok(load_lyrics(&state, &path).await?.map(with_words))
}

/// Paroles du fichier sans mots : ceux de LRCLIB déjà trouvés, sinon la recherche à faire.
fn with_words(mut lyrics: Lyrics) -> Lyrics {
    if from_files(&lyrics) && !lyrics.words().is_some_and(has_words) {
        match lyrics.online_words.as_deref().is_some_and(has_words) {
            true => lyrics.words_online = true,
            false => lyrics.words_lookup = lyrics.online_words_checked_at.is_none(),
        }
    }
    lyrics
}

/// Paroles lues dans les fichiers du morceau : tags, `.lrc`, `.lyricsfile.yaml`.
fn from_files(lyrics: &Lyrics) -> bool {
    matches!(lyrics.source, LyricsSource::Sidecar | LyricsSource::Embedded)
}

/// Le Lyricsfile chante au moins une ligne mot à mot.
fn has_words(yaml: &str) -> bool {
    parse_lyricsfile(yaml).is_some_and(|f| f.has_words())
}

/// Mot à mot de LRCLIB pour des paroles du fichier qui n'en ont pas (#70) : le texte et les
/// lignes restent ceux du fichier. Cherché une fois par morceau, trouvé ou non ; LRCLIB
/// injoignable, rien n'est noté. Les mots d'une autre version du morceau sont écartés.
pub async fn lookup_words(
    state: State<'_, AppState>,
    path: String,
) -> Result<Option<Lyrics>, AppError> {
    let Some(lyrics) = load_lyrics(&state, &path).await?.map(with_words) else {
        return Ok(None);
    };
    if !lyrics.words_lookup {
        return Ok(Some(lyrics));
    }

    let track = track_of(&state, &path).await?;
    let artist = track.artist.unwrap_or_default();
    let found = if artist.is_empty() || track.title.is_empty() {
        None
    } else {
        let duration = track.duration.unwrap_or(0.0).round() as u32;
        match lrclib_client::fetch_lyrics(&artist, &track.title, track.album.as_deref(), duration).await {
            Ok(resp) => resp.map(|r| r.word_lyricsfile()).filter(|yaml| has_words(yaml) && same_song(&lyrics, yaml)),
            Err(e) => {
                log::warn!("LRCLIB (mots) injoignable pour {path} : {e}");
                return Ok(Some(Lyrics { words_lookup: false, ..lyrics }));
            }
        }
    };

    LyricsRepository::set_online_words(&state.pool, &lyrics.track_id, found.as_deref()).await.map_err(AppError::from)?;
    let checked = Some(chrono::Utc::now().timestamp());
    Ok(Some(with_words(Lyrics { online_words: found, online_words_checked_at: checked, words_lookup: false, ..lyrics })))
}

/// Les mots de LRCLIB vont avec les lignes du fichier : au moins 60 % de ces lignes se
/// retrouvent dans celles de LRCLIB, à la casse, la ponctuation et aux espaces près.
fn same_song(lyrics: &Lyrics, yaml: &str) -> bool {
    let Some(file) = parse_lyricsfile(yaml) else {
        return false;
    };
    let online: std::collections::HashSet<String> = file.lines.iter().map(|l| comparable(&l.text)).filter(|t| !t.is_empty()).collect();
    let local: Vec<String> = lyrics
        .synced
        .as_deref()
        .or(lyrics.plain.as_deref())
        .unwrap_or_default()
        .lines()
        .map(|l| comparable(without_tags(l)))
        .filter(|t| !t.is_empty())
        .collect();
    let hits = local.iter().filter(|l| online.contains(*l)).count();
    !local.is_empty() && hits * 10 >= local.len() * 6
}

/// Ligne LRC sans ses balises de tête (`[00:12.34]`, `[ar:…]`).
fn without_tags(line: &str) -> &str {
    let mut rest = line.trim_start();
    while let (true, Some(end)) = (rest.starts_with('['), rest.find(']')) {
        rest = rest[end + 1..].trim_start();
    }
    rest
}

fn comparable(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Piste d'un chemin : `library_files` puis `library_tracks`.
async fn track_of(state: &AppState, path: &str) -> Result<TrackListRow, AppError> {
    let file_id = find_file_id_by_path(&state.pool, path)
        .await
        .map_err(AppError::from)?
        .ok_or(ErrorCode::NotInLibrary)?;
    Ok(LibraryTrackRepository::find_track_view_by_file_id(&state.pool, &file_id)
        .await
        .map_err(AppError::from)?
        .ok_or(ErrorCode::NotInLibrary)?)
}

async fn load_lyrics(state: &AppState, path: &str) -> Result<Option<Lyrics>, AppError> {
    // 1-2. Fichier puis piste
    let track = track_of(state, path).await?;

    let track_id = track.id.clone();

    // 3. Cache DB : paroles du fichier, saisies ou du serveur, gardées telles quelles. Celles
    //    du fichier mises en cache avant la lecture des Lyricsfile sont relues une fois.
    let cached = LyricsRepository::find_by_track_id(&state.pool, &track_id).await.ok().flatten();
    if let Some(c) = &cached {
        let local = matches!(c.source, LyricsSource::Embedded | LyricsSource::Sidecar);
        if !matches!(c.source, LyricsSource::Lrclib | LyricsSource::None) && !(local && c.lyricsfile.is_none()) {
            return Ok(cached);
        }
    }

    // 4. Paroles du fichier : elles passent avant LRCLIB, même déjà en cache.
    let audio_path = track.path.clone();
    let local = tokio::task::spawn_blocking(move || local_lyrics::read_local_lyrics(&audio_path)).await.ok().flatten();
    if let Some(found) = local {
        let saved = LyricsRepository::upsert(
            &state.pool,
            LyricsUpsert {
                track_id: track_id.clone(),
                plain: found.plain,
                synced: found.synced,
                source: found.source,
                lrclib_id: None,
                lyricsfile: Some(found.lyricsfile.unwrap_or_default()),
            },
        )
        .await
        .map_err(AppError::from)?;
        return Ok(Some(saved));
    }

    // 5. Déjà cherché en ligne : affiché tout de suite. Une version LRCLIB d'avant les
    //    Lyricsfile est complétée en arrière-plan (mot à mot à la prochaine ouverture) ;
    //    hors ligne, elle reste telle quelle et sera retentée.
    if let Some(c) = cached {
        if let (LyricsSource::Lrclib, None, Some(id)) = (c.source, &c.lyricsfile, c.lrclib_id) {
            let pool = state.pool.clone();
            let (track_id, plain, synced, source) = (c.track_id.clone(), c.plain.clone(), c.synced.clone(), c.source);
            crate::app::platform::runtime::spawn(async move {
                if let Ok(found) = lrclib_client::fetch_by_id(id).await {
                    let words = found.map(|r| r.word_lyricsfile()).unwrap_or_default();
                    let upgraded = LyricsUpsert { track_id, plain, synced, source, lrclib_id: Some(id), lyricsfile: Some(words) };
                    let _ = LyricsRepository::upsert(&pool, upgraded).await;
                }
            });
        }
        return Ok(Some(c));
    }

    let artist = track.artist.unwrap_or_default();
    let title = track.title.clone();

    // 6. Morceau d'un serveur : ses paroles (intégrées aux fichiers ou .lrc posés à côté, là-bas).
    if let Some(found) = crate::service::external_server::track_service::server_lyrics(&state.pool, path, &artist, &title).await {
        let saved = LyricsRepository::upsert(
            &state.pool,
            LyricsUpsert { track_id: track_id.clone(), plain: found.plain, synced: found.synced, source: LyricsSource::Server, lrclib_id: None, lyricsfile: Some(String::new()) },
        )
        .await
        .map_err(AppError::from)?;
        return Ok(Some(saved));
    }

    // 7. LRCLIB
    let album = track.album;
    let duration = track.duration.unwrap_or(0.0).round() as u32;

    if artist.is_empty() || title.is_empty() {
        let _ = LyricsRepository::mark_not_found(&state.pool, &track_id).await;
        return Ok(None);
    }

    match lrclib_client::fetch_lyrics(&artist, &title, album.as_deref(), duration).await {
        Ok(Some(resp)) => {
            let lyricsfile = Some(resp.word_lyricsfile());
            let saved = LyricsRepository::upsert(
                &state.pool,
                LyricsUpsert {
                    track_id: track_id.clone(),
                    plain: resp.plain_lyrics,
                    synced: resp.synced_lyrics,
                    source: LyricsSource::Lrclib,
                    lrclib_id: resp.id,
                    lyricsfile,
                },
            )
            .await
            .map_err(AppError::from)?;

            Ok(Some(saved))
        }
        Ok(None) => {
            let _ = LyricsRepository::mark_not_found(&state.pool, &track_id).await;
            Ok(None)
        }
        Err(e) => {
            log::warn!("LRCLIB fetch failed for {}: {}", path, e);
            Err(e.into())
        }
    }
}

/// Écrit à côté du morceau les paroles trouvées sur LRCLIB (`format` : `.lrc`, Lyricsfile ou
/// les deux), sans remplacer un fichier déjà là. Rend les noms des fichiers écrits ; les
/// paroles passent alors pour celles du fichier. Pour des paroles du fichier, seuls les
/// mots de LRCLIB s'écrivent (`.lyricsfile.yaml`).
pub async fn save_lyrics(
    state: State<'_, AppState>,
    path: String,
    format: sidecar::SaveFormat,
) -> Result<Vec<String>, AppError> {
    // Le `.lrc` d'un album en un seul fichier serait celui de toutes ses pistes.
    if crate::core::cue::virtual_path::is_virtual(&path) {
        return Err(ErrorCode::CueTrackReadOnly.into());
    }
    let track = track_of(&state, &path).await?;
    let lyrics = LyricsRepository::find_by_track_id(&state.pool, &track.id)
        .await
        .map_err(AppError::from)?
        .filter(|l| l.source == LyricsSource::Lrclib || (from_files(l) && l.online_words.is_some()))
        .ok_or(ErrorCode::NoLyricsToSave)?;

    let audio = std::path::PathBuf::from(&track.path);
    let files = match lyrics.source {
        LyricsSource::Lrclib => {
            let lrc = lyrics.synced.as_deref().filter(|s| !s.trim().is_empty()).or(lyrics.plain.as_deref());
            sidecar::sidecar_files(&audio, format, lrc, lyrics.words())
        }
        _ => online_words_to_save(&audio, &lyrics, format),
    };
    let written = tokio::task::spawn_blocking(move || {
        if !audio.is_file() {
            return Err(std::io::Error::from(std::io::ErrorKind::NotFound));
        }
        sidecar::write_sidecars(&files)
    })
    .await
    .map_err(AppError::from)?
    .map_err(AppError::from)?;

    // Mots posés à côté de paroles du fichier : relues avec eux au prochain affichage.
    if lyrics.source != LyricsSource::Lrclib && !written.is_empty() {
        LyricsRepository::delete_by_track_id(&state.pool, &track.id).await.map_err(AppError::from)?;
    } else if !written.is_empty() {
        LyricsRepository::upsert(
            &state.pool,
            LyricsUpsert { track_id: track.id, plain: lyrics.plain, synced: lyrics.synced, source: LyricsSource::Sidecar, lrclib_id: lyrics.lrclib_id, lyricsfile: lyrics.lyricsfile },
        )
        .await
        .map_err(AppError::from)?;
    }
    Ok(written.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).collect())
}

/// Mots de LRCLIB à côté de paroles du fichier : seulement le `.lyricsfile.yaml`, les lignes
/// sont déjà dans le fichier. Le format « .lrc seul » n'en veut pas.
fn online_words_to_save(audio: &std::path::Path, lyrics: &Lyrics, format: sidecar::SaveFormat) -> Vec<(std::path::PathBuf, String)> {
    match format {
        sidecar::SaveFormat::Lrc => Vec::new(),
        _ => lyrics.online_words.clone().filter(|y| has_words(y)).map(|y| (sidecar::lyricsfile_path(audio), y)).into_iter().collect(),
    }
}

/// Force un re-fetch en supprimant le cache puis en relançant `get_lyrics`.
pub async fn refresh_lyrics(
    state: State<'_, AppState>,
    path: String,
) -> Result<Option<Lyrics>, AppError> {
    // On a besoin du track_id pour delete : même lookup que get_lyrics
    let track = track_of(&state, &path).await?;

    LyricsRepository::delete_by_track_id(&state.pool, &track.id)
        .await
        .map_err(AppError::from)?;

    get_lyrics(state, path).await
}

#[cfg(test)]
mod tests;
