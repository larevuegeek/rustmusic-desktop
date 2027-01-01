//! Évaluation d'une playlist intelligente contre la bibliothèque.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use sqlx::{Sqlite, SqlitePool};

use super::field::TRACK_FROM;
use super::rules::{build_order, build_where, Bind, SmartRules};
use crate::query::playlist::playlist_track_row::PlaylistTrackRow;

/// Colonnes rendues, dans la forme qu'attend `PlaylistTrackRow`.
///
/// Les trois premières n'existent pas ici : le contenu d'une playlist
/// intelligente n'est pas rangé dans `playlist_items`, il est calculé.
///
/// `playlist_item_id` vaut zéro — il n'y a pas de ligne à retirer, et
/// l'interface le lit ainsi. `sort_index` vaut zéro aussi, et c'est un choix :
/// une playlist intelligente n'a **pas** de position enregistrée. L'ordre est
/// celui que la requête rend, et le rendre par une numérotation donnerait
/// l'illusion d'un rang qu'on pourrait modifier. Un `ROW_NUMBER() OVER ()`
/// aurait de surcroît numéroté dans l'ordre du balayage, pas dans l'ordre
/// trié — un numéro faux valant moins que pas de numéro.
const SELECT: &str = "\
    SELECT
        0                    AS playlist_item_id,
        ?                    AS playlist_id,
        0                    AS sort_index,
        lt.id                AS library_track_id,
        lt.title             AS title,
        COALESCE(lt.duration, lc.duration) AS duration,
        lt.play_count        AS play_count,
        lt.track_number      AS track_number,
        lt.disc_number       AS disc_number,
        la.id                AS album_id,
        la.title             AS album_title,
        a.id                 AS artist_id,
        a.name               AS artist_name,
        lf.path              AS path,
        lc.thumbnail_path    AS thumbnail_path";

/// Nombre de morceaux au-delà duquel on cesse d'en rendre.
///
/// Une règle mal posée — « durée supérieure à 0 » — désigne toute la
/// bibliothèque. Sans borne, l'interface recevrait quatorze mille lignes d'un
/// coup. La coupe explicite de l'utilisateur, quand elle existe, passe avant.
const CEILING: i64 = 5000;

fn bind_args<'q>(
    mut q: sqlx::query::QueryAs<'q, Sqlite, PlaylistTrackRow, sqlx::sqlite::SqliteArguments>,
    binds: &'q [Bind],
) -> sqlx::query::QueryAs<'q, Sqlite, PlaylistTrackRow, sqlx::sqlite::SqliteArguments> {
    for b in binds {
        q = match b {
            Bind::Text(s) => q.bind(s),
            Bind::Number(n) => q.bind(*n),
        };
    }
    q
}

/// Restriction aux bibliothèques d'une source ; son paramètre suit ceux des règles.
fn source_filter(source: Option<i64>) -> String {
    match source {
        Some(_) => format!(" AND lt.library_id IN ({})", crate::core::remote::LIBRARIES_OF_SOURCE),
        None => String::new(),
    }
}

/// Graine du tri au hasard de chaque playlist, tirée à la première évaluation : la
/// playlist garde le même tirage d'une ouverture à l'autre, jusqu'à `new_draw`.
fn draws() -> &'static Mutex<HashMap<i64, u32>> {
    static DRAWS: OnceLock<Mutex<HashMap<i64, u32>>> = OnceLock::new();
    DRAWS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn draw_seed(playlist_id: i64) -> u32 {
    let mut map = draws().lock().unwrap_or_else(|e| e.into_inner());
    *map.entry(playlist_id).or_insert_with(fresh_seed)
}

fn fresh_seed() -> u32 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9);
    (nanos ^ (nanos >> 29)) as u32
}

/// Oublie le tirage de la playlist : la prochaine évaluation en fait un autre.
pub fn new_draw(playlist_id: i64) {
    draws().lock().unwrap_or_else(|e| e.into_inner()).remove(&playlist_id);
}

/// Rend les morceaux qui satisfont les règles ; `source` : celle de la playlist (`None` : toutes).
pub async fn evaluate(
    pool: &SqlitePool,
    playlist_id: i64,
    rules: &SmartRules,
    source: Option<i64>,
) -> Result<Vec<PlaylistTrackRow>, String> {
    let filtre = build_where(rules)?;
    let (order, order_binds) = build_order(&rules.limit, draw_seed(playlist_id))?;

    // Le plafond ne s'ajoute que si l'utilisateur n'a pas déjà coupé.
    let ceiling = if order.contains(" LIMIT ") {
        String::new()
    } else {
        format!(" LIMIT {CEILING}")
    };

    let sql = format!("{SELECT}\n{TRACK_FROM}\nWHERE ({}){}{order}{ceiling}", filtre.sql, source_filter(source));

    // L'ordre des liaisons suit celui des `?` dans le texte : l'identifiant de
    // playlist du SELECT, puis les valeurs du WHERE, puis celles de l'ORDER BY.
    let mut q = sqlx::query_as::<_, PlaylistTrackRow>(sqlx::AssertSqlSafe(sql)).bind(playlist_id);
    q = bind_args(q, &filtre.binds);
    if let Some(s) = source {
        q = q.bind(s);
    }
    q = bind_args(q, &order_binds);

    q.fetch_all(pool)
        .await
        .map_err(|e| format!("DB error: rules evaluation: {e}"))
}

