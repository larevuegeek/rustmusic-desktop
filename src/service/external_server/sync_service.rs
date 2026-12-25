//! Synchronisation d'une bibliothèque distante : le catalogue du serveur passe par le même
//! enregistrement que le scan d'un dossier. Seul ce qui a changé est réécrit.

use crate::helper::error::app_error::AppError;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant};

use sqlx::SqlitePool;

use crate::core::subsonic::catalog::RemoteSong;
use crate::entity::audio::audio_file::{AudioFile, AudioFormat};
use crate::entity::audio::audio_tags::AudioTags;
use crate::helper::library::thumbnail_helper::thumbnail_saver;
use crate::helper::task::TaskToken;
use crate::repository::library::library_album_repository::LibraryAlbumRepository;
use crate::repository::library::library_files_repository::LibraryFilesRepository;
use crate::repository::library::library_repository::LibraryRepository;
use crate::repository::library::library_track_repository::LibraryTrackRepository;
use crate::repository::server::server_repository::ServerRepository;
use crate::service::external_server::{feedback_service, playlist_service};
use crate::service::library::library_service::{create_context, save_analysed_to_db, FileAnalysisResult, ImportComplete, ImportListing, ImportProgress, ImportStart};

/// Écritures validées par lots : une transaction par paquet de morceaux.
const BATCH: usize = 100;

/// Marge sous le début de la dernière lecture : l'horloge du serveur n'est pas la nôtre.
const OVERLAP: chrono::TimeDelta = chrono::TimeDelta::hours(1);
/// Une lecture complète au moins à cet intervalle : seule elle voit les morceaux supprimés.
const FULL_EVERY: chrono::TimeDelta = chrono::TimeDelta::days(7);

/// Date à partir de laquelle ne lister que les fiches réenregistrées par le serveur ; `None` :
/// tout le catalogue (serveur qui ne sait pas filtrer, bibliothèque jamais lue en entier, ou
/// dernière lecture complète trop ancienne).
fn listing_cutoff(
    filters: bool,
    listed: Option<chrono::DateTime<chrono::Utc>>,
    full: Option<chrono::DateTime<chrono::Utc>>,
    now: chrono::DateTime<chrono::Utc>,
) -> Option<chrono::DateTime<chrono::Utc>> {
    if !filters {
        return None;
    }
    let (listed, full) = (listed?, full?);
    (now - full < FULL_EVERY).then(|| listed - OVERLAP)
}

/// Chemin d'un morceau distant : `remote://<server>/<album>/<morceau>` (l'album groupe comme un dossier).
pub fn song_path(server_id: i64, song: &RemoteSong) -> String {
    format!("{}{server_id}/{}/{}", crate::core::remote::SCHEME, song.album_id.as_deref().unwrap_or("_"), song.id)
}

pub(crate) fn audio_format(suffix: Option<&str>) -> AudioFormat {
    match suffix.unwrap_or("") {
        "mp3" => AudioFormat::MP3,
        "flac" => AudioFormat::FLAC,
        "ogg" | "oga" | "opus" => AudioFormat::OGG,
        "m4a" | "mp4" | "aac" => AudioFormat::AAC,
        "alac" => AudioFormat::ALAC,
        "wav" => AudioFormat::WAV,
        "dsf" => AudioFormat::DSF,
        "dff" => AudioFormat::DFF,
        "ape" => AudioFormat::APE,
        "wv" => AudioFormat::WavPack,
        "tta" => AudioFormat::TTA,
        "mpc" => AudioFormat::Musepack,
        "wma" | "asf" => AudioFormat::WMA,
        "dts" => AudioFormat::DTS,
        "ac3" => AudioFormat::AC3,
        "eac3" | "ec3" => AudioFormat::EAC3,
        _ => AudioFormat::Unknown,
    }
}

/// Le morceau sous la forme d'un fichier analysé, prêt pour l'enregistrement commun.
fn as_analysis(path: String, song: &RemoteSong, thumbnail: Option<String>) -> FileAnalysisResult {
    let mut tags = AudioTags::new();
    tags.title = Some(song.title.clone());
    tags.artist = song.artist.clone();
    tags.album = song.album.clone();
    tags.album_artist = song.album_artist.clone();
    tags.year = song.year.map(|y| y.to_string());
    tags.genre = song.genre.clone();
    tags.track_number = song.track;
    tags.disc_number = song.disc;
    tags.rating = song.user_rating;
    tags.duration = song.duration.map(|d| d as u32);
    let extension = song.suffix.clone().unwrap_or_default();
    // Nom affiché : celui du fichier sur le serveur, sinon le titre.
    let filename = song
        .server_path
        .as_deref()
        .and_then(|p| p.rsplit(['/', '\\']).next())
        .map(str::to_string)
        .unwrap_or_else(|| if extension.is_empty() { song.title.clone() } else { format!("{}.{extension}", song.title) });
    let audio_file = AudioFile {
        path: path.clone(),
        audio_format: audio_format(song.suffix.as_deref()),
        file_size: song.size.unwrap_or(0).max(0) as u64,
        duration: song.duration.unwrap_or(0.0) as f32,
        bits_per_sample: song.bit_depth.unwrap_or(0),
        bitrate: song.bit_rate.unwrap_or(0),
        sample_rate: song.sampling_rate.unwrap_or(0),
        channels: song.channels.unwrap_or(2) as usize,
        track_id: None,
        tags,
        cue_sheet: None,
    };
    FileAnalysisResult {
        path,
        filename,
        extension,
        size: song.size.unwrap_or(0),
        // L'empreinte tient lieu de date : inchangée, le morceau n'est pas réécrit.
        file_modified: Some(song.fingerprint()),
        audio_file,
        thumbnail_url: thumbnail,
        extra_tags: None,
    }
}

