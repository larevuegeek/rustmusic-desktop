use sqlx::SqlitePool;
use uuid::Uuid;

use crate::models::quality::TrackSound;
use crate::query::track::track_detail_row::TrackDetailRow;
use crate::repository::library::library_album_repository::LibraryAlbumRepository;
use crate::query::track::track_list_row::{TRACK_VIEW_FROM, TRACK_VIEW_SELECT};
use crate::{entity::library::library_track::{LibraryTrack, LibraryTrackCreate, TrackArtistTagRow, TrackLocation}, query::track::track_list_row::TrackListRow};


/// Filtres de l'onglet Morceaux au-delà de la recherche texte.
#[derive(Default)]
pub struct TrackFilters<'a> {
    /// Niveaux et formats des titres.
    pub quality: Option<&'a TrackSound>,
    /// Seulement les titres aimés du profil de la bibliothèque.
    pub favorites: bool,
    pub genre: Option<&'a str>,
    /// Années incluses, par l'année de l'album d'abord.
    pub years: Option<(i64, i64)>,
    /// Liste JSON des albums retenus (un niveau de qualité).
    pub albums: Option<&'a str>,
}

/// Clauses WHERE de l'onglet Morceaux : recherche (3 `?`), couverture, qualité, favoris, genre (1 `?`).
/// Les liaisons suivent cet ordre : motif ×3 si recherche, puis genre.
fn filter_clauses(filter: Option<&str>, missing_cover: bool, extra: &TrackFilters<'_>) -> (&'static str, String, Option<String>) {
    let like_pattern = filter.map(crate::helper::string::string::search_like);
    let filter_clause = if like_pattern.is_some() {
        "AND (LOWER(lt.title) LIKE ? OR LOWER(a.name) LIKE ? OR LOWER(la.title) LIKE ?)"
    } else {
        ""
    };
    let mut cover_clause = String::from(if missing_cover {
        "AND (lc.thumbnail_path IS NULL OR lc.thumbnail_path = '')"
    } else {
        ""
    });
    // Qualité : écrite dans la clause (rangs entiers, formats aux guillemets doublés).
    if let Some(sound) = extra.quality {
        if !sound.ranks.is_empty() {
            let ranks = sound.ranks.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
            cover_clause.push_str(&format!(" AND COALESCE({}, 0) IN ({ranks})", LibraryAlbumRepository::TRACK_QUALITY_RANK));
        }
        if !sound.formats.is_empty() {
            let formats = sound.formats.iter().map(|f| format!("'{}'", f.replace('\'', "''"))).collect::<Vec<_>>().join(",");
            cover_clause.push_str(&format!(" AND UPPER(lc.audio_format) IN ({formats})"));
        }
    }
    // Paires (chemin, bibliothèque) des likes, calculées une fois : la sous-requête qui lisait
    // `lt.library_id` était refaite pour chaque piste (6 s sur 72 000 morceaux).
    if extra.favorites {
        cover_clause.push_str(" AND (lf.path, lt.library_id) IN (SELECT tl.path, l.id FROM track_liked tl JOIN library l ON l.profil_id = tl.profil_id)");
    }
    if extra.genre.is_some() {
        cover_clause.push_str(" AND EXISTS (SELECT 1 FROM library_track_genres g WHERE g.track_id = lt.id AND g.k = LOWER(?))");
    }
    if extra.years.is_some() {
        cover_clause.push_str(" AND COALESCE(la.year, CAST(substr(lc.year, 1, 4) AS INTEGER)) BETWEEN ? AND ?");
    }
    if extra.albums.is_some() {
        cover_clause.push_str(" AND lt.library_album_id IN (SELECT value FROM json_each(?))");
    }
    (filter_clause, cover_clause, like_pattern)
}

/// Jointures facultatives d'un comptage : seulement celles que les clauses lisent. Le fichier
/// reste joint (une piste sans fichier n'est pas listée) ; joindre aussi cache, album et
/// artiste pour chaque piste rendait le comptage vingt fois plus lent sur 160 000 pistes.
fn count_joins(clauses: &[&str]) -> String {
    let reads = |alias: &str| clauses.iter().any(|c| c.contains(alias));
    let mut joins = String::new();
    if reads("lc.") {
        joins.push_str(" LEFT JOIN library_cache lc ON lc.id = lt.cache_id");
    }
    if reads("la.") {
        joins.push_str(" LEFT JOIN library_albums la ON la.id = lt.library_album_id");
    }
    if reads("a.name") {
        joins.push_str(" LEFT JOIN artists a ON a.id = lt.artist_id");
    }
    joins
}

/// Ce que la bibliothèque sait d'un fichier, retrouvé par son chemin.
#[derive(sqlx::FromRow)]
pub struct PathRecord {
    pub path: String,
    pub track_id: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail_path: Option<String>,
}

/// Compteur d'écoutes d'une piste, juste après une écoute.
#[derive(sqlx::FromRow, serde::Serialize)]
pub struct PlayStats {
    pub play_count: i64,
    pub last_played_at: Option<String>,
}

/// Une piste sous un dossier : de quoi résumer ses sous-dossiers (pochettes, qualité).
#[derive(sqlx::FromRow)]
pub struct FolderTrackRow {
    pub path: String,
    pub album_id: Option<String>,
    pub cover: Option<String>,
    pub audio_format: Option<String>,
    pub bits_per_sample: Option<i64>,
    pub sample_rate: Option<i64>,
}

/// Une piste d'une bibliothèque distante, rangée par son chemin sur le serveur.
#[derive(sqlx::FromRow, Clone, Debug, Default)]
pub struct RemoteFolderRow {
    pub path: String,
    pub server_path: Option<String>,
    pub filename: String,
    pub extension: Option<String>,
    pub size: Option<i64>,
    pub track_id: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album_artist: Option<String>,
    pub album: Option<String>,
    pub album_id: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail_path: Option<String>,
    pub cover: Option<String>,
    pub audio_format: Option<String>,
    pub bits_per_sample: Option<i64>,
    pub sample_rate: Option<i64>,
}

/// Colonnes d'une piste en liste, pour les requêtes par dossier.
const FOLDER_TRACKS: &str = r#"
            SELECT
                lt.id AS id, lt.title AS title, lt.title_normalized AS title_normalized,
                COALESCE(lt.track_number, lc.track_number) AS track_number,
                COALESCE(lt.disc_number, lc.disc_number, 1) AS disc_number,
                COALESCE(lt.duration, lc.duration) AS duration,
                COALESCE(lt.bitrate, lc.bitrate) AS bitrate,
                COALESCE(lt.sample_rate, lc.sample_rate) AS sample_rate,
                lt.play_count AS play_count, lt.last_played_at AS last_played_at,
                lt.rating AS rating, lt.favorite AS favorite,
                lt.tags AS tags,
                lt.created_at AS created_at, lt.updated_at AS updated_at,
                lf.path AS path, lf.filename AS filename, lf.extension AS extension,
                lf.size AS size, lf.status AS status, lf.is_available AS is_available,
                lf.error_message AS error_message,
                a.id AS artist_id, lat.id AS library_artist_id, a.name AS artist,
                la.id AS album_id, la.title AS album,
                lc.album_artist AS album_artist, lc.year AS year, lc.genre AS genre,
                lc.bits_per_sample AS bits_per_sample, lc.channels AS channels,
                lc.audio_format AS audio_format, lc.mime_type AS mime_type,
                lc.file_size AS file_size, lc.extra_tags AS extra_tags,
                lc.thumbnail_path AS thumbnail_path, lc.last_scanned_at AS last_scanned_at
            FROM library_tracks lt
            INNER JOIN library_files lf ON lf.id = lt.file_id
            LEFT JOIN library_cache lc ON lc.id = lt.cache_id
            LEFT JOIN library_albums la ON la.id = lt.library_album_id
            LEFT JOIN artists a ON a.id = lt.artist_id
            LEFT JOIN library_artists lat ON lat.artist_id = a.id AND lat.library_id = lt.library_id
"#;

/// Pistes d'une feuille CUE : rangées sous leur fichier, le numéro de piste départage ensuite.
const FILE_ORDER: &str = "CASE WHEN instr(lf.path, '#cue/') > 0 THEN rtrim(lf.path, '0123456789') ELSE lf.path END";

pub struct LibraryTrackRepository;

impl LibraryTrackRepository {
    /// Titre, artiste, durée et pochette par chemin (toutes bibliothèques si `library_id` est absent).
    pub async fn find_entries_by_paths(
        pool: &SqlitePool,
        library_id: Option<i64>,
        paths: &[String],
    ) -> std::collections::HashMap<String, PathRecord> {
        let mut records = std::collections::HashMap::new();
        for lot in paths.chunks(400) {
            let gaps = vec!["?"; lot.len()].join(",");
            let sql = format!(
                "SELECT f.path AS path,
                        t.id AS track_id,
                        COALESCE(t.title, c.title) AS title,
                        a.name AS artist,
                        COALESCE(t.duration, c.duration) AS duration,
                        COALESCE(c.thumbnail_path, la.cover_url) AS thumbnail_path
                 FROM library_files f
                 LEFT JOIN library_tracks t ON t.file_id = f.id
                 LEFT JOIN library_cache c ON c.id = COALESCE(t.cache_id, f.cache_id)
                 LEFT JOIN library_albums la ON la.id = t.library_album_id
                 LEFT JOIN artists a ON a.id = t.artist_id
                 WHERE (? IS NULL OR f.library_id = ?) AND f.path IN ({gaps})"
            );
            let mut query = sqlx::query_as::<_, PathRecord>(sqlx::AssertSqlSafe(sql)).bind(library_id).bind(library_id);
            for p in lot {
                query = query.bind(p);
            }
            match query.fetch_all(pool).await {
                Ok(lines) => for l in lines { records.entry(l.path.clone()).or_insert(l); },
                Err(e) => eprintln!("[bibliothèque] fiches par chemin : {e}"),
            }
        }
        records
    }


