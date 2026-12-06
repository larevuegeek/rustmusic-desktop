//! Non-régression des genres : les résultats de toutes les requêtes de genre sur une copie
//! d'une vraie base, à comparer avant et après un changement. Ignoré par défaut :
//!
//! `RUSTMUSIC_GENRE_BASELINE=<photo.db> RUSTMUSIC_GENRE_DUMP=<sortie.json> cargo test genre_dump -- --ignored`
//!
//! La photo n'est jamais ouverte : elle est recopiée à côté de la sortie, qui doit être dans
//! un dossier de travail (`scratchpad`).

use super::library_artist_repository::LibraryArtistRepository;
use super::library_genre_repository::LibraryGenreRepository;
use super::library_stats_repository::LibraryStatsRepository;
use super::library_track_repository::{LibraryTrackRepository, TrackFilters};
use serde_json::{json, Value};

/// Liste triée : l'ordre à égalité de compte n'est garanti par aucune requête.
fn sorted<T: serde::Serialize>(items: impl IntoIterator<Item = T>) -> Value {
    let mut v: Vec<String> = items.into_iter().map(|x| serde_json::to_string(&x).unwrap()).collect();
    v.sort();
    json!(v)
}

#[tokio::test]
#[ignore]
async fn genre_dump() {
    let base = std::env::var("RUSTMUSIC_GENRE_BASELINE").expect("RUSTMUSIC_GENRE_BASELINE");
    let out = std::env::var("RUSTMUSIC_GENRE_DUMP").expect("RUSTMUSIC_GENRE_DUMP");
    assert!(out.replace('\\', "/").contains("scratchpad"), "sortie hors du dossier de travail : {out}");
    let work = format!("{out}.db");
    for ext in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{work}{ext}"));
    }
    std::fs::copy(&base, &work).expect("copie de la photo");
    let url = format!("sqlite:{}?mode=rwc", work.replace('\\', "/"));
    let state = crate::app::platform::app_state::AppState::new(&url).await.expect("base");
    let pool = &state.pool;

    let libraries: Vec<i64> = sqlx::query_scalar("SELECT DISTINCT library_id FROM library_tracks ORDER BY 1").fetch_all(pool).await.unwrap();
    let mut dump = serde_json::Map::new();
    for lib in libraries {
        let mut d = serde_json::Map::new();
        let genres = LibraryGenreRepository::find_all_genres(pool, lib).await.unwrap();
        d.insert("genres".into(), sorted(&genres));
        d.insert("covers".into(), sorted(LibraryGenreRepository::find_all_covers(pool, lib).await));
        d.insert("top_artists".into(), sorted(LibraryGenreRepository::find_top_artists(pool, lib).await));
        d.insert("mix_genres".into(), sorted(LibraryGenreRepository::find_mix_genres(pool, lib, 1, 1).await.unwrap()));
        d.insert("count_genres".into(), json!(LibraryStatsRepository::count_genres(pool, lib).await));
        // Les dix premiers : à égalité au dixième rang, le nom retenu n'est pas garanti.
        let top = LibraryStatsRepository::get_top_genres(pool, lib).await;
        let last = top.last().map(|t| t.1).unwrap_or(0);
        d.insert("top_genres_counts".into(), json!(top.iter().map(|t| t.1).collect::<Vec<_>>()));
        d.insert("top_genres_names".into(), sorted(top.iter().filter(|t| t.1 > last).map(|t| t.0.clone())));

        let mut per_genre = serde_json::Map::new();
        for (name, ..) in &genres {
            let mut g = serde_json::Map::new();
            let by_genre = LibraryTrackRepository::find_tracks_by_genre(pool, lib, name).await.unwrap();
            g.insert("tracks".into(), sorted(by_genre.iter().map(|t| t.id.clone())));
            let extra = TrackFilters { genre: Some(name), ..Default::default() };
            let (page, total) = LibraryTrackRepository::find_tracks_paginated(pool, lib, 0, 1_000_000, "lt.title_normalized", None, "ASC", None, false, &extra).await.unwrap();
            g.insert("tab_total".into(), json!(total));
            g.insert("tab_tracks".into(), sorted(page.iter().map(|t| t.id.clone())));
            let letters = LibraryTrackRepository::find_title_letter_offsets(pool, lib, false, None, false, &extra).await.unwrap();
            g.insert("letters".into(), json!(letters));
            per_genre.insert(name.to_lowercase(), Value::Object(g));
        }
        d.insert("per_genre".into(), Value::Object(per_genre));

        // Artistes proches : tirés au hasard, donc tous (limite haute) et triés.
        let artists: Vec<String> = sqlx::query_scalar("SELECT DISTINCT artist_id FROM library_albums WHERE library_id = ? AND genre IS NOT NULL ORDER BY 1 LIMIT 150")
            .bind(lib)
            .fetch_all(pool)
            .await
            .unwrap();
        let mut similar = serde_json::Map::new();
        for a in artists {
            let rows = LibraryArtistRepository::find_similar_artists(pool, lib, &a, 100_000).await.unwrap();
            similar.insert(a, sorted(rows.iter().map(|r| r.id.clone())));
        }
        d.insert("similar_artists".into(), Value::Object(similar));
        dump.insert(lib.to_string(), Value::Object(d));
    }
    std::fs::write(&out, serde_json::to_string_pretty(&dump).unwrap()).expect("écriture");
    state.pool.close().await;
}