/// Étapes de la synchronisation, relayées à l'interface comme un import.
enum Step {
    Listing(usize),
    Progress { done: usize, total: usize, written: usize, name: String },
}

/// Synchronise la bibliothèque distante `library_id` ; s'arrête entre deux lots si `token` est annulé.
pub async fn sync_library(app: crate::app::AppHandle, pool: &SqlitePool, library_id: i64, token: &TaskToken) -> Result<(), AppError> {
    let start = Instant::now();
    let library = LibraryRepository::find_library_by_id(pool, library_id).await?;
    let label = library.server_name.clone().unwrap_or_else(|| library.name.clone());
    let _ = app.emit("import-start", ImportStart { library_id, directory: label.clone() });
    let covers_dir = create_context(app.clone(), pool).covers_dir;
    let result = run(pool, &covers_dir, library_id, token, |step| match step {
        Step::Listing(found) => {
            let _ = app.emit("import-listing", ImportListing { library_id, directory: label.clone(), found });
        }
        Step::Progress { done, total, written, name } => {
            let _ = app.emit("import-progress", ImportProgress {
                library_id,
                directory: label.clone(),
                current: done,
                total,
                percent: (done * 100).checked_div(total).unwrap_or(100),
                file_name: name,
                added: written,
            });
        }
    })
    .await;
    let (total, cancelled) = result.as_ref().map_or((0, false), |r| (r.0, r.1));
    if result.is_ok() {
        crate::service::external_server::offline_service::kick(app.clone(), pool.clone());
    }
    let _ = app.emit("import-complete", ImportComplete {
        library_id,
        directory: label,
        total,
        cancelled,
        duration_ms: start.elapsed().as_millis(),
        skipped: 0,
    });
    result.map(|_| ())
}

