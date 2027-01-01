use crate::service::library::cue_tests::Bench;
use crate::service::library::rating_check;

/// Le FLAC de test, avec ces seuls commentaires Vorbis.
fn flac(comments: &[&str]) -> Vec<u8> {
    let source = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/flac16.flac")).unwrap();
    let mut block = 0u32.to_le_bytes().to_vec();
    block.extend((comments.len() as u32).to_le_bytes());
    for comment in comments {
        block.extend((comment.len() as u32).to_le_bytes());
        block.extend(comment.as_bytes());
    }
    // STREAMINFO d'origine, nos commentaires en dernier bloc, puis l'audio.
    let (mut at, mut last) = (4, false);
    while !last {
        last = source[at] & 0x80 != 0;
        at += 4 + u32::from_be_bytes([0, source[at + 1], source[at + 2], source[at + 3]]) as usize;
    }
    let mut out = source[..42].to_vec();
    out[4] &= 0x7F;
    out.push(0x84);
    out.extend(&(block.len() as u32).to_be_bytes()[1..]);
    out.extend(block);
    out.extend(&source[at..]);
    out
}

/// (titre, note) de chaque morceau.
async fn ratings(b: &Bench) -> Vec<(String, Option<f64>)> {
    sqlx::query_as("SELECT title, rating FROM library_tracks ORDER BY title").fetch_all(&b.pool).await.unwrap()
}

fn seen(list: &[(String, Option<f64>)]) -> Vec<(&str, Option<f64>)> {
    list.iter().map(|(title, rating)| (title.as_str(), *rating)).collect()
}

/// dBpoweramp et Mp3tag écrivent RATING de 1 à 5 ; d'autres logiciels sur 100.
#[tokio::test]
async fn a_flac_rating_is_read_on_its_own_scale() {
    let b = Bench::new("rating-scale").await;
    for (name, value) in [("a1", "1"), ("a2", "2"), ("a3", "3"), ("a4", "4"), ("a5", "5"), ("b45", "4.5"), ("c60", "60"), ("d100", "100"), ("e0", "0")] {
        b.write(&format!("{name}.flac"), &flac(&[&format!("TITLE={name}"), &format!("RATING={value}")]), 1);
    }
    b.write("f.flac", &flac(&["TITLE=f"]), 1);
    assert_eq!(b.scan().await, 0);
    assert_eq!(
        seen(&ratings(&b).await),
        [
            ("a1", Some(1.0)),
            ("a2", Some(2.0)),
            ("a3", Some(3.0)),
            ("a4", Some(4.0)),
            ("a5", Some(5.0)),
            ("b45", Some(4.5)),
            ("c60", Some(3.0)),
            ("d100", Some(5.0)),
            ("e0", None),
            ("f", None),
        ]
    );
}

/// Une note changée dans le fichier est reprise ; celle donnée dans RustMusic reste.
#[tokio::test]
async fn a_rescan_follows_the_file_unless_rated_here() {
    let b = Bench::new("rating-follow").await;
    let write = |name: &str, rating: Option<&str>, day| {
        let (title, rating) = (format!("TITLE={name}"), rating.map(|r| format!("RATING={r}")));
        let tags: Vec<&str> = std::iter::once(title.as_str()).chain(rating.as_deref()).collect();
        b.write(&format!("{name}.flac"), &flac(&tags), day);
    };
    for name in ["changed", "cleared here", "rated here", "removed"] {
        write(name, Some("2"), 1);
    }
    write("added", None, 1);
    b.scan().await;
    sqlx::query("UPDATE library_tracks SET rating = 3.5 WHERE title = 'rated here'").execute(&b.pool).await.unwrap();
    sqlx::query("UPDATE library_tracks SET rating = NULL WHERE title = 'cleared here'").execute(&b.pool).await.unwrap();

    for name in ["added", "changed", "cleared here", "rated here"] {
        write(name, Some("5"), 2);
    }
    write("removed", None, 2);
    b.scan().await;
    assert_eq!(seen(&ratings(&b).await), [("added", Some(5.0)), ("changed", Some(5.0)), ("cleared here", None), ("rated here", Some(3.5)), ("removed", None)]);
}

const CHECKED: &str = "SELECT COUNT(*) FROM settings WHERE key = 'rating_scale_checked:1:d1'";

/// Une bibliothèque importée par une version d'avant : ses notes sont corrigées une fois, sauf
/// celles données dans RustMusic.
#[tokio::test]
async fn ratings_read_on_the_wrong_scale_are_corrected_once() {
    let b = Bench::new("rating-once").await;
    for (name, value) in [("five", "5"), ("low", "10"), ("mine", "5"), ("none", "0"), ("three", "3")] {
        b.write(&format!("{name}.flac"), &flac(&[&format!("TITLE={name}"), &format!("RATING={value}")]), 1);
    }
    b.scan().await;
    // Ce que l'ancienne lecture avait écrit, dans la note comme dans les tags.
    for (name, rating) in [("five", 0.5), ("low", 0.5), ("mine", 0.5), ("none", 0.0), ("three", 0.0)] {
        sqlx::query("UPDATE library_tracks SET rating = ?1, tags = json_set(tags, '$.rating', ?1) WHERE title = ?2").bind(rating).bind(name).execute(&b.pool).await.unwrap();
    }
    sqlx::query("UPDATE library_tracks SET rating = 0 WHERE title = 'mine'").execute(&b.pool).await.unwrap();

    // Disque absent : rien ne bouge, à refaire.
    let away = b.root.with_extension("away");
    std::fs::rename(&b.root, &away).unwrap();
    assert_eq!((rating_check::run(&b.pool).await.unwrap(), b.count(CHECKED).await), (0, 0));
    std::fs::rename(&away, &b.root).unwrap();

    assert_eq!(rating_check::run(&b.pool).await.unwrap(), 3);
    let expected = [("five", Some(5.0)), ("low", Some(0.5)), ("mine", Some(0.0)), ("none", None), ("three", Some(3.0))];
    assert_eq!(seen(&ratings(&b).await), expected);
    assert_eq!(b.count("SELECT COUNT(*) FROM library_tracks WHERE json_extract(tags, '$.rating') = 5.0 AND title = 'five'").await, 1);
    assert_eq!(b.count(CHECKED).await, 1);
    assert_eq!(rating_check::run(&b.pool).await.unwrap(), 0);
    b.scan().await;
    assert_eq!(seen(&ratings(&b).await), expected, "un rescan ne défait rien");
}