    /// Fichiers audio découpés par une feuille CUE, parmi `paths` : leurs pistes, dans l'ordre.
    pub async fn find_cue_entries(pool: &SqlitePool, library_id: i64, paths: &[String]) -> std::collections::HashMap<String, Vec<PathRecord>> {
        let mut found = std::collections::HashMap::new();
        for path in paths {
            let pieces: Vec<String> = sqlx::query_scalar("SELECT path FROM library_files WHERE library_id = ? AND path > ? || '#cue/' AND path < ? || '#cue0'")
                .bind(library_id)
                .bind(path)
                .bind(path)
                .fetch_all(pool)
                .await
                .unwrap_or_default();
            if pieces.is_empty() {
                continue;
            }
            let mut lines: Vec<PathRecord> = Self::find_entries_by_paths(pool, Some(library_id), &pieces).await.into_values().collect();
            lines.sort_by_key(|l| crate::core::cue::virtual_path::parse(&l.path).map_or(0, |(_, n)| n));
            found.insert(path.clone(), lines);
        }
        found
    }

    /// Pistes dont le chemin commence par `prefix` (séparateur final compris), dans l'ordre des chemins.
    pub async fn find_under_prefix(pool: &SqlitePool, library_id: i64, prefix: &str) -> Result<Vec<FolderTrackRow>, sqlx::Error> {
        sqlx::query_as::<_, FolderTrackRow>(
            "SELECT f.path AS path, t.library_album_id AS album_id,
                    COALESCE(la.cover_url, c.thumbnail_path) AS cover,
                    c.audio_format AS audio_format, c.bits_per_sample AS bits_per_sample, c.sample_rate AS sample_rate
             FROM library_files f
             JOIN library_tracks t ON t.file_id = f.id
             LEFT JOIN library_cache c ON c.id = COALESCE(t.cache_id, f.cache_id)
             LEFT JOIN library_albums la ON la.id = t.library_album_id
             WHERE f.library_id = ? AND SUBSTR(f.path, 1, ?) = ?
             ORDER BY f.path",
        )
        .bind(library_id)
        .bind(prefix.chars().count() as i64)
        .bind(prefix)
        .fetch_all(pool)
        .await
    }

    /// Toutes les pistes d'une bibliothèque distante, avec leur chemin sur le serveur.
    pub async fn find_remote_folder_rows(pool: &SqlitePool, library_id: i64) -> Result<Vec<RemoteFolderRow>, sqlx::Error> {
        sqlx::query_as::<_, RemoteFolderRow>(
            "SELECT f.path AS path, f.server_path AS server_path, f.filename AS filename, f.extension AS extension, f.size AS size,
                    t.id AS track_id, COALESCE(t.title, c.title) AS title, a.name AS artist, c.album_artist AS album_artist,
                    la.title AS album, t.library_album_id AS album_id, COALESCE(t.duration, c.duration) AS duration,
                    COALESCE(c.thumbnail_path, la.cover_url) AS thumbnail_path, COALESCE(la.cover_url, c.thumbnail_path) AS cover,
                    c.audio_format AS audio_format, c.bits_per_sample AS bits_per_sample, c.sample_rate AS sample_rate
             FROM library_files f
             JOIN library_tracks t ON t.file_id = f.id
             LEFT JOIN library_cache c ON c.id = COALESCE(t.cache_id, f.cache_id)
             LEFT JOIN library_albums la ON la.id = t.library_album_id
             LEFT JOIN artists a ON a.id = t.artist_id
             WHERE f.library_id = ?",
        )
        .bind(library_id)
        .fetch_all(pool)
        .await
    }