/// Le cœur, sans l'appli : rend (morceaux listés, interrompu).
async fn run(pool: &SqlitePool, covers_dir: &Path, library_id: i64, token: &TaskToken, mut report: impl FnMut(Step)) -> Result<(usize, bool), AppError> {
    let start = Instant::now();
    let library = LibraryRepository::find_library_by_id(pool, library_id).await?;
    let (Some(server_id), Some(folder_id)) = (library.server_id, LibraryRepository::remote_folder_id(pool, library_id).await.ok().flatten()) else {
        return Err(AppError::text(format!("library {library_id} is not a server library")));
    };
    let server = ServerRepository::server(pool, server_id).await?;
    // Ce qui attendait (favoris, notes, écoutes faits hors connexion) part d'abord : le serveur fera foi ensuite.
    // Un échec ne bloque pas la synchronisation : la liste peut très bien venir quand même.
    if let Err(e) = feedback_service::flush(pool, server_id, &server).await {
        log::warn!("☁️  Actions en attente non renvoyées : {e}");
    }
    // Jellyfin et Emby : seules les fiches réenregistrées depuis la dernière lecture, une
    // bibliothèque inchangée répond aussitôt. Une lecture complète par semaine voit les suppressions.
    let started = chrono::Utc::now();
    let (listed, full) = LibraryRepository::remote_listed_at(pool, library_id).await?;
    let since = listing_cutoff(server.lists_changes_since(), listed, full, started);
    let complete = since.is_none();
    let songs = match since {
        Some(since) => server.songs_since(&folder_id, since, |found| report(Step::Listing(found))).await?,
        None => server.all_songs(&folder_id, |found| report(Step::Listing(found))).await?,
    };
    let total = songs.len();
    if complete {
        log::info!("☁️  {} : {total} morceaux sur le serveur", library.name);
    } else {
        log::info!("☁️  {} : {total} morceaux changés sur le serveur", library.name);
    }

    let indexes = if total == 0 { HashMap::new() } else { LibraryFilesRepository::indexed_by_path(pool, library_id).await.unwrap_or_default() };
    // Une pochette par album : Navidrome en donne une par morceau, identique.
    let mut covers: HashMap<String, Option<String>> = HashMap::new();
    let mut seen: HashSet<String> = HashSet::with_capacity(total);
    let (mut done, mut written, mut cancelled) = (0usize, 0usize, false);
    let mut last_emit: Option<Instant> = None;

    for chunk in songs.chunks(BATCH) {
        if token.is_cancelled() {
            cancelled = true;
            break;
        }
        // Pochettes du lot d'abord (réseau), écriture ensuite (transaction courte).
        let mut pending = Vec::new();
        for song in chunk {
            let path = song_path(server_id, song);
            seen.insert(path.clone());
            let fingerprint = song.fingerprint();
            if indexes.get(&path).is_some_and(|(_, m)| m.as_deref() == Some(fingerprint.as_str())) {
                continue;
            }
            let key = song.album_id.clone().or_else(|| song.cover_art.clone()).unwrap_or_default();
            if !covers.contains_key(&key) {
                let thumb = match song.cover_art.as_deref() {
                    Some(id) => fetch_cover(&server, id, covers_dir).await,
                    None => None,
                };
                covers.insert(key.clone(), thumb);
            }
            pending.push(as_analysis(path, song, covers.get(&key).cloned().flatten()));
        }
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        for analysis in pending {
            let name = analysis.filename.clone();
            match save_analysed_to_db(&mut tx, library_id, None, analysis).await {
                Ok(_) => written += 1,
                Err(e) => log::warn!("☁️  Morceau ignoré ({name}) : {e}"),
            }
        }
        tx.commit().await?;
        done += chunk.len();
        if last_emit.is_none_or(|t| t.elapsed() >= Duration::from_millis(100)) || done == total {
            last_emit = Some(Instant::now());
            report(Step::Progress { done, total, written, name: chunk.last().map(|s| s.title.clone()).unwrap_or_default() });
        }
    }

    // Disparus du serveur (lecture complète seulement) : retirés, avec les albums vidés.
    let removed = if cancelled || !complete { 0 } else { remove_missing(pool, library_id, &seen).await.unwrap_or(0) };
    // Compilations éclatées par le serveur : réunies comme en local.
    if !cancelled && (complete || written > 0) {
        if let Err(e) = super::album_regroup::regroup(pool, library_id).await {
            log::warn!("💿 Albums distants non réunis : {e}");
        }
    }
    if !cancelled {
        match apply_server_paths(pool, server_id, library_id, &songs).await {
            Ok(n) if n > 0 => log::info!("☁️  {n} chemin(s) du serveur noté(s)"),
            Ok(_) => {}
            Err(e) => log::warn!("☁️  Chemins du serveur non notés : {e}"),
        }
        match apply_added_dates(pool, server_id, library_id, &songs).await {
            Ok(n) if n > 0 => log::info!("☁️  {n} date(s) d'ajout du serveur appliquée(s)"),
            Ok(_) => {}
            Err(e) => log::warn!("☁️  Dates d'ajout du serveur non appliquées : {e}"),
        }
        if complete {
            match feedback_service::apply_server_state(pool, server_id, &songs, server.has_ratings()).await {
                Ok((likes, ratings)) if likes + ratings > 0 => log::info!("☁️  Depuis le serveur : {likes} favori(s), {ratings} note(s)"),
                Ok(_) => {}
                Err(e) => log::warn!("☁️  Favoris et notes du serveur non appliqués : {e}"),
            }
        } else {
            // Un favori ne réenregistre pas la fiche : la liste des favoris est relue à part.
            match server.favorite_songs(&folder_id).await {
                Ok(favorites) => match feedback_service::apply_server_favorites(pool, server_id, library_id, &favorites).await {
                    Ok(changes) if changes > 0 => log::info!("☁️  Depuis le serveur : {changes} favori(s) changé(s)"),
                    Ok(_) => {}
                    Err(e) => log::warn!("☁️  Favoris du serveur non appliqués : {e}"),
                },
                Err(e) => log::warn!("☁️  Favoris du serveur non relus : {e}"),
            }
        }
        match playlist_service::apply_server_playlists(pool, server_id, &server).await {
            Ok(n) => log::info!("☁️  {n} playlist(s) du serveur à jour"),
            Err(e) => log::warn!("☁️  Playlists du serveur non synchronisées : {e}"),
        }
        let _ = ServerRepository::set_synced(pool, server_id).await;
        let _ = LibraryRepository::set_remote_listed_at(pool, library_id, started, complete).await;
    }
    log::info!("☁️  {} synchronisée en {:.1} s : {written} écrits, {removed} retirés", library.name, start.elapsed().as_secs_f64());
    Ok((total, cancelled))
}

