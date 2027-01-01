use sqlx::SqlitePool;

use crate::core::smart_playlist::related_mix::{arrange, genre_weights, MixPick, MixSeed, OWN_TRACKS};
use crate::query::track::track_list_row::{TrackListRow, TRACK_VIEW_FROM, TRACK_VIEW_SELECT};

/// Mix tiré autour d'un morceau, d'un album ou d'un artiste.
pub struct LibraryMixRepository;

/// Années d'écart : la même époque, puis la voisine.
const SAME_ERA: i64 = 5;
const NEAR_ERA: i64 = 10;
/// Derniers titres de la file dont la suite s'inspire, et ceux qu'elle ne redonne pas.
const RECENT: i64 = 10;
const QUEUE_SEEN: usize = 500;

/// Un titre de la file et son rang.
#[derive(sqlx::FromRow)]
struct QueuedPick {
    rank: i64,
    library_id: i64,
    #[sqlx(flatten)]
    pick: MixPick,
}

fn json(list: &[String]) -> String {
    serde_json::to_string(list).unwrap_or_else(|_| "[]".into())
}

impl LibraryMixRepository {
    /// Au plus `limit` titres, celui de départ en tête ; vide si rien ne lui ressemble.
    pub async fn find_related_mix(pool: &SqlitePool, library_id: i64, seed: &MixSeed, limit: usize) -> Result<Vec<TrackListRow>, sqlx::Error> {
        let seeds = Self::seed_tracks(pool, library_id, seed).await?;
        if seeds.is_empty() {
            return Ok(Vec::new());
        }
        let ids = json(&seeds.iter().map(|s| s.id.clone()).collect::<Vec<_>>());
        let mut artists: Vec<String> = match seed {
            MixSeed::Artist(id) => vec![id.clone()],
            _ => seeds.iter().filter_map(|s| s.artist_id.clone()).collect(),
        };
        artists.sort();
        artists.dedup();
        let artists = json(&artists);

        // Le titre de départ : le morceau choisi, ou l'un de ceux de l'album ou de l'artiste.
        let first = seeds[0].clone();
        let mut own = Self::tracks_of_artists(pool, library_id, &artists, &json(std::slice::from_ref(&first.id)), limit).await?;
        own.insert(0, first);
        let close = Self::close_tracks(pool, library_id, &ids, &artists, &ids, true, limit * 6).await?;
        let picked = arrange(own, close, limit, OWN_TRACKS);
        if picked.len() < 2 {
            return Ok(Vec::new());
        }
        Self::rows(pool, &picked).await
    }

    /// La suite d'une file de lecture (`queue` : ses chemins, le titre en cours en dernier) :
    /// des titres proches des derniers, sans ceux qu'elle a déjà. Quand plus rien n'est proche,
    /// toute la bibliothèque ; vide si la file n'en vient pas.
    pub async fn find_more_like(pool: &SqlitePool, libraries: &[i64], current: i64, queue: &[String], limit: usize) -> Result<Vec<TrackListRow>, sqlx::Error> {
        let queue = &queue[queue.len().saturating_sub(QUEUE_SEEN)..];
        let queued: Vec<QueuedPick> = sqlx::query_as(
            "SELECT q.key AS rank, lt.library_id, lt.id, lt.artist_id, lt.title_normalized
               FROM json_each(?1) q
               CROSS JOIN library_files f ON f.path = q.value
               CROSS JOIN library_tracks lt ON lt.file_id = f.id
              WHERE lt.library_id IN (SELECT value FROM json_each(?2))
              ORDER BY q.key DESC, lt.library_id <> ?3",
        )
        .bind(json(queue))
        .bind(serde_json::to_string(libraries).unwrap_or_default())
        .bind(current)
        .fetch_all(pool)
        .await?;
        let Some(library_id) = queued.first().map(|q| q.library_id) else { return Ok(Vec::new()) };
        let queued: Vec<QueuedPick> = queued.into_iter().filter(|q| q.library_id == library_id).collect();
        let recent: Vec<&MixPick> = queued.iter().filter(|q| q.rank + RECENT >= queue.len() as i64).map(|q| &q.pick).collect();
        if recent.is_empty() {
            return Ok(Vec::new());
        }
        let ids = |list: &[&MixPick]| json(&list.iter().map(|p| p.id.clone()).collect::<Vec<_>>());
        let skip = ids(&queued.iter().map(|q| &q.pick).collect::<Vec<_>>());
        let seeds = ids(&recent);
        // Seul l'artiste en cours est à part : les autres derniers restent parmi les titres proches.
        let artists = json(recent[0].artist_id.as_slice());
        // Le même titre sur un autre disque est déjà passé.
        let heard: std::collections::HashSet<(&Option<String>, &str)> = queued.iter().map(|q| (&q.pick.artist_id, q.pick.title_normalized.as_str())).collect();
        let new = |p: &MixPick| !heard.contains(&(&p.artist_id, p.title_normalized.as_str()));

        let mut close = Self::close_tracks(pool, library_id, &seeds, &artists, &skip, true, limit * 6).await?;
        close.retain(new);
        if close.is_empty() {
            close = Self::close_tracks(pool, library_id, &seeds, &artists, &skip, false, limit * 6).await?;
            close.retain(new);
        }
        let mut own = Self::tracks_of_artists(pool, library_id, &artists, &skip, limit).await?;
        own.retain(new);
        let mut picked = arrange(own, close, limit, limit / 4);
        for skip in [skip, seeds, ids(&recent[..1])] {
            if picked.is_empty() {
                picked = arrange(Vec::new(), Self::any_tracks(pool, library_id, &skip, limit * 6).await?, limit, 0);
            }
        }
        Self::rows(pool, &picked).await
    }

