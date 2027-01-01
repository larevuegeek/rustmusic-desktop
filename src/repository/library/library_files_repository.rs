use sqlx::Row;
use uuid::Uuid;

use crate::entity::library::library_files::{AudioRow, FileFingerprint, IncompleteRow, LibraryFile, RatedFile};
use crate::entity::library::library_files::LibraryFileCreate;

pub struct LibraryFilesRepository;

impl LibraryFilesRepository {
    /// Identifiant d'un fichier, par son chemin.
    ///
    /// Volontairement limité à cette colonne : lire la ligne entière casse sur
    /// `modified_at`, stocké en INTEGER mais déclaré `Option<String>` dans
    /// l'entité. Tant que ce conflit de décodage n'est pas repris, la requête
    /// ciblée est la seule à passer.
    pub async fn find_id_by_path<'e, E>(exec: E, path: &str) -> Result<Option<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar::<_, String>("SELECT id FROM library_files WHERE path = ? LIMIT 1")
            .bind(path)
            .fetch_optional(exec)
            .await
    }


    /// Fichiers déjà indexés d'une bibliothèque : chemin → (id, date de modification).
    /// Le rescan s'en sert pour ne pas relire un fichier inchangé.
    pub async fn indexed_by_path<'e, E>(
        exec: E,
        library_id: i64,
    ) -> Result<std::collections::HashMap<String, (String, Option<String>)>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        let lines = sqlx::query(
            "SELECT path, id, CAST(modified_at AS TEXT) AS modified_at
             FROM library_files WHERE library_id = ? AND status = 'indexed'",
        )
        .bind(library_id)
        .fetch_all(exec)
        .await?;
        Ok(lines
            .into_iter()
            .map(|l| (l.get("path"), (l.get("id"), l.get("modified_at"))))
            .collect())
    }

    /// Comme `indexed_by_path`, pour un seul fichier audio et ses pistes CUE.
    pub async fn find_indexed_audio<'e, E>(
        exec: E,
        library_id: i64,
        audio_path: &str,
    ) -> Result<std::collections::HashMap<String, (String, Option<String>)>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        let rows: Vec<(String, String, Option<String>)> = sqlx::query_as(
            "SELECT path, id, CAST(modified_at AS TEXT) FROM library_files
             WHERE library_id = ?1 AND status = 'indexed' AND (path = ?2 OR (path >= ?2 || '#cue/' AND path < ?2 || '#cue0'))",
        )
        .bind(library_id)
        .bind(audio_path)
        .fetch_all(exec)
        .await?;
        Ok(rows.into_iter().map(|(path, id, date)| (path, (id, date))).collect())
    }

    pub async fn insert_library_file<'e, E>(
        exec: E,
        data: LibraryFileCreate,
    ) -> Result<LibraryFile, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        let id: String = Uuid::new_v4().to_string();

        let result: LibraryFile = sqlx::query_as::<_, LibraryFile>(
            r#"
            INSERT INTO library_files (
                id, library_id, library_dir_id, cache_id,
                path, filename, extension, size,
                file_hash, modified_at, status, is_available,
                error_message, created_at, updated_at, last_verified_at
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(library_id, path) DO UPDATE SET
                id = library_files.id
            RETURNING
                id, library_id, library_dir_id, cache_id,
                path, filename, extension, size,
                file_hash, CAST(modified_at AS TEXT) AS modified_at,
                status, is_available, error_message,
                created_at, updated_at, last_verified_at
            "#
        )
        .bind(&id)
        .bind(data.library_id)
        .bind(data.library_dir_id)
        .bind(data.cache_id)
        .bind(&data.path)
        .bind(&data.filename)
        .bind(&data.extension)
        .bind(data.size)
        .bind(data.file_hash)
        .bind(&data.modified_at)
        .bind(&data.status)
        .bind(data.is_available)
        .bind(data.error_message)
        .bind(&data.created_at)
        .bind(&data.updated_at)
        .bind(data.last_verified_at)
        .fetch_one(exec)
        .await?;

        Ok(result)
    }

    pub async fn find_by_path<'e, E>(
        exec: E,
        library_id: i64,
        path: &str,
    ) -> Result<Option<LibraryFile>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, LibraryFile>(
            r#"
            SELECT
                id, library_id, library_dir_id, cache_id,
                path, filename, extension, size,
                file_hash, CAST(modified_at AS TEXT) AS modified_at,
                status, is_available, error_message,
                created_at, updated_at, last_verified_at
            FROM library_files
            WHERE library_id = ? AND path = ?
            LIMIT 1
            "#
        )
        .bind(library_id)
        .bind(path)
        .fetch_optional(exec)
        .await
    }

    // Chercher un fichier par chemin dans toutes les bibliothèques
    pub async fn find_by_path_any<'e, E>(
        exec: E,
        path: &str,
    ) -> Result<Option<LibraryFile>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query_as::<_, LibraryFile>(
            r#"
            SELECT
                id, library_id, library_dir_id, cache_id,
                path, filename, extension, size,
                file_hash, CAST(modified_at AS TEXT) AS modified_at,
                status, is_available, error_message,
                created_at, updated_at, last_verified_at
            FROM library_files
            WHERE path = ?
            LIMIT 1
            "#
        )
        .bind(path)
        .fetch_optional(exec)
        .await
    }

    // Marquer un fichier comme indexé avec sa date de modification
    pub async fn mark_as_indexed<'e, E>(
        exec: E,
        id: &str,
        modified_at: Option<&str>,
    ) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {
        sqlx::query(
            "UPDATE library_files SET status = 'indexed', modified_at = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?"
        )
        .bind(modified_at)
        .bind(id)
        .execute(exec)
        .await?;
        Ok(())
    }


    /// Fichiers d'une bibliothèque venus d'un serveur : (id, chemin).
    pub async fn find_remote_by_library<'e, E>(exec: E, library_id: i64) -> Result<Vec<(String, String)>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as("SELECT id, path FROM library_files WHERE library_id = ? AND path LIKE ? || '%'")
            .bind(library_id)
            .bind(crate::core::remote::SCHEME)
            .fetch_all(exec)
            .await
    }

    /// Chemins sur le serveur des fichiers d'une bibliothèque distante, par chemin `remote://`.
    pub async fn server_paths<'e, E>(exec: E, library_id: i64) -> Result<std::collections::HashMap<String, Option<String>>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        let rows: Vec<(String, Option<String>)> = sqlx::query_as("SELECT path, server_path FROM library_files WHERE library_id = ?")
            .bind(library_id)
            .fetch_all(exec)
            .await?;
        Ok(rows.into_iter().collect())
    }

    pub async fn set_server_path<'e, E>(exec: E, library_id: i64, path: &str, server_path: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_files SET server_path = ? WHERE library_id = ? AND path = ?")
            .bind(server_path)
            .bind(library_id)
            .bind(path)
            .execute(exec)
            .await
            .map(|_| ())
    }

    pub async fn delete_by_id<'e, E>(exec: E, id: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("DELETE FROM library_files WHERE id = ?").bind(id).execute(exec).await.map(|_| ())
    }
    /// Extension enregistrée pour ce chemin (`None` : inconnue ou fichier absent).
    pub async fn find_extension_by_path<'e, E>(exec: E, path: &str) -> Result<Option<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar::<_, Option<String>>("SELECT extension FROM library_files WHERE path = ? LIMIT 1")
            .bind(path)
            .fetch_optional(exec)
            .await
            .map(Option::flatten)
    }

    /// Chemins des fichiers de la bibliothèque si elle est reliée à un serveur (sinon aucun).
    pub async fn find_remote_paths_by_library<'e, E>(exec: E, library_id: i64) -> Result<Vec<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar(
            "SELECT f.path FROM library_files f JOIN library l ON l.id = f.library_id WHERE f.library_id = ? AND l.server_id IS NOT NULL",
        )
        .bind(library_id)
        .fetch_all(exec)
        .await
    }

    /// Tous les fichiers de la bibliothèque : (id, chemin).
    pub async fn find_paths_by_library<'e, E>(exec: E, library_id: i64) -> Result<Vec<(String, String)>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as("SELECT id, path FROM library_files WHERE library_id = ?").bind(library_id).fetch_all(exec).await
    }

    /// Les lignes d'un fichier audio : lui-même, et ses pistes CUE.
    pub async fn find_audio_rows<'e, E>(exec: E, library_id: i64, audio_path: &str) -> Result<Vec<AudioRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        // Bornes plutôt que LIKE : l'index (library_id, path) sert, et rien n'est à échapper (« 0 » suit « / »).
        sqlx::query_as(
            "SELECT lf.id, lf.path, lt.id AS track_id, lt.library_album_id AS album_id
             FROM library_files lf
             LEFT JOIN library_tracks lt ON lt.file_id = lf.id
             WHERE lf.library_id = ?1 AND (lf.path = ?2 OR (lf.path >= ?2 || '#cue/' AND lf.path < ?2 || '#cue0'))",
        )
        .bind(library_id)
        .bind(audio_path)
        .fetch_all(exec)
        .await
    }

    /// Fichiers entiers d'au moins `seconds` : ceux qui peuvent cacher une feuille CUE intégrée.
    pub async fn find_long_paths<'e, E>(exec: E, library_id: i64, seconds: f64) -> Result<std::collections::HashSet<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        let paths: Vec<String> = sqlx::query_scalar(
            "SELECT lf.path FROM library_files lf JOIN library_tracks lt ON lt.file_id = lf.id
             WHERE lf.library_id = ? AND lt.duration >= ?",
        )
        .bind(library_id)
        .bind(seconds)
        .fetch_all(exec)
        .await?;
        Ok(paths.into_iter().collect())
    }

    /// Les mêmes, dans un seul dossier de la bibliothèque.
    pub async fn find_long_paths_of_dir<'e, E>(exec: E, library_id: i64, dir_id: &str, seconds: f64) -> Result<Vec<String>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_scalar(
            "SELECT lf.path FROM library_files lf JOIN library_tracks lt ON lt.file_id = lf.id
             WHERE lf.library_id = ? AND lf.library_dir_id = ? AND lt.duration >= ? ORDER BY lf.path",
        )
        .bind(library_id)
        .bind(dir_id)
        .bind(seconds)
        .fetch_all(exec)
        .await
    }

    /// MP3 à qui il manque un titre, un artiste, un album, une année ou un genre (hors pistes CUE).
    /// Avant 1900, l'année est souvent un jour-mois lu à sa place (#99) : relue aussi.
    pub async fn find_incomplete_mp3<'e, E>(exec: E, library_id: i64) -> Result<Vec<IncompleteRow>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            "SELECT lf.path, lf.library_dir_id, CAST(lf.modified_at AS TEXT) AS modified_at,
                    lc.title, lc.artist, lc.album, lc.year, lc.genre
             FROM library_files lf
             JOIN library_tracks lt ON lt.file_id = lf.id
             JOIN library_cache lc ON lc.id = lt.cache_id
             WHERE lf.library_id = ? AND lf.status = 'indexed' AND lf.extension = 'mp3' AND lf.path NOT LIKE '%#cue/%'
               AND (TRIM(COALESCE(lc.title, '')) = '' OR TRIM(COALESCE(lc.artist, '')) = '' OR TRIM(COALESCE(lc.album, '')) = ''
                    OR CAST(COALESCE(lc.year, '') AS INTEGER) < 1900 OR TRIM(COALESCE(lc.genre, '')) = '')
             ORDER BY lf.path",
        )
        .bind(library_id)
        .fetch_all(exec)
        .await
    }

    /// Fichiers entiers notés une demi-étoile au plus, d'après leur tag et non par l'utilisateur.
    pub async fn find_lowest_rated<'e, E>(exec: E, library_id: i64) -> Result<Vec<RatedFile>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            "SELECT lf.id, lf.path, lf.library_dir_id, lt.rating
             FROM library_files lf
             JOIN library_tracks lt ON lt.file_id = lf.id
             WHERE lf.library_id = ? AND lf.status = 'indexed' AND lf.path NOT LIKE '%#cue/%'
               AND lt.rating <= 0.5 AND lt.rating = json_extract(lt.tags, '$.rating')
             ORDER BY lf.path",
        )
        .bind(library_id)
        .fetch_all(exec)
        .await
    }

    /// Le prochain enregistrement de ce fichier ne le croira pas inchangé.
    pub async fn forget_date<'e, E>(exec: E, library_id: i64, path: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("UPDATE library_files SET modified_at = NULL WHERE library_id = ? AND path = ?")
            .bind(library_id)
            .bind(path)
            .execute(exec)
            .await?;
        Ok(())
    }

    /// Empreintes des fichiers indexés de la bibliothèque, pour reconnaître un renommage.
    pub async fn find_fingerprints<'e, E>(exec: E, library_id: i64) -> Result<Vec<FileFingerprint>, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query_as(
            "SELECT lf.path, lf.size, CAST(lf.modified_at AS TEXT) AS modified_at,
                    lc.title, lc.artist, COALESCE(lt.duration, lc.duration) AS duration, lt.library_album_id
             FROM library_files lf
             LEFT JOIN library_tracks lt ON lt.file_id = lf.id
             LEFT JOIN library_cache lc ON lc.id = COALESCE(lt.cache_id, lf.cache_id)
             WHERE lf.library_id = ? AND lf.status = 'indexed'",
        )
        .bind(library_id)
        .fetch_all(exec)
        .await
    }

}
