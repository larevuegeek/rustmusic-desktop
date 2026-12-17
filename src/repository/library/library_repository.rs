use crate::entity::library::library::{Library, LibraryCreate};

pub struct LibraryRepository;

/// Dates des lectures du catalogue distant, en UTC, comme `CURRENT_TIMESTAMP`.
const LISTED_AT_FORMAT: &str = "%Y-%m-%d %H:%M:%S";

impl LibraryRepository {

    pub async fn insert_library<'e, E>(
        exec: E,
        library: &LibraryCreate,
    ) -> Result<Library, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let inserted: Library = sqlx::query_as::<_, Library>(
            r#"
            INSERT INTO library (
                profil_id,
                name,
                description,
                position,
                created_at,
                updated_at
            )
            VALUES (
                ?1, ?2, ?3, ?4,
                CURRENT_TIMESTAMP,
                CURRENT_TIMESTAMP
            )
            RETURNING
                id,
                profil_id,
                name,
                description,
                cover,
                position,
                total_tracks,
                total_albums,
                total_artists,
                is_default,
                created_at,
                updated_at
            "#
        )
        .bind(library.profile_id)
        .bind(&library.name)
        .bind(&library.description)
        .bind(0)
        .fetch_one(exec)
        .await?;

        Ok(inserted)
    }

    pub async fn find_library_by_id<'e, E>(
        exec: E,
        library_id: i64,
    ) -> Result<Library, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let library: Library = sqlx::query_as::<_, Library>(
            r#"
            SELECT
                id,
                profil_id,
                name,
                description,
                cover,
                position,
                total_tracks,
                total_albums,
                -- Compte vivant : `total_artists`, tenue par des declencheurs,
                -- ne redescend jamais quand une cascade efface pistes et
                -- albums. Par ensembles et non par artiste — la version
                -- correlee prenait 8,5 s contre 16 ms.
                (SELECT COUNT(*) FROM (
                    SELECT la.artist_id FROM library_artists la
                    WHERE la.library_id = library.id
                    INTERSECT
                    SELECT artist_id FROM (
                        SELECT lt.artist_id FROM library_tracks lt
                        WHERE lt.library_id = library.id AND lt.artist_id IS NOT NULL
                        UNION
                        SELECT lta.artist_id FROM library_track_artists lta
                        WHERE lta.library_id = library.id
                        UNION
                        SELECT lb.artist_id FROM library_albums lb
                        WHERE lb.library_id = library.id AND lb.artist_id IS NOT NULL
                    )
                )) AS total_artists,
                is_default,
                created_at,
                updated_at,
                server_id,
                (SELECT s.name FROM media_servers s WHERE s.id = library.server_id) AS server_name
            FROM library
            WHERE id = ?
            "#
        )
        .bind(library_id)
        .fetch_one(exec)
        .await?;

        Ok(library)
    }

    /// All libraries across all profiles, ordered by position then id.
    /// Used by features that span profiles (e.g. DLNA server exposing every lib).
    pub async fn find_all<'e, E>(exec: E) -> Result<Vec<Library>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, Library>(
            r#"
            SELECT
                id,
                profil_id,
                name,
                description,
                cover,
                position,
                total_tracks,
                total_albums,
                -- Compte vivant : `total_artists`, tenue par des declencheurs,
                -- ne redescend jamais quand une cascade efface pistes et
                -- albums. Par ensembles et non par artiste — la version
                -- correlee prenait 8,5 s contre 16 ms.
                (SELECT COUNT(*) FROM (
                    SELECT la.artist_id FROM library_artists la
                    WHERE la.library_id = library.id
                    INTERSECT
                    SELECT artist_id FROM (
                        SELECT lt.artist_id FROM library_tracks lt
                        WHERE lt.library_id = library.id AND lt.artist_id IS NOT NULL
                        UNION
                        SELECT lta.artist_id FROM library_track_artists lta
                        WHERE lta.library_id = library.id
                        UNION
                        SELECT lb.artist_id FROM library_albums lb
                        WHERE lb.library_id = library.id AND lb.artist_id IS NOT NULL
                    )
                )) AS total_artists,
                is_default,
                created_at,
                updated_at
            FROM library
            -- Les bibliothèques distantes n'ont pas de fichiers à servir.
            WHERE server_id IS NULL
            ORDER BY position ASC, id ASC
            "#
        )
        .fetch_all(exec)
        .await
    }

    pub async fn profile_id_of<'e, E>(exec: E, library_id: i64) -> Result<Option<i64>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar::<_, i64>("SELECT profil_id FROM library WHERE id = ?")
            .bind(library_id)
            .fetch_optional(exec)
            .await
    }

    pub async fn find_libraries_by_profile_id<'e, E>(
        exec: E,
        profile_id: i64,
    ) -> Result<Vec<Library>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let libraries: Vec<Library> = sqlx::query_as::<_, Library>(
            r#"
            SELECT
                id,
                profil_id,
                name,
                description,
                cover,
                position,
                total_tracks,
                total_albums,
                -- Compte vivant : `total_artists`, tenue par des declencheurs,
                -- ne redescend jamais quand une cascade efface pistes et
                -- albums. Par ensembles et non par artiste — la version
                -- correlee prenait 8,5 s contre 16 ms.
                (SELECT COUNT(*) FROM (
                    SELECT la.artist_id FROM library_artists la
                    WHERE la.library_id = library.id
                    INTERSECT
                    SELECT artist_id FROM (
                        SELECT lt.artist_id FROM library_tracks lt
                        WHERE lt.library_id = library.id AND lt.artist_id IS NOT NULL
                        UNION
                        SELECT lta.artist_id FROM library_track_artists lta
                        WHERE lta.library_id = library.id
                        UNION
                        SELECT lb.artist_id FROM library_albums lb
                        WHERE lb.library_id = library.id AND lb.artist_id IS NOT NULL
                    )
                )) AS total_artists,
                is_default,
                created_at,
                updated_at,
                server_id,
                (SELECT s.name FROM media_servers s WHERE s.id = library.server_id) AS server_name
            FROM library
            -- Serveur désactivé : ses bibliothèques disparaissent, sans rien perdre.
            WHERE profil_id = ?
              AND (server_id IS NULL OR server_id IN (SELECT id FROM media_servers WHERE enabled = 1))
            ORDER BY position ASC, id ASC
            "#
        )
        .bind(profile_id)
        .fetch_all(exec)
        .await?;

        Ok(libraries)
    }

    /// Désigne `library_id` comme bibliothèque par défaut de son profil.
    ///
    /// Les deux ordres sont indissociables : l'index partiel n'admet qu'un seul
    /// défaut par profil, donc poser le nouveau avant d'avoir retiré l'ancien
    /// échouerait. D'où la transaction — et la signature qui prend le pool
    /// plutôt qu'un exécuteur quelconque, puisqu'il faut pouvoir l'ouvrir.
    /// Nouveau nom. L'unicité par profil est tenue par la base.
    pub async fn rename(
        pool: &sqlx::SqlitePool,
        library_id: i64,
        name: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE library SET name = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
            .bind(name)
            .bind(library_id)
            .execute(pool)
            .await?;
        Ok(())
    }

    pub async fn set_default(
        pool: &sqlx::SqlitePool,
        library_id: i64,
    ) -> Result<(), sqlx::Error> {
        let mut tx = pool.begin().await?;

        sqlx::query(
            r#"
            UPDATE library
            SET is_default = 0
            WHERE profil_id = (SELECT profil_id FROM library WHERE id = ?1)
            "#
        )
        .bind(library_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            UPDATE library
            SET is_default = 1
            WHERE id = ?1
            "#
        )
        .bind(library_id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await
    }

    /// S'assure que le profil a bien une bibliothèque par défaut.
    ///
    /// Deux moments l'exigent : la création de la toute première bibliothèque
    /// d'un profil, et la suppression de celle qui était par défaut. Sans ça le
    /// profil se retrouverait sans point d'entrée et le démarrage retomberait
    /// silencieusement sur la première venue — le comportement qu'on remplace.
    ///
    /// La clause `NOT EXISTS` rend l'appel sans effet quand un défaut existe
    /// déjà : on peut l'appeler sans avoir à vérifier d'abord.
    pub async fn ensure_default<'e, E>(exec: E, profile_id: i64) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query(
            r#"
            UPDATE library
            SET is_default = 1
            WHERE id = (
                SELECT id FROM library
                WHERE profil_id = ?1
                ORDER BY position ASC, id ASC
                LIMIT 1
            )
            AND NOT EXISTS (
                SELECT 1 FROM library WHERE profil_id = ?1 AND is_default = 1
            )
            "#
        )
        .bind(profile_id)
        .execute(exec)
        .await?;

        Ok(())
    }

    pub async fn remove_library<'e, E>(
        exec: E,
        library_id: i64,
    ) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        // Une playlist rattachée à la bibliothèque est gardée, détachée (son lien bloquait la suppression).
        sqlx::query(
            r#"
            UPDATE playlists SET library_id = NULL WHERE library_id = ?1;
            DELETE FROM library
            WHERE id = ?1
            "#
        )
        .bind(library_id)
        .execute(exec)
        .await?;

        Ok(())
    }

    /// Dossier du serveur synchronisé dans cette bibliothèque (aucun pour une bibliothèque locale).
    /// Débuts des dernières lectures réussies du catalogue distant : (toutes, complètes).
    pub async fn remote_listed_at(pool: &sqlx::SqlitePool, library_id: i64) -> Result<(Option<chrono::DateTime<chrono::Utc>>, Option<chrono::DateTime<chrono::Utc>>), sqlx::Error> {
        let row: Option<(Option<String>, Option<String>)> =
            sqlx::query_as("SELECT remote_listed_at, remote_full_listed_at FROM library WHERE id = ?").bind(library_id).fetch_optional(pool).await?;
        let parse = |stamp: Option<String>| stamp.and_then(|s| chrono::NaiveDateTime::parse_from_str(s.trim(), LISTED_AT_FORMAT).ok()).map(|d| d.and_utc());
        Ok(row.map_or((None, None), |(listed, full)| (parse(listed), parse(full))))
    }

    /// Lecture du catalogue distant commencée à `at` et menée à bien ; `complete` : tout le catalogue.
    pub async fn set_remote_listed_at(pool: &sqlx::SqlitePool, library_id: i64, at: chrono::DateTime<chrono::Utc>, complete: bool) -> Result<(), sqlx::Error> {
        let stamp = at.format(LISTED_AT_FORMAT).to_string();
        let sql = if complete {
            "UPDATE library SET remote_listed_at = ?1, remote_full_listed_at = ?1 WHERE id = ?2"
        } else {
            "UPDATE library SET remote_listed_at = ?1 WHERE id = ?2"
        };
        sqlx::query(sql).bind(stamp).bind(library_id).execute(pool).await.map(|_| ())
    }

    pub async fn remote_folder_id<'e, E>(exec: E, library_id: i64) -> Result<Option<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar::<_, Option<String>>("SELECT remote_folder_id FROM library WHERE id = ?")
            .bind(library_id)
            .fetch_optional(exec)
            .await
            .map(Option::flatten)
    }
    pub async fn recount_albums<'e, E>(exec: E, library_id: i64) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            "UPDATE library SET total_albums =
               (SELECT COUNT(*) FROM library_albums b WHERE b.library_id = library.id)
             WHERE id = ?",
        )
        .bind(library_id)
        .execute(exec)
        .await
        .map(|_| ())
    }

    /// Bibliothèques reliées à un serveur.
    pub async fn find_remote_ids<'e, E>(exec: E) -> Result<Vec<i64>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar("SELECT id FROM library WHERE server_id IS NOT NULL").fetch_all(exec).await
    }

}