/// Dates d'ajout du serveur sur les pistes, puis chaque album prend celle de sa piste la plus
/// récente. Seuls les écarts sont écrits : rien n'est réenregistré ni retéléchargé.
async fn apply_added_dates(pool: &SqlitePool, server_id: i64, library_id: i64, songs: &[RemoteSong]) -> Result<usize, sqlx::Error> {
    // Serveur sans dates (DLNA, RustMusic Server) : rien ne change.
    if songs.iter().all(|s| s.added_at.is_none()) {
        return Ok(0);
    }
    let known = LibraryTrackRepository::added_dates(pool, library_id).await?;
    let changes: Vec<(String, &str)> = songs
        .iter()
        .filter_map(|s| {
            let date = s.added_at.as_deref()?;
            let path = song_path(server_id, s);
            known.get(&path).is_some_and(|d| d != date).then_some((path, date))
        })
        .collect();
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    for (path, date) in &changes {
        LibraryTrackRepository::set_added_date(&mut *tx, library_id, path, date).await?;
    }
    LibraryAlbumRepository::follow_newest_track(&mut *tx, library_id).await?;
    tx.commit().await?;
    Ok(changes.len())
}

/// Chemin de chaque fichier sur le serveur (vide s'il n'en donne pas), pour la vue Dossiers.
/// Seuls les écarts sont écrits : un morceau inchangé n'est ni réenregistré ni retéléchargé.
async fn apply_server_paths(pool: &SqlitePool, server_id: i64, library_id: i64, songs: &[RemoteSong]) -> Result<usize, sqlx::Error> {
    let known = LibraryFilesRepository::server_paths(pool, library_id).await?;
    let changes: Vec<(String, &str)> = songs
        .iter()
        .filter_map(|s| {
            let path = song_path(server_id, s);
            let wanted = s.server_path.as_deref().map(str::trim).unwrap_or("");
            let stored = known.get(&path)?;
            (stored.as_deref() != Some(wanted)).then_some((path, wanted))
        })
        .collect();
    if changes.is_empty() {
        return Ok(0);
    }
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    for (path, server_path) in &changes {
        LibraryFilesRepository::set_server_path(&mut *tx, library_id, path, server_path).await?;
    }
    tx.commit().await?;
    Ok(changes.len())
}

async fn fetch_cover(server:&crate::core::remote::Backend, id: &str, covers_dir: &Path) -> Option<String> {
    let bytes = server.cover_art(id, 600).await?;
    let dir = covers_dir.to_path_buf();
    tokio::task::spawn_blocking(move || thumbnail_saver(&dir, &bytes, false).ok()).await.ok().flatten()
}

async fn remove_missing(pool: &SqlitePool, library_id: i64, seen: &HashSet<String>) -> Result<u64, sqlx::Error> {
    let known = LibraryFilesRepository::find_remote_by_library(pool, library_id).await?;
    let gone: Vec<(String, String)> = known.into_iter().filter(|(_, p)| !seen.contains(p)).collect();
    let mut tx = pool.begin().await?;
    for (id, _) in &gone {
        LibraryFilesRepository::delete_by_id(&mut *tx, id).await?;
    }
    let paths: Vec<String> = gone.iter().map(|(_, p)| p.clone()).collect();
    ServerRepository::purge_paths(&mut tx, &paths).await?;
    if !gone.is_empty() {
        LibraryAlbumRepository::delete_empty(&mut *tx, library_id).await?;
    }
    tx.commit().await?;
    Ok(gone.len() as u64)
}

