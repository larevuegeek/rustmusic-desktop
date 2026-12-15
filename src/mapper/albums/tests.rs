use super::album_detail::{disc_order, sort_tracks};
use super::album_list::{albums_filterable, filter_albums};
use super::album_sort::{natural_cmp, read_sort_setting, sort_key, sort_letter, sort_setting, year_cmp};
use crate::models::albums::AlbumsPage;
use crate::models::shared::ListFilters;
use crate::query::album::album_list_row::AlbumListRow;
use crate::query::track::track_list_row::TrackListRow;
use std::cmp::Ordering;

fn album(title: &str, artist: &str, year: Option<i32>, genre: Option<&str>) -> AlbumListRow {
    AlbumListRow {
        id: title.to_lowercase(),
        title: title.into(),
        artist: artist.into(),
        year,
        genre: genre.map(String::from),
        album_type: "album".into(),
        ..Default::default()
    }
}

fn titles(list: &[(&AlbumListRow, &str)]) -> Vec<String> {
    list.iter().map(|(a, _)| a.title.clone()).collect()
}

#[test]
fn the_sort_key_drops_accents_and_leading_articles() {
    assert_eq!(sort_key("The Wall"), "wall");
    assert_eq!(sort_key("L'Été indien"), "ete indien");
    assert_eq!(sort_key("  Écho "), "echo");
    assert_eq!(sort_letter("The Wall"), "W");
    assert_eq!(sort_letter("1999"), "#");
}

#[test]
fn natural_order_reads_numbers_as_numbers() {
    assert_eq!(natural_cmp("disc 2", "disc 10"), Ordering::Less);
    assert_eq!(natural_cmp("abc", "abd"), Ordering::Less);
    assert_eq!(natural_cmp("a", "a"), Ordering::Equal);
}

#[test]
fn albums_are_sorted_by_title_without_articles() {
    let albums = [album("The Wall", "Pink Floyd", Some(1979), None), album("Animals", "Pink Floyd", Some(1977), None), album("Meddle", "Pink Floyd", Some(1971), None)];
    let page = AlbumsPage::new(1);
    assert_eq!(titles(&filter_albums(&page, &albums)), ["Animals", "Meddle", "The Wall"]);
}

#[test]
fn the_year_sort_puts_recent_albums_first() {
    let albums = [album("A", "x", Some(1971), None), album("B", "x", Some(1999), None), album("C", "x", None, None)];
    let mut page = AlbumsPage::new(1);
    page.sort = "year".into();
    assert_eq!(titles(&filter_albums(&page, &albums)), ["B", "A", "C"]);
}

#[test]
fn search_and_genre_filters_combine() {
    let albums = [
        album("Nevermind", "Nirvana", Some(1991), Some("Rock")),
        album("Blue Train", "John Coltrane", Some(1957), Some("Jazz")),
        album("Bleach", "Nirvana", Some(1989), None),
    ];
    let mut page = AlbumsPage::new(1);
    page.search_term = "nirvana".into();
    assert_eq!(titles(&filter_albums(&page, &albums)), ["Bleach", "Nevermind"]);
    page.filters.genres = vec!["rock".into()];
    assert_eq!(titles(&filter_albums(&page, &albums)), ["Nevermind"]);
    page.filters = ListFilters { without_genre: true, ..Default::default() };
    assert_eq!(titles(&filter_albums(&page, &albums)), ["Bleach"]);
}

#[test]
fn the_field_count_follows_filters_but_not_the_search() {
    let albums = [
        album("Nevermind", "Nirvana", Some(1991), Some("Rock")),
        album("Blue Train", "John Coltrane", Some(1957), Some("Jazz")),
        album("In Utero", "Nirvana", Some(1993), Some("Rock")),
    ];
    let mut page = AlbumsPage::new(1);
    assert_eq!(albums_filterable(&page, &albums), 3);
    page.filters.genres = vec!["rock".into()];
    assert_eq!(albums_filterable(&page, &albums), 2);
    page.search_term = "utero".into();
    assert_eq!(albums_filterable(&page, &albums), 2);
}

