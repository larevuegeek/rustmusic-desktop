use super::genre_split::{add_genre_value, clean_delimiters, genre_split_sql_with, split_genres_with};

#[test]
fn without_delimiters_a_tag_stays_one_genre_as_written() {
    assert_eq!(split_genres_with("Jazz; Funk", ""), ["Jazz; Funk"]);
    assert_eq!(split_genres_with(" Rock ", ""), [" Rock "]);
    assert_eq!(split_genres_with("", ""), [""]);
}

#[test]
fn delimiters_split_trim_and_drop_repeats() {
    assert_eq!(split_genres_with("Jazz; Funk", ";"), ["Jazz", "Funk"]);
    assert_eq!(split_genres_with("Rock/rock ; Pop;", ";/"), ["Rock", "Pop"]);
    assert_eq!(split_genres_with("Film, Bandes originales", ";/"), ["Film, Bandes originales"]);
    assert!(split_genres_with(" ; ", ";").is_empty());
}

#[test]
fn only_allowed_delimiters_are_kept_once() {
    assert_eq!(clean_delimiters("//;x\"\\;"), ";/");
}

/// La découpe SQL donne exactement la découpe Rust, guillemets et barres obliques inverses compris.
#[tokio::test]
async fn sql_split_matches_rust_split() {
    let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
    let samples = ["Jazz; Funk", "Rock/rock ; Pop;", "A \"quoted\" ; B\\C", " ; ", "Solo", "x\ty; z", ""];
    for delimiters in ["", ";", ";/", ";/,|"] {
        let (source, name) = genre_split_sql_with("t.g", delimiters);
        for raw in samples {
            let sql = format!(
                "SELECT n FROM (SELECT {name} AS n, MIN(gs.key) AS o FROM (SELECT ? AS g) t, {source}
                 WHERE {name} IS NOT NULL GROUP BY LOWER({name})) ORDER BY o"
            );
            let got: Vec<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).bind(raw).fetch_all(&pool).await.unwrap();
            assert_eq!(got, split_genres_with(raw, delimiters), "{raw:?} avec {delimiters:?}");
        }
    }
}

/// Champs GENRE répétés : réunis par « ; » sans doublon si le point-virgule sépare ; sinon le
/// dernier, comme avant.
#[test]
fn repeated_genre_fields_join_only_when_split() {
    let read = |values: &[&str], d: &str| values.iter().fold(None, |acc, v| Some(add_genre_value(acc, v, d))).unwrap();
    assert_eq!(read(&["Jazz", "Funk", "jazz"], ";"), "Jazz; Funk");
    assert_eq!(read(&["Jazz", "Funk"], ";/"), "Jazz; Funk");
    assert_eq!(read(&["Jazz", "Funk"], "/"), "Funk");
    assert_eq!(read(&["Jazz", "Funk"], ""), "Funk");
    assert_eq!(read(&["", "Funk"], ";"), "Funk");
}

/// Miniature absente : la pochette entière sert tout de suite, la 2x est générée en fond
/// (JPEG lisible, jamais de fichier partiel), puis servie aux affichages suivants.
#[test]
fn missing_thumbnail_is_generated_in_the_background_then_used() {
    use super::covers::on_disk;
    let root = std::env::temp_dir().join(format!("rm-miniature-{}", std::process::id()));
    let full = root.join("full").join("pochette.jpg");
    std::fs::create_dir_all(full.parent().unwrap()).unwrap();
    image::RgbImage::from_pixel(900, 600, image::Rgb([200, 40, 40])).save(&full).unwrap();
    let path = full.to_str().unwrap();
    assert_eq!(on_disk(path, 448), full);
    let small = root.join("2x").join("pochette.jpg");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !small.is_file() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(on_disk(path, 448), small);
    let image = image::open(&small).unwrap();
    assert_eq!((image.width(), image.height()), (500, 333));
    assert!(!root.join("2x").join("pochette.part").exists());
    let _ = std::fs::remove_dir_all(&root);
}