#[cfg(test)]
mod added_tests;
#[cfg(test)]
mod path_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_changes_are_listed_between_two_weekly_full_listings() {
        let at = |s: &str| chrono::DateTime::parse_from_rfc3339(s).unwrap().to_utc();
        let now = at("2026-12-04T12:00:00Z");
        let listed = Some(at("2026-12-04T09:00:00Z"));
        let full = Some(at("2026-12-01T09:00:00Z"));
        // Lue il y a trois heures, en entier il y a trois jours : les changements, avec une heure de marge.
        assert_eq!(listing_cutoff(true, listed, full, now), Some(at("2026-12-04T08:00:00Z")));
        // Serveur sans filtre (Subsonic, DLNA, RustMusic Server) : tout le catalogue.
        assert_eq!(listing_cutoff(false, listed, full, now), None);
        // Bibliothèque jamais lue en entier (nouvelle, ou avant cette version) : tout le catalogue.
        assert_eq!(listing_cutoff(true, None, None, now), None);
        assert_eq!(listing_cutoff(true, listed, None, now), None);
        // Dernière lecture complète il y a une semaine : tout le catalogue, suppressions comprises.
        assert_eq!(listing_cutoff(true, listed, Some(at("2026-11-27T12:00:00Z")), now), None);
    }

    #[test]
    fn paths_group_songs_by_album() {
        let song = RemoteSong { id: "s1".into(), album_id: Some("al9".into()), ..Default::default() };
        let path = song_path(3, &song);
        assert_eq!(path, "remote://3/al9/s1");
        // Même album, même « dossier » : le regroupement d'albums du scan s'applique.
        assert_eq!(crate::service::library::album_folder::album_root(&path), "remote://3/al9");
    }

    #[test]
    fn a_song_becomes_an_analysed_file() {
        let song = RemoteSong {
            id: "s1".into(), title: "Get Lucky".into(), artist: Some("Daft Punk".into()), suffix: Some("flac".into()),
            sampling_rate: Some(88200), bit_depth: Some(24), size: Some(10), server_path: Some("DP/RAM/08 Get Lucky.flac".into()),
            ..Default::default()
        };
        let a = as_analysis("remote://1/_/s1".into(), &song, None);
        assert_eq!(a.filename, "08 Get Lucky.flac");
        assert!(matches!(a.audio_file.audio_format, AudioFormat::FLAC));
        assert_eq!((a.audio_file.sample_rate, a.audio_file.bits_per_sample), (88200, 24));
        assert_eq!(a.file_modified, Some(song.fingerprint()));
    }

    #[tokio::test]
    #[ignore = "réseau"]
    async fn real_demo_sync_into_memory() {
        use crate::core::subsonic::client::{Auth, Server, ServerInfo};
        use crate::entity::library::library::LibraryCreate;
        use sqlx::sqlite::SqlitePoolOptions;
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();
        let (server, info) = Server::connect("demo.navidrome.org", Auth::from_password("demo", "demo"), &[]).await.unwrap();
        let folder = server.music_folders().await.unwrap().remove(0);
        let sid = ServerRepository::upsert(&pool, 1, "Démo", "demo", &crate::core::remote::Backend::Subsonic(server.clone()), &info).await.unwrap();
        let lib = LibraryRepository::insert_library(&pool, &LibraryCreate { profile_id: 1, name: "Démo".into(), description: None }).await.unwrap();
        ServerRepository::attach_library(&pool, lib.id, sid, &folder.id).await.unwrap();
        let _ = ServerInfo::default();

        let covers = std::env::temp_dir().join("rustmusic-test-covers");
        static TASK: crate::helper::task::Task = crate::helper::task::Task::new();
        let token = TASK.start().unwrap();
        let mut writes = 0;
        let (total, cancelled) = run(&pool, &covers, lib.id, &token, |s| if let Step::Progress { written, .. } = s { writes = written }).await.unwrap();
        let lib2 = LibraryRepository::find_library_by_id(&pool, lib.id).await.unwrap();
        println!("{total} morceaux, {writes} écrits ; bibliothèque : {} titres, {} albums, {} artistes", lib2.total_tracks, lib2.total_albums, lib2.total_artists);
        assert!(!cancelled && total > 0);
        assert_eq!(lib2.total_tracks as usize, total);
        // Rien n'a changé : la resynchronisation n'écrit rien.
        let mut rewrites = usize::MAX;
        run(&pool, &covers, lib.id, &token, |s| if let Step::Progress { written, .. } = s { rewrites = written }).await.unwrap();
        assert_eq!(rewrites, 0);
    }

    // Essai réel RustMusic Server (`RUSTMUSIC_SERVER_TEST` = « adresse|utilisateur|mot de passe ») :
    // connexion, enregistrement, synchro, écoute de quelques morceaux, hors ligne par le cache des
    // conversions, retours (favori, écoute), jeton renouvelé et enregistré. Avec `--test-threads=1`.
    #[tokio::test]
    #[ignore = "réseau"]
    async fn real_rustmusic_server_sync_and_stream() {
        use crate::core::remote::{Backend, Kind};
        use crate::core::rustmusic::client::{connect, identify, trim_base, Connected, Credentials};
        use crate::entity::library::library::LibraryCreate;
        use crate::service::external_server::feedback_service::{send, Feedback};
        use crate::service::external_server::track_service::{prepare, start_download, stream_request, Wait};
        use sqlx::sqlite::SqlitePoolOptions;
        let target = std::env::var("RUSTMUSIC_SERVER_TEST").expect("RUSTMUSIC_SERVER_TEST");
        let [url, login, password]: [&str; 3] = target.splitn(3, '|').collect::<Vec<_>>().try_into().expect("adresse|utilisateur|mot de passe");
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();

        let base = trim_base(url);
        let info = identify(&base, &Default::default()).await.unwrap();
        let Connected::Ready(mut rm) = connect(&base, Credentials::Password { login: login.into(), password: password.into() }, Default::default()).await.unwrap() else {
            panic!("double authentification inattendue")
        };
        rm.profil = rm.account().await.unwrap().profils.first().map(|p| p.id);
        let server = Backend::RustMusic(rm);
        let folder = server.music_folders().await.unwrap().remove(0);
        let sid = ServerRepository::upsert(&pool, 1, "Salon", login, &server, &info).await.unwrap();
        let Backend::RustMusic(saved) = ServerRepository::server(&pool, sid).await.unwrap() else { panic!("sorte perdue") };
        assert_eq!(ServerRepository::server(&pool, sid).await.unwrap().kind(), Kind::RustMusic);
        let lib = LibraryRepository::insert_library(&pool, &LibraryCreate { profile_id: 1, name: "Salon".into(), description: None }).await.unwrap();
        ServerRepository::attach_library(&pool, lib.id, sid, &folder.id).await.unwrap();

        let covers = std::env::temp_dir().join("rustmusic-test-covers");
        static TASK: crate::helper::task::Task = crate::helper::task::Task::new();
        let token = TASK.start().unwrap();
        let (total, _) = run(&pool, &covers, lib.id, &token, |_| {}).await.unwrap();
        assert!(total > 0);
        let paths: Vec<String> = sqlx::query_scalar("SELECT path FROM library_files WHERE library_id = ? ORDER BY path").bind(lib.id).fetch_all(&pool).await.unwrap();
        assert_eq!(paths.len(), total);
        for path in paths.iter().take(3) {
            prepare(&pool, Path::new(path), Wait::Whole).await.unwrap();
            let ext = crate::core::subsonic::stream::cached(Path::new(path)).and_then(|f| f.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()));
            println!("RustMusic Server : {path} prêt ({ext:?})");
        }

        // Hors ligne : le fichier par le cache des conversions du serveur, taille annoncée.
        let mut req = stream_request(&pool, &paths[0]).await.unwrap();
        req.offline = true;
        let file = std::env::temp_dir().join(format!("rustmusic-offline-{}", req.name));
        let _ = std::fs::remove_file(&file);
        let dl = start_download(&pool, &req, &file, |_| {}).await.unwrap();
        let dl2 = dl.clone();
        tokio::task::spawn_blocking(move || dl2.wait_for(u64::MAX, std::time::Duration::from_secs(300))).await.unwrap().unwrap();
        let (written, announced) = dl.progress();
        println!("hors ligne : {written} octets, annoncés {announced:?}");
        assert_eq!(announced, Some(written));
        let _ = std::fs::remove_file(&file);

        // Favori posé depuis RustMusic : vu par le serveur.
        send(&pool, &paths[0], Feedback::Star(true)).await;
        send(&pool, &paths[0], Feedback::Scrobble(chrono::Utc::now().timestamp_millis())).await;
        let (_, song) = crate::service::external_server::track_service::parse(&paths[0]).unwrap();
        let again = server.all_songs(&folder.id, |_| {}).await.unwrap();
        assert!(again.iter().any(|s| s.id == song && s.starred), "favori non reçu par le serveur");
        send(&pool, &paths[0], Feedback::Star(false)).await;

        // Jeton d'accès perdu : renouvelé, et le nouveau jeton de session est en base.
        saved.session.forget_access();
        saved.music_folders().await.unwrap();
        let stored: Option<String> = sqlx::query_scalar("SELECT token FROM media_servers WHERE id = ?").bind(sid).fetch_one(&pool).await.unwrap();
        assert_eq!(stored.as_deref(), Some(saved.session.refresh_token().as_str()));
        saved.logout().await;
    }

    // Essai réel Emby (`RUSTMUSIC_EMBY_TEST` = « adresse|utilisateur|mot de passe ») : connexion,
    // enregistrement, synchro, puis chaque morceau téléchargé en entier.
    #[tokio::test]
    #[ignore = "réseau"]
    async fn real_emby_sync_and_stream() {
        use crate::core::remote::{Backend, Kind};
        use crate::entity::library::library::LibraryCreate;
        use crate::service::external_server::track_service::{prepare, Wait};
        use sqlx::sqlite::SqlitePoolOptions;
        let target = std::env::var("RUSTMUSIC_EMBY_TEST").expect("RUSTMUSIC_EMBY_TEST");
        let [url, user, password]: [&str; 3] = target.splitn(3, '|').collect::<Vec<_>>().try_into().expect("adresse|utilisateur|mot de passe");
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();
        let (server, info) = Backend::connect(Kind::Emby, url, user, Some(password), None, &[]).await.unwrap();
        assert_eq!(info.kind.as_deref(), Some("emby"));
        let folder = server.music_folders().await.unwrap().remove(0);
        let sid = ServerRepository::upsert(&pool, 1, "Emby", user, &server, &info).await.unwrap();
        assert_eq!(ServerRepository::server(&pool, sid).await.unwrap().kind(), Kind::Emby);
        let lib = LibraryRepository::insert_library(&pool, &LibraryCreate { profile_id: 1, name: "Emby".into(), description: None }).await.unwrap();
        ServerRepository::attach_library(&pool, lib.id, sid, &folder.id).await.unwrap();

        let covers = std::env::temp_dir().join("rustmusic-test-covers");
        static TASK: crate::helper::task::Task = crate::helper::task::Task::new();
        let token = TASK.start().unwrap();
        let (total, _) = run(&pool, &covers, lib.id, &token, |_| {}).await.unwrap();
        assert!(total > 0);
        let paths: Vec<String> = sqlx::query_scalar("SELECT path FROM library_files WHERE library_id = ?").bind(lib.id).fetch_all(&pool).await.unwrap();
        for path in &paths {
            prepare(&pool, Path::new(path), Wait::Whole).await.unwrap();
            let ext = crate::core::subsonic::stream::cached(Path::new(path)).and_then(|f| f.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()));
            println!("Emby {:?} : {path} prêt ({ext:?})", info.version);
        }
        assert_eq!(paths.len() as u64, total as u64);

        // Favori, écoute, paroles et écoute suivie, vérifiés côté serveur.
        use crate::service::external_server::feedback_service::{send, Feedback};
        use crate::service::external_server::session_service;
        let Backend::Jellyfin(j) = ServerRepository::server(&pool, sid).await.unwrap() else { unreachable!() };
        let path = paths.iter().find(|p| p.contains('/')).unwrap().clone();
        let (_, song) = crate::service::external_server::track_service::parse(&path).unwrap();
        let song = song.to_string();
        let user_data = |j: crate::core::jellyfin::client::Server, song: String| async move {
            j.get(&format!("/Users/{}/Items/{song}", j.user_id), &[]).await.unwrap()["UserData"].clone()
        };
        send(&pool, &path, Feedback::Star(true)).await;
        assert_eq!(user_data(j.clone(), song.clone()).await["IsFavorite"], serde_json::json!(true));
        send(&pool, &path, Feedback::Scrobble(chrono::Utc::now().timestamp_millis() - 60_000)).await;
        assert_eq!(user_data(j.clone(), song.clone()).await["Played"], serde_json::json!(true));
        send(&pool, &path, Feedback::Star(false)).await;
        assert_eq!(user_data(j.clone(), song.clone()).await["IsFavorite"], serde_json::json!(false));

        let mut with_lyrics = 0;
        for p in &paths {
            let (_, id) = crate::service::external_server::track_service::parse(p).unwrap();
            if let Some(l) = j.lyrics(id).await.unwrap() {
                println!("paroles de {id} : synchronisées {}, simples {}", l.synced.is_some(), l.plain.is_some());
                with_lyrics += 1;
            }
        }
        assert!(with_lyrics > 0, "aucune parole lue");

        session_service::started(&pool, &path).await;
        let sessions = j.get("/Sessions", &[]).await.unwrap();
        let playing: Vec<String> = sessions.as_array().unwrap().iter().filter_map(|s| s.pointer("/NowPlayingItem/Id").and_then(|v| v.as_str()).map(str::to_string)).collect();
        println!("en cours sur le serveur : {playing:?}");
        assert!(playing.contains(&song), "le serveur ne voit pas l'écoute");
        session_service::progress(&pool, &path, 3.0).await;
        session_service::stopped(&pool).await;
        let sessions = j.get("/Sessions", &[]).await.unwrap();
        assert!(!sessions.as_array().unwrap().iter().any(|s| s.pointer("/NowPlayingItem/Id").and_then(|v| v.as_str()) == Some(song.as_str())), "écoute pas close");
    }

    // Essai réel Jellyfin : connexion, enregistrement, synchro, puis un morceau téléchargé en entier.
    #[tokio::test]
    #[ignore = "réseau"]
    async fn real_jellyfin_demo_sync_and_stream() {
        use crate::core::remote::{Backend, Kind};
        use crate::entity::library::library::LibraryCreate;
        use crate::service::external_server::track_service::{prepare, Wait};
        use sqlx::sqlite::SqlitePoolOptions;
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();
        let (server, info) = Backend::connect(Kind::Jellyfin, "demo.jellyfin.org/stable", "demo", Some(""), None, &[]).await.unwrap();
        let folder = server.music_folders().await.unwrap().remove(0);
        let sid = ServerRepository::upsert(&pool, 1, "Démo", "demo", &server, &info).await.unwrap();
        assert!(matches!(ServerRepository::server(&pool, sid).await.unwrap(), Backend::Jellyfin(_)));
        let lib = LibraryRepository::insert_library(&pool, &LibraryCreate { profile_id: 1, name: "Démo".into(), description: None }).await.unwrap();
        ServerRepository::attach_library(&pool, lib.id, sid, &folder.id).await.unwrap();

        let covers = std::env::temp_dir().join("rustmusic-test-covers");
        static TASK: crate::helper::task::Task = crate::helper::task::Task::new();
        let token = TASK.start().unwrap();
        let (total, _) = run(&pool, &covers, lib.id, &token, |_| {}).await.unwrap();
        assert!(total > 0);
        // Seconde passe : seules les fiches réenregistrées depuis la première (MinDateLastSaved).
        let tracks = LibraryRepository::find_library_by_id(&pool, lib.id).await.unwrap().total_tracks;
        let t0 = Instant::now();
        let (changed, _) = run(&pool, &covers, lib.id, &token, |_| {}).await.unwrap();
        println!("{total} morceaux, puis {changed} changés en {:?}", t0.elapsed());
        assert!(changed < total, "passe incrémentale");
        assert_eq!(LibraryRepository::find_library_by_id(&pool, lib.id).await.unwrap().total_tracks, tracks, "rien de retiré");
        // Le filtre trie bien : depuis une date ancienne, tout le catalogue revient.
        let long_ago = chrono::DateTime::parse_from_rfc3339("2000-01-01T00:00:00Z").unwrap().to_utc();
        assert_eq!(server.songs_since(&folder.id, long_ago, |_| {}).await.unwrap().len(), total);
        server.favorite_songs(&folder.id).await.unwrap();
        let path: String = sqlx::query_scalar("SELECT path FROM library_files WHERE library_id = ? LIMIT 1").bind(lib.id).fetch_one(&pool).await.unwrap();
        prepare(&pool, Path::new(&path), Wait::Whole).await.unwrap();
        let ext = crate::core::subsonic::stream::cached(Path::new(&path)).and_then(|f| f.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()));
        println!("{total} morceaux ; {path} prêt ({ext:?})");
        // Transcodé par le serveur : un autre morceau, en MP3 192.
        ServerRepository::set_transcode(&pool, sid, Some(("mp3", 192))).await.unwrap();
        let other: String = sqlx::query_scalar("SELECT path FROM library_files WHERE library_id = ? AND path <> ? LIMIT 1").bind(lib.id).bind(&path).fetch_one(&pool).await.unwrap();
        prepare(&pool, Path::new(&other), Wait::Whole).await.unwrap();
        let ext = crate::core::subsonic::stream::cached(Path::new(&other)).and_then(|f| f.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()));
        assert_eq!(ext.as_deref(), Some("mp3"));
    }

    // Essai réel DLNA : le MiniDLNA d'essai (`J:\docker\minidlna`), premier dossier de « Browse Folders ».
    #[tokio::test]
    #[ignore = "réseau"]
    async fn real_minidlna_sync_and_stream() {
        use crate::core::remote::{Backend, Kind};
        use crate::entity::library::library::LibraryCreate;
        use crate::service::external_server::track_service::{prepare, Wait};
        use sqlx::sqlite::SqlitePoolOptions;
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();
        let (server, info) = Backend::connect(Kind::Dlna, "localhost:8201", "", None, None, &[]).await.unwrap();
        let Backend::Dlna(dlna) = &server else { unreachable!() };
        let folder = dlna.folders("64").await.unwrap().remove(0);
        let sid = ServerRepository::upsert(&pool, 1, "MiniDLNA", "", &server, &info).await.unwrap();
        // Transcodage demandé : ignoré pour un serveur DLNA.
        ServerRepository::set_transcode(&pool, sid, Some(("mp3", 192))).await.unwrap();
        let lib = LibraryRepository::insert_library(&pool, &LibraryCreate { profile_id: 1, name: folder.name.clone(), description: None }).await.unwrap();
        ServerRepository::attach_library(&pool, lib.id, sid, &folder.id).await.unwrap();

        let covers = std::env::temp_dir().join("rustmusic-test-covers");
        static TASK: crate::helper::task::Task = crate::helper::task::Task::new();
        let token = TASK.start().unwrap();
        let t0 = std::time::Instant::now();
        let (total, _) = run(&pool, &covers, lib.id, &token, |_| {}).await.unwrap();
        let lib2 = LibraryRepository::find_library_by_id(&pool, lib.id).await.unwrap();
        println!("{} : {total} morceaux en {:?} ; {} albums, {} artistes", folder.name, t0.elapsed(), lib2.total_albums, lib2.total_artists);
        assert!(total > 0);
        let path: String = sqlx::query_scalar("SELECT path FROM library_files WHERE library_id = ? AND lower(extension) <> 'dsf' LIMIT 1").bind(lib.id).fetch_one(&pool).await.unwrap();
        prepare(&pool, Path::new(&path), Wait::Start).await.unwrap();
        let ext = crate::core::subsonic::stream::cached(Path::new(&path)).and_then(|f| f.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()));
        println!("{path} prêt ({ext:?})");
        assert_ne!(ext.as_deref(), Some("mp3"), "fichier d'origine, pas de transcodage");
    }
}
