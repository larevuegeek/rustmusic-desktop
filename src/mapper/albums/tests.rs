use super::album_detail::{disc_order, sort_tracks};
use super::album_list::{albums_filterable, filter_albums};
use super::album_split::{hint, proposal, window_order};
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
fn a_cell_of_the_windowed_grid_holds_the_track_split_columns_puts_there() {
    use super::row_columns::cell_index;
    use super::split_columns;
    for (len, n) in [(1, 3), (4, 3), (5, 2), (22, 3), (23, 3), (24, 3), (7, 1)] {
        let columns = split_columns((0..len).collect::<Vec<_>>(), n);
        let cells: Vec<usize> = (0..len).map(|cell| cell_index(cell, len, n)).collect();
        let expected: Vec<usize> = (0..len).map(|cell| columns[cell % n][cell / n]).collect();
        assert_eq!(cells, expected, "{len} morceaux, {n} colonnes");
    }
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

fn tagged(artist: &str, title: &str, year: &str, number: i32) -> TrackListRow {
    TrackListRow { id: title.into(), artist: Some(artist.into()), album_artist: Some(artist.into()), title: title.into(), year: Some(year.into()), track_number: Some(number), disc_number: 1, ..Default::default() }
}

fn two_albums() -> Vec<TrackListRow> {
    vec![tagged("U2", "Seconds", "1983", 2), tagged("Queen", "We Will Rock You", "1977", 1), tagged("U2", "War", "1983", 1), tagged("Queen", "Spread Your Wings", "1977", 2)]
}

#[test]
fn the_split_window_lists_each_album_in_one_block() {
    let names: Vec<String> = window_order(two_albums()).into_iter().map(|x| x.title).collect();
    assert_eq!(names, ["We Will Rock You", "Spread Your Wings", "War", "Seconds"]);
    // Un titre isolé (compilation) : l'ordre du disque.
    let mut mixed = two_albums();
    mixed.push(tagged("ABBA", "SOS", "1975", 3));
    assert_eq!(window_order(mixed).last().unwrap().title, "SOS");
}

#[test]
fn the_split_hint_names_the_albums_and_stays_silent_when_unsure() {
    let text = hint(&two_albums()).expect("proposition sûre");
    assert!(!text.title.is_empty() && !text.text.is_empty());
    let same_year: Vec<TrackListRow> = two_albums().into_iter().map(|x| TrackListRow { year: Some("1977".into()), ..x }).collect();
    assert!(hint(&same_year).is_none());
}

#[test]
fn moved_tracks_join_the_chosen_album_and_empty_ones_vanish() {
    let tracks = window_order(two_albums());
    let found = proposal(&tracks);
    let mut split = crate::models::albums::AlbumSplit {
        album_id: "a".into(),
        title: "Greatest Hits".into(),
        groups: found.groups.clone(),
        proposal: found,
        tracks,
        manual: false,
        by_artist: false,
        edited: false,
        selected: [2].into(),
        applying: false,
    };
    split.move_selected(Some(0));
    assert_eq!(split.groups, [vec![0, 1, 2], vec![3]]);
    assert!(split.selected.is_empty() && split.edited);
    split.selected = [3].into();
    split.move_selected(None);
    assert_eq!(split.groups, [vec![0, 1, 2], vec![3]], "un album vidé disparaît");
}

#[test]
fn equal_keys_fall_back_on_artist_album_disc_and_track() {
    let t = |id: &str, artist: &str, album: &str, disc: i32, n: i32| TrackListRow {
        id: id.into(), artist: Some(artist.into()), album: Some(album.into()), genre: Some("Rock".into()), disc_number: disc, track_number: Some(n), ..Default::default()
    };
    let mut l = vec![t("e", "Muse", "Absolution", 1, 2), t("d", "Muse", "Absolution", 1, 1), t("c", "Blur", "Parklife", 2, 1), t("b", "Blur", "Parklife", 1, 3), t("a", "Blur", "Blur", 1, 1)];
    for asc in [true, false] {
        sort_tracks(&mut l, "genre", asc);
        let ids: Vec<&str> = l.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c", "d", "e"], "asc = {asc}");
    }
}
