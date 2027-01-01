use super::*;
use crate::app::platform::app_state::AppState;
use crate::repository::library::library_album_repository::LibraryAlbumRepository;
use crate::repository::library::library_genre_repository::LibraryGenreRepository;

/// Deux albums de deux titres : « a » par Ana (jazz), « b » par Bo (rock).
async fn library() -> AppState {
    let state = AppState::new("sqlite::memory:").await.unwrap();
    for sql in [
        "INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')",
        "INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L')",
        "INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('a', 'Ana', 'ana', 'Ana'), ('b', 'Bo', 'bo', 'Bo')",
        "INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized, album_dir) VALUES ('a', 1, 'a', 'A', 'a', '/a'), ('b', 1, 'b', 'B', 'b', '/b'), ('vide', 1, 'b', 'C', 'c', '/c')",
    ] {
        sqlx::query(sql).execute(&state.pool).await.unwrap();
    }
    for (i, (album, genre, bits, plays)) in [("a", "Jazz", 16, 2), ("a", "Jazz", 24, 0), ("b", "Rock", 16, 7), ("b", "Rock", 16, 0)].into_iter().enumerate() {
        let i = i as i64 + 1;
        sqlx::query("INSERT INTO library_cache (id, path, genre, audio_format, bits_per_sample, sample_rate, bitrate) VALUES (?, '/' || ?, ?, 'FLAC', ?, 44100, 900)")
            .bind(i).bind(i).bind(genre).bind(bits).execute(&state.pool).await.unwrap();
        sqlx::query("INSERT INTO library_files (id, library_id, cache_id, path, filename, size) VALUES ('f' || ?1, 1, ?1, '/' || ?1, 'x', 10)").bind(i).execute(&state.pool).await.unwrap();
        sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, cache_id, artist_id, library_album_id, title, title_normalized, duration, play_count) VALUES ('t' || ?1, 1, 'f' || ?1, ?1, ?2, ?2, 'Titre ' || ?1, 'x', 100, ?3)")
            .bind(i).bind(album).bind(plays).execute(&state.pool).await.unwrap();
    }
    state
}

#[tokio::test]
async fn the_most_played_tracks_come_with_their_artist() {
    let state = library().await;
    let top = LibraryStatsRepository::get_top_played(&state.pool, 1).await;
    let top: Vec<_> = top.iter().map(|(title, artist, plays, _)| (title.as_str(), artist.as_str(), *plays)).collect();
    assert_eq!(top, [("Titre 3", "Bo", 7), ("Titre 1", "Ana", 2)]);
}

/// Les totaux de l'accueil ne lisent que l'index, jamais les tags (#137).
#[tokio::test]
async fn whole_library_reads_stay_in_the_scan_index() {
    let state = library().await;
    let plan: Vec<(i64, i64, i64, String)> = sqlx::query_as(
        "EXPLAIN QUERY PLAN SELECT id, library_album_id, cache_id, file_id, artist_id, duration, bitrate, sample_rate, play_count, last_played_at FROM library_tracks WHERE library_id = 1",
    )
    .fetch_all(&state.pool)
    .await
    .unwrap();
    assert!(plan[0].3.contains("COVERING INDEX idx_lt_scan"), "{plan:?}");
}

#[tokio::test]
async fn albums_and_genres_keep_their_totals() {
    let state = library().await;
    let albums = LibraryAlbumRepository::find_all_albums_by_library_id(&state.pool, 1, None).await.unwrap();
    let totals: Vec<_> = albums.iter().map(|a| (a.id.as_str(), a.total_tracks, a.total_duration, a.max_bits)).collect();
    assert_eq!(totals, [("a", 2, 200.0, Some(24)), ("b", 2, 200.0, Some(16)), ("vide", 0, 0.0, None)]);
    assert_eq!(albums[0].qualities.0.iter().map(|q| q.tracks).collect::<Vec<_>>(), [1, 1], "un titre par qualité");
    let two = |name: &str| (name.to_string(), 2);
    assert_eq!(LibraryStatsRepository::get_top_genres(&state.pool, 1).await, [two("Jazz"), two("Rock")]);
    assert_eq!(LibraryStatsRepository::get_top_artists(&state.pool, 1).await.len(), 2);
    assert_eq!(LibraryGenreRepository::find_mix_genres(&state.pool, 1, 2, 1).await.unwrap(), [("Jazz".to_string(), 2, 1), ("Rock".to_string(), 2, 1)]);
}