    pub async fn insert_library_track<'e, E>(
        exec: E,
        track_data: LibraryTrackCreate
    ) -> Result<LibraryTrack, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let id: String = Uuid::new_v4().to_string();

        let result: LibraryTrack = sqlx::query_as::<_, LibraryTrack>(
            r#"
            INSERT INTO library_tracks (
                id,
                library_id,
                file_id,
                cache_id,
                artist_id,
                library_album_id,
                title,
                title_normalized,
                track_number,
                disc_number,
                tags,
                duration,
                bitrate,
                sample_rate,
                rating,
                play_count,
                favorite,
                created_at,
                updated_at
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, 0, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
            -- Fichier déjà connu (rescan, tags écrits) : ce que dit le fichier remplace l'ancien.
            -- Restent ceux de l'utilisateur : écoutes, favori, date d'ajout, et la note s'il l'a changée
            -- (elle diffère alors de celle lue dans le fichier au passage précédent).
            ON CONFLICT(library_id, file_id) DO UPDATE SET
                cache_id = excluded.cache_id,
                artist_id = excluded.artist_id,
                library_album_id = excluded.library_album_id,
                title = excluded.title,
                title_normalized = excluded.title_normalized,
                track_number = excluded.track_number,
                disc_number = excluded.disc_number,
                tags = excluded.tags,
                duration = excluded.duration,
                bitrate = excluded.bitrate,
                sample_rate = excluded.sample_rate,
                rating = CASE WHEN library_tracks.rating IS json_extract(library_tracks.tags, '$.rating')
                              THEN excluded.rating ELSE library_tracks.rating END,
                updated_at = CURRENT_TIMESTAMP
            RETURNING *
            "#
        )
        .bind(&id)
        .bind(&track_data.library_id)
        .bind(&track_data.file_id)
        .bind(&track_data.cache_id)
        .bind(&track_data.artist_id)
        .bind(&track_data.library_album_id)
        .bind(&track_data.title)
        .bind(&track_data.title_normalized)
        .bind(&track_data.track_number)
        .bind(&track_data.disc_number)
        .bind(&track_data.tags)
        .bind(&track_data.duration)
        .bind(&track_data.bitrate)
        .bind(&track_data.sample_rate)
        .bind(&track_data.rating)
        .fetch_one(exec)
        .await?;

        Ok(result)
    }

    /// Date d'ajout de chaque piste de la bibliothèque, par chemin.
    pub async fn added_dates<'e, E>(exec: E, library_id: i64) -> Result<std::collections::HashMap<String, String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        let rows: Vec<(String, Option<String>)> = sqlx::query_as(
            "SELECT f.path, CAST(lt.created_at AS TEXT)
             FROM library_tracks lt JOIN library_files f ON f.id = lt.file_id
             WHERE lt.library_id = ?",
        )
        .bind(library_id)
        .fetch_all(exec)
        .await?;
        Ok(rows.into_iter().map(|(path, date)| (path, date.unwrap_or_default())).collect())
    }

    /// Date d'ajout d'une piste, retrouvée par son chemin.
    pub async fn set_added_date<'e, E>(exec: E, library_id: i64, path: &str, date: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            "UPDATE library_tracks SET created_at = ?1
             WHERE library_id = ?2 AND file_id = (SELECT id FROM library_files WHERE library_id = ?2 AND path = ?3)",
        )
        .bind(date)
        .bind(library_id)
        .bind(path)
        .execute(exec)
        .await
        .map(|_| ())
    }

    /// L'album d'une piste déjà connue, avant de la relire (pour retirer l'ancien s'il se vide).
    pub async fn album_of_file<'e, E>(exec: E, library_id: i64, file_id: &str) -> Result<Option<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        Ok(sqlx::query_scalar::<_, Option<String>>("SELECT library_album_id FROM library_tracks WHERE library_id = ? AND file_id = ?")
            .bind(library_id)
            .bind(file_id)
            .fetch_optional(exec)
            .await?
            .flatten())
    }

    pub async fn update_rating<'e, E>(
        exec: E,
        track_id: &str,
        rating: Option<f64>,
    ) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query("UPDATE library_tracks SET rating = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(rating)
            .bind(track_id)
            .execute(exec)
            .await?;
        Ok(())
    }

    /// La note relue dans le fichier, si la piste porte encore celle qu'on y avait mal lue.
    pub async fn correct_file_rating<'e, E>(exec: E, file_id: &str, wrong: f64, rating: Option<f64>) -> Result<u64, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            "UPDATE library_tracks SET rating = ?1, tags = json_set(tags, '$.rating', ?1), updated_at = CURRENT_TIMESTAMP
             WHERE file_id = ?2 AND rating = ?3 AND json_extract(tags, '$.rating') = ?3",
        )
        .bind(rating)
        .bind(file_id)
        .bind(wrong)
        .execute(exec)
        .await
        .map(|done| done.rows_affected())
    }

    /// Note et J'aime de `from` repris par `to`, sans effacer les siens.
    pub async fn inherit_opinion<'e, E>(exec: E, from: &str, to: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            "UPDATE library_tracks SET rating = COALESCE(library_tracks.rating, old.rating),
                    favorite = MAX(COALESCE(library_tracks.favorite, 0), COALESCE(old.favorite, 0))
             FROM (SELECT rating, favorite FROM library_tracks WHERE id = ?1) AS old
             WHERE library_tracks.id = ?2 AND (old.rating IS NOT NULL OR old.favorite)",
        )
        .bind(from)
        .bind(to)
        .execute(exec)
        .await?;
        Ok(())
    }

    pub async fn find_by_file_id<'e, E>(
        exec: E,
        file_id: &str,
    ) -> Result<Option<LibraryTrack>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        sqlx::query_as::<_, LibraryTrack>(
            "SELECT * FROM library_tracks WHERE file_id = ? LIMIT 1"
        )
        .bind(file_id)
        .fetch_optional(exec)
        .await
    }

    pub async fn find_all_tracks_by_library_id<'e, E>(
        exec: E,
        library_id: i64,
    ) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let tracks: Vec<TrackListRow> = sqlx::query_as::<_, TrackListRow>(
            r#"
            SELECT
                -- =========================
                -- TRACK
                -- =========================
                lt.id                             AS id,
                lt.title                          AS title,
                lt.title_normalized               AS title_normalized,
                COALESCE(lt.track_number, lc.track_number) AS track_number,
                COALESCE(lt.disc_number, lc.disc_number, 1) AS disc_number,

                COALESCE(lt.duration, lc.duration)         AS duration,
                COALESCE(lt.bitrate, lc.bitrate)           AS bitrate,
                COALESCE(lt.sample_rate, lc.sample_rate)   AS sample_rate,

                lt.play_count                      AS play_count,
                lt.last_played_at                  AS last_played_at,
                lt.rating                          AS rating,
                lt.favorite                        AS favorite,
                -- Les tags ne sont pas transportés ici, et c'est délibéré.
                --
                -- Cette requête charge la bibliothèque entière d'un coup, et le
                -- résultat est ensuite gardé en mémoire et mis en cache côté
                -- interface. Y joindre le JSON des tags fait passer la charge
                -- de 6,9 à 18,3 Mo sur neuf mille pistes — mesuré — pour une
                -- vue qui n'affiche que des cartes, sans colonne de tag.
                --
                -- La colonne reste sélectionnée, à NULL : `TrackListRow`
                -- l'exige, et une requête qui ne la fournirait pas échouerait à
                -- l'exécution sans que le compilateur puisse le signaler.
                --
                -- Toute vue en tableau passe par une requête ciblée — album,
                -- artiste, genre, ou la requête paginée — qui les porte.
                NULL                               AS tags,
                lt.created_at                      AS created_at,
                lt.updated_at                      AS updated_at,

                -- =========================
                -- FILE
                -- =========================
                lf.path                            AS path,
                lf.filename                        AS filename,
                lf.extension                       AS extension,
                lf.size                            AS size,
                lf.status                          AS status,
                lf.is_available                    AS is_available,
                lf.error_message                   AS error_message,

                -- =========================
                -- ARTIST / ALBUM
                -- =========================
                a.id                               AS artist_id,
                lat.id                             AS library_artist_id,
                a.name                             AS artist,
                la.id                              AS album_id,
                la.title                           AS album,

                -- =========================
                -- CACHE
                -- =========================
                lc.album_artist                    AS album_artist,
                lc.year                            AS year,
                lc.genre                           AS genre,

                lc.bits_per_sample                 AS bits_per_sample,
                lc.channels                        AS channels,
                lc.audio_format                    AS audio_format,
                lc.mime_type                       AS mime_type,
                lc.file_size                       AS file_size,
                lc.extra_tags                      AS extra_tags,
                lc.thumbnail_path                  AS thumbnail_path,
                lc.last_scanned_at                 AS last_scanned_at

            FROM library_tracks lt
            INNER JOIN library_files lf ON lf.id = lt.file_id
            LEFT JOIN library_cache lc ON lc.id = lt.cache_id
            LEFT JOIN library_albums la ON la.id = lt.library_album_id
            LEFT JOIN artists a ON a.id = lt.artist_id
            LEFT JOIN library_artists lat ON lat.artist_id = a.id AND lat.library_id = lt.library_id

            WHERE lt.library_id = ?
            ORDER BY artist, album, disc_number, track_number
            "#
        )
        .bind(library_id)
        .fetch_all(exec)
        .await?;

        Ok(tracks)
    }

    /// Où commence chaque lettre dans la liste triée par titre (mêmes filtres que la pagination).
    ///
    /// Groupe par premier caractère du titre normalisé, dans l'ordre du tri (binaire) :
    /// le cumul des groupes donne la position de la première piste de chacun.
    pub async fn find_title_letter_offsets(
        pool: &SqlitePool,
        library_id: i64,
        descending: bool,
        filter: Option<&str>,
        missing_cover: bool,
        extra: &TrackFilters<'_>,
    ) -> Result<Vec<(String, i64)>, sqlx::Error> {
        let (filter_clause, cover_clause, like_pattern) = filter_clauses(filter, missing_cover, extra);
        let sql = format!(
            r#"SELECT SUBSTR(lt.title_normalized, 1, 1) AS c, COUNT(*) AS n
               FROM library_tracks lt
               INNER JOIN library_files lf ON lf.id = lt.file_id
               {}
               WHERE lt.library_id = ?
               {}
               {}
               GROUP BY c ORDER BY c {}"#,
            count_joins(&[filter_clause, &cover_clause]), filter_clause, cover_clause, if descending { "DESC" } else { "ASC" }
        );
        let mut query = sqlx::query_as::<_, (Option<String>, i64)>(sqlx::AssertSqlSafe(sql)).bind(library_id);
        if let Some(ref pat) = like_pattern {
            query = query.bind(pat).bind(pat).bind(pat);
        }
        if let Some(g) = extra.genre {
            query = query.bind(g);
        }
        if let Some((a, b)) = extra.years {
            query = query.bind(a).bind(b);
        }
        if let Some(ids) = extra.albums {
            query = query.bind(ids);
        }
        let groups = query.fetch_all(pool).await?;

        // « é » se range sous E ; chiffres et ponctuation sous « # ». Première occurrence seulement.
        let mut letters: Vec<(String, i64)> = Vec::new();
        let mut position = 0i64;
        for (c, n) in groups {
            let raw = c.unwrap_or_default();
            let first_one = unidecode::unidecode(&raw).chars().next().unwrap_or('#').to_ascii_uppercase();
            let letter = if first_one.is_ascii_uppercase() { first_one.to_string() } else { "#".to_string() };
            if !letters.iter().any(|(l, _)| *l == letter) {
                letters.push((letter, position));
            }
            position += n;
        }
        Ok(letters)
    }

    /// Tracks paginés avec filtre et tri dynamique
    pub async fn find_tracks_paginated(
        pool: &SqlitePool,
        library_id: i64,
        offset: i64,
        limit: i64,
        sort_col: &str,
        // Valeur à lier au `?` que `sort_col` peut contenir — le nom d'un tag,
        // tenu hors du texte de la requête. Voir `resolve_sort`.
        sort_bind: Option<&str>,
        sort_dir: &str,
        filter: Option<&str>,
        missing_cover: bool,
        extra: &TrackFilters<'_>,
    ) -> Result<(Vec<TrackListRow>, i64), sqlx::Error> {

        let (filter_clause, cover_clause, like_pattern) = filter_clauses(filter, missing_cover, extra);

        // Count total
        let count_sql = format!(
            r#"SELECT COUNT(*)
               FROM library_tracks lt
               INNER JOIN library_files lf ON lf.id = lt.file_id
               {}
               WHERE lt.library_id = ?
               {}
               {}"#,
            count_joins(&[filter_clause, &cover_clause]), filter_clause, cover_clause
        );

        let mut count_query = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(count_sql))
            .bind(library_id);
        if let Some(ref pat) = like_pattern {
            count_query = count_query.bind(pat).bind(pat).bind(pat);
        }
        if let Some(g) = extra.genre {
            count_query = count_query.bind(g);
        }
        if let Some((a, b)) = extra.years {
            count_query = count_query.bind(a).bind(b);
        }
        if let Some(ids) = extra.albums {
            count_query = count_query.bind(ids);
        }
        let total = count_query.fetch_one(&*pool).await.unwrap_or(0);

        // Data query
        let data_sql = format!(
            r#"SELECT
                lt.id AS id, lt.title AS title, lt.title_normalized AS title_normalized,
                COALESCE(lt.track_number, lc.track_number) AS track_number,
                COALESCE(lt.disc_number, lc.disc_number, 1) AS disc_number,
                COALESCE(lt.duration, lc.duration) AS duration,
                COALESCE(lt.bitrate, lc.bitrate) AS bitrate,
                COALESCE(lt.sample_rate, lc.sample_rate) AS sample_rate,
                lt.play_count AS play_count, lt.last_played_at AS last_played_at,
                lt.rating AS rating, lt.favorite AS favorite,
                lt.tags AS tags,
                lt.created_at AS created_at, lt.updated_at AS updated_at,
                lf.path AS path, lf.filename AS filename, lf.extension AS extension,
                lf.size AS size, lf.status AS status, lf.is_available AS is_available,
                lf.error_message AS error_message,
                a.id AS artist_id, lat.id AS library_artist_id,
                a.name AS artist, la.id AS album_id, la.title AS album,
                lc.album_artist AS album_artist, lc.year AS year, lc.genre AS genre,
                lc.bits_per_sample AS bits_per_sample, lc.channels AS channels,
                lc.audio_format AS audio_format, lc.mime_type AS mime_type,
                lc.file_size AS file_size, lc.extra_tags AS extra_tags,
                lc.thumbnail_path AS thumbnail_path, lc.last_scanned_at AS last_scanned_at
            FROM library_tracks lt
            INNER JOIN library_files lf ON lf.id = lt.file_id
            LEFT JOIN library_cache lc ON lc.id = lt.cache_id
            LEFT JOIN library_albums la ON la.id = lt.library_album_id
            LEFT JOIN artists a ON a.id = lt.artist_id
            LEFT JOIN library_artists lat ON lat.artist_id = a.id AND lat.library_id = lt.library_id
            WHERE lt.library_id = ?
            {}
            {}
            ORDER BY {} {}
            LIMIT ? OFFSET ?"#,
            filter_clause, cover_clause, sort_col, sort_dir
        );

        // L'ordre des liaisons suit celui des `?` dans le texte : la clause
        // WHERE, puis l'expression de tri qui la suit dans l'ORDER BY, puis
        // LIMIT et OFFSET. Intervertir ces deux-là ferait trier sur « 100 ».
        let mut data_query = sqlx::query_as::<_, TrackListRow>(sqlx::AssertSqlSafe(data_sql))
            .bind(library_id);
        if let Some(ref pat) = like_pattern {
            data_query = data_query.bind(pat).bind(pat).bind(pat);
        }
        if let Some(g) = extra.genre {
            data_query = data_query.bind(g);
        }
        if let Some((a, b)) = extra.years {
            data_query = data_query.bind(a).bind(b);
        }
        if let Some(ids) = extra.albums {
            data_query = data_query.bind(ids);
        }
        if let Some(name) = sort_bind {
            data_query = data_query.bind(name);
        }
        let data_query = data_query.bind(limit).bind(offset);
        let tracks = data_query.fetch_all(&*pool).await?;

        Ok((tracks, total))
    }

    // Retourne les TrackListRow d'un artiste (via artist_id direct OU library_track_artists)
    pub async fn find_tracks_view_by_artist_id<'e, E>(
        exec: E,
        library_id: i64,
        artist_id: &str,
    ) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        // Two indexed lookups via UNION: direct artist_id + library_track_artists
        sqlx::query_as::<_, TrackListRow>(
            r#"
            SELECT
                lt.id AS id, lt.title AS title, lt.title_normalized AS title_normalized,
                COALESCE(lt.track_number, lc.track_number) AS track_number,
                COALESCE(lt.disc_number, lc.disc_number, 1) AS disc_number,
                COALESCE(lt.duration, lc.duration) AS duration,
                COALESCE(lt.bitrate, lc.bitrate) AS bitrate,
                COALESCE(lt.sample_rate, lc.sample_rate) AS sample_rate,
                lt.play_count AS play_count, lt.last_played_at AS last_played_at,
                lt.rating AS rating, lt.favorite AS favorite,
                lt.tags AS tags,
                lt.created_at AS created_at, lt.updated_at AS updated_at,
                lf.path AS path, lf.filename AS filename, lf.extension AS extension,
                lf.size AS size, lf.status AS status, lf.is_available AS is_available,
                lf.error_message AS error_message,
                a.id AS artist_id, lat.id AS library_artist_id, a.name AS artist,
                la.id AS album_id, la.title AS album,
                lc.album_artist AS album_artist, lc.year AS year, lc.genre AS genre,
                lc.bits_per_sample AS bits_per_sample, lc.channels AS channels,
                lc.audio_format AS audio_format, lc.mime_type AS mime_type,
                lc.file_size AS file_size, lc.extra_tags AS extra_tags,
                lc.thumbnail_path AS thumbnail_path, lc.last_scanned_at AS last_scanned_at
            FROM library_tracks lt
            INNER JOIN library_files lf ON lf.id = lt.file_id
            LEFT JOIN library_cache lc ON lc.id = lt.cache_id
            LEFT JOIN library_albums la ON la.id = lt.library_album_id
            LEFT JOIN artists a ON a.id = lt.artist_id
            LEFT JOIN library_artists lat ON lat.artist_id = a.id AND lat.library_id = lt.library_id
            WHERE lt.library_id = ?1
              AND lt.id IN (
                SELECT id FROM library_tracks WHERE artist_id = ?2 AND +library_id = ?1
                UNION
                SELECT library_track_id FROM library_track_artists WHERE artist_id = ?2 AND library_id = ?1
              )
            ORDER BY la.title, lt.disc_number, lt.track_number
            "#
        )
        .bind(library_id)
        .bind(artist_id)
        .fetch_all(exec)
        .await
    }

    pub async fn find_tracks_view_by_artist_id_paginated<'e, E>(
        exec: E,
        library_id: i64,
        artist_id: &str,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, TrackListRow>(
            r#"
            SELECT DISTINCT
                lt.id AS id, lt.title AS title, lt.title_normalized AS title_normalized,
                COALESCE(lt.track_number, lc.track_number) AS track_number,
                COALESCE(lt.disc_number, lc.disc_number, 1) AS disc_number,
                COALESCE(lt.duration, lc.duration) AS duration,
                COALESCE(lt.bitrate, lc.bitrate) AS bitrate,
                COALESCE(lt.sample_rate, lc.sample_rate) AS sample_rate,
                lt.play_count AS play_count, lt.last_played_at AS last_played_at,
                lt.rating AS rating, lt.favorite AS favorite,
                lt.tags AS tags,
                lt.created_at AS created_at, lt.updated_at AS updated_at,
                lf.path AS path, lf.filename AS filename, lf.extension AS extension,
                lf.size AS size, lf.status AS status, lf.is_available AS is_available,
                lf.error_message AS error_message,
                a.id AS artist_id, lat.id AS library_artist_id, a.name AS artist,
                la.id AS album_id, la.title AS album,
                lc.album_artist AS album_artist, lc.year AS year, lc.genre AS genre,
                lc.bits_per_sample AS bits_per_sample, lc.channels AS channels,
                lc.audio_format AS audio_format, lc.mime_type AS mime_type,
                lc.file_size AS file_size, lc.extra_tags AS extra_tags,
                lc.thumbnail_path AS thumbnail_path, lc.last_scanned_at AS last_scanned_at
            FROM library_tracks lt
            INNER JOIN library_files lf ON lf.id = lt.file_id
            LEFT JOIN library_cache lc ON lc.id = lt.cache_id
            LEFT JOIN library_albums la ON la.id = lt.library_album_id
            LEFT JOIN artists a ON a.id = lt.artist_id
            LEFT JOIN library_artists lat ON lat.artist_id = a.id AND lat.library_id = lt.library_id
            WHERE +lt.library_id = ?1
              AND (lt.artist_id = ?2 OR lt.id IN (
                SELECT lta.library_track_id FROM library_track_artists lta WHERE lta.artist_id = ?2
              ))
            ORDER BY la.title, lt.disc_number, lt.track_number
            LIMIT ?3 OFFSET ?4
            "#
        )
        .bind(library_id)
        .bind(artist_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(exec)
        .await
    }

    pub async fn count_tracks_by_artist_id<'e, E>(
        exec: E,
        library_id: i64,
        artist_id: &str,
    ) -> Result<i64, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        let row: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(DISTINCT lt.id)
            FROM library_tracks lt
            WHERE +lt.library_id = ?1
              AND (lt.artist_id = ?2 OR lt.id IN (
                SELECT lta.library_track_id FROM library_track_artists lta WHERE lta.artist_id = ?2
              ))
            "#
        )
        .bind(library_id)
        .bind(artist_id)
        .fetch_one(exec)
        .await?;
        Ok(row.0)
    }

    // Retourne les tracks d'un dossier spécifique (library_dir_id)
    pub async fn find_tracks_by_dir_id<'e, E>(
        exec: E,
        library_id: i64,
        dir_id: &str,
    ) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        let sql = format!("{FOLDER_TRACKS} WHERE lt.library_id = ? AND lf.library_dir_id = ? ORDER BY {FILE_ORDER}, lt.disc_number, lt.track_number");
        sqlx::query_as::<_, TrackListRow>(sqlx::AssertSqlSafe(sql))
            .bind(library_id)
            .bind(dir_id)
            .fetch_all(exec)
            .await
    }

    /// Les pistes rangées sous un dossier quelconque (sous-dossiers compris), par son chemin.
    pub async fn find_tracks_under_path<'e, E>(
        exec: E,
        library_id: i64,
        folder: &str,
    ) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        // Préfixe exact suivi d'un séparateur : « Muse » n'attrape pas « Muse 2 », et LIKE n'aurait rien à échapper.
        let base = folder.trim_end_matches(['/', '\\']);
        let (windows, unix) = (format!("{base}\\"), format!("{base}/"));
        let sql = format!("{FOLDER_TRACKS} WHERE lt.library_id = ? AND (substr(lf.path, 1, length(?)) = ? OR substr(lf.path, 1, length(?)) = ?) ORDER BY {FILE_ORDER}, lt.disc_number, lt.track_number");
        sqlx::query_as::<_, TrackListRow>(sqlx::AssertSqlSafe(sql))
            .bind(library_id)
            .bind(&windows)
            .bind(&windows)
            .bind(&unix)
            .bind(&unix)
            .fetch_all(exec)
            .await
    }

    // Retourne un TrackListRow complet pour un file_id donné
    // Utilisé pour récupérer la vue d'un track déjà importé sans re-analyser le fichier
    pub async fn find_track_view_by_file_id<'e, E>(
        exec: E,
        file_id: &str,
    ) -> Result<Option<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, TrackListRow>(
            r#"
            SELECT
                lt.id AS id, lt.title AS title, lt.title_normalized AS title_normalized,
                COALESCE(lt.track_number, lc.track_number) AS track_number,
                COALESCE(lt.disc_number, lc.disc_number, 1) AS disc_number,
                COALESCE(lt.duration, lc.duration) AS duration,
                COALESCE(lt.bitrate, lc.bitrate) AS bitrate,
                COALESCE(lt.sample_rate, lc.sample_rate) AS sample_rate,
                lt.play_count AS play_count, lt.last_played_at AS last_played_at,
                lt.rating AS rating, lt.favorite AS favorite,
                lt.tags AS tags,
                lt.created_at AS created_at, lt.updated_at AS updated_at,
                lf.path AS path, lf.filename AS filename, lf.extension AS extension,
                lf.size AS size, lf.status AS status, lf.is_available AS is_available,
                lf.error_message AS error_message,
                a.id AS artist_id, lat.id AS library_artist_id, a.name AS artist,
                la.id AS album_id, la.title AS album,
                lc.album_artist AS album_artist, lc.year AS year, lc.genre AS genre,
                lc.bits_per_sample AS bits_per_sample, lc.channels AS channels,
                lc.audio_format AS audio_format, lc.mime_type AS mime_type,
                lc.file_size AS file_size, lc.extra_tags AS extra_tags,
                lc.thumbnail_path AS thumbnail_path, lc.last_scanned_at AS last_scanned_at
            FROM library_tracks lt
            INNER JOIN library_files lf ON lf.id = lt.file_id
            LEFT JOIN library_cache lc ON lc.id = lt.cache_id
            LEFT JOIN library_albums la ON la.id = lt.library_album_id
            LEFT JOIN artists a ON a.id = lt.artist_id
            LEFT JOIN library_artists lat ON lat.artist_id = a.id AND lat.library_id = lt.library_id
            WHERE lt.file_id = ?
            LIMIT 1
            "#
        )
        .bind(file_id)
        .fetch_optional(exec)
        .await
    }

    pub async fn find_all_tracks_album_by_library_id<'e, E>(
        exec: E,
        library_id: i64,
        library_album_id: String
    ) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let tracks: Vec<TrackListRow> = sqlx::query_as::<_, TrackListRow>(
            r#"
            SELECT
                -- =========================
                -- TRACK
                -- =========================
                lt.id                             AS id,
                lt.title                          AS title,
                lt.title_normalized               AS title_normalized,
                COALESCE(lt.track_number, lc.track_number) AS track_number,
                COALESCE(lt.disc_number, lc.disc_number, 1) AS disc_number,

                COALESCE(lt.duration, lc.duration)         AS duration,
                COALESCE(lt.bitrate, lc.bitrate)           AS bitrate,
                COALESCE(lt.sample_rate, lc.sample_rate)   AS sample_rate,

                lt.play_count                      AS play_count,
                lt.last_played_at                  AS last_played_at,
                lt.rating                          AS rating,
                lt.favorite                        AS favorite,
                lt.tags                            AS tags,
                lt.created_at                      AS created_at,
                lt.updated_at                      AS updated_at,

                -- =========================
                -- FILE
                -- =========================
                lf.path                            AS path,
                lf.filename                        AS filename,
                lf.extension                       AS extension,
                lf.size                            AS size,
                lf.status                          AS status,
                lf.is_available                    AS is_available,
                lf.error_message                   AS error_message,

                -- =========================
                -- ARTIST / ALBUM
                -- =========================
                a.id                               AS artist_id,
                lat.id                             AS library_artist_id,
                a.name                             AS artist,
                la.id                              AS album_id,
                la.title                           AS album,

                -- =========================
                -- CACHE
                -- =========================
                lc.album_artist                    AS album_artist,
                lc.year                            AS year,
                lc.genre                           AS genre,

                lc.bits_per_sample                 AS bits_per_sample,
                lc.channels                        AS channels,
                lc.audio_format                    AS audio_format,
                lc.mime_type                       AS mime_type,
                lc.file_size                       AS file_size,
                lc.extra_tags                      AS extra_tags,
                lc.thumbnail_path                  AS thumbnail_path,
                lc.last_scanned_at                 AS last_scanned_at

            FROM library_tracks lt
            INNER JOIN library_files lf ON lf.id = lt.file_id
            LEFT JOIN library_cache lc ON lc.id = lt.cache_id
            LEFT JOIN library_albums la ON la.id = lt.library_album_id
            LEFT JOIN artists a ON a.id = lt.artist_id
            LEFT JOIN library_artists lat ON lat.artist_id = a.id AND lat.library_id = lt.library_id

            WHERE lt.library_id = ? AND lt.library_album_id = ?
            ORDER BY disc_number, track_number, lf.filename
            "#
        )
        .bind(library_id)
        .bind(library_album_id)
        .fetch_all(exec)
        .await?;

        Ok(tracks)
    }

    pub async fn find_track_by_id<'e, E>(
        exec: E,
        library_track_id: String, // ⚠️ id = String chez toi
    ) -> Result<TrackDetailRow, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let track: TrackDetailRow = sqlx::query_as::<_, TrackDetailRow>(
            r#"
            SELECT
                -- =========================
                -- IDENTITÉ
                -- =========================
                lt.id                               AS id,
                lt.library_id                       AS library_id,

                -- =========================
                -- TRACK
                -- =========================
                lt.title                            AS title,
                lt.title_normalized                 AS title_normalized,

                COALESCE(lt.track_number, lc.track_number)
                                                    AS track_number,

                COALESCE(lt.disc_number, lc.disc_number, 1)
                                                    AS disc_number,

                CAST(COALESCE(lt.duration, lc.duration) AS REAL)
                                                    AS duration,

                COALESCE(lt.bitrate, lc.bitrate)     AS bitrate,

                COALESCE(lt.sample_rate, lc.sample_rate)
                                                    AS sample_rate,

                lt.play_count                       AS play_count,
                lt.last_played_at                   AS last_played_at,
                lt.rating                           AS rating,
                lt.favorite                         AS favorite,
                lt.created_at                       AS created_at,
                lt.updated_at                       AS updated_at,

                -- =========================
                -- FILE
                -- =========================
                lf.path                             AS path,
                lf.filename                         AS filename,
                lf.extension                        AS extension,
                lf.size                             AS size,
                lf.status                           AS status,
                lf.is_available                     AS is_available,
                lf.error_message                    AS error_message,

                -- =========================
                -- ARTIST / ALBUM
                -- =========================
                a.name                              AS artist,
                lart.id                             AS library_artist_id,
                la.title                            AS album,
                la.id                               AS album_id,
                la.cover_url                        AS cover_url,

                -- =========================
                -- CACHE
                -- =========================
                lc.album_artist                     AS album_artist,
                lc.year                             AS year,
                lc.genre                            AS genre,

                lc.bits_per_sample                  AS bits_per_sample,
                lc.channels                         AS channels,
                lc.audio_format                     AS audio_format,
                lc.mime_type                        AS mime_type,
                lc.file_size                        AS file_size,
                lc.extra_tags                       AS extra_tags,
                lc.thumbnail_path                   AS thumbnail_path,
                lc.last_scanned_at                  AS last_scanned_at

            FROM library_tracks lt
            INNER JOIN library_files lf
                ON lf.id = lt.file_id

            LEFT JOIN library_cache lc
                ON lc.id = lt.cache_id

            LEFT JOIN library_albums la
                ON la.id = lt.library_album_id

            LEFT JOIN artists a
                ON a.id = lt.artist_id

            LEFT JOIN library_artists lart
                ON lart.artist_id = lt.artist_id
                AND lart.library_id = lt.library_id

            WHERE lt.id = ?
            LIMIT 1
            "#
        )
        .bind(library_track_id)
        .fetch_one(exec)
        .await?;

        Ok(track)
    }

    pub async fn search<'e, E>(
        exec: E,
        search_term: &str,
        limit: i64,
        profile_id: i64,
        source: Option<i64>,
    ) -> Result<Vec<crate::entity::search::search_result::SearchResult>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        let ranks = crate::repository::search_rank::terms(search_term);
        sqlx::query_as::<_, crate::entity::search::search_result::SearchResult>(
            r#"
            SELECT
                lt.id AS id,
                'track' AS result_type,
                lt.title AS title,
                lc.artist AS subtitle,
                lc.thumbnail_path AS thumbnail_path,
                lf.path AS path,
                lt.library_id AS library_id
            FROM library_tracks lt
            LEFT JOIN library_cache lc ON lt.cache_id = lc.id
            LEFT JOIN library_files lf ON lt.file_id = lf.id
            WHERE (LOWER(lt.title) LIKE ?1
               OR LOWER(COALESCE(lc.artist, '')) LIKE ?1)
              AND lt.library_id IN (SELECT id FROM library WHERE profil_id = ?4)
              AND (CASE WHEN ?3 IS NULL THEN lt.library_id IN (SELECT id FROM library WHERE server_id IS NULL OR server_id IN (SELECT id FROM media_servers WHERE enabled = 1)) ELSE lt.library_id IN (SELECT id FROM library WHERE COALESCE(server_id, 0) = ?3) END)
            -- Titre exact, puis qui commence par la recherche, puis un mot qui commence
            -- par elle, puis qui la contient ; enfin les morceaux trouvés par l'artiste.
            ORDER BY CASE
                    WHEN LOWER(lt.title) LIKE ?5 THEN 0
                    WHEN LOWER(lt.title) LIKE ?6 THEN 1
                    WHEN LOWER(lt.title) LIKE ?7 THEN 2
                    WHEN LOWER(lt.title) LIKE ?1 THEN 3
                    ELSE 4
                END,
                LENGTH(lt.title), lt.title
            LIMIT ?2
            "#
        )
        .bind(search_term)
        .bind(limit)
        .bind(source)
        .bind(profile_id)
        .bind(ranks.0)
        .bind(ranks.1)
        .bind(ranks.2)
        .fetch_all(exec)
        .await
    }

    /// Un mix tiré au hasard. `oublies` : pas écoutés depuis six mois, ou
    /// jamais. `hires` : plus de 16 bits ou plus de 48 kHz. `hasard` : tout.
    /// `genre` : ceux du genre donné.
    /// `decade` / `year` : par date de l'album. Au plus quelques titres par artiste.
    #[allow(clippy::too_many_arguments)]
    pub async fn find_mix_tracks(
        pool: &sqlx::SqlitePool,
        library_id: i64,
        kind: &str,
        genre: Option<&str>,
        decade: Option<i64>,
        year: Option<i64>,
        limit: i64,
    ) -> Result<Vec<TrackListRow>, sqlx::Error> {
        // Le critère vient d'une liste fermée, jamais de l'appelant.
        let mut texts: Vec<String> = Vec::new();
        let criterion: String = match kind {
            "oublies" => "(lt.last_played_at IS NULL OR lt.last_played_at < datetime('now', '-6 months'))".into(),
            "hires" => "(lc.bits_per_sample > 16 OR COALESCE(lt.sample_rate, lc.sample_rate) > 48000)".into(),
            "hasard" => "1 = 1".into(),
            "genre" if genre.is_some() => {
                texts.push(genre.unwrap_or_default().to_string());
                "EXISTS (SELECT 1 FROM library_track_genres g WHERE g.track_id = lt.id AND g.k = LOWER(?))".into()
            }
            // L'année de l'album d'abord : c'est elle qui range les albums par décennie.
            "decennie" if decade.is_some() => "COALESCE(la.year, CAST(substr(lc.year, 1, 4) AS INTEGER)) BETWEEN ? AND ? + 9".into(),
            "annee" if year.is_some() => "COALESCE(la.year, CAST(substr(lc.year, 1, 4) AS INTEGER)) = ?".into(),
            _ => return Ok(Vec::new()),
        };

        // Le tirage d'abord, sur les seuls identifiants : tirer des lignes entières relisait les
        // tags de toute la bibliothèque pour chaque mix.
        let sql = format!(r#"
            WITH picked AS MATERIALIZED (
                SELECT lt.id
                FROM library_tracks lt
                LEFT JOIN library_cache lc ON lc.id = lt.cache_id
                LEFT JOIN library_albums la ON la.id = lt.library_album_id
                WHERE lt.library_id = ? AND {criterion}
                ORDER BY RANDOM()
                LIMIT ?
            )
            SELECT
                lt.id AS id, lt.title AS title, lt.title_normalized AS title_normalized,
                COALESCE(lt.track_number, lc.track_number) AS track_number,
                COALESCE(lt.disc_number, lc.disc_number, 1) AS disc_number,
                COALESCE(lt.duration, lc.duration) AS duration,
                COALESCE(lt.bitrate, lc.bitrate) AS bitrate,
                COALESCE(lt.sample_rate, lc.sample_rate) AS sample_rate,
                lt.play_count, lt.last_played_at, lt.rating, lt.favorite,
                lt.tags,
                lt.created_at, lt.updated_at,
                lf.path, lf.filename, lf.extension, lf.size,
                lf.status, lf.is_available, lf.error_message,
                a.id AS artist_id, lat.id AS library_artist_id, a.name AS artist,
                la.id AS album_id, la.title AS album,
                lc.album_artist, lc.year, lc.genre,
                lc.bits_per_sample, lc.channels, lc.audio_format, lc.mime_type,
                lc.file_size, lc.extra_tags, lc.thumbnail_path, lc.last_scanned_at
            FROM picked p
            CROSS JOIN library_tracks lt ON lt.id = p.id
            INNER JOIN library_files lf ON lf.id = lt.file_id
            LEFT JOIN library_cache lc ON lc.id = lt.cache_id
            LEFT JOIN library_albums la ON la.id = lt.library_album_id
            LEFT JOIN artists a ON a.id = lt.artist_id
            LEFT JOIN library_artists lat ON lat.artist_id = a.id AND lat.library_id = lt.library_id
            ORDER BY RANDOM()
        "#);

        let mut query = sqlx::query_as::<_, TrackListRow>(sqlx::AssertSqlSafe(sql)).bind(library_id);
        for t in &texts {
            query = query.bind(t);
        }
        if kind == "decennie" {
            query = query.bind(decade).bind(decade);
        }
        if kind == "annee" {
            query = query.bind(year);
        }
        // Tirage large, puis variété : un artiste ne remplit pas le mix à lui seul.
        let draw = query.bind((limit * 6).min(1200)).fetch_all(pool).await?;
        Ok(crate::core::smart_playlist::mix_variety::diversify(draw, limit as usize, |p| p.artist_id.clone()))
    }

    pub async fn find_tracks_by_genre<'e, E>(
        exec: E,
        library_id: i64,
        genre: &str,
    ) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        let tracks = sqlx::query_as::<_, TrackListRow>(
            r#"
            SELECT
                lt.id AS id, lt.title AS title, lt.title_normalized AS title_normalized,
                COALESCE(lt.track_number, lc.track_number) AS track_number,
                COALESCE(lt.disc_number, lc.disc_number, 1) AS disc_number,
                COALESCE(lt.duration, lc.duration) AS duration,
                COALESCE(lt.bitrate, lc.bitrate) AS bitrate,
                COALESCE(lt.sample_rate, lc.sample_rate) AS sample_rate,
                lt.play_count, lt.last_played_at, lt.rating, lt.favorite,
                lt.tags,
                lt.created_at, lt.updated_at,
                lf.path, lf.filename, lf.extension, lf.size,
                lf.status, lf.is_available, lf.error_message,
                a.id AS artist_id, lat.id AS library_artist_id, a.name AS artist,
                la.id AS album_id, la.title AS album,
                lc.album_artist, lc.year, lc.genre,
                lc.bits_per_sample, lc.channels, lc.audio_format, lc.mime_type,
                lc.file_size, lc.extra_tags, lc.thumbnail_path, lc.last_scanned_at
            FROM library_tracks lt
            INNER JOIN library_files lf ON lf.id = lt.file_id
            LEFT JOIN library_cache lc ON lc.id = lt.cache_id
            LEFT JOIN library_albums la ON la.id = lt.library_album_id
            LEFT JOIN artists a ON a.id = lt.artist_id
            LEFT JOIN library_artists lat ON lat.artist_id = a.id AND lat.library_id = lt.library_id
            WHERE lt.library_id = ?1 AND lt.id IN (SELECT track_id FROM library_track_genres WHERE library_id = ?1 AND k = LOWER(?2))
            ORDER BY la.title, disc_number, track_number
            "#
        )
        .bind(library_id)
        .bind(genre)
        .fetch_all(exec)
        .await?;

        Ok(tracks)
    }

    /// Les titres sortis entre deux années (incluses) : l'année de l'album
    /// d'abord, comme pour les mix et la page Années.
    pub async fn find_tracks_by_years<'e, E>(
        exec: E,
        library_id: i64,
        start: i64,
        end: i64,
    ) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, TrackListRow>(
            r#"
            SELECT
                lt.id AS id, lt.title AS title, lt.title_normalized AS title_normalized,
                COALESCE(lt.track_number, lc.track_number) AS track_number,
                COALESCE(lt.disc_number, lc.disc_number, 1) AS disc_number,
                COALESCE(lt.duration, lc.duration) AS duration,
                COALESCE(lt.bitrate, lc.bitrate) AS bitrate,
                COALESCE(lt.sample_rate, lc.sample_rate) AS sample_rate,
                lt.play_count, lt.last_played_at, lt.rating, lt.favorite,
                lt.tags,
                lt.created_at, lt.updated_at,
                lf.path, lf.filename, lf.extension, lf.size,
                lf.status, lf.is_available, lf.error_message,
                a.id AS artist_id, lat.id AS library_artist_id, a.name AS artist,
                la.id AS album_id, la.title AS album,
                lc.album_artist, lc.year, lc.genre,
                lc.bits_per_sample, lc.channels, lc.audio_format, lc.mime_type,
                lc.file_size, lc.extra_tags, lc.thumbnail_path, lc.last_scanned_at
            FROM library_tracks lt
            INNER JOIN library_files lf ON lf.id = lt.file_id
            LEFT JOIN library_cache lc ON lc.id = lt.cache_id
            LEFT JOIN library_albums la ON la.id = lt.library_album_id
            LEFT JOIN artists a ON a.id = lt.artist_id
            LEFT JOIN library_artists lat ON lat.artist_id = a.id AND lat.library_id = lt.library_id
            WHERE lt.library_id = ?
              AND COALESCE(la.year, CAST(substr(lc.year, 1, 4) AS INTEGER)) BETWEEN ? AND ?
            ORDER BY la.title, la.id, disc_number, track_number
            "#
        )
        .bind(library_id)
        .bind(start)
        .bind(end)
        .fetch_all(exec)
        .await
    }
    /// Les titres de ces albums (niveau de qualité, groupe).
    pub async fn find_tracks_by_albums<'e, E>(
        exec: E,
        library_id: i64,
        album_ids: &[String],
    ) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, TrackListRow>(
            r#"
            SELECT
                lt.id AS id, lt.title AS title, lt.title_normalized AS title_normalized,
                COALESCE(lt.track_number, lc.track_number) AS track_number,
                COALESCE(lt.disc_number, lc.disc_number, 1) AS disc_number,
                COALESCE(lt.duration, lc.duration) AS duration,
                COALESCE(lt.bitrate, lc.bitrate) AS bitrate,
                COALESCE(lt.sample_rate, lc.sample_rate) AS sample_rate,
                lt.play_count, lt.last_played_at, lt.rating, lt.favorite,
                lt.tags,
                lt.created_at, lt.updated_at,
                lf.path, lf.filename, lf.extension, lf.size,
                lf.status, lf.is_available, lf.error_message,
                a.id AS artist_id, lat.id AS library_artist_id, a.name AS artist,
                la.id AS album_id, la.title AS album,
                lc.album_artist, lc.year, lc.genre,
                lc.bits_per_sample, lc.channels, lc.audio_format, lc.mime_type,
                lc.file_size, lc.extra_tags, lc.thumbnail_path, lc.last_scanned_at
            FROM library_tracks lt
            INNER JOIN library_files lf ON lf.id = lt.file_id
            LEFT JOIN library_cache lc ON lc.id = lt.cache_id
            LEFT JOIN library_albums la ON la.id = lt.library_album_id
            LEFT JOIN artists a ON a.id = lt.artist_id
            LEFT JOIN library_artists lat ON lat.artist_id = a.id AND lat.library_id = lt.library_id
            WHERE lt.library_id = ?
              AND lt.library_album_id IN (SELECT value FROM json_each(?))
            ORDER BY la.title, la.id, disc_number, track_number
            "#
        )
        .bind(library_id)
        .bind(serde_json::to_string(album_ids).unwrap_or_else(|_| "[]".into()))
        .fetch_all(exec)
        .await
    }
    /// Range une piste dans un album.
    pub async fn set_album<'e, E>(exec: E, track_id: &str, album_id: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_tracks SET library_album_id = ? WHERE id = ?").bind(album_id).bind(track_id).execute(exec).await.map(|_| ())
    }

    /// Rattache toutes les pistes d'un album à un autre.
    pub async fn move_to_album<'e, E>(exec: E, from_album: &str, to_album: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_tracks SET library_album_id = ? WHERE library_album_id = ?")
            .bind(to_album)
            .bind(from_album)
            .execute(exec)
            .await
            .map(|_| ())
    }

    /// Piste du fichier à ce chemin.
    pub async fn find_id_by_path<'e, E>(exec: E, path: &str) -> Result<Option<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT lt.id FROM library_tracks lt JOIN library_files lf ON lf.id = lt.file_id WHERE lf.path = ? LIMIT 1")
            .bind(path)
            .fetch_optional(exec)
            .await
    }

    /// Note entière du serveur (0 = aucune), posée si la note locale ne s'y arrondit pas. Rend 1 si elle change.
    pub async fn set_rating_from_server<'e, E>(exec: E, path: &str, remote: i64) -> Result<u64, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            "UPDATE library_tracks SET rating = ?1, updated_at = CURRENT_TIMESTAMP
              WHERE file_id IN (SELECT id FROM library_files WHERE path = ?2)
                AND COALESCE(CAST(ROUND(rating) AS INTEGER), 0) != ?3",
        )
        .bind((remote > 0).then_some(remote as f64))
        .bind(path)
        .bind(remote)
        .execute(exec)
        .await
        .map(|r| r.rows_affected())
    }

    /// Toutes les pistes : (id, chemin, titre, artiste, album), pour apparier un import.
    #[allow(clippy::type_complexity)]
    pub async fn find_all_refs<'e, E>(exec: E) -> Result<Vec<(String, String, Option<String>, Option<String>, Option<String>)>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            "SELECT lt.id, lf.path, lt.title, a.name, la.title
               FROM library_tracks lt
               JOIN library_files lf ON lf.id = lt.file_id
          LEFT JOIN library_albums la ON la.id = lt.library_album_id
          LEFT JOIN artists a ON a.id = lt.artist_id",
        )
        .fetch_all(exec)
        .await
    }

    /// Pistes et leur tag « artiste » ; toutes les bibliothèques si `library_id` est `None`.
    pub async fn find_artist_tags<'e, E>(exec: E, library_id: Option<i64>) -> Result<Vec<TrackArtistTagRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            "SELECT lt.id AS id, lt.library_id AS library_id,
                    lt.artist_id AS artist_id, lc.artist AS artist
             FROM library_tracks lt
             LEFT JOIN library_cache lc ON lc.id = lt.cache_id
             WHERE (?1 IS NULL OR lt.library_id = ?1)",
        )
        .bind(library_id)
        .fetch_all(exec)
        .await
    }

    pub async fn set_artist<'e, E>(exec: E, track_id: &str, artist_id: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_tracks SET artist_id = ? WHERE id = ?")
            .bind(artist_id)
            .bind(track_id)
            .execute(exec)
            .await
            .map(|_| ())
    }

    /// Morceaux des bibliothèques locales du profil : (chemin, id de piste).
    pub async fn find_local_paths_by_profile<'e, E>(exec: E, profile_id: i64) -> Result<Vec<(String, String)>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            "SELECT lf.path, lt.id FROM library_files lf
             JOIN library_tracks lt ON lt.file_id = lf.id
             JOIN library l ON l.id = lf.library_id
             WHERE l.profil_id = ? AND l.server_id IS NULL",
        )
        .bind(profile_id)
        .fetch_all(exec)
        .await
    }

    /// Les premières pochettes de ces morceaux, dans leur ordre, une par album.
    pub async fn covers_of(pool: &SqlitePool, ids: &[String], limit: usize) -> Vec<String> {
        let mut covers: Vec<String> = Vec::new();
        for lot in ids.chunks(200) {
            let holes = vec!["?"; lot.len()].join(",");
            let sql = format!(
                "SELECT t.id, COALESCE(la.cover_url, c.thumbnail_path) FROM library_tracks t
                 LEFT JOIN library_albums la ON la.id = t.library_album_id
                 LEFT JOIN library_files f ON f.id = t.file_id
                 LEFT JOIN library_cache c ON c.id = COALESCE(t.cache_id, f.cache_id)
                 WHERE t.id IN ({holes})"
            );
            let mut query = sqlx::query_as::<_, (String, Option<String>)>(sqlx::AssertSqlSafe(sql));
            for id in lot {
                query = query.bind(id);
            }
            let found: std::collections::HashMap<String, Option<String>> = query.fetch_all(pool).await.unwrap_or_default().into_iter().collect();
            for cover in lot.iter().filter_map(|id| found.get(id)?.clone()).filter(|c| !c.is_empty()) {
                if !covers.contains(&cover) {
                    covers.push(cover);
                }
                if covers.len() == limit {
                    return covers;
                }
            }
        }
        covers
    }

    /// Piste, bibliothèque, artiste, album et artiste de l'album de chaque chemin connu.
    pub async fn find_locations<'e, E>(exec: E, paths: &[String]) -> Result<Vec<TrackLocation>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        // Les `?` sont générés, jamais les valeurs : elles restent liées.
        let holes = vec!["?"; paths.len()].join(",");
        let sql = format!(
            "SELECT f.path AS path,
                    t.library_id AS library_id,
                    t.id AS library_track_id,
                    t.artist_id AS artist_id,
                    t.library_album_id AS library_album_id,
                    al.artist_id AS album_artist_id,
                    aa.name AS album_artist_name
             FROM library_tracks t
             JOIN library_files f ON f.id = t.file_id
             LEFT JOIN library_albums al ON al.id = t.library_album_id
             LEFT JOIN artists aa ON aa.id = al.artist_id
             WHERE f.path IN ({holes})"
        );
        let mut query = sqlx::query_as::<_, TrackLocation>(sqlx::AssertSqlSafe(sql));
        for p in paths {
            query = query.bind(p);
        }
        query.fetch_all(exec).await
    }

    pub async fn find_path_by_id<'e, E>(exec: E, track_id: &str) -> Result<Option<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT lf.path FROM library_tracks lt JOIN library_files lf ON lf.id = lt.file_id WHERE lt.id = ?")
            .bind(track_id)
            .fetch_optional(exec)
            .await
    }

    /// Une écoute de plus pour le fichier à ce chemin ; rend le nombre de pistes touchées.
    pub async fn mark_played<'e, E>(exec: E, path: &str) -> Result<u64, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            "UPDATE library_tracks
                SET play_count = play_count + 1,
                    last_played_at = CURRENT_TIMESTAMP,
                    updated_at = CURRENT_TIMESTAMP
              WHERE file_id IN (SELECT id FROM library_files WHERE path = ?)",
        )
        .bind(path)
        .execute(exec)
        .await
        .map(|r| r.rows_affected())
    }

    /// Compteur et dernière écoute du fichier à ce chemin, pour l'affichage en direct.
    pub async fn find_play_stats<'e, E>(exec: E, path: &str) -> Result<Option<PlayStats>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as::<_, PlayStats>(
            "SELECT play_count, last_played_at FROM library_tracks
              WHERE file_id IN (SELECT id FROM library_files WHERE path = ?) LIMIT 1",
        )
        .bind(path)
        .fetch_optional(exec)
        .await
    }

    /// Tags supplémentaires (JSON) de chaque piste de la bibliothèque.
    pub async fn find_tags_json<'e, E>(exec: E, library_id: i64) -> Result<Vec<Option<String>>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT tags FROM library_tracks WHERE library_id = ?").bind(library_id).fetch_all(exec).await
    }

    /// Source de la piste (celle de sa bibliothèque, 0 = cet ordinateur).
    pub async fn source_of<'e, E>(exec: E, track_id: &str) -> Result<Option<i64>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT COALESCE(l.server_id, 0) FROM library_tracks lt JOIN library l ON l.id = lt.library_id WHERE lt.id = ?")
            .bind(track_id)
            .fetch_optional(exec)
            .await
    }

    /// Vue tableau des pistes à ces chemins (ordre libre).
    pub async fn find_views_by_paths<'e, E>(exec: E, paths: &[String]) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        // Un `?` par chemin : les valeurs restent liées.
        let holes = vec!["?"; paths.len()].join(",");
        let sql = format!("{TRACK_VIEW_SELECT}\n{TRACK_VIEW_FROM}\nWHERE lf.path IN ({holes})");
        let mut query = sqlx::query_as::<_, TrackListRow>(sqlx::AssertSqlSafe(sql));
        for p in paths {
            query = query.bind(p);
        }
        query.fetch_all(exec).await
    }

    /// Vue tableau de ces pistes (ordre libre).
    pub async fn find_views_by_ids<'e, E>(exec: E, ids: &[String]) -> Result<Vec<TrackListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let holes = vec!["?"; ids.len()].join(",");
        let sql = format!("{TRACK_VIEW_SELECT}\n{TRACK_VIEW_FROM}\nWHERE lt.id IN ({holes})");
        let mut query = sqlx::query_as::<_, TrackListRow>(sqlx::AssertSqlSafe(sql));
        for id in ids {
            query = query.bind(id);
        }
        query.fetch_all(exec).await
    }

    /// Durée trouvée à la lecture : elle remplace celle d'un scan qui s'était trompé (#132).
    /// Vrai si la base a changé.
    pub async fn correct_duration(pool: &sqlx::SqlitePool, path: &str, seconds: f64) -> Result<bool, sqlx::Error> {
        // Un écart d'une seconde, ou de 1 % : l'estimation d'un fichier sans index, pas une erreur.
        let wrong = "ABS(COALESCE(duration, 0) - ?2) > MAX(1.0, ?2 * 0.01)";
        let mut tx = pool.begin().await?;
        let sql = format!("UPDATE library_cache SET duration = ?2 WHERE path = ?1 AND {wrong}");
        let cached = sqlx::query(sqlx::AssertSqlSafe(sql)).bind(path).bind(seconds).execute(&mut *tx).await?;
        let sql = format!(
            "UPDATE library_tracks SET duration = ?2 WHERE file_id IN (SELECT id FROM library_files WHERE path = ?1) AND {wrong} RETURNING library_album_id"
        );
        let albums: Vec<Option<String>> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).bind(path).bind(seconds).fetch_all(&mut *tx).await?;
        for album in albums.iter().flatten() {
            super::library_album_repository::LibraryAlbumRepository::recount(&mut *tx, album).await?;
        }
        tx.commit().await?;
        Ok(cached.rows_affected() > 0 || !albums.is_empty())
    }
}

