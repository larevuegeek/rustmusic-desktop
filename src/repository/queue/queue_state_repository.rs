use sqlx::SqlitePool;


use crate::query::queue::queue_state_row::QueueStateRow;
use crate::{entity::queue::queue_state::QueueState, repository::queue::queue_track_repository::QueueTrackRepository};
use crate::entity::queue::queue_track::QueueTrack;

pub struct QueueStateRepository;

impl QueueStateRepository {

    pub async fn get_queue(
        pool: &SqlitePool,
        profile_id: i64
    ) -> Result<QueueStateRow, sqlx::Error>
    {

        // Seul le premier profil a sa ligne d'origine ; sans elle, aucun morceau n'est gardé.
        sqlx::query("INSERT OR IGNORE INTO queue_state (profil_id) VALUES (?)").bind(profile_id).execute(pool).await?;
        let queue_state: QueueState = Self::get_queue_state_by_profile_id(pool, profile_id).await?;

        // get_queue_tracks_profil_id
        let queue_tracks: Vec<QueueTrack> = QueueTrackRepository::get_queue_tracks_by_profile_id(pool, profile_id).await?;

        Ok(QueueStateRow{
            profile_id: queue_state.profile_id,
            current_index: queue_state.current_index,
            is_shuffled: queue_state.is_shuffled,
            repeat_mode: queue_state.repeat_mode,
            radio_url: queue_state.radio_url,
            tracks: queue_tracks,
        })
    }

    pub async fn get_queue_state_by_profile_id<'e, E>(
            exec: E,
            profile_id: i64
        ) -> Result<QueueState, sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

            let queue_state: QueueState = sqlx::query_as::<_, QueueState>(
                r#"
                SELECT
                qs.profil_id,
                qs.current_index,
                qs.is_shuffled,
                qs.repeat_mode,
                qs.radio_url
                FROM queue_state qs
                WHERE qs.profil_id = ?
                LIMIT 1
                "#
            )
            .bind(profile_id)
            .fetch_one(exec)
            .await?;

            Ok(queue_state)
    }

    pub async fn clear_queue(pool: &SqlitePool, profile_id: i64) -> Result<(), sqlx::Error>
    {

        // On lance une transaction
        let mut tx: sqlx::Transaction<'_, sqlx::Sqlite> = pool.begin().await?;

        // 1. On remet l'état à zéro
        sqlx::query("UPDATE queue_state SET current_index = -1 WHERE profil_id = ?")
            .bind(profile_id)
            .execute(&mut *tx)
            .await?;

        // 2. On vide les pistes
        sqlx::query("DELETE FROM queue_tracks WHERE profil_id = ?")
            .bind(profile_id)
            .execute(&mut *tx)
            .await?;

        // On valide le tout !
        tx.commit().await?;

        Ok(())
    }

    pub async fn update_current_index<'e, E>(
        exec: E,
        profile_id: i64,
        current_index: i32,
    ) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        sqlx::query(
            r#"
            UPDATE queue_state
            SET current_index = ?
            WHERE profil_id = ?
            "#
        )
        .bind(current_index)
        .bind(profile_id)
        .execute(exec)
        .await?;

        Ok(())
    }

    pub async fn update_is_shuffled<'e, E>(
        exec: E,
        profile_id: i64,
        is_shuffled: bool,
    ) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        sqlx::query(
            r#"
            UPDATE queue_state
            SET is_shuffled = ?
            WHERE profil_id = ?
            "#
        )
        .bind(is_shuffled)
        .bind(profile_id)
        .execute(exec)
        .await?;

        Ok(())
    }

    /// La radio à retrouver au prochain lancement ; `None` : la file seule.
    pub async fn update_radio(pool: &SqlitePool, profile_id: i64, radio_url: Option<&str>) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE queue_state SET radio_url = ? WHERE profil_id = ?")
            .bind(radio_url)
            .bind(profile_id)
            .execute(pool)
            .await
            .map(|_| ())
    }

    pub async fn update_repeat_mode<'e, E>(
        exec: E,
        profile_id: i64,
        repeat_mode: &str,
    ) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'e, Database = sqlx::Sqlite>
    {

        sqlx::query(
            r#"
            UPDATE queue_state
            SET repeat_mode = ?
            WHERE profil_id = ?
            "#
        )
        .bind(repeat_mode)
        .bind(profile_id)
        .execute(exec)
        .await?;

        Ok(())
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    #[tokio::test]
    async fn every_profile_keeps_its_own_queue() {
        let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'Socle'), (2, 'Autre')").execute(&pool).await.unwrap();
        let queue = QueueStateRepository::get_queue(&pool, 2).await.unwrap();
        assert_eq!((queue.current_index, queue.tracks.len()), (-1, 0));

        let track = QueueTrack { queue_id: "q".into(), profile_id: 2, position: 0, path: "/a.flac".into(), title: "A".into(), artist: None, duration: None, cover: None };
        QueueTrackRepository::replace_all(&pool, 2, vec![track]).await.unwrap();
        QueueStateRepository::update_current_index(&pool, 2, 0).await.unwrap();
        let queue = QueueStateRepository::get_queue(&pool, 2).await.unwrap();
        assert_eq!((queue.current_index, queue.tracks.len()), (0, 1), "la relecture ne remet rien à zéro");
        assert!(QueueStateRepository::get_queue(&pool, 1).await.unwrap().tracks.is_empty());
    }
}
