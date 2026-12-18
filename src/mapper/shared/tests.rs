use super::list_filters::{Group, Traits};
use crate::models::shared::{FilterMsg, ListFilters};
use crate::query::album::album_list_row::AlbumListRow;
use crate::query::track::track_list_row::TrackListRow;

fn album(id: &str, year: Option<i32>, genre: Option<&str>) -> AlbumListRow {
    AlbumListRow { id: id.into(), title: id.into(), year, genre: genre.map(String::from), ..Default::default() }
}

#[test]
fn years_and_decades_form_one_group() {
    let a94 = album("a", Some(1994), Some("Rock"));
    let a03 = album("b", Some(2003), Some("Rock"));
    let a71 = album("c", Some(1971), Some("Rock"));
    let mut f = ListFilters::default();
    f.apply(FilterMsg::Decade(1990));
    f.apply(FilterMsg::Year(2003));
    // Une décennie ou une année suffit.
    assert!(f.album_passes(&a94, ";") && f.album_passes(&a03, ";"));
    assert!(!f.album_passes(&a71, ";"));
    // Ignorée pour compter ses propres choix.
    assert!(f.passes(&Traits::of_album(&a71, ";"), Group::Decade));
    assert_eq!(f.count(), 2);
    f.apply(FilterMsg::Year(2003));
    assert!(!f.album_passes(&a03, ";"));
}

#[test]
fn untagged_keeps_albums_without_genre() {
    let rock = album("a", Some(1994), Some("Rock; Grunge"));
    let bare = album("c", Some(1971), None);
    let f = ListFilters { without_genre: true, ..Default::default() };
    assert!(f.album_passes(&bare, ";") && !f.album_passes(&rock, ";"));
    let f = ListFilters { genres: vec!["grunge".into()], ..Default::default() };
    assert!(f.album_passes(&rock, ";") && !f.album_passes(&bare, ";"));
}

#[test]
fn tracks_take_the_year_of_their_album_or_their_own() {
    let albums = [album("a", Some(1994), None), album("b", Some(2003), None)];
    let tracks = [
        TrackListRow { album_id: Some("a".into()), filename: "1".into(), ..Default::default() },
        TrackListRow { album_id: Some("b".into()), filename: "2".into(), ..Default::default() },
        TrackListRow { year: Some("1998-04-01".into()), filename: "3".into(), ..Default::default() },
    ];
    let index = super::list_filters::albums_by_id(&albums);
    let f = ListFilters { decades: vec![1990], ..Default::default() };
    let kept: Vec<&str> = tracks.iter().filter(|x| f.track_passes(x, x.album_id.as_deref().and_then(|id| index.get(id)).copied(), ";", false)).map(|x| x.filename.as_str()).collect();
    assert_eq!(kept, ["1", "3"]);
    // « Aimés » : seulement les titres aimés.
    let f = ListFilters { favorites: true, ..Default::default() };
    assert!(!f.track_passes(&tracks[0], None, ";", false) && f.track_passes(&tracks[0], None, ";", true));
}

#[test]
fn an_artist_carries_every_album_it_appears_on() {
    let mut artist = Traits::default();
    artist.merge(Traits::of_album(&album("a", Some(1994), Some("Rock")), ";"));
    artist.merge(Traits::of_album(&album("b", Some(2003), Some("rock; Jazz")), ";"));
    assert_eq!(artist.genres, vec!["Rock".to_string(), "Jazz".to_string()]);
    assert_eq!(artist.decades, vec![1990, 2000]);
    let f = ListFilters { genres: vec!["jazz".into()], decades: vec![1990], ..Default::default() };
    // Jazz d'un album, années 90 d'un autre : l'artiste passe.
    assert!(f.passes(&artist, Group::None));
    let f = ListFilters { decades: vec![1980], ..Default::default() };
    assert!(!f.passes(&artist, Group::None) && f.passes(&artist, Group::Decade));
    // Favoris et portrait ne se jugent pas sur les albums.
    assert!(!ListFilters { favorites: true, without_portrait: true, ..Default::default() }.on_albums());
}

#[test]
fn a_menu_always_has_a_name() {
    // Un album au tag vide (#84) : karbon-ui refuse un menu sans nom.
    assert!(!super::label::or_untitled("").is_empty());
    assert!(!super::label::or_untitled("  ").trim().is_empty());
    assert_eq!(super::label::or_untitled("Core"), "Core");
}
