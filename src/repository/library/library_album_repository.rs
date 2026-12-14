// repository/album/album_repository.rs

use uuid::Uuid;

use crate::entity::library::library_album::LibraryAlbum;
use crate::entity::library::library_album::{AlbumMergeRow, RemoteAlbumRow};
use crate::entity::library::library_album::LibraryAlbumCreate;
use crate::query::album::album_detail_row::AlbumDetailRow;
use crate::query::album::album_list_row::AlbumListRow;

pub struct LibraryAlbumRepository;

/// L'unicité d'avant la 0.2.5. Plus posée au démarrage depuis la 0.5 : une base migrée
/// ne s'ouvre plus dans une version aussi ancienne, et sur une grande bibliothèque la
/// tentative échouait à chaque lancement (deux albums du même titre chez un artiste).
/// Une base qui la porte encore la garde ; `insert_library_album` sait la contourner.
pub const INDEX_COMPAT_0_2_4: &str =
    "CREATE UNIQUE INDEX IF NOT EXISTS idx_la_compat_0_2_4
     ON library_albums(library_id, artist_id, title_normalized)";

impl LibraryAlbumRepository {

    /// Retire l'index de compatibilité quand il refuse un album légitime : deux
    /// compilations du même titre dans deux dossiers. Le démarrage ne le reposera
    /// pas tant que ces doublons existent.
    pub async fn drop_compat_index(conn: &mut sqlx::SqliteConnection) -> Result<(), sqlx::Error> {
        sqlx::query("DROP INDEX IF EXISTS idx_la_compat_0_2_4").execute(&mut *conn).await?;
        Ok(())
    }

