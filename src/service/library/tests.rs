use sqlx::sqlite::SqlitePoolOptions;
use sqlx::SqlitePool;

use super::genre_index::{drop_triggers, ensure, needs_rebuild, rebuild};

async fn base() -> SqlitePool {
    let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
    sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')").execute(&pool).await.unwrap();
    sqlx::query("INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L'), (2, 1, 'M')").execute(&pool).await.unwrap();
    pool
}

async fn add_track(pool: &SqlitePool, n: i64, library: i64, genre: Option<&str>) {
    let path = format!("S:/m/{n}.flac");
    sqlx::query("INSERT INTO library_cache (id, path, genre, duration) VALUES (?, ?, ?, 200)").bind(n).bind(&path).bind(genre).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO library_files (id, library_id, cache_id, path, filename, extension, size, status) VALUES (?, ?, ?, ?, 'x.flac', 'flac', 1, 'ok')")
        .bind(format!("f{n}")).bind(library).bind(n).bind(&path).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, cache_id, title, title_normalized, duration) VALUES (?, ?, ?, ?, 't', 't', 200)")
        .bind(format!("t{n}")).bind(library).bind(format!("f{n}")).bind(n).execute(pool).await.unwrap();
}

/// Lignes de la table, triées : (piste, bibliothèque, nom, clé).
async fn rows(pool: &SqlitePool) -> Vec<(String, i64, String, String)> {
    sqlx::query_as("SELECT track_id, library_id, name, k FROM library_track_genres ORDER BY track_id, k").fetch_all(pool).await.unwrap()
}

fn row(track: &str, library: i64, name: &str) -> (String, i64, String, String) {
    (track.into(), library, name.into(), name.to_ascii_lowercase())
}

async fn trigger_sql(pool: &SqlitePool) -> Vec<(String, String)> {
    let all: Vec<(String, String)> = sqlx::query_as("SELECT name, sql FROM sqlite_master WHERE type = 'trigger' AND name LIKE 'trg_ltg_%' ORDER BY name")
        .fetch_all(pool)
        .await
        .unwrap();
    all.into_iter().map(|(n, s)| (n, s.split_whitespace().collect::<Vec<_>>().join(" "))).collect()
}

/// Les déclencheurs de la migration sont ceux que l'application pose sans séparateur : les
/// tests et une base fraîchement migrée se comportent comme l'application.
#[tokio::test]
async fn migration_triggers_match_the_generated_ones() {
    let pool = base().await;
    let migrated = trigger_sql(&pool).await;
    assert_eq!(migrated.len(), 6);
    rebuild(&pool, "").await.unwrap();
    assert_eq!(trigger_sql(&pool).await, migrated);
}

async fn setting(pool: &SqlitePool, key: &str) -> Option<String> {
    sqlx::query_scalar("SELECT value FROM settings WHERE key = ?").bind(key).fetch_optional(pool).await.unwrap()
}

/// Installation neuve : séparation d'office, question jamais posée. Bibliothèque déjà
/// remplie : genres entiers comme avant, question en attente.
#[tokio::test]
async fn only_an_existing_library_is_asked() {
    let fresh = base().await;
    assert_eq!(setting(&fresh, super::genre_index::ASKED_KEY).await.as_deref(), Some("1"));
    assert_eq!(setting(&fresh, "genre_delimiters").await, None);

    let pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    let mut migrator = sqlx::migrate!("./SQL/");
    let all = migrator.migrations.clone();
    let genres = all.iter().position(|m| m.version == 202612050001).unwrap();
    migrator.migrations = all[..genres].to_vec().into();
    migrator.run(&pool).await.unwrap();
    sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')").execute(&pool).await.unwrap();
    sqlx::query("INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L')").execute(&pool).await.unwrap();
    add_track(&pool, 1, 1, Some("Jazz; Funk")).await;
    migrator.migrations = all;
    migrator.run(&pool).await.unwrap();
    assert_eq!(setting(&pool, super::genre_index::ASKED_KEY).await, None);
    assert_eq!(setting(&pool, "genre_delimiters").await.as_deref(), Some(""));
}

#[tokio::test]
async fn every_write_path_keeps_the_table_in_step() {
    let pool = base().await;
    rebuild(&pool, ";/").await.unwrap();

    // Nouvelle piste ; tag vide ou absent : aucun genre.
    add_track(&pool, 1, 1, Some("Jazz; Funk/jazz")).await;
    add_track(&pool, 2, 1, Some("")).await;
    add_track(&pool, 3, 2, None).await;
    assert_eq!(rows(&pool).await, [row("t1", 1, "Funk"), row("t1", 1, "Jazz")]);

    // Tag modifié (édition, rescan), et tag qui apparaît.
    sqlx::query("UPDATE library_cache SET genre = 'Soul' WHERE id = 1").execute(&pool).await.unwrap();
    sqlx::query("UPDATE library_cache SET genre = 'Rock' WHERE id = 3").execute(&pool).await.unwrap();
    assert_eq!(rows(&pool).await, [row("t1", 1, "Soul"), row("t3", 2, "Rock")]);

    // Upsert du scan : même chemin, tag changé.
    sqlx::query("INSERT INTO library_cache (path, genre) VALUES ('S:/m/1.flac', 'Blues;Pop') ON CONFLICT(path) DO UPDATE SET genre = excluded.genre")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(rows(&pool).await[..2], [row("t1", 1, "Blues"), row("t1", 1, "Pop")]);

    // La piste change de fiche, puis de bibliothèque.
    sqlx::query("UPDATE library_tracks SET cache_id = 3 WHERE id = 't2'").execute(&pool).await.unwrap();
    sqlx::query("UPDATE library_tracks SET library_id = 2 WHERE id = 't1'").execute(&pool).await.unwrap();
    assert_eq!(rows(&pool).await, [row("t1", 2, "Blues"), row("t1", 2, "Pop"), row("t2", 1, "Rock"), row("t3", 2, "Rock")]);

    // Remplacement d'une piste par `INSERT OR REPLACE`.
    sqlx::query("INSERT OR REPLACE INTO library_tracks (id, library_id, file_id, cache_id, title, title_normalized) VALUES ('t2', 1, 'f2', 2, 't', 't')")
        .execute(&pool)
        .await
        .unwrap();
    assert!(!rows(&pool).await.iter().any(|r| r.0 == "t2"));

    // Fiche supprimée (la piste perd son tag), piste supprimée, bibliothèque supprimée.
    sqlx::query("DELETE FROM library_cache WHERE id = 3").execute(&pool).await.unwrap();
    assert!(!rows(&pool).await.iter().any(|r| r.0 == "t3"));
    add_track(&pool, 4, 1, Some("Electro")).await;
    sqlx::query("DELETE FROM library_tracks WHERE id = 't4'").execute(&pool).await.unwrap();
    assert!(!rows(&pool).await.iter().any(|r| r.0 == "t4"));
    sqlx::query("DELETE FROM library WHERE id = 2").execute(&pool).await.unwrap();
    assert!(rows(&pool).await.is_empty());
}

