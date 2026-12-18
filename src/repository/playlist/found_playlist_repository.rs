//! Listes vues pendant l'analyse des dossiers (`found_playlists`).

use sqlx::SqlitePool;

pub struct FoundPlaylistRepository;

/// En attente d'un choix : seules celles-ci se montrent.
const OPEN: &str = "status IN ('new', 'later', 'refused')";

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct FoundPlaylistRow {
    pub id: i64,
    pub path: String,
    pub status: String,
}

impl FoundPlaylistRepository {
    pub async fn all(pool: &SqlitePool, library_id: i64) -> Result<Vec<FoundPlaylistRow>, sqlx::Error> {
        sqlx::query_as("SELECT id, path, status FROM found_playlists WHERE library_id = ?").bind(library_id).fetch_all(pool).await
    }

    pub async fn open(pool: &SqlitePool, library_id: i64) -> Result<Vec<FoundPlaylistRow>, sqlx::Error> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT id, path, status FROM found_playlists WHERE library_id = ? AND {OPEN} ORDER BY path COLLATE NOCASE")))
            .bind(library_id)
            .fetch_all(pool)
            .await
    }

    pub async fn count(pool: &SqlitePool, library_id: i64) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM found_playlists WHERE library_id = ? AND {OPEN}"))).bind(library_id).fetch_one(pool).await
    }

    pub async fn add(pool: &SqlitePool, library_id: i64, path: &str) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT OR IGNORE INTO found_playlists (library_id, path) VALUES (?, ?)").bind(library_id).bind(path).execute(pool).await.map(|_| ())
    }

    pub async fn remove(pool: &SqlitePool, id: i64) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM found_playlists WHERE id = ?").bind(id).execute(pool).await.map(|_| ())
    }

    pub async fn set_status(pool: &SqlitePool, id: i64, status: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE found_playlists SET status = ? WHERE id = ?").bind(status).bind(id).execute(pool).await.map(|_| ())
    }

    /// Fichiers écrits par l'export automatique des playlists.
    pub async fn exported_files(pool: &SqlitePool) -> Result<Vec<String>, sqlx::Error> {
        sqlx::query_scalar("SELECT export_file FROM playlists WHERE export_file IS NOT NULL").fetch_all(pool).await
    }

    /// (album, fichier) de ces morceaux.
    pub async fn places(pool: &SqlitePool, ids: &[String]) -> Result<Vec<(Option<String>, String)>, sqlx::Error> {
        let mut out = Vec::with_capacity(ids.len());
        for lot in ids.chunks(500) {
            let holes = vec!["?"; lot.len()].join(",");
            let sql = format!("SELECT t.library_album_id, f.path FROM library_tracks t JOIN library_files f ON f.id = t.file_id WHERE t.id IN ({holes})");
            let mut query = sqlx::query_as(sqlx::AssertSqlSafe(sql));
            for id in lot {
                query = query.bind(id);
            }
            out.extend(query.fetch_all(pool).await?);
        }
        Ok(out)
    }
}