    /// Pose l'album, ou rend celui qui existe déjà.
    ///
    /// Deux unicités cohabitent : la nôtre, `(bibliothèque, title, folder)`,
    /// et celle d'avant la 0.2.5, `(bibliothèque, artist_name, title)`, gardée
    /// pour qu'une version antérieure réinstallée sache encore indexer. La
    /// seconde ne peut être heurtée que par un même artiste ayant deux fois le
    /// même titre dans deux dossiers — un double rip. On réutilise alors sa
    /// fiche, exactement comme le faisait la 0.2.4.
    pub async fn insert_library_album(
        conn: &mut sqlx::SqliteConnection,
        album_data: LibraryAlbumCreate,
    ) -> Result<LibraryAlbum, sqlx::Error>
    {

        let id: String = Uuid::new_v4().to_string();

        // Une année impossible (jour-mois lu comme année, #99) cède la place à celle relue.
        let placed = sqlx::query_as::<_, LibraryAlbum>(
            r#"
            INSERT INTO library_albums (
                id,
                library_id,
                artist_id,
                title,
                title_normalized,
                album_dir,
                year,
                genre,
                cover_url,
                album_type,
                created_at,
                updated_at
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, COALESCE(?, CURRENT_TIMESTAMP), CURRENT_TIMESTAMP)

            ON CONFLICT(library_id, title_normalized, album_dir)
            DO UPDATE SET
                id = library_albums.id,
                -- La date d'ajout vient du serveur pour un fichier distant ; en local elle
                -- reste. Lue deux fois : `excluded` ne dit pas si le serveur en donna une.
                created_at = COALESCE(?, library_albums.created_at),
                year = CASE WHEN library_albums.year > CAST(strftime('%Y', 'now') AS INTEGER) + 1
                            THEN excluded.year ELSE library_albums.year END

            RETURNING *
            "#
        )
        .bind(&id)
        .bind(album_data.library_id)
        .bind(&album_data.artist_id)
        .bind(&album_data.title)
        .bind(&album_data.title_normalized)
        .bind(&album_data.album_dir)
        .bind(album_data.year)
        .bind(&album_data.genre)
        .bind(&album_data.cover_url)
        .bind(album_data.album_type.as_deref().unwrap_or("album"))
        // La date d'ajout, deux fois : une pour `VALUES`, une pour le conflit (voir plus haut).
        .bind(album_data.created_at.as_deref())
        .bind(album_data.created_at.as_deref())
        .fetch_one(&mut *conn)
        .await;

        match placed {
            Ok(album) => Ok(album),
            Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                sqlx::query_as::<_, LibraryAlbum>(
                    "SELECT * FROM library_albums
                     WHERE library_id = ? AND artist_id = ? AND title_normalized = ?",
                )
                .bind(album_data.library_id)
                .bind(&album_data.artist_id)
                .bind(&album_data.title_normalized)
                .fetch_one(&mut *conn)
                .await
            }
            Err(e) => Err(e),
        }
    }

    /// La date d'ajout d'un album : celle de son morceau le plus récent.
    ///
    /// Chaque piste d'un fichier distant porte la date que donne le serveur ; l'album
    /// prend la plus récente d'entre elles, celle qui le fait apparaître dans
    /// « Ajouté récemment ». Les albums sans piste, et ceux déjà justes, ne bougent pas.
    pub async fn recompute_added_dates<'e, E>(exec: E, library_id: i64) -> Result<u64, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        let result = sqlx::query(
            "UPDATE library_albums
             SET created_at = (SELECT MAX(lt.created_at) FROM library_tracks lt
                               WHERE lt.library_album_id = library_albums.id)
             WHERE library_id = ?
               AND EXISTS (SELECT 1 FROM library_tracks lt WHERE lt.library_album_id = library_albums.id)
               AND created_at IS NOT (SELECT MAX(lt.created_at) FROM library_tracks lt
                                      WHERE lt.library_album_id = library_albums.id)",
        )
        .bind(library_id)
        .execute(exec)
        .await?;
        Ok(result.rows_affected())
    }

    pub async fn update_library_album_cover<'e, E>(
            exec: E,
            new_path_str: &str,
            old_path_str: &str,
        ) -> Result<(), sqlx::Error>
        where
            E: sqlx::Executor<'e, Database = sqlx::Sqlite>
        {

        sqlx::query("UPDATE library_albums SET cover_url = ? WHERE cover_url = ?")
            .bind(new_path_str)
            .bind(old_path_str)
            .execute(exec)
            .await?;

            Ok(())
    }

    pub async fn update_cover_url_by_id<'e, E>(
        exec: E,
        album_id: &str,
        cover_url: &str,
    ) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query("UPDATE library_albums SET cover_url = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(cover_url)
            .bind(album_id)
            .execute(exec)
            .await?;
        Ok(())
    }

    pub async fn find_albums_without_cover<'e, E>(
        exec: E,
        library_id: i64,
    ) -> Result<Vec<LibraryAlbum>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, LibraryAlbum>(
            "SELECT * FROM library_albums WHERE library_id = ? AND (cover_url IS NULL OR cover_url = '') ORDER BY title"
        )
        .bind(library_id)
        .fetch_all(exec)
        .await
    }

    /// Le niveau de qualité d'un morceau : 6 DSD, 5 Hi-Res, 4 sans perte, 3 avec perte
    /// à 224 kbit/s ou plus, 2 en dessous, NULL quand rien ne permet de le dire.
    /// 224 plutôt que 256 : un MP3 V0 (VBR, 220 à 260 kbit/s) reste en haute qualité.
    pub(crate) const TRACK_QUALITY_RANK: &str = "(CASE
                WHEN lc.bits_per_sample = 1 OR UPPER(lc.audio_format) IN ('DSF', 'DFF') THEN 6
                WHEN UPPER(lc.audio_format) IN ('FLAC', 'ALAC', 'WAV', 'AIFF', 'AIF', 'APE', 'WV', 'WAVPACK', 'TTA')
                     AND (lc.bits_per_sample > 16 OR COALESCE(lt.sample_rate, lc.sample_rate) > 48000) THEN 5
                WHEN UPPER(lc.audio_format) IN ('FLAC', 'ALAC', 'WAV', 'AIFF', 'AIF', 'APE', 'WV', 'WAVPACK', 'TTA') THEN 4
                WHEN COALESCE(NULLIF(lc.bitrate, 0), lt.bitrate, 0) >= 224 THEN 3
                WHEN COALESCE(NULLIF(lc.bitrate, 0), lt.bitrate, 0) > 0 THEN 2
            END)";

    /// Niveau, bits et fréquence d'un morceau DSD ou Hi-Res, en un nombre : le minimum de
    /// l'album donne bits et fréquence d'un même morceau, pris au niveau le plus faible.
    const TRACK_RESOLUTION: &str = "(CASE WHEN lc.bits_per_sample > 0 AND COALESCE(lt.sample_rate, lc.sample_rate) > 0 THEN
                {rank} * 100000000000 + lc.bits_per_sample * 100000000 + COALESCE(lt.sample_rate, lc.sample_rate) END)";

    pub async fn find_all_albums_by_library_id<'e, E>(
        exec: E,
        library_id: i64,
        missing_cover: Option<bool>,
    ) -> Result<Vec<AlbumListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let where_query = if missing_cover.unwrap_or(false) {
            " AND (la.cover_url IS NULL OR la.cover_url = '')"
        } else {
            ""
        };

        let query_sql = format!(r#"
            SELECT
                -- =========================
                -- Identité Album
                -- =========================
                la.id,
                la.library_id,
                la.title,
                la.title_normalized,
                la.album_type,
                la.musicbrainz_id,
                la.artist_id,
                a.name                         AS artist,
                la.year,
                la.genre,
                la.cover_url,
                COUNT(lt.id)                   AS total_tracks,
                COALESCE(SUM(lt.duration), 0.0)  AS total_duration,
                la.notes,
                MAX(lc.bits_per_sample)                        AS max_bits,
                MAX(COALESCE(lt.sample_rate, lc.sample_rate))  AS max_sample_rate,

                -- =========================
                -- Qualité (onglet Qualité)
                -- =========================
                MIN({rank})                                    AS quality_min,
                MAX({rank})                                    AS quality_max,
                MIN({resolution}) % 100000000000 / 100000000   AS min_bits,
                MIN({resolution}) % 100000000                  AS min_sample_rate,
                AVG(CASE WHEN {rank} IN (2, 3) THEN COALESCE(NULLIF(lc.bitrate, 0), lt.bitrate) END) AS lossy_bitrate,
                GROUP_CONCAT(DISTINCT UPPER(lc.audio_format))  AS formats,

                -- =========================
                -- Timestamps
                -- =========================
                la.created_at,
                la.updated_at

            FROM library_albums la
            LEFT JOIN artists a ON a.id = la.artist_id
            LEFT JOIN library_tracks lt ON lt.library_album_id = la.id
            LEFT JOIN library_cache lc ON lc.id = lt.cache_id
            WHERE la.library_id = ? {where_query}
            GROUP BY la.id
            ORDER BY la.title_normalized ASC
            "#, rank = Self::TRACK_QUALITY_RANK, resolution = Self::TRACK_RESOLUTION.replace("{rank}", Self::TRACK_QUALITY_RANK));


        let albums: Vec<AlbumListRow> = sqlx::query_as::<_, AlbumListRow>(sqlx::AssertSqlSafe(query_sql))
        .bind(library_id)
        .fetch_all(exec)
        .await?;

        Ok(albums)
    }

    /// Les albums d'un artiste. `participations` y ajoute ceux où il n'a que
    /// des pistes — compilations, bandes originales, featurings — sans quoi un
    /// invité affiche zéro album alors que ses morceaux sont bien rangés.
    pub async fn find_albums_by_artist_id<'e, E>(
        exec: E,
        library_id: i64,
        artist_id: &str,
        participations: bool,
    ) -> Result<Vec<AlbumListRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        // Les deux branches d'union ne filtrent pas sur `library_id` : le
        // planificateur préférait alors son index, mille fois moins sélectif
        // que celui sur l'artiste (8,3 ms contre 0,08 ms). La bibliothèque est
        // retenue en sortie, ce qui donne le même résultat.
        sqlx::query_as::<_, AlbumListRow>(
            r#"
            WITH ses_albums(id) AS (
                SELECT id FROM library_albums
                    WHERE library_id = ?1 AND artist_id = ?2
                UNION
                SELECT t.library_album_id FROM library_tracks t
                    WHERE t.artist_id = ?2 AND t.library_album_id IS NOT NULL AND ?3
                UNION
                SELECT t.library_album_id FROM library_track_artists ta
                    JOIN library_tracks t ON t.id = ta.library_track_id
                    WHERE ta.artist_id = ?2 AND t.library_album_id IS NOT NULL AND ?3
            )
            SELECT
                la.id,
                la.library_id,
                la.title,
                la.title_normalized,
                la.album_type,
                la.musicbrainz_id,
                la.artist_id,
                a.name                         AS artist,
                la.year,
                la.genre,
                la.cover_url,
                COUNT(lt.id)                   AS total_tracks,
                COALESCE(SUM(lt.duration), 0.0)  AS total_duration,
                la.notes,
                (la.artist_id IS NOT ?2)       AS participation,
                la.created_at,
                la.updated_at
            FROM library_albums la
            JOIN ses_albums s ON s.id = la.id
            LEFT JOIN artists a ON a.id = la.artist_id
            LEFT JOIN library_tracks lt ON lt.library_album_id = la.id
            WHERE la.library_id = ?1
            GROUP BY la.id
            ORDER BY participation ASC, la.year DESC, la.title_normalized ASC
            "#
        )
        .bind(library_id)
        .bind(artist_id)
        .bind(participations)
        .fetch_all(exec)
        .await
    }

    pub async fn find_album_by_id<'e, E>(
        exec: E,
        library_album_id: String,
    ) -> Result<AlbumDetailRow, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let album: AlbumDetailRow = sqlx::query_as::<_, AlbumDetailRow>(
            r#"
            SELECT
                la.id,
                la.library_id,
                la.title,
                la.title_normalized,
                la.album_type,
                la.musicbrainz_id,

                la.artist_id,
                a.name AS artist,

                la.year,
                la.genre,
                la.notes,

                la.cover_url,

                -- fallback éventuel depuis cache
                MAX(lc.thumbnail_path) AS thumbnail_path,
                -- =========================
                COUNT(lt.id) AS total_tracks,
                COALESCE(SUM(lt.duration), 0) AS total_duration,
                la.created_at,
                la.updated_at

            FROM library_albums la
            LEFT JOIN artists a ON a.id = la.artist_id
            LEFT JOIN library_tracks lt ON lt.library_album_id = la.id
            LEFT JOIN library_cache lc ON lc.id = lt.cache_id

            WHERE la.id = ?

            GROUP BY la.id
            "#
        )
        .bind(library_album_id)
        .fetch_one(exec)
        .await?;

        Ok(album)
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
                la.id AS id,
                'album' AS result_type,
                la.title AS title,
                a.name AS subtitle,
                la.cover_url AS thumbnail_path,
                NULL AS path,
                la.library_id AS library_id
            FROM library_albums la
            LEFT JOIN artists a ON la.artist_id = a.id
            WHERE LOWER(la.title) LIKE ?1
              AND la.library_id IN (SELECT id FROM library WHERE profil_id = ?4)
              AND (CASE WHEN ?3 IS NULL THEN la.library_id IN (SELECT id FROM library WHERE server_id IS NULL OR server_id IN (SELECT id FROM media_servers WHERE enabled = 1)) ELSE la.library_id IN (SELECT id FROM library WHERE COALESCE(server_id, 0) = ?3) END)
            -- Nom exact, puis qui commence par la recherche, puis un mot qui commence
            -- par elle, puis qui la contient.
            ORDER BY CASE
                    WHEN LOWER(la.title) LIKE ?5 THEN 0
                    WHEN LOWER(la.title) LIKE ?6 THEN 1
                    WHEN LOWER(la.title) LIKE ?7 THEN 2
                    ELSE 3
                END,
                LENGTH(la.title), la.title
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









    /// Retire cet album s'il n'a plus aucune piste (ses morceaux ont changé d'album dans leurs tags).
    pub async fn delete_if_empty<'e, E>(exec: E, album_id: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("DELETE FROM library_albums WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM library_tracks WHERE library_album_id = ?1)")
            .bind(album_id)
            .execute(exec)
            .await
            .map(|_| ())
    }

    /// Albums de la bibliothèque qui n'ont plus aucune piste.
    pub async fn delete_empty<'e, E>(exec: E, library_id: i64) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            "DELETE FROM library_albums WHERE library_id = ?1
               AND id NOT IN (SELECT library_album_id FROM library_tracks WHERE library_id = ?1 AND library_album_id IS NOT NULL)",
        )
        .bind(library_id)
        .execute(exec)
        .await
        .map(|_| ())
    }
    /// Albums sans `album_dir`, une ligne par piste (album vide : une ligne sans piste).
    pub async fn find_without_dir<'e, E>(exec: E) -> Result<Vec<AlbumMergeRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            r#"
            SELECT b.id               AS album_id,
                   b.library_id       AS library_id,
                   b.title_normalized AS title_normalized,
                   b.artist_id        AS artist_id,
                   b.cover_url        AS cover_url,
                   f.path             AS path,
                   t.artist_id        AS track_artist,
                   lc.album_artist    AS tag_album
            FROM library_albums b
            LEFT JOIN library_tracks t ON t.library_album_id = b.id
            LEFT JOIN library_files f ON f.id = t.file_id
            LEFT JOIN library_cache lc ON lc.id = t.cache_id
            WHERE b.album_dir IS NULL
            "#,
        )
        .fetch_all(exec)
        .await
    }

    /// Albums distants de la bibliothèque, une ligne par piste.
    pub async fn find_remote_with_tracks<'e, E>(exec: E, library_id: i64) -> Result<Vec<RemoteAlbumRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            "SELECT b.id AS album_id, b.title_normalized, b.year, b.cover_url,
                    t.disc_number AS disc, t.track_number AS track, lc.album_artist AS tag_album
             FROM library_albums b
             JOIN library_tracks t ON t.library_album_id = b.id
             LEFT JOIN library_cache lc ON lc.id = t.cache_id
             WHERE b.library_id = ? AND b.album_dir LIKE ? || '%'",
        )
        .bind(library_id)
        .bind(crate::core::remote::SCHEME)
        .fetch_all(exec)
        .await
    }

    pub async fn set_artist<'e, E>(exec: E, album_id: &str, artist_id: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_albums SET artist_id = ? WHERE id = ?")
            .bind(artist_id)
            .bind(album_id)
            .execute(exec)
            .await
            .map(|_| ())
    }

    /// `album` ou `compilation`.
    pub async fn set_album_type<'e, E>(exec: E, album_id: &str, album_type: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_albums SET album_type = ? WHERE id = ?")
            .bind(album_type)
            .bind(album_id)
            .execute(exec)
            .await
            .map(|_| ())
    }

    pub async fn set_album_dir<'e, E>(exec: E, album_id: &str, album_dir: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_albums SET album_dir = ? WHERE id = ?")
            .bind(album_dir)
            .bind(album_id)
            .execute(exec)
            .await
            .map(|_| ())
    }

    pub async fn delete_by_id<'e, E>(exec: E, album_id: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("DELETE FROM library_albums WHERE id = ?").bind(album_id).execute(exec).await.map(|_| ())
    }

    /// Pistes et durée de l'album, recomptées (les déclencheurs ne suivent pas les pistes déplacées).
    pub async fn recount<'e, E>(exec: E, album_id: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            "UPDATE library_albums SET
               total_tracks = (SELECT COUNT(*) FROM library_tracks WHERE library_album_id = ?1),
               total_duration = (SELECT COALESCE(SUM(duration), 0) FROM library_tracks WHERE library_album_id = ?1)
             WHERE id = ?1",
        )
        .bind(album_id)
        .execute(exec)
        .await
        .map(|_| ())
    }

    /// Albums distants de la bibliothèque restés sans piste.
    pub async fn delete_empty_remote<'e, E>(exec: E, library_id: i64) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            "DELETE FROM library_albums WHERE library_id = ? AND album_dir LIKE ? || '%'
               AND NOT EXISTS (SELECT 1 FROM library_tracks t WHERE t.library_album_id = library_albums.id)",
        )
        .bind(library_id)
        .bind(crate::core::remote::SCHEME)
        .execute(exec)
        .await
        .map(|_| ())
    }

    /// Artiste propriétaire et type (`album` ou `compilation`), en une seule écriture.
    pub async fn set_owner<'e, E>(exec: E, album_id: &str, artist_id: &str, album_type: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_albums SET artist_id = ?, album_type = ? WHERE id = ?")
            .bind(artist_id)
            .bind(album_type)
            .bind(album_id)
            .execute(exec)
            .await
            .map(|_| ())
    }

    /// Albums sans tag « artiste de l'album » dont toutes les pistes ont le même artiste
    /// principal, mais rangés sous un autre : (album, artiste de ses pistes). Seuls les albums
    /// dont une piste a un autre artiste que l'album sont regroupés : les autres ne peuvent
    /// pas changer de main, et les grouper tous prenait des secondes sur une grande bibliothèque.
    pub async fn owners_to_restore<'e, E>(exec: E, library_id: i64) -> Result<Vec<(String, String)>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            r#"
            SELECT la.id, MIN(lt.artist_id)
            FROM library_albums la
            JOIN library_tracks lt ON lt.library_album_id = la.id
            LEFT JOIN library_cache lc ON lc.id = lt.cache_id
            WHERE la.id IN (
                SELECT other.library_album_id
                FROM library_tracks other
                JOIN library_albums owner ON owner.id = other.library_album_id
                WHERE other.library_id = ?1 AND other.artist_id IS NOT NULL AND other.artist_id <> owner.artist_id
            )
              AND la.library_id = ?1 AND lt.artist_id IS NOT NULL
            GROUP BY la.id
            HAVING COUNT(DISTINCT lt.artist_id) = 1
               AND MIN(lt.artist_id) <> la.artist_id
               AND COUNT(NULLIF(TRIM(COALESCE(lc.album_artist, '')), '')) = 0
            "#,
        )
        .bind(library_id)
        .fetch_all(exec)
        .await
    }

    /// Chemins des fichiers de l'album.
    pub async fn track_paths<'e, E>(exec: E, album_id: &str) -> Result<Vec<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar(
            "SELECT lf.path FROM library_tracks lt JOIN library_files lf ON lf.id = lt.file_id WHERE lt.library_album_id = ?",
        )
        .bind(album_id)
        .fetch_all(exec)
        .await
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};

    async fn base() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("base mémoire");
        sqlx::migrate!("./SQL/").run(&pool).await.expect("migrations");
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle')")
            .execute(&pool).await.expect("profil");
        sqlx::query("INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'test')")
            .execute(&pool).await.expect("bibliothèque");
        pool
    }

    async fn insert_artist(pool: &SqlitePool, id: &str, name: &str) {
        sqlx::query("INSERT INTO artists (id, name, name_normalized, sort_name) VALUES (?, ?, ?, ?)")
            .bind(id).bind(name).bind(name.to_lowercase()).bind(name)
            .execute(pool).await.expect("artiste");
    }

    async fn insert_album(pool: &SqlitePool, id: &str, title: &str, owner: &str) {
        sqlx::query("INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized, year) VALUES (?, 1, ?, ?, ?, 2000)")
            .bind(id).bind(owner).bind(title).bind(title.to_lowercase())
            .execute(pool).await.expect("album");
    }

    /// Une piste rangée dans un album, avec son artiste principal.
    async fn insert_track(pool: &SqlitePool, id: &str, album: &str, artist_name: &str) {
        sqlx::query("INSERT INTO library_files (id, library_id, path, filename, extension, size, status) VALUES (?, 1, ?, 'f', 'flac', 1, 'indexed')")
            .bind(format!("f-{id}")).bind(format!("/{id}.flac"))
            .execute(pool).await.expect("fichier");
        sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, library_album_id, artist_id, title, title_normalized) VALUES (?, 1, ?, ?, ?, 'T', 't')")
            .bind(id).bind(format!("f-{id}")).bind(album).bind(artist_name)
            .execute(pool).await.expect("piste");
    }

    async fn list_albums(pool: &SqlitePool, artist_name: &str, participations: bool) -> Vec<(String, bool)> {
        LibraryAlbumRepository::find_albums_by_artist_id(pool, 1, artist_name, participations)
            .await.expect("requête")
            .into_iter().map(|a| (a.title, a.participation)).collect()
    }

    #[tokio::test]
    async fn a_guest_on_a_compilation_sees_the_album() {
        let pool = base().await;
        insert_artist(&pool, "va", "Various Artists").await;
        insert_artist(&pool, "pj", "PJ Harvey").await;
        insert_album(&pool, "alb", "Peaky Blinders OST", "va").await;
        insert_track(&pool, "t1", "alb", "pj").await;

        assert_eq!(list_albums(&pool, "pj", false).await, vec![]);
        assert_eq!(list_albums(&pool, "pj", true).await,
                   vec![("Peaky Blinders OST".into(), true)]);
    }

    #[tokio::test]
    async fn own_albums_come_before_guest_appearances() {
        let pool = base().await;
        insert_artist(&pool, "va", "Various Artists").await;
        insert_artist(&pool, "dp", "Daft Punk").await;
        insert_album(&pool, "a1", "Discovery", "dp").await;
        insert_album(&pool, "a2", "NRJ Hits", "va").await;
        insert_track(&pool, "t1", "a1", "dp").await;
        insert_track(&pool, "t2", "a2", "dp").await;

        assert_eq!(list_albums(&pool, "dp", true).await,
                   vec![("Discovery".into(), false), ("NRJ Hits".into(), true)]);
    }

    #[tokio::test]
    async fn a_multi_artist_link_is_enough() {
        let pool = base().await;
        insert_artist(&pool, "jb", "Jacques Brel").await;
        insert_artist(&pool, "fr", "François Rauber").await;
        insert_album(&pool, "alb", "Ces gens-là", "jb").await;
        insert_track(&pool, "t1", "alb", "jb").await;
        sqlx::query("INSERT INTO library_track_artists (id, library_id, library_track_id, artist_id) VALUES ('l1', 1, 't1', 'fr')")
            .execute(&pool).await.expect("liaison");

        // Il n'a aucune piste à son nom : seule la liaison le rattache.
        assert_eq!(list_albums(&pool, "fr", true).await,
                   vec![("Ces gens-là".into(), true)]);
    }

    #[tokio::test]
    async fn an_album_appears_only_once() {
        let pool = base().await;
        insert_artist(&pool, "dp", "Daft Punk").await;
        insert_album(&pool, "alb", "Homework", "dp").await;
        insert_track(&pool, "t1", "alb", "dp").await;
        insert_track(&pool, "t2", "alb", "dp").await;
        sqlx::query("INSERT INTO library_track_artists (id, library_id, library_track_id, artist_id) VALUES ('l1', 1, 't1', 'dp')")
            .execute(&pool).await.expect("liaison");

        let albums = list_albums(&pool, "dp", true).await;
        assert_eq!(albums, vec![("Homework".into(), false)]);
    }

    #[tokio::test]
    async fn the_neighbouring_library_is_ignored() {
        let pool = base().await;
        sqlx::query("INSERT INTO library (id, profil_id, name) VALUES (2, 1, 'autre')")
            .execute(&pool).await.expect("2e bibliothèque");
        insert_artist(&pool, "dp", "Daft Punk").await;
        insert_album(&pool, "alb", "Homework", "dp").await;
        sqlx::query("INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized) VALUES ('ailleurs', 2, 'dp', 'Ailleurs', 'ailleurs')")
            .execute(&pool).await.expect("album voisin");
        sqlx::query("INSERT INTO library_files (id, library_id, path, filename, extension, size, status) VALUES ('f2', 2, '/x.flac', 'f', 'flac', 1, 'indexed')")
            .execute(&pool).await.expect("fichier voisin");
        sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, library_album_id, artist_id, title, title_normalized) VALUES ('t2', 2, 'f2', 'ailleurs', 'dp', 'T', 't')")
            .execute(&pool).await.expect("piste voisine");
        insert_track(&pool, "t1", "alb", "dp").await;

        assert_eq!(list_albums(&pool, "dp", true).await, vec![("Homework".into(), false)]);
    }

    /// Pose l'unicité d'avant la 0.2.5, exactement comme le démarrage.
    async fn insert_compat_index(pool: &SqlitePool) {
        sqlx::query(INDEX_COMPAT_0_2_4).execute(pool).await.expect("index de compatibilité");
    }

    #[tokio::test]
    async fn an_older_version_can_still_index() {
        let pool = base().await;
        insert_artist(&pool, "dp", "Daft Punk").await;
        insert_album(&pool, "alb", "Homework", "dp").await;
        insert_compat_index(&pool).await;

        // La requête textuelle de la 0.2.4, mot pour mot.
        let r = sqlx::query(
            "INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized)
             VALUES ('neuf', 1, 'dp', 'Homework', 'homework')
             ON CONFLICT(library_id, artist_id, title_normalized)
             DO UPDATE SET id = library_albums.id",
        )
        .execute(&pool)
        .await;

        assert!(r.is_ok(), "la 0.2.4 ne saurait plus indexer : {:?}", r.err());
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM library_albums")
            .fetch_one(&pool).await.unwrap();
        assert_eq!(n, 1, "elle aurait dû retrouver la fiche, pas en créer une");
    }

    #[tokio::test]
    async fn a_double_rip_reuses_the_record_instead_of_failing() {
        let pool = base().await;
        insert_artist(&pool, "ff", "Foo Fighters").await;
        insert_compat_index(&pool).await;

        let create = |folder: &'static str| LibraryAlbumCreate {
            library_id: 1,
            artist_id: "ff".into(),
            album_dir: folder.into(),
            title: "Echoes".into(),
            title_normalized: "echoes".into(),
            year: None, genre: None, cover_url: None, album_type: None, created_at: None,
        };

        let mut conn = pool.acquire().await.unwrap();
        let un = LibraryAlbumRepository::insert_library_album(&mut conn, create(r"S:\M\Echoes"))
            .await.expect("premier dossier");
        // Même artiste, même titre, autre dossier : l'unicité d'avant s'y oppose.
        let two = LibraryAlbumRepository::insert_library_album(&mut conn, create(r"S:\M\Echoes - Copie"))
            .await.expect("le double rip ne doit pas faire échouer l'indexation");

        assert_eq!(un.id, two.id, "les deux dossiers doivent partager la fiche");

        drop(conn); // la base d'essai n'ouvre qu'une connexion
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM library_albums")
            .fetch_one(&pool).await.unwrap();
        assert_eq!(n, 1);
    }

    #[tokio::test]
    async fn two_artists_under_one_roof_stay_one_album() {
        let pool = base().await;
        insert_artist(&pool, "a1", "Ava Max").await;
        insert_artist(&pool, "a2", "Soprano").await;
        insert_compat_index(&pool).await;

        let create = |artist_name: &'static str| LibraryAlbumCreate {
            library_id: 1,
            artist_id: artist_name.into(),
            album_dir: r"S:\M\NRJ Hits".into(),
            title: "NRJ Hits".into(),
            title_normalized: "nrj hits".into(),
            year: None, genre: None, cover_url: None, album_type: None, created_at: None,
        };

        let mut conn = pool.acquire().await.unwrap();
        let un = LibraryAlbumRepository::insert_library_album(&mut conn, create("a1"))
            .await.expect("premier artiste");
        let two = LibraryAlbumRepository::insert_library_album(&mut conn, create("a2"))
            .await.expect("second artiste");

        assert_eq!(un.id, two.id, "un dossier, un album — c'est tout l'objet de la 0.2.5");
    }

    /// L'album prend la date de son morceau le plus récent : c'est elle qui le fait
    /// apparaître dans « Ajouté récemment », pas l'heure de la dernière synchro.
    #[tokio::test]
    async fn an_album_takes_the_newest_date_of_its_tracks() {
        let pool = base().await;
        insert_artist(&pool, "dp", "Daft Punk").await;
        insert_album(&pool, "alb", "Homework", "dp").await;
        insert_track(&pool, "t1", "alb", "dp").await;
        insert_track(&pool, "t2", "alb", "dp").await;
        sqlx::query("UPDATE library_tracks SET created_at = '2024-05-01 10:00:00' WHERE id = 't1'")
            .execute(&pool).await.unwrap();
        sqlx::query("UPDATE library_tracks SET created_at = '2026-12-13 08:30:00' WHERE id = 't2'")
            .execute(&pool).await.unwrap();

        assert_eq!(LibraryAlbumRepository::recompute_added_dates(&pool, 1).await.unwrap(), 1);
        let at: String = sqlx::query_scalar("SELECT created_at FROM library_albums WHERE id = 'alb'")
            .fetch_one(&pool).await.unwrap();
        assert_eq!(at, "2026-12-13 08:30:00");

        // Déjà juste : rien n'est réécrit.
        assert_eq!(LibraryAlbumRepository::recompute_added_dates(&pool, 1).await.unwrap(), 0);
    }

    /// Une date de serveur s'écrit ; une réécriture locale, qui n'en a pas, ne la bouge pas.
    #[tokio::test]
    async fn the_added_date_of_an_album_follows_the_server() {
        let pool = base().await;
        insert_artist(&pool, "dp", "Daft Punk").await;
        let create = |at: Option<&str>| LibraryAlbumCreate {
            library_id: 1,
            artist_id: "dp".into(),
            album_dir: r"S:\M\Homework".into(),
            title: "Homework".into(),
            title_normalized: "homework".into(),
            year: None, genre: None, cover_url: None, album_type: None,
            created_at: at.map(str::to_string),
        };
        let added = |at: chrono::DateTime<chrono::Utc>| at.format("%Y-%m-%d %H:%M:%S").to_string();

        let mut conn = pool.acquire().await.unwrap();
        let first = LibraryAlbumRepository::insert_library_album(&mut conn, create(Some("2024-05-01 10:00:00")))
            .await.expect("album daté");
        assert_eq!(added(first.created_at), "2024-05-01 10:00:00");

        let local = LibraryAlbumRepository::insert_library_album(&mut conn, create(None))
            .await.expect("réécriture locale");
        assert_eq!(added(local.created_at), "2024-05-01 10:00:00");
    }
}
