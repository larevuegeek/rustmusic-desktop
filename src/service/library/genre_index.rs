//! Table `library_track_genres` : les genres de chaque piste, découpés selon le réglage.
//!
//! Des déclencheurs la tiennent à jour à chaque écriture de piste ou de tag, quel que soit le
//! chemin (scan, édition, synchro, suppression). Ils portent les séparateurs dans leur texte :
//! changer de séparateurs les recrée et reconstruit la table. Au démarrage, `ensure` vérifie
//! qu'ils sont là et à jour ; une migration qui reconstruit une table peut les avoir emportés.

use sqlx::SqlitePool;

use crate::core::smart_playlist::rules::{Node, Op, SmartRules, Value};
use crate::helper::library::genre_split::{clean_delimiters, genre_split_sql_with, set_delimiters, split_genres_with, ALLOWED, DELIMITERS_KEY};
use crate::repository::settings::settings_repository::SettingsRepository;

/// Séparateurs d'une nouvelle installation. `/` coupe aussi « Singer/Songwriter » : il se
/// choisit, il n'est pas imposé.
pub const DEFAULT_DELIMITERS: &str = ";";
/// La question « séparer les genres ? » a eu sa réponse.
pub const ASKED_KEY: &str = "genre_split_asked";

/// Format de la table et des déclencheurs : l'augmenter force une reconstruction.
const VERSION: u32 = 1;
const MARKER_KEY: &str = "genre_index";
const TRIGGERS: [&str; 6] = [
    "trg_ltg_track_insert",
    "trg_ltg_track_update",
    "trg_ltg_track_delete",
    "trg_ltg_cache_insert",
    "trg_ltg_cache_update",
    "trg_ltg_cache_delete",
];

fn marker(delimiters: &str) -> String {
    format!("{VERSION}:{delimiters}")
}

/// Remplit la table pour les pistes que `condition` retient (alias `lt`). Une ligne par genre
/// et par piste, la première orthographe d'un tag gardée.
fn insert_sql(delimiters: &str, condition: &str) -> String {
    let (source, name) = genre_split_sql_with("lc.genre", delimiters);
    format!(
        "INSERT OR IGNORE INTO library_track_genres (track_id, library_id, name, k)
         SELECT track_id, library_id, name, k FROM (
             SELECT lt.id AS track_id, lt.library_id AS library_id, {name} AS name, LOWER({name}) AS k, MIN(gs.key) AS position
             FROM library_tracks lt
             JOIN library_cache lc ON lc.id = lt.cache_id
             JOIN {source}
             WHERE {condition} AND lc.genre IS NOT NULL AND lc.genre != '' AND {name} IS NOT NULL
             GROUP BY lt.id, LOWER({name})
         )"
    )
}

/// Pistes d'une ligne de `library_cache`.
fn tracks_of(cache_id: &str) -> String {
    format!("SELECT id FROM library_tracks WHERE cache_id = {cache_id}")
}

