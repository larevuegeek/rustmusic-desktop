//! Points de la boucle A-B, par chemin de titre (`track_loops`).

use sqlx::SqlitePool;

use crate::models::player::LoopPoints;

pub struct TrackLoopRepository;

impl TrackLoopRepository {
    pub async fn find(pool: &SqlitePool, path: &str) -> Result<Option<LoopPoints>, sqlx::Error> {
        sqlx::query_as("SELECT start_at, end_at FROM track_loops WHERE path = ?").bind(path).fetch_optional(pool).await
    }

    /// Garde les points ; aucun point : la ligne s'en va.
    pub async fn save(pool: &SqlitePool, path: &str, points: LoopPoints) -> Result<(), sqlx::Error> {
        if points.is_empty() {
            return sqlx::query("DELETE FROM track_loops WHERE path = ?").bind(path).execute(pool).await.map(|_| ());
        }
        sqlx::query(
            "INSERT INTO track_loops (path, start_at, end_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(path) DO UPDATE SET start_at = excluded.start_at, end_at = excluded.end_at",
        )
        .bind(path)
        .bind(points.start)
        .bind(points.end)
        .execute(pool)
        .await
        .map(|_| ())
    }
}

#[cfg(test)]
mod tests;