#[test]
fn tracks_follow_disc_then_track_number() {
    let t = |disc: i32, n: i32, name: &str| TrackListRow { disc_number: disc, track_number: Some(n), filename: name.into(), ..Default::default() };
    let mut l = vec![t(2, 1, "c"), t(1, 2, "b"), t(1, 1, "a")];
    l.sort_by(disc_order);
    assert_eq!(l.iter().map(|x| x.filename.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
    sort_tracks(&mut l, "index", false);
    assert_eq!(l.first().map(|x| x.filename.as_str()), Some("b"));
}

#[test]
fn an_album_is_split_by_disc_unless_sorted() {
    use super::album_detail::disc_groups;
    let t = |disc: i32| TrackListRow { disc_number: disc, ..Default::default() };
    let tracks = [t(1), t(1), t(2), t(0)];
    assert_eq!(disc_groups(&tracks, true), [(1, vec![0, 1, 3]), (2, vec![2])]);
    assert_eq!(disc_groups(&tracks, false), [(0, vec![0, 1, 2, 3])]);
    assert_eq!(disc_groups(&tracks[..2], true), [(0, vec![0, 1])]);
}

#[test]
fn album_filters_take_several_choices_per_group_and_join_the_groups() {
    let mut best = album("Best Of", "Various", Some(1995), Some("Rock; Pop"));
    best.album_type = "compilation".into();
    best.cover_url = Some("c.jpg".into());
    let albums = [album("Nevermind", "Nirvana", Some(1991), Some("Rock")), album("Thriller", "Michael Jackson", Some(1982), Some("Pop")), best];
    let mut page = AlbumsPage::new(1);
    page.filters.genres = vec!["rock".into(), "pop".into()];
    assert_eq!(titles(&filter_albums(&page, &albums)), ["Best Of", "Nevermind", "Thriller"]);
    page.filters.decades = vec![1990];
    assert_eq!(titles(&filter_albums(&page, &albums)), ["Best Of", "Nevermind"]);
    page.filters.types = vec!["compilation".into()];
    assert_eq!(titles(&filter_albums(&page, &albums)), ["Best Of"]);
    page.filters.without_cover = true;
    assert!(filter_albums(&page, &albums).is_empty());
}

#[test]
fn rows_split_into_balanced_columns_read_top_to_bottom() {
    use super::split_columns;
    let lens = |n: usize, cols: usize| split_columns((0..n).collect::<Vec<_>>(), cols).iter().map(Vec::len).collect::<Vec<_>>();
    assert_eq!(lens(22, 3), [8, 7, 7]);
    assert_eq!(lens(5, 2), [3, 2]);
    assert_eq!(lens(4, 3), [2, 1, 1]);
    assert_eq!(lens(1, 3), [1, 0, 0]);
    assert_eq!(split_columns(vec![1, 2, 3, 4, 5], 2), [vec![1, 2, 3], vec![4, 5]]);
}

#[test]
fn undated_albums_come_last_whatever_the_direction() {
    assert_eq!(year_cmp(Some(1990), Some(2000), true), Ordering::Less);
    assert_eq!(year_cmp(Some(1990), Some(2000), false), Ordering::Greater);
    assert_eq!(year_cmp(None, Some(2000), true), Ordering::Greater);
    assert_eq!(year_cmp(Some(0), Some(2000), false), Ordering::Greater);
    assert_eq!(year_cmp(None, Some(0), true), Ordering::Equal);
}

#[test]
fn a_remembered_sort_reads_back() {
    assert_eq!(read_sort_setting(&sort_setting("album", true)), Some(("album".into(), true)));
    assert_eq!(read_sort_setting(&sort_setting("tag:work", false)), Some(("tag:work".into(), false)));
    assert_eq!(read_sort_setting("year"), None);
    assert_eq!(read_sort_setting("up:year"), None);
    assert_eq!(read_sort_setting("asc:"), None);
}

#[test]
fn see_all_appears_only_when_albums_overflow() {
    use super::carousel_overflows;
    // Cinq cartes de 165 px et leurs écarts : 897 px.
    assert!(!carousel_overflows(5, 1047.));
    assert!(carousel_overflows(6, 1047.));
    assert!(!carousel_overflows(0, 500.));
    assert!(carousel_overflows(22, 2400.));
}
