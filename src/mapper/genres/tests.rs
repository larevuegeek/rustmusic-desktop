use super::genre_detail::{artist_counts, decade_hue, genre_albums, short_decade, year_span};
use crate::models::genres::GenrePage;
use crate::query::album::album_list_row::AlbumListRow;
use crate::query::track::track_list_row::TrackListRow;

fn album(id: &str, title: &str, year: Option<i32>, genre: Option<&str>) -> AlbumListRow {
    AlbumListRow { id: id.into(), title: title.into(), year, genre: genre.map(String::from), ..Default::default() }
}

fn titles(list: &[&AlbumListRow]) -> Vec<String> {
    list.iter().map(|a| a.title.clone()).collect()
}

fn sound(raw: &str) -> crate::models::quality::AlbumQualities {
    raw.to_string().into()
}

#[test]
fn a_genre_keeps_its_albums_whatever_the_case() {
    let albums = [album("1", "Nevermind", Some(1991), Some("Rock")), album("2", "Kind of Blue", Some(1959), Some("Jazz")), album("3", "In Utero", Some(1993), Some("ROCK"))];
    let page = GenrePage::new("rock".into(), None);
    assert_eq!(titles(&genre_albums(&page, &albums)), ["In Utero", "Nevermind"]);
}

#[test]
fn a_decade_keeps_the_albums_of_its_ten_years() {
    let albums = [album("1", "A", Some(1989), None), album("2", "B", Some(1990), None), album("3", "C", Some(1999), None), album("4", "D", Some(2000), None)];
    let decade = GenrePage::new("x".into(), Some((1990, None)));
    assert_eq!(titles(&genre_albums(&decade, &albums)), ["C", "B"]);
    let year = GenrePage::new("x".into(), Some((1990, Some(1999))));
    assert_eq!(titles(&genre_albums(&year, &albums)), ["C"]);
}

#[test]
fn a_composer_keeps_the_albums_of_his_tracks() {
    let albums = [album("1", "A", None, None), album("2", "B", None, None)];
    let mut page = GenrePage::new("Bach".into(), None);
    page.composer = true;
    page.tracks = vec![TrackListRow { album_id: Some("2".into()), ..Default::default() }];
    assert_eq!(titles(&genre_albums(&page, &albums)), ["B"]);
}

#[test]
fn artists_are_counted_most_present_first() {
    let t = |id: &str| TrackListRow { artist_id: Some(id.into()), ..Default::default() };
    let counts = artist_counts(&[t("a"), t("b"), t("b"), TrackListRow::default(), t("b"), t("a"), t("c")]);
    assert_eq!(counts, [("b".to_string(), 3), ("a".to_string(), 2), ("c".to_string(), 1)]);
}

#[test]
fn the_year_span_ignores_undated_albums() {
    let a = [album("1", "A", Some(1999), None), album("2", "B", Some(1971), None), album("3", "C", None, None)];
    assert_eq!(year_span(&a.iter().collect::<Vec<_>>()), Some("1971 – 1999".into()));
    assert_eq!(year_span(&[&a[0]]), Some("1999".into()));
    assert_eq!(year_span(&[&a[2]]), None);
}

#[test]
fn decades_are_written_short_before_2000() {
    assert_eq!(short_decade(1980), "80");
    assert_eq!(short_decade(2010), "2010");
    assert_eq!(decade_hue(1950), 0.);
    assert!((0. ..360.).contains(&decade_hue(1900)));
}

