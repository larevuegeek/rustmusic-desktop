use uuid::Uuid;

use crate::entity::library::library_album_artist::{
    LibraryAlbumArtist,
    LibraryAlbumArtistCreate,
};

pub struct LibraryAlbumArtistRepository;

impl LibraryAlbumArtistRepository {

    // ----------------------------------------------------
    // INSERT
    // ----------------------------------------------------
    pub async fn insert_library_album_artist<'e, E>(
        exec: E,
        data: LibraryAlbumArtistCreate,
    ) -> Result<LibraryAlbumArtist, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        let id: String = Uuid::new_v4().to_string();

        let result: LibraryAlbumArtist = sqlx::query_as::<_, LibraryAlbumArtist>(
            r#"
            INSERT INTO library_album_artists (
                id,
                library_id,
                library_album_id,
                artist_id
            )
            VALUES (?1, ?2, ?3, ?4)

            ON CONFLICT(library_album_id, artist_id)
            DO UPDATE SET
                library_id = excluded.library_id

            RETURNING *
            "#
        )
        .bind(id)
        .bind(data.library_id)
        .bind(data.library_album_id)
        .bind(data.artist_id)
        .fetch_one(exec)
        .await?;

        Ok(result)
    }

    // ----------------------------------------------------
    // FIND BY ALBUM
    // ----------------------------------------------------
    // ----------------------------------------------------
    // FIND BY ARTIST
    // ----------------------------------------------------
    // ----------------------------------------------------
    // DELETE ONE
    // ----------------------------------------------------

    // ----------------------------------------------------
    // DELETE ALL BY ALBUM
    // ----------------------------------------------------

    /// Recopie les artistes d'un album sur un autre (ceux déjà présents sont gardés).
    pub async fn copy_to_album<'e, E>(exec: E, from_album: &str, to_album: &str) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query(
            "INSERT OR IGNORE INTO library_album_artists (library_id, library_album_id, artist_id, role)
             SELECT library_id, ?1, artist_id, role
             FROM library_album_artists WHERE library_album_id = ?2",
        )
        .bind(to_album)
        .bind(from_album)
        .execute(exec)
        .await
        .map(|_| ())
    }

    /// Retire de l'album les artistes absents de cette liste.
    pub async fn keep_only<'e, E>(exec: E, album_id: &str, artists: &[String]) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
    {
        sqlx::query("DELETE FROM library_album_artists WHERE library_album_id = ? AND artist_id NOT IN (SELECT value FROM json_each(?))")
            .bind(album_id)
            .bind(serde_json::to_string(artists).unwrap_or_else(|_| "[]".into()))
            .execute(exec)
            .await
            .map(|_| ())
    }

}