fn trigger_sql(delimiters: &str) -> Vec<String> {
    let for_track = insert_sql(delimiters, "lt.id = NEW.id");
    let for_cache = insert_sql(delimiters, "lt.cache_id = NEW.id");
    vec![
        // Un `INSERT OR REPLACE` remplace la piste sans passer par la suppression : on efface d'abord.
        format!(
            "CREATE TRIGGER trg_ltg_track_insert AFTER INSERT ON library_tracks BEGIN
                 DELETE FROM library_track_genres WHERE track_id = NEW.id;
                 {for_track};
             END"
        ),
        format!(
            "CREATE TRIGGER trg_ltg_track_update AFTER UPDATE OF id, library_id, cache_id ON library_tracks
             WHEN OLD.id IS NOT NEW.id OR OLD.library_id IS NOT NEW.library_id OR OLD.cache_id IS NOT NEW.cache_id BEGIN
                 DELETE FROM library_track_genres WHERE track_id IN (OLD.id, NEW.id);
                 {for_track};
             END"
        ),
        "CREATE TRIGGER trg_ltg_track_delete AFTER DELETE ON library_tracks BEGIN
             DELETE FROM library_track_genres WHERE track_id = OLD.id;
         END"
        .to_string(),
        format!(
            "CREATE TRIGGER trg_ltg_cache_insert AFTER INSERT ON library_cache BEGIN
                 DELETE FROM library_track_genres WHERE track_id IN ({});
                 {for_cache};
             END",
            tracks_of("NEW.id")
        ),
        format!(
            "CREATE TRIGGER trg_ltg_cache_update AFTER UPDATE OF id, genre ON library_cache
             WHEN OLD.id IS NOT NEW.id OR OLD.genre IS NOT NEW.genre BEGIN
                 DELETE FROM library_track_genres WHERE track_id IN ({}) OR track_id IN ({});
                 {for_cache};
             END",
            tracks_of("OLD.id"),
            tracks_of("NEW.id")
        ),
        format!(
            "CREATE TRIGGER trg_ltg_cache_delete AFTER DELETE ON library_cache BEGIN
                 DELETE FROM library_track_genres WHERE track_id IN ({});
             END",
            tracks_of("OLD.id")
        ),
    ]
}

/// Les séparateurs enregistrés. Une bibliothèque d'avant la séparation a un réglage vide (posé
/// par la migration) ; sans réglage, c'est une nouvelle installation.
pub async fn load_delimiters(pool: &SqlitePool) -> String {
    match SettingsRepository::get(pool, DELIMITERS_KEY).await.ok().flatten() {
        Some(stored) => clean_delimiters(&stored),
        None => DEFAULT_DELIMITERS.to_string(),
    }
}

/// Retire les déclencheurs : avant les migrations, qui pourraient reconstruire une table qu'ils
/// lisent (SQLite refuse alors de renommer). `ensure` les remet ensuite.
pub async fn drop_triggers(pool: &SqlitePool) {
    for name in TRIGGERS {
        if let Err(e) = sqlx::query(sqlx::AssertSqlSafe(format!("DROP TRIGGER IF EXISTS {name}"))).execute(pool).await {
            log::warn!("Genres : déclencheur {name} non retiré : {e}");
        }
    }
}

/// Vrai si la table ne reflète pas ces séparateurs : marqueur différent ou déclencheur absent.
pub async fn needs_rebuild(pool: &SqlitePool, delimiters: &str) -> Result<bool, sqlx::Error> {
    let stored = SettingsRepository::get(pool, MARKER_KEY).await?;
    if stored.as_deref() != Some(marker(delimiters).as_str()) {
        return Ok(true);
    }
    let present: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type = 'trigger' AND name LIKE 'trg\\_ltg\\_%' ESCAPE '\\'")
        .fetch_one(pool)
        .await?;
    Ok(present != TRIGGERS.len() as i64)
}

/// Recrée les déclencheurs et remplit la table, en une transaction. Nombre de lignes écrites.
pub async fn rebuild(pool: &SqlitePool, delimiters: &str) -> Result<u64, sqlx::Error> {
    let delimiters = clean_delimiters(delimiters);
    let mut tx = pool.begin().await?;
    for name in TRIGGERS {
        sqlx::query(sqlx::AssertSqlSafe(format!("DROP TRIGGER IF EXISTS {name}"))).execute(&mut *tx).await?;
    }
    for sql in trigger_sql(&delimiters) {
        sqlx::query(sqlx::AssertSqlSafe(sql)).execute(&mut *tx).await?;
    }
    sqlx::query("DELETE FROM library_track_genres").execute(&mut *tx).await?;
    let written = sqlx::query(sqlx::AssertSqlSafe(insert_sql(&delimiters, "1 = 1"))).execute(&mut *tx).await?.rows_affected();
    SettingsRepository::set(&mut *tx, MARKER_KEY, &marker(&delimiters)).await?;
    tx.commit().await?;
    Ok(written)
}

