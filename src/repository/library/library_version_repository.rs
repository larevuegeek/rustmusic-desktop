use crate::query::track::version_row::VersionRow;

/// Les albums présents en plusieurs qualités.
pub struct LibraryVersionRepository;

impl LibraryVersionRepository {
    /// Les fichiers des albums de même titre et même artiste qui ont au moins deux sons.
    pub async fn find_rows<'e, E>(exec: E, library_id: i64) -> Result<Vec<VersionRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as::<_, VersionRow>(
            "WITH files AS MATERIALIZED (
                 SELECT lt.id, lf.path, COALESCE(lt.title, '') AS title, la.id AS album_id, la.title_normalized,
                        COALESCE(la.artist_id, '') AS artist_id, COALESCE(la.album_dir, '') AS album_dir,
                        la.version_sound, lt.version_pick,
                        COALESCE(lt.disc_number, lc.disc_number, 1) AS disc_number,
                        COALESCE(lt.track_number, lc.track_number) AS track_number,
                        COALESCE(lt.duration, lc.duration, 0.0) AS duration,
                        COALESCE(lc.file_size, lf.size, 0) AS size,
                        UPPER(COALESCE(lc.audio_format, '')) AS audio_format,
                        COALESCE(lc.bits_per_sample, 0) AS bits_per_sample,
                        COALESCE(lt.sample_rate, lc.sample_rate, 0) AS sample_rate,
                        COALESCE(NULLIF(lc.bitrate, 0), lt.bitrate, 0) AS bitrate
                   FROM library_tracks lt
                   JOIN library_files lf ON lf.id = lt.file_id
                   JOIN library_albums la ON la.id = lt.library_album_id
                   LEFT JOIN library_cache lc ON lc.id = lt.cache_id
                  WHERE lt.library_id = ?
             ), families AS (
                 SELECT title_normalized, artist_id FROM files
                  GROUP BY title_normalized, artist_id
                 HAVING COUNT(DISTINCT audio_format || '|' || bits_per_sample || '|' || sample_rate) > 1
             )
             SELECT files.* FROM files JOIN families USING (title_normalized, artist_id)
              ORDER BY files.album_id, files.disc_number, files.track_number, files.path",
        )
        .bind(library_id)
        .fetch_all(exec)
        .await
    }

    pub async fn set_album_sound<'e, E>(exec: E, albums: &[String], sound: Option<&str>) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_albums SET version_sound = ? WHERE id IN (SELECT value FROM json_each(?))")
            .bind(sound)
            .bind(serde_json::json!(albums).to_string())
            .execute(exec)
            .await
            .map(|_| ())
    }

    pub async fn clear_picks<'e, E>(exec: E, albums: &[String]) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_tracks SET version_pick = 0 WHERE version_pick = 1 AND library_album_id IN (SELECT value FROM json_each(?))")
            .bind(serde_json::json!(albums).to_string())
            .execute(exec)
            .await
            .map(|_| ())
    }

    pub async fn set_pick<'e, E>(exec: E, tracks: &[String], picked: Option<&str>) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_tracks SET version_pick = COALESCE(id = ?, 0) WHERE id IN (SELECT value FROM json_each(?))")
            .bind(picked)
            .bind(serde_json::json!(tracks).to_string())
            .execute(exec)
            .await
            .map(|_| ())
    }
}