#[tokio::test]
async fn a_rebuild_follows_the_delimiters_and_ensure_repairs() {
    let pool = base().await;
    add_track(&pool, 1, 1, Some("Jazz; Funk")).await;
    add_track(&pool, 2, 1, Some("Film, Bandes originales")).await;
    // Migration : sans séparateur, le tag entier.
    assert_eq!(rows(&pool).await, [row("t1", 1, "Jazz; Funk"), row("t2", 1, "Film, Bandes originales")]);

    // Réglage vide (bibliothèque d'avant) : rien ne change, mais le marqueur est posé une fois.
    crate::repository::settings::settings_repository::SettingsRepository::set(&pool, "genre_delimiters", "").await.unwrap();
    assert!(ensure(&pool).await.unwrap().is_some());
    assert_eq!(ensure(&pool).await.unwrap(), None);
    assert_eq!(rows(&pool).await.len(), 2);

    // Séparateurs choisis : la table est reconstruite. (`rebuild` plutôt que `ensure`, qui
    // changerait les séparateurs de tout le processus de test.)
    assert_eq!(rebuild(&pool, ";").await.unwrap(), 3);
    assert!(!needs_rebuild(&pool, ";").await.unwrap());
    assert!(needs_rebuild(&pool, "").await.unwrap());
    assert_eq!(rows(&pool).await, [row("t1", 1, "Funk"), row("t1", 1, "Jazz"), row("t2", 1, "Film, Bandes originales")]);

    // Déclencheurs emportés (migration) : il faut reconstruire, et la reconstruction rattrape
    // ce qui a changé entre-temps.
    drop_triggers(&pool).await;
    assert!(needs_rebuild(&pool, ";").await.unwrap());
    sqlx::query("UPDATE library_cache SET genre = 'Rock' WHERE id = 2").execute(&pool).await.unwrap();
    assert_eq!(rows(&pool).await[2], row("t2", 1, "Film, Bandes originales"));
    assert_eq!(rebuild(&pool, ";").await.unwrap(), 3);
    assert_eq!(rows(&pool).await[2], row("t2", 1, "Rock"));
}

#[tokio::test]
async fn combined_genres_are_those_another_delimiter_would_split() {
    let pool = base().await;
    for (n, genre) in [(1, "Rap/Hip Hop"), (2, "Rap/Hip Hop"), (3, "Jazz; Funk"), (4, "Rock"), (5, "Singer/Songwriter")] {
        add_track(&pool, n, 1, Some(genre)).await;
    }
    let names = |found: Vec<(String, i64)>| found.into_iter().map(|(g, n)| format!("{g}:{n}")).collect::<Vec<_>>();
    use super::genre_index::detect_combined;
    assert_eq!(names(detect_combined(&pool, "").await.unwrap()), ["Rap/Hip Hop:2", "Jazz; Funk:1", "Singer/Songwriter:1"]);
    assert_eq!(names(detect_combined(&pool, ";").await.unwrap()), ["Rap/Hip Hop:2", "Singer/Songwriter:1"]);
    assert!(detect_combined(&pool, ";/").await.unwrap().is_empty());
}

/// « Genre est Jazz; Funk » devient « contient » : la playlist garde ses morceaux.
#[tokio::test]
async fn smart_rules_on_a_combined_genre_keep_their_tracks() {
    let pool = base().await;
    let rules = r#"{"match":"all","rules":[{"field":"genre","op":"is","value":"Jazz; Funk"},{"field":"genre","op":"is","value":"Rock"},{"match":"any","rules":[{"field":"genre","op":"is_not","value":"Pop;Soul"},{"field":"genre","op":"is","value":"A/B"}]}]}"#;
    sqlx::query("INSERT INTO playlists (profil_id, name, is_smart, rules) VALUES (1, 'p', 1, ?), (1, 'q', 1, ?)")
        .bind(rules)
        .bind(r#"{"match":"all","rules":[{"field":"genre","op":"is","value":"Rock"}]}"#)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(super::genre_index::convert_smart_rules(&pool, ";").await.unwrap(), 1);
    let stored: String = sqlx::query_scalar("SELECT rules FROM playlists WHERE name = 'p'").fetch_one(&pool).await.unwrap();
    let ops: Vec<String> = stored.match_indices("\"op\":\"").map(|(i, _)| stored[i + 6..].split('"').next().unwrap().to_string()).collect();
    assert_eq!(ops, ["contains", "is", "not_contains", "is"]);
}