/// Au démarrage : charge les séparateurs, puis reconstruit la table si elle n'est pas à jour.
/// `Some(lignes)` après une reconstruction.
pub async fn ensure(pool: &SqlitePool) -> Result<Option<u64>, sqlx::Error> {
    let delimiters = load_delimiters(pool).await;
    set_delimiters(&delimiters);
    if !needs_rebuild(pool, &delimiters).await? {
        return Ok(None);
    }
    rebuild(pool, &delimiters).await.map(Some)
}

/// Tags qu'un autre séparateur permis découperait davantage que ceux choisis, avec leur nombre
/// de pistes, les plus fréquents d'abord.
pub async fn detect_combined(pool: &SqlitePool, delimiters: &str) -> Result<Vec<(String, i64)>, sqlx::Error> {
    let any: Vec<String> = ALLOWED.chars().map(|c| format!("instr(lc.genre, '{c}') > 0")).collect();
    let rows: Vec<(String, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT lc.genre, COUNT(*) AS n FROM library_tracks lt
         JOIN library_cache lc ON lc.id = lt.cache_id
         WHERE lc.genre IS NOT NULL AND ({})
         GROUP BY lc.genre ORDER BY n DESC, lc.genre",
        any.join(" OR ")
    )))
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .filter(|(raw, _)| split_genres_with(raw, ALLOWED).len() > split_genres_with(raw, delimiters).len())
        .collect())
}

/// « Genre est Jazz; Funk » : une fois le tag découpé, aucune piste n'a plus ce genre.
/// « contient » garde les mêmes pistes. Vrai si la règle a changé.
fn keep_combined_rules(node: &mut Node, delimiters: &str) -> bool {
    match node {
        Node::Group(g) => g.rules.iter_mut().fold(false, |changed, n| keep_combined_rules(n, delimiters) | changed),
        Node::Rule(r) => {
            let combined = matches!(&r.value, Some(Value::Text(v)) if split_genres_with(v, delimiters).len() > 1);
            let op = match r.op {
                Op::Is => Op::Contains,
                Op::IsNot => Op::NotContains,
                _ => return false,
            };
            if r.field != "genre" || !combined {
                return false;
            }
            r.op = op;
            true
        }
    }
}

/// Playlists intelligentes dont une règle visait un genre combiné. Nombre de playlists revues.
pub async fn convert_smart_rules(pool: &SqlitePool, delimiters: &str) -> Result<usize, sqlx::Error> {
    let all: Vec<(i64, String)> = sqlx::query_as("SELECT id, rules FROM playlists WHERE is_smart = 1 AND rules IS NOT NULL").fetch_all(pool).await?;
    let mut changed = 0;
    for (id, json) in all {
        let Ok(mut rules) = serde_json::from_str::<SmartRules>(&json) else { continue };
        let mut root = Node::Group(rules.root);
        let touched = keep_combined_rules(&mut root, delimiters);
        let Node::Group(g) = root else { continue };
        rules.root = g;
        if !touched {
            continue;
        }
        let Ok(json) = serde_json::to_string(&rules) else { continue };
        sqlx::query("UPDATE playlists SET rules = ? WHERE id = ?").bind(json).bind(id).execute(pool).await?;
        changed += 1;
    }
    Ok(changed)
}

/// Enregistre les séparateurs choisis, reconstruit la table et revoit les playlists intelligentes.
pub async fn apply_delimiters(pool: &SqlitePool, delimiters: &str) -> Result<u64, sqlx::Error> {
    let delimiters = clean_delimiters(delimiters);
    SettingsRepository::set(pool, DELIMITERS_KEY, &delimiters).await?;
    SettingsRepository::set(pool, ASKED_KEY, "1").await?;
    let written = rebuild(pool, &delimiters).await?;
    set_delimiters(&delimiters);
    if !delimiters.is_empty() {
        match convert_smart_rules(pool, &delimiters).await {
            Ok(0) => {}
            Ok(n) => log::info!("🏷️ Playlists intelligentes revues pour les genres séparés : {n}"),
            Err(e) => log::warn!("Playlists intelligentes et genres séparés : {e}"),
        }
    }
    Ok(written)
}