#[cfg(test)]
mod reimport_tests {
    use super::*;
    use crate::entity::library::library_track::LibraryTrackCreate;
    use crate::repository::library::library_album_repository::LibraryAlbumRepository;
    use sqlx::sqlite::SqlitePoolOptions;

    fn track(album: &str, title: &str, composer: &str) -> LibraryTrackCreate {
        LibraryTrackCreate {
            library_id: 1, file_id: "f1".into(), cache_id: None, artist_id: None, library_album_id: Some(album.into()),
            title: title.into(), title_normalized: title.to_lowercase(), track_number: Some(1), disc_number: 1,
            tags: Some(serde_json::json!({ "composer": composer }).to_string()),
            duration: Some(100.0), bitrate: None, sample_rate: None, rating: None,
        }
    }

    /// Durée fausse gardée par un scan : la lecture la corrige, album compris, et une seule fois.
    #[tokio::test]
    async fn the_duration_found_while_playing_replaces_a_wrong_one() {
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        for sql in [
            "INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')",
            "INSERT INTO library (id, profil_id, name) VALUES (1, 1, 'L')",
            "INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('ar', 'A', 'a', 'A')",
            "INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized) VALUES ('al', 1, 'ar', 'x', 'x')",
            "INSERT INTO library_files (id, library_id, path, filename) VALUES ('f1', 1, '/m/set.mp3', 'set')",
            "INSERT INTO library_cache (id, path, duration) VALUES (1, '/m/set.mp3', 1)",
        ] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        let wrong = LibraryTrackCreate { duration: Some(1.0), ..track("al", "Set", "") };
        LibraryTrackRepository::insert_library_track(&pool, wrong).await.unwrap();

        assert!(LibraryTrackRepository::correct_duration(&pool, "/m/set.mp3", 10_800.0).await.unwrap());
        let durations: (f64, f64, f64) = sqlx::query_as(
            "SELECT (SELECT duration FROM library_tracks), (SELECT duration FROM library_cache), (SELECT total_duration FROM library_albums)",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(durations, (10_800.0, 10_800.0, 10_800.0));
        assert!(!LibraryTrackRepository::correct_duration(&pool, "/m/set.mp3", 10_850.0).await.unwrap(), "écart d'estimation");
        assert!(!LibraryTrackRepository::correct_duration(&pool, "/m/other.mp3", 60.0).await.unwrap());
    }

    /// Tags réécrits puis relus : la piste suit le fichier, la note et les écoutes restent, l'ancien album vide part.
    #[tokio::test]
    async fn a_reread_track_takes_the_new_tags_and_keeps_user_data() {
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library (id, profil_id, name) VALUES (1, 1, 'L')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('ar', 'A', 'a', 'A')").execute(&pool).await.unwrap();
        for al in ["old", "new"] {
            sqlx::query("INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized) VALUES (?, 1, 'ar', ?, ?)")
                .bind(al).bind(al).bind(al).execute(&pool).await.unwrap();
        }
        sqlx::query("INSERT INTO library_files (id, library_id, path, filename) VALUES ('f1', 1, '/m/a.flac', 'a')").execute(&pool).await.unwrap();

        let first = LibraryTrackRepository::insert_library_track(&pool, track("old", "Prélude", "Serge Rachmaninoff")).await.unwrap();
        sqlx::query("UPDATE library_tracks SET rating = 4, play_count = 7 WHERE id = ?").bind(&first.id).execute(&pool).await.unwrap();

        assert_eq!(LibraryTrackRepository::album_of_file(&pool, 1, "f1").await.unwrap().as_deref(), Some("old"));
        let again = LibraryTrackRepository::insert_library_track(&pool, track("new", "Prélude en ut", "Sergei Rachmaninoff")).await.unwrap();
        LibraryAlbumRepository::delete_if_empty(&pool, "old").await.unwrap();

        assert_eq!(again.id, first.id, "même piste, pas un doublon");
        let (title, composer, album, rating, plays): (String, String, String, Option<f64>, i64) = sqlx::query_as(
            "SELECT title, json_extract(tags, '$.composer'), library_album_id, rating, play_count FROM library_tracks WHERE id = ?",
        )
        .bind(&first.id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!((title.as_str(), composer.as_str(), album.as_str()), ("Prélude en ut", "Sergei Rachmaninoff", "new"));
        assert_eq!((rating, plays), (Some(4.0), 7));
        let albums: Vec<String> = sqlx::query_scalar("SELECT id FROM library_albums ORDER BY id").fetch_all(&pool).await.unwrap();
        assert_eq!(albums, ["new"]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joins(filter: Option<&str>, missing_cover: bool, extra: TrackFilters<'_>) -> String {
        let (filter_clause, cover_clause, _) = filter_clauses(filter, missing_cover, &extra);
        count_joins(&[filter_clause, &cover_clause])
    }

    #[test]
    fn a_count_joins_only_the_tables_its_filters_read() {
        let none = TrackFilters { quality: None, favorites: false, genre: None, ..Default::default() };
        assert_eq!(joins(None, false, none), "");
        let search = joins(Some("nirvana"), false, TrackFilters { quality: None, favorites: false, genre: None, ..Default::default() });
        assert!(search.contains("library_albums la") && search.contains("artists a") && !search.contains("library_cache"));
        let genre = joins(None, false, TrackFilters { quality: None, favorites: false, genre: Some("Rock"), ..Default::default() });
        assert_eq!(genre, "");
        assert!(joins(None, true, TrackFilters { quality: None, favorites: false, genre: None, ..Default::default() }).contains("library_cache lc"));
        assert_eq!(joins(None, false, TrackFilters { quality: None, favorites: true, genre: None, ..Default::default() }), "");
    }

    /// Compilation : l'ordre des pistes ne dépend pas de l'artiste de chacune (#43).
    #[tokio::test]
    async fn a_compilation_keeps_the_disc_order_whatever_its_artists() {
        use sqlx::sqlite::SqlitePoolOptions;
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.expect("base mémoire");
        sqlx::migrate!("./SQL/").run(&pool).await.expect("migrations");
        for sql in [
            "INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')",
            "INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'test')",
            "INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('va', 'Various Artists', 'various artists', 'Various Artists'), ('zz', 'Zappa', 'zappa', 'Zappa'), ('aa', 'Ambrosia', 'ambrosia', 'Ambrosia')",
            "INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized) VALUES ('alb', 1, 'va', 'Arthur', 'arthur')",
        ] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        for (n, artist) in [(1, "zz"), (2, "aa"), (3, "zz")] {
            let file = format!("f{n}");
            sqlx::query("INSERT INTO library_files (id, library_id, path, filename, extension, size, status) VALUES (?, 1, ?, ?, 'flac', 1, 'indexed')")
                .bind(&file).bind(format!("/a/{n}.flac")).bind(format!("{n}.flac")).execute(&pool).await.unwrap();
            sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, artist_id, library_album_id, title, title_normalized, track_number, disc_number) VALUES (?, 1, ?, ?, 'alb', ?, ?, ?, 1)")
                .bind(format!("t{n}")).bind(&file).bind(artist).bind(format!("Piste {n}")).bind(format!("piste {n}")).bind(n).execute(&pool).await.unwrap();
        }
        let tracks = LibraryTrackRepository::find_all_tracks_album_by_library_id(&pool, 1, "alb".into()).await.unwrap();
        let numbers: Vec<_> = tracks.iter().map(|t| t.track_number).collect();
        assert_eq!(numbers, vec![Some(1), Some(2), Some(3)]);
    }

    /// Le lieu d'un morceau donne aussi l'artiste de son album (option du lecteur).
    #[tokio::test]
    async fn a_location_carries_the_album_artist() {
        use sqlx::sqlite::SqlitePoolOptions;
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.expect("base mémoire");
        sqlx::migrate!("./SQL/").run(&pool).await.expect("migrations");
        for sql in [
            "INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')",
            "INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'test')",
            "INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('va', 'Various Artists', 'various artists', 'Various Artists'), ('aa', 'Ambrosia', 'ambrosia', 'Ambrosia')",
            "INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized) VALUES ('alb', 1, 'va', 'Arthur', 'arthur')",
            "INSERT INTO library_files (id, library_id, path, filename, extension, size, status) VALUES ('f1', 1, '/a/1.flac', '1.flac', 'flac', 1, 'indexed')",
            "INSERT INTO library_tracks (id, library_id, file_id, artist_id, library_album_id, title, title_normalized, track_number, disc_number) VALUES ('t1', 1, 'f1', 'aa', 'alb', 'Piste', 'piste', 1, 1)",
        ] {
            sqlx::query(sql).execute(&pool).await.unwrap();
        }
        let places = LibraryTrackRepository::find_locations(&pool, &["/a/1.flac".into(), "/ailleurs.flac".into()]).await.unwrap();
        assert_eq!(places.len(), 1);
        assert_eq!(places[0].artist_id.as_deref(), Some("aa"));
        assert_eq!(places[0].album_artist_id.as_deref(), Some("va"));
        assert_eq!(places[0].album_artist_name.as_deref(), Some("Various Artists"));
    }
}