#[test]
fn genres_follow_the_chosen_sort() {
    use super::genre_list::sort_genres;
    use crate::entity::library::genre_view::GenreView;
    let g = |name: &str, albums: i64, tracks: i64| GenreView { name: name.into(), total_albums: albums, total_tracks: tracks, ..Default::default() };
    let list = [g("Rock", 3, 90), g("Jazz", 9, 40), g("Blues", 3, 90)];
    let names = |sort| {
        let mut l: Vec<&GenreView> = list.iter().collect();
        sort_genres(&mut l, sort);
        l.iter().map(|x| x.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(names("name"), ["Blues", "Jazz", "Rock"]);
    assert_eq!(names("albums"), ["Jazz", "Blues", "Rock"]);
    assert_eq!(names("tracks"), ["Blues", "Rock", "Jazz"]);
}

#[test]
fn genre_facts_keep_each_album_once_per_split_genre() {
    use super::genre_filters::genre_facts;
    use crate::models::quality::QualityTier;
    let mut a = album("a", "A", Some(1994), Some("Rock; Pop; rock"));
    a.qualities = sound("6|DSF|1|2822400|0|1;5|FLAC|24|96000|0|9");
    let b = AlbumListRow { qualities: sound("3|MP3|0|44100|320|9"), ..album("b", "B", Some(2031), Some("rock")) };
    let c = album("c", "C", Some(1300), Some("Pop"));
    let albums = [a, b, c, album("d", "D", Some(1980), None)];
    let facts = genre_facts(&albums, ";");
    let rock = &facts["rock"];
    assert_eq!(rock.iter().map(|x| x.decade).collect::<Vec<_>>(), [Some(1990), Some(2030)]);
    assert_eq!(rock[0].album.qualities.tiers(), [QualityTier::Dsd, QualityTier::HiRes]);
    assert_eq!(rock[0].album.qualities.formats(), ["DSF", "FLAC"]);
    // Un tag « 1300 » ne fait pas une décennie.
    assert_eq!(facts["pop"].iter().map(|x| x.decade).collect::<Vec<_>>(), [Some(1990), None]);
    assert_eq!(facts.len(), 2);
}

#[test]
fn filters_combine_choices_of_a_group_with_or_and_groups_with_and() {
    use super::genre_filters::{genre_facts, Skip};
    use crate::models::genres::GenreFilters;
    use crate::models::quality::QualityTier;
    let mut a = album("a", "A", Some(1994), Some("Rock"));
    a.qualities = sound("4|FLAC|16|44100|0|9");
    let albums = [a];
    let facts = genre_facts(&albums, ";");
    let rock = facts.get("rock");
    let mut f = GenreFilters { decades: vec![1980, 1990], ..Default::default() };
    assert!(f.passes(rock, Skip::None));
    f.tiers = vec![QualityTier::HiRes];
    assert!(!f.passes(rock, Skip::None));
    assert!(f.passes(rock, Skip::Tier));
    f.tiers.push(QualityTier::Cd);
    f.formats = vec!["MP3".into()];
    assert!(!f.passes(rock, Skip::None));
    assert!(!f.passes(None, Skip::Format));
}

#[test]
fn every_group_must_hold_on_the_same_album() {
    use super::genre_filters::{genre_facts, Skip};
    use crate::models::genres::GenreFilters;
    use crate::models::quality::QualityTier;
    // Un album DSD des années 2010 et un album CD des années 90.
    let mut dsd = album("a", "A", Some(2015), Some("Jazz"));
    dsd.qualities = sound("6|DSF|1|2822400|0|9");
    let mut cd = album("b", "B", Some(1994), Some("Jazz"));
    cd.qualities = sound("4|FLAC|16|44100|0|9");
    let albums = [dsd, cd];
    let facts = genre_facts(&albums, ";");
    let f = GenreFilters { decades: vec![1990], tiers: vec![QualityTier::Dsd], ..Default::default() };
    assert!(!f.passes(facts.get("jazz"), Skip::None));
    assert!(!f.album_passes(&albums[0]) && !f.album_passes(&albums[1]));
    let f = GenreFilters { tiers: vec![QualityTier::Dsd], ..Default::default() };
    assert!(f.album_passes(&albums[0]) && !f.album_passes(&albums[1]));
    assert!(GenreFilters::default().album_passes(&albums[1]));
}

#[test]
fn a_genre_page_keeps_the_filters_carried_from_the_list() {
    use crate::models::quality::QualityTier;
    use crate::models::shared::ListFilters;
    let mut dsd = album("1", "Kind of Blue", Some(1959), Some("Jazz"));
    dsd.qualities = sound("6|DSF|1|2822400|0|9");
    let albums = [dsd, album("2", "Mingus Ah Um", Some(1959), Some("Jazz"))];
    let mut page = GenrePage::new("jazz".into(), None);
    page.filters = ListFilters { tiers: vec![QualityTier::Dsd], ..Default::default() };
    assert_eq!(titles(&genre_albums(&page, &albums)), ["Kind of Blue"]);
}

#[test]
fn each_page_hides_the_group_that_defines_it() {
    use super::genre_page_filters::page_axis;
    use crate::mapper::shared::list_filters::Group;
    let genre = GenrePage::new("jazz".into(), None);
    assert_eq!(page_axis(&genre), [Group::Genre]);
    let period = GenrePage::new("1990".into(), Some((1990, None)));
    assert_eq!(page_axis(&period), [Group::Decade]);
    let mut composer = GenrePage::new("Bach".into(), None);
    composer.composer = true;
    assert!(page_axis(&composer).is_empty());
}

#[test]
fn the_small_genres_slider_keeps_nothing_hidden_at_rest_and_stops_at_its_last_step() {
    use super::genre_filters::min_tracks;
    assert_eq!(min_tracks(0), 0);
    assert_eq!(min_tracks(4), 50);
    assert_eq!(min_tracks(99), 1000);
}

#[test]
fn a_composer_sorts_its_albums_by_title_or_year_undated_last() {
    let albums = [album("1", "Goldberg Variations", None, None), album("2", "Cello Suites", Some(2001), None), album("3", "Art of Fugue", Some(1983), None), album("4", "Brandenburg Concertos", Some(0), None)];
    let mut page = GenrePage::new("Bach".into(), None);
    page.composer = true;
    page.tracks = ["1", "2", "3", "4"].map(|id| TrackListRow { album_id: Some(id.into()), ..Default::default() }).to_vec();
    assert_eq!(titles(&genre_albums(&page, &albums)), ["Cello Suites", "Art of Fugue", "Brandenburg Concertos", "Goldberg Variations"]);
    page.sort_albums = "title";
    assert_eq!(titles(&genre_albums(&page, &albums)), ["Art of Fugue", "Brandenburg Concertos", "Cello Suites", "Goldberg Variations"]);
}

/// Un album 24 bits avec un bonus MP3 : le niveau et le format doivent tenir sur les mêmes titres.
#[test]
fn tier_and_format_hold_on_the_same_tracks() {
    use crate::models::genres::GenreFilters;
    use crate::models::quality::QualityTier;
    let mut a = album("a", "A", Some(2024), Some("Pop"));
    a.qualities = sound("5|FLAC|24|44100|0|13;3|MP3|0|44100|320|1");
    let of = |tiers: Vec<QualityTier>, formats: &[&str]| GenreFilters { tiers, formats: formats.iter().map(|f| f.to_string()).collect(), ..Default::default() };
    assert!(of(vec![QualityTier::HiRes], &["FLAC"]).album_passes(&a) && !of(vec![QualityTier::HiRes], &["MP3"]).album_passes(&a));
    assert_eq!(of(vec![QualityTier::HiRes], &[]).album_tracks(&a), 13);
    assert_eq!(of(vec![], &["MP3"]).album_tracks(&a), 1);
}