/// Compte les morceaux retenus, sans les rapporter.
///
/// Sert l'aperçu pendant qu'on compose les règles : montrer le nombre à chaque
/// frappe coûterait cher si l'on rapatriait les lignes.
pub async fn count(pool: &SqlitePool, rules: &SmartRules, source: Option<i64>) -> Result<i64, String> {
    let filtre = build_where(rules)?;

    // La coupe ne s'applique pas au comptage : on veut savoir combien de
    // morceaux répondent aux règles, pas combien seront affichés.
    let sql = format!("SELECT COUNT(*)\n{TRACK_FROM}\nWHERE ({}){}", filtre.sql, source_filter(source));

    let mut q = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(sql));
    for b in &filtre.binds {
        q = match b {
            Bind::Text(s) => q.bind(s.clone()),
            Bind::Number(n) => q.bind(*n),
        };
    }
    if let Some(s) = source {
        q = q.bind(s);
    }

    q.fetch_one(pool)
        .await
        .map_err(|e| format!("DB error: count: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::smart_playlist::rules::{Group, Limit, Match, Node, Op, Rule, Value};
    use sqlx::sqlite::SqlitePoolOptions;

    async fn base() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("base mémoire");
        sqlx::migrate!("./SQL/").run(&pool).await.expect("migrations");

        // `OR IGNORE` : les migrations posent déjà un profil par défaut, et
        // s'appuyer dessus rendrait le test dépendant de son contenu.
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')")
            .execute(&pool)
            .await
            .expect("profil");
        sqlx::query("INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L')")
            .execute(&pool)
            .await
            .expect("bibliothèque");
        pool
    }

    /// Pose une piste complète. `tags` est le JSON du fichier, comme au scan.
    #[allow(clippy::too_many_arguments)]
    async fn insert_track(
        pool: &SqlitePool,
        id: &str,
        title: &str,
        artist_name: &str,
        genre: &str,
        note: Option<f64>,
        listens: i64,
        tags: Option<&str>,
    ) {
        let aid = format!("a-{}", artist_name.to_lowercase());
        sqlx::query(
            "INSERT OR IGNORE INTO artists (id, name, name_normalized, sort_name)
             VALUES (?, ?, ?, ?)",
        )
        .bind(&aid)
        .bind(artist_name)
        .bind(artist_name.to_lowercase())
        .bind(artist_name)
        .execute(pool)
        .await
        .expect("artiste");

        let path_part = format!("S:/m/{id}.flac");

        sqlx::query("INSERT INTO library_cache (path, genre, duration) VALUES (?, ?, 200)")
            .bind(&path_part)
            .bind(genre)
            .execute(pool)
            .await
            .expect("cache");

        let cid: i64 = sqlx::query_scalar("SELECT id FROM library_cache WHERE path = ?")
            .bind(&path_part)
            .fetch_one(pool)
            .await
            .expect("cache id");

        sqlx::query(
            "INSERT INTO library_files (id, library_id, cache_id, path, filename, extension, size, status)
             VALUES (?, 1, ?, ?, ?, 'flac', 1, 'ok')",
        )
        .bind(format!("f-{id}"))
        .bind(cid)
        .bind(&path_part)
        .bind(format!("{id}.flac"))
        .execute(pool)
        .await
        .expect("fichier");

        sqlx::query(
            "INSERT INTO library_tracks
                 (id, library_id, file_id, cache_id, artist_id, title, title_normalized,
                  duration, rating, play_count, tags)
             VALUES (?, 1, ?, ?, ?, ?, ?, 200, ?, ?, ?)",
        )
        .bind(id)
        .bind(format!("f-{id}"))
        .bind(cid)
        .bind(&aid)
        .bind(title)
        .bind(title.to_lowercase())
        .bind(note)
        .bind(listens)
        .bind(tags)
        .execute(pool)
        .await
        .expect("piste");
    }

    fn r(field: &str, op: Op, value: Option<Value>) -> Node {
        Node::Rule(Rule {
            field: field.into(),
            op,
            value,
        })
    }

    fn make_rules(mode: Match, n: Vec<Node>, limit: Option<Limit>) -> SmartRules {
        SmartRules {
            root: Group {
                match_mode: mode,
                rules: n,
            },
            limit,
        }
    }

    #[tokio::test]
    async fn a_rating_rule_selects_the_right_tracks() {
        let pool = base().await;
        insert_track(&pool, "t1", "Un", "Nirvana", "Grunge", Some(5.0), 3, None).await;
        insert_track(&pool, "t2", "Deux", "Nirvana", "Grunge", Some(2.0), 0, None).await;
        insert_track(&pool, "t3", "Trois", "Queen", "Rock", None, 9, None).await;

        let rg = make_rules(
            Match::All,
            vec![r("rating", Op::Gte, Some(Value::Number(4.0)))],
            None,
        );
        assert_eq!(count(&pool, &rg, None).await.expect("comptage"), 1);

        let tracks_list = evaluate(&pool, 7, &rg, None).await.expect("évaluation");
        assert_eq!(tracks_list.len(), 1);
        assert_eq!(tracks_list[0].library_track_id, "t1");
        // La playlist doit se reconnaître dans ce qu'elle rend.
        assert_eq!(tracks_list[0].playlist_id, 7);
    }

    #[tokio::test]
    async fn a_missing_rating_is_not_zero() {
        // `rating` NULL veut dire « jamais noté ». Ni « au moins 3 » ni
        // « moins de 3 » ne doivent le ramener : sans note, la comparaison n'a
        // pas de sens, et le compter comme zéro fausserait toute règle de
        // sélection par qualité.
        let pool = base().await;
        insert_track(&pool, "t1", "Un", "A", "G", None, 0, None).await;

        for op in [Op::Gte, Op::Lt] {
            let rg = make_rules(
                Match::All,
                vec![r("rating", op, Some(Value::Number(3.0)))],
                None,
            );
            assert_eq!(count(&pool, &rg, None).await.expect("comptage"), 0);
        }
    }

    #[tokio::test]
    async fn an_any_group_joins_its_conditions() {
        let pool = base().await;
        insert_track(&pool, "t1", "Un", "Nirvana", "Grunge", None, 0, None).await;
        insert_track(&pool, "t2", "Deux", "Queen", "Rock", None, 0, None).await;
        insert_track(&pool, "t3", "Trois", "Miles", "Jazz", None, 0, None).await;

        let rg = make_rules(
            Match::Any,
            vec![
                r("genre", Op::Is, Some(Value::Text("Grunge".into()))),
                r("genre", Op::Is, Some(Value::Text("Rock".into()))),
            ],
            None,
        );
        assert_eq!(count(&pool, &rg, None).await.expect("comptage"), 2);
    }

    /// « Genre est Jazz » retient « Jazz; Funk » quand les genres se découpent ; « contient »
    /// lit toujours le tag entier.
    #[tokio::test]
    async fn genre_is_matches_one_of_several_genres() {
        let pool = base().await;
        insert_track(&pool, "t1", "Un", "Miles", "Jazz; Funk", None, 0, None).await;
        insert_track(&pool, "t2", "Deux", "Queen", "Rock", None, 0, None).await;
        insert_track(&pool, "t3", "Trois", "Nina", "Acid Jazz", None, 0, None).await;
        let is = |op, v: &str| make_rules(Match::All, vec![r("genre", op, Some(Value::Text(v.into())))], None);

        // Sans séparateur, comme avant : le tag entier.
        assert_eq!(count(&pool, &is(Op::Is, "jazz"), None).await.unwrap(), 0);
        assert_eq!(count(&pool, &is(Op::Is, "Jazz; Funk"), None).await.unwrap(), 1);

        crate::service::library::genre_index::rebuild(&pool, ";").await.unwrap();
        assert_eq!(count(&pool, &is(Op::Is, "jazz"), None).await.unwrap(), 1);
        assert_eq!(count(&pool, &is(Op::IsNot, "Jazz"), None).await.unwrap(), 2);
        assert_eq!(count(&pool, &is(Op::Contains, "jazz"), None).await.unwrap(), 2);
    }

    /// Une année se compare comme un nombre, écrite seule ou dans une date (#136). Un morceau
    /// sans année n'est avant ni après aucune.
    #[tokio::test]
    async fn a_year_rule_compares_numbers() {
        let pool = base().await;
        for (id, year) in [
            ("y1944", Some("1944")), ("y1945", Some("1945")), ("y1957", Some("1957-08-17")), ("y1969", Some("31-12-1969")),
            ("y1970", Some("1970")), ("empty", Some("")), ("zero", Some("0000")), ("none", None),
        ] {
            insert_track(&pool, id, id, "A", "G", None, 0, None).await;
            sqlx::query("UPDATE library_cache SET year = ? WHERE path = ?").bind(year).bind(format!("S:/m/{id}.flac")).execute(&pool).await.unwrap();
        }
        let one = |op, n: f64| (op, Value::Number(n));
        for ((op, value), expected) in [
            ((Op::Between, Value::Pair(1945.0, 1969.0)), vec!["y1945", "y1957", "y1969"]),
            ((Op::Between, Value::Pair(1969.0, 1945.0)), vec!["y1945", "y1957", "y1969"]),
            (one(Op::Gt, 1957.0), vec!["y1969", "y1970"]),
            (one(Op::Gte, 1957.0), vec!["y1957", "y1969", "y1970"]),
            (one(Op::Lt, 1957.0), vec!["y1944", "y1945"]),
            (one(Op::Lte, 1957.0), vec!["y1944", "y1945", "y1957"]),
            // Saisi au clavier, le nombre arrive en texte.
            ((Op::Lt, Value::Text("1945".into())), vec!["y1944"]),
            // Les règles déjà enregistrées gardent leur sens.
            ((Op::StartsWith, Value::Text("194".into())), vec!["y1944", "y1945"]),
            ((Op::Is, Value::Text("1970".into())), vec!["y1970"]),
        ] {
            let rules = make_rules(Match::All, vec![r("year", op, Some(value))], None);
            let mut found: Vec<String> = evaluate(&pool, 1, &rules, None).await.unwrap().into_iter().map(|t| t.library_track_id).collect();
            found.sort();
            assert_eq!(found, expected, "{op:?}");
        }
    }

    #[tokio::test]
    async fn a_rule_targets_a_free_tag() {
        // Le cœur de la richesse : filtrer sur un tag que seul le fichier porte.
        let pool = base().await;
        insert_track(
            &pool, "t1", "Un", "A", "G", None, 0,
            Some(r#"{"custom_tags":[["Label","Sub Pop"]]}"#),
        )
        .await;
        insert_track(
            &pool, "t2", "Deux", "B", "G", None, 0,
            Some(r#"{"custom_tags":[["Label","Motown"]]}"#),
        )
        .await;

        let rg = make_rules(
            Match::All,
            vec![r(
                "tag:custom:Label",
                Op::Is,
                Some(Value::Text("Sub Pop".into())),
            )],
            None,
        );
        let tracks_list = evaluate(&pool, 1, &rg, None).await.expect("évaluation");
        assert_eq!(tracks_list.len(), 1);
        assert_eq!(tracks_list[0].library_track_id, "t1");
    }

    #[tokio::test]
    async fn a_rule_targets_a_named_tag_field() {
        let pool = base().await;
        insert_track(&pool, "t1", "Un", "A", "G", None, 0, Some(r#"{"composer":"Mozart"}"#)).await;
        insert_track(&pool, "t2", "Deux", "B", "G", None, 0, Some(r#"{"composer":"Bach"}"#)).await;

        let rg = make_rules(
            Match::All,
            vec![r("tag:composer", Op::Contains, Some(Value::Text("moz".into())))],
            None,
        );
        assert_eq!(count(&pool, &rg, None).await.expect("comptage"), 1);
    }

    #[tokio::test]
    async fn negation_also_returns_empty_fields() {
        // Une piste sans compositeur « n'a pas Mozart comme compositeur ». Sans
        // le COALESCE, SQLite rendrait NULL — donc faux — et la règle raterait
        // exactement les lignes qu'elle devrait retenir.
        let pool = base().await;
        insert_track(&pool, "t1", "Un", "A", "G", None, 0, Some(r#"{"composer":"Mozart"}"#)).await;
        insert_track(&pool, "t2", "Deux", "B", "G", None, 0, None).await;

        let rg = make_rules(
            Match::All,
            vec![r(
                "tag:composer",
                Op::NotContains,
                Some(Value::Text("mozart".into())),
            )],
            None,
        );
        assert_eq!(count(&pool, &rg, None).await.expect("comptage"), 1);
    }

    #[tokio::test]
    async fn a_random_draw_stays_until_a_new_one() {
        let pool = base().await;
        for i in 0..40 {
            insert_track(&pool, &format!("t{i:02}"), "x", "A", "G", None, 0, None).await;
        }
        let rg = make_rules(
            Match::All,
            vec![r("play_count", Op::Eq, Some(Value::Number(0.0)))],
            Some(Limit { count: Some(20), sort: Some("random".into()), desc: false }),
        );
        let ids = |p: Vec<PlaylistTrackRow>| p.into_iter().map(|t| t.library_track_id).collect::<Vec<_>>();
        let first = ids(evaluate(&pool, 901, &rg, None).await.unwrap());
        assert_eq!(first.len(), 20);
        assert_eq!(ids(evaluate(&pool, 901, &rg, None).await.unwrap()), first);

        // Mélangé, pas dans l'ordre d'insertion.
        let mut sorted = first.clone();
        sorted.sort();
        assert_ne!(first, sorted);

        let mut changed = false;
        for _ in 0..5 {
            new_draw(901);
            std::thread::sleep(std::time::Duration::from_millis(2));
            changed |= ids(evaluate(&pool, 901, &rg, None).await.unwrap()) != first;
        }
        assert!(changed, "un nouveau tirage rend d'autres morceaux");
    }

    #[tokio::test]
    async fn limit_and_sort_are_applied() {
        let pool = base().await;
        for (id, note) in [("t1", 1.0), ("t2", 5.0), ("t3", 3.0)] {
            insert_track(&pool, id, id, "A", "G", Some(note), 0, None).await;
        }

        let rg = make_rules(
            Match::All,
            vec![r("rating", Op::IsNotEmpty, None)],
            Some(Limit {
                count: Some(2),
                sort: Some("rating".into()),
                desc: true,
            }),
        );
        let tracks_list = evaluate(&pool, 1, &rg, None).await.expect("évaluation");
        assert_eq!(tracks_list.len(), 2);
        assert_eq!(tracks_list[0].library_track_id, "t2");
        assert_eq!(tracks_list[1].library_track_id, "t3");

        // Le comptage ignore la coupe : il dit combien de morceaux répondent aux
        // règles, pas combien seront affichés.
        assert_eq!(count(&pool, &rg, None).await.expect("comptage"), 3);
    }

    #[tokio::test]
    async fn a_source_keeps_only_its_libraries() {
        let pool = base().await;
        for (id, note) in [("t1", 1.0), ("t2", 5.0), ("t3", 3.0)] {
            insert_track(&pool, id, id, "A", "G", Some(note), 0, None).await;
        }
        // t2 passe dans une bibliothèque du serveur 4.
        sqlx::query("INSERT INTO media_servers (id, profil_id, name, url, username) VALUES (4, 1, 'NAS', 'http://nas', '')").execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO library (id, profil_id, name, server_id) VALUES (2, 1, 'NAS', 4)").execute(&pool).await.unwrap();
        sqlx::query("UPDATE library_tracks SET library_id = 2 WHERE id = 't2'").execute(&pool).await.unwrap();

        // Une coupe triée : le paramètre de source se glisse entre ceux des règles et de l'ordre.
        let rg = make_rules(Match::All, vec![r("rating", Op::IsNotEmpty, None)], Some(Limit { count: Some(5), sort: Some("rating".into()), desc: true }));
        let ids = |p: Vec<PlaylistTrackRow>| p.into_iter().map(|t| t.library_track_id).collect::<Vec<_>>();
        assert_eq!(ids(evaluate(&pool, 1, &rg, Some(0)).await.unwrap()), vec!["t3", "t1"]);
        assert_eq!(ids(evaluate(&pool, 1, &rg, Some(4)).await.unwrap()), vec!["t2"]);
        assert_eq!(ids(evaluate(&pool, 1, &rg, None).await.unwrap()), vec!["t2", "t3", "t1"]);
        assert_eq!((count(&pool, &rg, Some(0)).await.unwrap(), count(&pool, &rg, Some(4)).await.unwrap()), (2, 1));
    }

    #[tokio::test]
    async fn the_returned_order_matches_the_request_both_ways() {
        // C'est l'ordre des lignes qui fait foi, pas un rang : une playlist
        // intelligente n'a pas de position enregistrée.
        let pool = base().await;
        insert_track(&pool, "t1", "Un", "A", "G", Some(1.0), 0, None).await;
        insert_track(&pool, "t2", "Deux", "A", "G", Some(5.0), 0, None).await;

        for (desc, first) in [(true, "t2"), (false, "t1")] {
            let rg = make_rules(
                Match::All,
                vec![r("rating", Op::IsNotEmpty, None)],
                Some(Limit {
                    count: None,
                    sort: Some("rating".into()),
                    desc,
                }),
            );
            let tracks_list = evaluate(&pool, 1, &rg, None).await.expect("évaluation");
            assert_eq!(tracks_list[0].library_track_id, first, "sens desc={desc}");
        }
    }

    #[tokio::test]
    async fn an_unknown_field_fails_cleanly() {
        // Pas de filtre silencieusement ignoré : une règle intraduisible doit se
        // voir, sinon la playlist rend autre chose que ce qu'on a demandé sans
        // que rien ne l'indique.
        let pool = base().await;
        let rg = make_rules(
            Match::All,
            vec![r(
                "champ_qui_n_existe_pas",
                Op::Is,
                Some(Value::Text("x".into())),
            )],
            None,
        );
        let err = evaluate(&pool, 1, &rg, None).await.unwrap_err();
        assert!(err.contains("unknown field"), "message : {err}");
    }

    #[tokio::test]
    async fn empty_rules_return_the_whole_library() {
        let pool = base().await;
        insert_track(&pool, "t1", "Un", "A", "G", None, 0, None).await;
        insert_track(&pool, "t2", "Deux", "B", "G", None, 0, None).await;

        let rg = make_rules(Match::All, vec![], None);
        assert_eq!(count(&pool, &rg, None).await.expect("comptage"), 2);
    }

    #[tokio::test]
    async fn a_typed_percent_does_not_become_a_wildcard() {
        // « contient 100% » ne doit pas ramener toute la bibliothèque.
        let pool = base().await;
        insert_track(&pool, "t1", "Pur à 100%", "A", "G", None, 0, None).await;
        insert_track(&pool, "t2", "Autre chose", "B", "G", None, 0, None).await;

        let rg = make_rules(
            Match::All,
            vec![r("title", Op::Contains, Some(Value::Text("100%".into())))],
            None,
        );
        assert_eq!(count(&pool, &rg, None).await.expect("comptage"), 1);
    }

    #[tokio::test]
    async fn ranking_sums_plays_per_value() {
        // Le point qui fait toute la différence : « les genres les plus
        // écoutés » n'est pas « les genres qui contiennent le morceau le plus
        // écouté ». Ici le Jazz a une piste à 100 écoutes, le Rock en a trois à
        // 50 — soit 150. Trier sur le maximum donnerait le Jazz ; sommer donne
        // le Rock, et c'est ce qu'on veut dire.
        let pool = base().await;
        insert_track(&pool, "j1", "Jazz1", "A", "Jazz", None, 100, None).await;
        insert_track(&pool, "r1", "Rock1", "B", "Rock", None, 50, None).await;
        insert_track(&pool, "r2", "Rock2", "B", "Rock", None, 50, None).await;
        insert_track(&pool, "r3", "Rock3", "B", "Rock", None, 50, None).await;
        insert_track(&pool, "z1", "Zero", "C", "Ambient", None, 0, None).await;

        let rg = make_rules(
            Match::All,
            vec![r("genre", Op::InTopPlayed, Some(Value::Number(1.0)))],
            None,
        );
        let tracks_list = evaluate(&pool, 1, &rg, None).await.expect("évaluation");
        assert_eq!(tracks_list.len(), 3, "le genre le plus écouté doit être le Rock");
        for p in &tracks_list {
            assert!(p.library_track_id.starts_with('r'), "piste inattendue : {}", p.library_track_id);
        }
    }

    #[tokio::test]
    async fn ranking_keeps_the_requested_number() {
        let pool = base().await;
        insert_track(&pool, "a1", "A", "X", "Jazz", None, 30, None).await;
        insert_track(&pool, "b1", "B", "X", "Rock", None, 20, None).await;
        insert_track(&pool, "c1", "C", "X", "Ambient", None, 10, None).await;

        for (n, expected) in [(1.0, 1), (2.0, 2), (3.0, 3), (9.0, 3)] {
            let rg = make_rules(
                Match::All,
                vec![r("genre", Op::InTopPlayed, Some(Value::Number(n)))],
                None,
            );
            assert_eq!(
                count(&pool, &rg, None).await.expect("comptage"),
                expected,
                "pour les {n} premiers"
            );
        }
    }

    #[tokio::test]
    async fn ranking_ignores_empty_values() {
        // Un genre absent n'est pas un genre : il ne doit pas occuper un rang
        // du classement, sinon « les 3 styles les plus écoutés » en rendrait
        // deux plus un paquet de pistes sans genre.
        let pool = base().await;
        insert_track(&pool, "a1", "A", "X", "Jazz", None, 5, None).await;
        insert_track(&pool, "b1", "B", "X", "", None, 900, None).await;

        let rg = make_rules(
            Match::All,
            vec![r("genre", Op::InTopPlayed, Some(Value::Number(1.0)))],
            None,
        );
        let tracks_list = evaluate(&pool, 1, &rg, None).await.expect("évaluation");
        assert_eq!(tracks_list.len(), 1);
        assert_eq!(tracks_list[0].library_track_id, "a1");
    }

    #[tokio::test]
    async fn ranking_works_on_a_free_tag() {
        // La liaison du nom de tag doit se faire deux fois — dehors et dans la
        // sous-requête — et dans le bon ordre. Une inversion chercherait le tag
        // nommé « 1 ».
        let pool = base().await;
        insert_track(&pool, "a1", "A", "X", "G", None, 100, Some(r#"{"custom_tags":[["Label","Sub Pop"]]}"#)).await;
        insert_track(&pool, "b1", "B", "X", "G", None, 1, Some(r#"{"custom_tags":[["Label","Motown"]]}"#)).await;

        let rg = make_rules(
            Match::All,
            vec![r("tag:custom:Label", Op::InTopPlayed, Some(Value::Number(1.0)))],
            None,
        );
        let tracks_list = evaluate(&pool, 1, &rg, None).await.expect("évaluation");
        assert_eq!(tracks_list.len(), 1);
        assert_eq!(tracks_list[0].library_track_id, "a1");
    }

    #[tokio::test]
    async fn a_zero_rank_is_refused() {
        let pool = base().await;
        let rg = make_rules(
            Match::All,
            vec![r("genre", Op::InTopPlayed, Some(Value::Number(0.0)))],
            None,
        );
        let err = evaluate(&pool, 1, &rg, None).await.unwrap_err();
        assert_eq!(err, crate::helper::error::app_error::ErrorCode::RankNeedsOne.legacy());
    }

    #[tokio::test]
    async fn most_played_combines_with_the_rest() {
        // La recette « mes morceaux préférés dans mes styles favoris » : le
        // classement doit se combiner aux autres conditions sans les gêner.
        let pool = base().await;
        insert_track(&pool, "a1", "A", "X", "Rock", Some(5.0), 90, None).await;
        insert_track(&pool, "a2", "B", "X", "Rock", Some(1.0), 80, None).await;
        insert_track(&pool, "b1", "C", "X", "Jazz", Some(5.0), 1, None).await;

        let rg = make_rules(
            Match::All,
            vec![
                r("genre", Op::InTopPlayed, Some(Value::Number(1.0))),
                r("rating", Op::Gte, Some(Value::Number(4.0))),
            ],
            None,
        );
        let tracks_list = evaluate(&pool, 1, &rg, None).await.expect("évaluation");
        assert_eq!(tracks_list.len(), 1);
        assert_eq!(tracks_list[0].library_track_id, "a1");
    }

    #[tokio::test]
    async fn every_track_comes_out_once() {
        // L'interface indexe la liste par `library_track_id`. Une jointure qui
        // se multiplierait — un album à plusieurs artistes, par exemple —
        // rendrait la même piste deux fois, et l'affichage refuserait la liste
        // entière pour clé en double. Le test verrouille l'unicité à la source.
        let pool = base().await;
        insert_track(&pool, "t1", "Un", "A", "Rock", Some(5.0), 3, None).await;
        insert_track(&pool, "t2", "Deux", "A", "Rock", Some(4.0), 2, None).await;
        insert_track(&pool, "t3", "Trois", "B", "Jazz", Some(4.0), 1, None).await;

        // Un album partagé par deux artistes : la configuration qui, avec une
        // jointure de trop, dupliquerait les lignes.
        sqlx::query("INSERT INTO library_albums (id, library_id, artist_id, title, title_normalized) VALUES ('al1', 1, 'a-a', 'Commun', 'commun')")
            .execute(&pool)
            .await
            .expect("album");
        sqlx::query("UPDATE library_tracks SET library_album_id = 'al1'")
            .execute(&pool)
            .await
            .expect("rattachement");
        sqlx::query("INSERT INTO library_album_artists (library_id, library_album_id, artist_id) VALUES (1, 'al1', 'a-a'), (1, 'al1', 'a-b')")
            .execute(&pool)
            .await
            .ok();

        let rg = make_rules(
            Match::All,
            vec![r("rating", Op::IsNotEmpty, None)],
            None,
        );
        let tracks_list = evaluate(&pool, 1, &rg, None).await.expect("évaluation");

        let mut seen = std::collections::HashSet::new();
        for p in &tracks_list {
            assert!(
                seen.insert(p.library_track_id.clone()),
                "piste rendue deux fois : {}",
                p.library_track_id
            );
        }
        assert_eq!(tracks_list.len(), 3);
    }

    /// Le cycle complet d'une playlist intelligente, contre une vraie base.
    ///
    /// Créer puis relire puis modifier passe par trois traductions successives —
    /// structure vers JSON, JSON vers base, base vers structure. Chacune peut se
    /// tromper sans que le compilateur n'y voie rien.
    #[tokio::test]
    async fn a_playlist_is_created_read_and_updated() {
        let pool = base().await;
        insert_track(&pool, "t1", "Un", "A", "Rock", Some(5.0), 3, None).await;
        insert_track(&pool, "t2", "Deux", "A", "Rock", Some(1.0), 0, None).await;

        let start_point = SmartRules {
            root: Group {
                match_mode: Match::All,
                rules: vec![r("rating", Op::Gte, Some(Value::Number(4.0)))],
            },
            limit: Some(Limit {
                count: Some(10),
                sort: Some("rating".into()),
                desc: true,
            }),
        };

        // ── Création ──
        let json = serde_json::to_string(&start_point).expect("sérialisation");
        let (id,): (i64,) = sqlx::query_as(
            "INSERT INTO playlists (profil_id, name, color, icon, is_smart, rules)
             VALUES (1, 'Test', '#fff', 'i', 1, ?) RETURNING id",
        )
        .bind(&json)
        .fetch_one(&pool)
        .await
        .expect("création");

        // ── Relecture ──
        let reread: Option<String> =
            sqlx::query_scalar("SELECT rules FROM playlists WHERE id = ? AND is_smart = 1")
                .bind(id)
                .fetch_optional(&pool)
                .await
                .expect("lecture")
                .flatten();

        let reread: SmartRules =
            serde_json::from_str(&reread.expect("règles présentes")).expect("relecture");
        assert_eq!(evaluate(&pool, id, &reread, None).await.expect("évaluation").len(), 1);

        // ── Modification ──
        let modified = SmartRules {
            root: Group {
                match_mode: Match::Any,
                rules: vec![r("play_count", Op::Gt, Some(Value::Number(0.0)))],
            },
            limit: None,
        };
        let json = serde_json::to_string(&modified).expect("sérialisation");

        sqlx::query(
            "UPDATE playlists SET
                 name = COALESCE(?, name),
                 color = COALESCE(?, color),
                 icon = COALESCE(?, icon),
                 rules = ?, is_smart = 1, updated_at = CURRENT_TIMESTAMP
             WHERE id = ?",
        )
        .bind(Some("Renommée"))
        .bind(None::<String>)
        .bind(None::<String>)
        .bind(&json)
        .bind(id)
        .execute(&pool)
        .await
        .expect("modification");

        // ── Les nouvelles règles ont bien pris ──
        let after: String =
            sqlx::query_scalar("SELECT rules FROM playlists WHERE id = ?")
                .bind(id)
                .fetch_one(&pool)
                .await
                .expect("relecture 2");
        let after: SmartRules = serde_json::from_str(&after).expect("relecture 2");
        let tracks_list = evaluate(&pool, id, &after, None).await.expect("évaluation 2");
        assert_eq!(tracks_list.len(), 1);
        assert_eq!(tracks_list[0].library_track_id, "t1");

        // Le nom a changé, la couleur non — `COALESCE` avec `NULL` conserve.
        let (name, color): (String, String) =
            sqlx::query_as("SELECT name, color FROM playlists WHERE id = ?")
                .bind(id)
                .fetch_one(&pool)
                .await
                .expect("identité");
        assert_eq!(name, "Renommée");
        assert_eq!(color, "#fff");
    }

    /// Pistes en base (0.5 : clé brute du fichier) et relues (0.6 : champ dédié, nom karbon).
    async fn old_and_reread_labels(pool: &SqlitePool) {
        insert_track(pool, "old-vorbis", "A", "X", "G", None, 0, Some(r#"{"custom_tags":[["LABEL","Sub Pop"]]}"#)).await;
        insert_track(pool, "old-id3", "B", "X", "G", None, 0, Some(r#"{"custom_tags":[["TPUB","Sub Pop"]]}"#)).await;
        insert_track(pool, "old-mp4", "C", "X", "G", None, 0, Some(r#"{"custom_tags":[["com.apple.iTunes:label","Sub Pop"]]}"#)).await;
        insert_track(pool, "reread", "D", "X", "G", None, 0, Some(r#"{"publisher":"Sub Pop","custom_tags":[]}"#)).await;
        insert_track(pool, "other", "E", "X", "G", None, 0, Some(r#"{"publisher":"Motown","custom_tags":[["Label","Motown"]]}"#)).await;
        insert_track(pool, "none", "F", "X", "G", None, 0, Some(r#"{"custom_tags":[["Asin","B000"]]}"#)).await;
    }

    async fn ids(pool: &SqlitePool, rules: &SmartRules) -> Vec<String> {
        let mut out: Vec<String> = evaluate(pool, 1, rules, None).await.expect("évaluation").into_iter().map(|t| t.library_track_id).collect();
        out.sort();
        out
    }

    #[tokio::test]
    async fn a_label_rule_finds_old_and_reread_tracks() {
        let pool = base().await;
        old_and_reread_labels(&pool).await;
        let sub_pop = ["old-id3", "old-mp4", "old-vorbis", "reread"];
        for field in ["tag:custom:Label", "tag:custom:LABEL", "tag:custom:label", "tag:custom:TPUB", "tag:custom:Organization", "tag:publisher"] {
            let rg = make_rules(Match::All, vec![r(field, Op::Is, Some(Value::Text("sub pop".into())))], None);
            assert_eq!(ids(&pool, &rg).await, sub_pop, "{field}");
        }
    }

    #[tokio::test]
    async fn a_free_tag_ignores_case() {
        let pool = base().await;
        old_and_reread_labels(&pool).await;
        let rg = make_rules(Match::All, vec![r("tag:custom:ASIN", Op::Is, Some(Value::Text("B000".into())))], None);
        assert_eq!(ids(&pool, &rg).await, ["none"]);
    }

    #[tokio::test]
    async fn a_repeated_tag_expression_keeps_the_binds_in_order() {
        // « Label vide » répète l'expression : sans double liaison, le titre d'après chercherait « LABEL ».
        let pool = base().await;
        old_and_reread_labels(&pool).await;
        let rg = make_rules(
            Match::All,
            vec![r("tag:custom:Label", Op::IsEmpty, None), r("title", Op::Is, Some(Value::Text("F".into())))],
            None,
        );
        assert_eq!(ids(&pool, &rg).await, ["none"]);
    }

    #[tokio::test]
    async fn sorting_on_a_free_tag_binds_both_occurrences() {
        let pool = base().await;
        for (id, number) in [("t3", "3"), ("t1", "1"), ("t2", "2")] {
            let tags = format!(r#"{{"custom_tags":[["CatNo","{number}"]]}}"#);
            insert_track(&pool, id, id, "X", "G", None, 0, Some(&tags)).await;
        }
        let limit = Limit { count: None, sort: Some("tag:custom:CATNO".into()), desc: false };
        let rg = make_rules(Match::All, vec![r("tag:custom:catno", Op::IsNotEmpty, None)], Some(limit));
        let order: Vec<String> = evaluate(&pool, 1, &rg, None).await.expect("évaluation").into_iter().map(|t| t.library_track_id).collect();
        assert_eq!(order, ["t1", "t2", "t3"]);
    }
}
