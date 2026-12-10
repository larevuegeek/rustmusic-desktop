use crate::entity::search::recent_search::RecentSearch;

pub struct SearchRecentRepository;

/// Éléments gardés par profil et par source ; l'affichage en montre moins.
pub const KEPT: i64 = 10;

/// Les bibliothèques du profil (`?1`).
const OWNED: &str = "SELECT id FROM library WHERE profil_id = ?1";

impl SearchRecentRepository {
    /// Les plus récents d'abord. Un élément disparu de la bibliothèque est sauté.
    pub async fn list<'e, E>(exec: E, profile_id: i64, source: i64) -> Result<Vec<RecentSearch>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        let sql = format!(
            r#"
            SELECT * FROM (
                SELECT r.id AS rid, r.kind, r.item, t.title AS title,
                       COALESCE(lc.thumbnail_path, r.cover) AS cover, f.path AS path,
                       a.id AS artist_id, COALESCE(a.name, lc.artist) AS artist,
                       al.id AS album_id, COALESCE(al.title, lc.album) AS album,
                       COALESCE(CAST(al.year AS TEXT), lc.year) AS year
                FROM search_recent r
                JOIN library_tracks t ON t.id = r.item AND t.library_id IN ({OWNED})
                LEFT JOIN library_cache lc ON lc.id = t.cache_id
                LEFT JOIN library_files f ON f.id = t.file_id
                LEFT JOIN artists a ON a.id = t.artist_id
                LEFT JOIN library_albums al ON al.id = t.library_album_id
                WHERE r.profil_id = ?1 AND r.source_id = ?2 AND r.kind = 'track'
                UNION ALL
                SELECT r.id, r.kind, r.item, al.title, COALESCE(al.cover_url, r.cover), NULL,
                       a.id, a.name, NULL, NULL,
                       COALESCE(CAST(al.year AS TEXT), (SELECT lc.year FROM library_tracks t
                           JOIN library_cache lc ON lc.id = t.cache_id
                           WHERE t.library_album_id = al.id AND lc.year IS NOT NULL LIMIT 1))
                FROM search_recent r
                JOIN library_albums al ON al.id = r.item AND al.library_id IN ({OWNED})
                LEFT JOIN artists a ON a.id = al.artist_id
                WHERE r.profil_id = ?1 AND r.source_id = ?2 AND r.kind = 'album'
                UNION ALL
                SELECT r.id, r.kind, r.item, a.name, COALESCE(a.image_url, r.cover), NULL,
                       NULL, NULL, NULL, NULL, NULL
                FROM search_recent r
                JOIN artists a ON a.id = r.item
                WHERE r.profil_id = ?1 AND r.source_id = ?2 AND r.kind = 'artist'
                  AND EXISTS (SELECT 1 FROM library_artists la WHERE la.artist_id = a.id AND la.library_id IN ({OWNED}))
                UNION ALL
                SELECT r.id, r.kind, r.item, r.item, r.cover, NULL, NULL, NULL, NULL, NULL, NULL
                FROM search_recent r
                WHERE r.profil_id = ?1 AND r.source_id = ?2 AND r.kind = 'composer'
            )
            ORDER BY rid DESC
            LIMIT ?3
            "#
        );
        sqlx::query_as::<_, RecentSearch>(sqlx::AssertSqlSafe(sql))
            .bind(profile_id)
            .bind(source)
            .bind(KEPT)
            .fetch_all(exec)
            .await
    }

    /// En tête de liste (un doublon remonte) ; au-delà de `KEPT`, les plus anciens partent.
    pub async fn add(pool: &sqlx::SqlitePool, profile_id: i64, source: i64, kind: &str, item: &str, cover: Option<&str>) -> Result<(), sqlx::Error> {
        let mut tx = pool.begin().await?;
        sqlx::query("DELETE FROM search_recent WHERE profil_id = ?1 AND source_id = ?2 AND kind = ?3 AND item = ?4")
            .bind(profile_id)
            .bind(source)
            .bind(kind)
            .bind(item)
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO search_recent (profil_id, source_id, kind, item, cover) VALUES (?1, ?2, ?3, ?4, ?5)")
            .bind(profile_id)
            .bind(source)
            .bind(kind)
            .bind(item)
            .bind(cover)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "DELETE FROM search_recent WHERE profil_id = ?1 AND source_id = ?2 AND id NOT IN
             (SELECT id FROM search_recent WHERE profil_id = ?1 AND source_id = ?2 ORDER BY id DESC LIMIT ?3)",
        )
        .bind(profile_id)
        .bind(source)
        .bind(KEPT)
        .execute(&mut *tx)
        .await?;
        tx.commit().await
    }

    pub async fn remove(pool: &sqlx::SqlitePool, profile_id: i64, source: i64, kind: &str, item: &str) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM search_recent WHERE profil_id = ?1 AND source_id = ?2 AND kind = ?3 AND item = ?4")
            .bind(profile_id)
            .bind(source)
            .bind(kind)
            .bind(item)
            .execute(pool)
            .await
            .map(|_| ())
    }

    /// `source` : `None` efface toutes les sources du profil.
    pub async fn clear(pool: &sqlx::SqlitePool, profile_id: i64, source: Option<i64>) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM search_recent WHERE profil_id = ?1 AND (?2 IS NULL OR source_id = ?2)")
            .bind(profile_id)
            .bind(source)
            .execute(pool)
            .await
            .map(|_| ())
    }
}
