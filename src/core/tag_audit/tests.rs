use std::collections::HashMap;

use super::albums::{worst_albums, AlbumOf};
use super::audit::{AuditGroup, Severity};

fn group(kind: &'static str, severity: Severity, paths: &[&str]) -> AuditGroup {
    AuditGroup { kind, severity, paths: paths.iter().map(|p| p.to_string()).collect(), samples: Vec::new() }
}

fn albums() -> HashMap<String, AlbumOf> {
    let of = |id: &str, title: &str| AlbumOf { id: id.into(), title: title.into(), artist: "Artiste".into(), cover: None };
    [("a1", of("a", "In Utero")), ("a2", of("a", "In Utero")), ("b1", of("b", "Ten")), ("c1", of("c", "")), ("d1", of("d", "Homework"))]
        .into_iter()
        .map(|(p, a)| (p.to_string(), a))
        .collect()
}

#[test]
fn the_albums_with_the_most_findings_come_first() {
    let groups = [
        group("missing_year", Severity::Incomplete, &["a1", "a2", "b1"]),
        group("missing_cover", Severity::Incomplete, &["a1"]),
        group("missing_title", Severity::Essential, &["b1", "d1"]),
    ];
    let worst = worst_albums(&groups, &albums(), 5);
    let ids: Vec<&str> = worst.iter().map(|w| w.album.id.as_str()).collect();
    assert_eq!(ids, ["a", "b", "d"]);
    assert_eq!(worst[0].count, 3);
    assert_eq!(worst[0].kind, "missing_year");
    // À égalité, le constat le plus grave l'emporte.
    assert_eq!(worst[1].kind, "missing_title");
}

#[test]
fn untitled_albums_and_unwritable_files_are_left_out() {
    let groups = [group("not_writable", Severity::Blocked, &["a1", "a2", "b1"]), group("missing_year", Severity::Incomplete, &["c1", "d1"])];
    let worst = worst_albums(&groups, &albums(), 5);
    let ids: Vec<&str> = worst.iter().map(|w| w.album.id.as_str()).collect();
    assert_eq!(ids, ["d"]);
}

#[test]
fn only_the_first_n_are_kept() {
    let groups = [group("missing_year", Severity::Incomplete, &["a1", "b1", "d1"])];
    assert_eq!(worst_albums(&groups, &albums(), 2).len(), 2);
}
