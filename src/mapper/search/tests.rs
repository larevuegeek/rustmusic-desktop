use super::recent_searches::{recent_item, year_of};
use crate::entity::search::recent_search::RecentSearch;

#[test]
fn a_track_links_its_artist_album_and_year() {
    let r = RecentSearch {
        kind: "track".into(),
        item: "t1".into(),
        title: "One More Time".into(),
        artist_id: Some("a1".into()),
        artist: Some("Daft Punk".into()),
        album_id: Some("al1".into()),
        album: Some("Discovery".into()),
        year: Some("2001-03-12".into()),
        ..Default::default()
    };
    let item = recent_item(0, &r, false);
    let texts: Vec<&str> = item.links.iter().map(|(t, _)| t.as_str()).collect();
    assert_eq!(&texts[1..], ["Daft Punk", "Discovery", "2001"]);
    assert!(item.links[0].1.is_none(), "le type n'est pas un lien");
    assert!(item.links[1..].iter().all(|(_, m)| m.is_some()));
    assert!(!item.round);
}

#[test]
fn an_artist_is_round_without_links() {
    let r = RecentSearch { kind: "artist".into(), item: "a1".into(), title: "The Cure".into(), ..Default::default() };
    let item = recent_item(2, &r, true);
    assert!(item.round && item.on);
    assert_eq!(item.links.len(), 1);
}

#[test]
fn an_artist_without_page_stays_plain_text() {
    let r = RecentSearch { kind: "album".into(), item: "al".into(), title: "AM".into(), artist: Some("Arctic Monkeys".into()), ..Default::default() };
    let item = recent_item(0, &r, false);
    assert_eq!(item.links[1].0, "Arctic Monkeys");
    assert!(item.links[1].1.is_none());
}

#[test]
fn only_plausible_years() {
    assert_eq!(year_of("1997"), Some(1997));
    assert_eq!(year_of("0000"), None);
    assert_eq!(year_of("97"), None);
}
