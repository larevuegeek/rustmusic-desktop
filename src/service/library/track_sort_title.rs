//! La clé de tri des titres de morceaux (`title_normalized`), recalculée une fois pour
//! les morceaux scannés avant qu'elle ne retire les accents latins.

use crate::helper::string::string::sort_title;
use sqlx::SqlitePool;

/// Réglage interne : version de la clé déjà appliquée à la base.
const DONE_KEY: &str = "track_sort_titles";
const VERSION: &str = "fold-latin-1";

pub async fn refresh_sort_titles(pool: &SqlitePool) -> Result<usize, sqlx::Error> {
    let done: Option<String> = sqlx::query_scalar("SELECT value FROM settings WHERE key = ?").bind(DONE_KEY).fetch_optional(pool).await?;
    if done.as_deref() == Some(VERSION) {
        return Ok(0);
    }
    let rows: Vec<(String, String, String)> = sqlx::query_as("SELECT id, title, title_normalized FROM library_tracks").fetch_all(pool).await?;
    let mut tx = pool.begin().await?;
    let mut changed = 0;
    for (id, title, stored) in rows {
        let key = sort_title(&title);
        if key != stored {
            sqlx::query("UPDATE library_tracks SET title_normalized = ? WHERE id = ?").bind(&key).bind(&id).execute(&mut *tx).await?;
            changed += 1;
        }
    }
    sqlx::query("INSERT INTO settings(key, value) VALUES(?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value")
        .bind(DONE_KEY)
        .bind(VERSION)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn old_sort_titles_are_folded_once() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::query("CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT)").execute(&pool).await.unwrap();
        sqlx::query("CREATE TABLE library_tracks (id TEXT PRIMARY KEY, title TEXT NOT NULL, title_normalized TEXT NOT NULL)").execute(&pool).await.unwrap();
        for (id, title) in [("a", "Đôi Bờ"), ("b", "Zombie")] {
            sqlx::query("INSERT INTO library_tracks VALUES (?, ?, lower(?))").bind(id).bind(title).bind(title).execute(&pool).await.unwrap();
        }
        assert_eq!(refresh_sort_titles(&pool).await.unwrap(), 1);
        let key: String = sqlx::query_scalar("SELECT title_normalized FROM library_tracks WHERE id = 'a'").fetch_one(&pool).await.unwrap();
        assert_eq!(key, "doi bo");
        // Déjà fait : la table n'est plus relue.
        sqlx::query("UPDATE library_tracks SET title_normalized = 'x' WHERE id = 'b'").execute(&pool).await.unwrap();
        assert_eq!(refresh_sort_titles(&pool).await.unwrap(), 0);
    }
}