    /// Les fiches de ces titres, dans leur ordre.
    async fn rows(pool: &SqlitePool, picked: &[String]) -> Result<Vec<TrackListRow>, sqlx::Error> {
        let sql = format!("{TRACK_VIEW_SELECT} {TRACK_VIEW_FROM} WHERE lt.id IN (SELECT value FROM json_each(?))");
        let mut rows = sqlx::query_as::<_, TrackListRow>(sqlx::AssertSqlSafe(sql)).bind(json(picked)).fetch_all(pool).await?;
        rows.sort_by_key(|r| picked.iter().position(|id| *id == r.id));
        Ok(rows)
    }

    /// Des titres au hasard, sans ceux de `skip` ; le tirage se fait dans l'index.
    async fn any_tracks(pool: &SqlitePool, library_id: i64, skip: &str, limit: usize) -> Result<Vec<MixPick>, sqlx::Error> {
        sqlx::query_as(
            "WITH drawn AS MATERIALIZED (
                 SELECT id FROM library_tracks
                  WHERE library_id = ? AND id NOT IN (SELECT value FROM json_each(?))
                  ORDER BY RANDOM() LIMIT ?)
             SELECT lt.id, lt.artist_id, lt.title_normalized FROM drawn CROSS JOIN library_tracks lt ON lt.id = drawn.id",
        )
        .bind(library_id)
        .bind(skip)
        .bind(limit as i64)
        .fetch_all(pool)
        .await
    }

    /// Les titres de départ, dans un ordre tiré au hasard.
    async fn seed_tracks(pool: &SqlitePool, library_id: i64, seed: &MixSeed) -> Result<Vec<MixPick>, sqlx::Error> {
        let (ids, value) = match seed {
            MixSeed::Track(id) => ("SELECT value FROM json_each(?2)", json(std::slice::from_ref(id))),
            MixSeed::Album(cards) => ("SELECT id FROM library_tracks WHERE library_album_id IN (SELECT value FROM json_each(?2))", json(cards)),
            MixSeed::Artist(id) => (
                "SELECT id FROM library_tracks WHERE artist_id IN (SELECT value FROM json_each(?2))
                 UNION SELECT library_track_id FROM library_track_artists WHERE artist_id IN (SELECT value FROM json_each(?2))",
                json(std::slice::from_ref(id)),
            ),
        };
        let sql = format!("SELECT lt.id, lt.artist_id, lt.title_normalized FROM library_tracks lt WHERE lt.id IN ({ids}) AND lt.library_id = ?1 ORDER BY RANDOM()");
        sqlx::query_as(sqlx::AssertSqlSafe(sql)).bind(library_id).bind(value).fetch_all(pool).await
    }

    async fn tracks_of_artists(pool: &SqlitePool, library_id: i64, artists: &str, skip: &str, limit: usize) -> Result<Vec<MixPick>, sqlx::Error> {
        sqlx::query_as(
            "SELECT id, artist_id, title_normalized FROM library_tracks
              WHERE library_id = ? AND artist_id IN (SELECT value FROM json_each(?)) AND id NOT IN (SELECT value FROM json_each(?))
              ORDER BY RANDOM() LIMIT ?",
        )
        .bind(library_id)
        .bind(artists)
        .bind(skip)
        .bind(limit as i64)
        .fetch_all(pool)
        .await
    }

    /// Les titres d'autres artistes, les plus proches d'abord, avec une part de hasard : genres
    /// en commun, puis époque ; ceux entendus dans la semaine reculent. Sans aucun genre, ou sans `by_genre`, l'époque seule.
    async fn close_tracks(pool: &SqlitePool, library_id: i64, seeds: &str, artists: &str, skip: &str, by_genre: bool, limit: usize) -> Result<Vec<MixPick>, sqlx::Error> {
        let mut genres: Vec<(String, i64, i64)> = sqlx::query_as(
            "SELECT g.k, COUNT(*), (SELECT COUNT(*) FROM library_track_genres x WHERE x.library_id = ?1 AND x.k = g.k)
               FROM library_track_genres g
              WHERE g.track_id IN (SELECT value FROM json_each(?2))
              GROUP BY g.k",
        )
        .bind(library_id)
        .bind(seeds)
        .fetch_all(pool)
        .await?;
        if !by_genre {
            genres.clear();
        }
        let year: Option<f64> = sqlx::query_scalar(
            "SELECT AVG(la.year) FROM library_tracks lt JOIN library_albums la ON la.id = lt.library_album_id
              WHERE lt.id IN (SELECT value FROM json_each(?)) AND la.year > 0",
        )
        .bind(seeds)
        .fetch_one(pool)
        .await?;
        if genres.is_empty() && year.is_none() {
            return Ok(Vec::new());
        }
        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM library_tracks WHERE library_id = ?").bind(library_id).fetch_one(pool).await?;
        let weights: serde_json::Map<String, serde_json::Value> = genre_weights(&genres, total).into_iter().map(|(k, w)| (k, w.into())).collect();

        // `CROSS JOIN` : les titres des genres d'abord, leurs fiches ensuite.
        let scored = if genres.is_empty() {
            "SELECT lt.id AS id, 0.0 AS score FROM library_albums la CROSS JOIN library_tracks lt ON lt.library_album_id = la.id
              WHERE la.library_id = ?1 AND la.year BETWEEN ?3 - ?6 AND ?3 + ?6 AND ?2 IS NOT NULL"
        } else {
            "SELECT g.track_id AS id, SUM(w.value) AS score
               FROM json_each(?2) w CROSS JOIN library_track_genres g ON g.library_id = ?1 AND g.k = w.key
              GROUP BY g.track_id"
        };
        let sql = format!(
            "WITH scored AS MATERIALIZED ({scored}),
                  heard AS MATERIALIZED (SELECT id FROM library_tracks WHERE library_id = ?1 AND last_played_at > datetime('now', '-7 days'))
             SELECT lt.id, lt.artist_id, lt.title_normalized
               FROM scored s
               CROSS JOIN library_tracks lt ON lt.id = s.id
               LEFT JOIN library_albums la ON la.id = lt.library_album_id
              WHERE COALESCE(lt.artist_id, '') NOT IN (SELECT value FROM json_each(?4))
                AND lt.id NOT IN (SELECT value FROM json_each(?8))
              ORDER BY (s.score + CASE WHEN ABS(la.year - ?3) <= ?5 THEN 0.3 WHEN ABS(la.year - ?3) <= ?6 THEN 0.15 ELSE 0 END)
                       * (0.5 + ABS(RANDOM() % 1000) / 2000.0)
                       * CASE WHEN lt.id IN (SELECT id FROM heard) THEN 0.5 ELSE 1 END DESC
              LIMIT ?7"
        );
        sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .bind(library_id)
            .bind(serde_json::Value::Object(weights).to_string())
            .bind(year)
            .bind(artists)
            .bind(SAME_ERA)
            .bind(NEAR_ERA)
            .bind(limit as i64)
            .bind(skip)
            .fetch_all(pool)
            .await
    }
}

#[cfg(test)]
pub(crate) mod tests;
