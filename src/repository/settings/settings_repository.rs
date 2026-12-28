pub struct SettingsRepository;

/// Clés d'association AirPlay 2, une par appareil : secrètes comme un mot de passe.
pub const AIRPLAY2_KEYS_PREFIX: &str = "airplay2_keys:";

impl SettingsRepository {
    pub async fn get<'e, E>(exec: E, key: &str) -> Result<Option<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_scalar::<_, String>(
            "SELECT value FROM settings WHERE key = ? LIMIT 1"
        )
        .bind(key)
        .fetch_optional(exec)
        .await
    }

    pub async fn set<'e, E>(exec: E, key: &str, value: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query(
            r#"
            INSERT INTO settings (key, value) VALUES (?, ?)
            ON CONFLICT(key) DO UPDATE SET value = excluded.value
            "#
        )
        .bind(key)
        .bind(value)
        .execute(exec)
        .await?;

        Ok(())
    }

    /// Réglage qui ne sort jamais de la base : ni interface, ni export, ni import.
    pub fn is_secret(key: &str) -> bool {
        key.starts_with(AIRPLAY2_KEYS_PREFIX)
    }

    /// Tous les réglages, sauf les secrets.
    pub async fn get_all<'e, E>(exec: E) -> Result<Vec<(String, String)>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        let mut rows = sqlx::query_as::<_, (String, String)>(
            "SELECT key, value FROM settings ORDER BY key"
        )
        .fetch_all(exec)
        .await?;
        rows.retain(|(key, _)| !Self::is_secret(key));

        Ok(rows)
    }

    /// Les réglages dont la clé commence par `prefix`, secrets compris.
    pub async fn with_prefix<'e, E>(exec: E, prefix: &str) -> Result<Vec<(String, String)>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, (String, String)>(
            "SELECT key, value FROM settings WHERE substr(key, 1, length(?1)) = ?1 ORDER BY key"
        )
        .bind(prefix)
        .fetch_all(exec)
        .await
    }

    /// Efface les réglages dont la clé commence par `prefix` (une clé entière n'efface qu'elle).
    pub async fn delete_with_prefix<'e, E>(exec: E, prefix: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query("DELETE FROM settings WHERE substr(key, 1, length(?1)) = ?1")
            .bind(prefix)
            .execute(exec)
            .await?;

        Ok(())
    }

}
