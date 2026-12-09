use super::year_list::{albums_by_decade, albums_by_year, dated, mosaic_covers, top_artists};
use crate::query::album::album_list_row::AlbumListRow;

fn album(year: Option<i32>) -> AlbumListRow {
    AlbumListRow { year, ..Default::default() }
}

#[test]
fn years_before_1900_are_not_dates() {
    assert_eq!(dated(Some(1899)), None);
    assert_eq!(dated(Some(1900)), Some(1900));
    assert_eq!(dated(None), None);
}

#[test]
fn albums_are_grouped_by_decade() {
    let albums = [album(Some(1994)), album(Some(1971)), album(Some(1999)), album(None), album(Some(12))];
    let decades = |recent| albums_by_decade(&albums, recent).iter().map(|(d, l)| (*d, l.len())).collect::<Vec<_>>();
    assert_eq!(decades(false), [(1970, 1), (1990, 2)]);
    assert_eq!(decades(true), [(1990, 2), (1970, 1)]);
}

fn by(id: &str, artist: &str, year: i32, tracks: i64, cover: bool) -> AlbumListRow {
    AlbumListRow { id: id.into(), artist: artist.into(), year: Some(year), total_tracks: tracks, cover_url: cover.then(|| format!("{id}.jpg")), ..Default::default() }
}

#[test]
fn a_decade_lists_only_the_years_that_have_albums() {
    let albums = [by("a", "X", 1994, 10, true), by("b", "Y", 1991, 10, true), by("c", "Z", 1994, 10, true)];
    let refs: Vec<&AlbumListRow> = albums.iter().collect();
    let years = |recent| albums_by_year(&refs, recent).iter().map(|(y, l)| (*y, l.len())).collect::<Vec<_>>();
    assert_eq!(years(false), [(1991, 1), (1994, 2)]);
    assert_eq!(years(true), [(1994, 2), (1991, 1)]);
}

#[test]
fn the_mosaic_prefers_different_artists_then_fills_up() {
    let albums = [by("a", "X", 1990, 20, true), by("b", "X", 1990, 18, true), by("c", "Y", 1990, 5, true), by("d", "Z", 1990, 30, false)];
    let refs: Vec<&AlbumListRow> = albums.iter().collect();
    assert_eq!(mosaic_covers(&refs), [Some("a.jpg".into()), Some("c.jpg".into()), Some("b.jpg".into()), None]);
}

#[test]
fn the_most_present_artists_come_first() {
    let albums = [by("a", "Yes", 1972, 1, false), by("b", "Can", 1972, 1, false), by("c", "Yes", 1973, 1, false), by("d", "", 1973, 1, false)];
    let refs: Vec<&AlbumListRow> = albums.iter().collect();
    assert_eq!(top_artists(&refs, 3), ["Yes", "Can"]);
    assert_eq!(top_artists(&refs, 1), ["Yes"]);
}

#[test]
fn a_year_link_opens_the_year_inside_its_decade() {
    use crate::models::{app::Msg, years::YearsMsg};
    assert_eq!(super::year_list::year_open(1995), Msg::Years(YearsMsg::Open(1990, Some(1995))));
    assert_eq!(super::year_list::year_open(2000), Msg::Years(YearsMsg::Open(2000, Some(2000))));
    assert_eq!(super::year_list::decade_open(2010), Msg::Years(YearsMsg::Open(2010, None)));
}
