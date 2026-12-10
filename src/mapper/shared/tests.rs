use super::facet_filters::filter_tracks;
use crate::mapper::albums::album_list::NO_GENRE;
use crate::models::shared::{Facet, Facets, YearSpan};
use crate::query::album::album_list_row::AlbumListRow;
use crate::query::track::track_list_row::TrackListRow;

fn album(id: &str, year: Option<i32>, genre: Option<&str>) -> AlbumListRow {
    AlbumListRow { id: id.into(), title: id.into(), year, genre: genre.map(String::from), ..Default::default() }
}

#[test]
fn a_decade_holds_its_ten_years() {
    let d = YearSpan::Decade(1990);
    assert!(d.contains(1990) && d.contains(1999));
    assert!(!d.contains(1989) && !d.contains(2000));
    assert_eq!(d.bounds(), (1990, 1999));
    assert_eq!(YearSpan::Year(1994).bounds(), (1994, 1994));
}

#[test]
fn albums_pass_genre_and_years_together() {
    let rock90 = album("a", Some(1994), Some("Rock; Grunge"));
    let jazz90 = album("b", Some(1995), Some("Jazz"));
    let bare = album("c", Some(1971), None);
    let mut f = Facets { genre: Some("grunge".into()), years: Some(YearSpan::Decade(1990)), quality: None };
    assert!(f.album_passes(&rock90, ";", None));
    assert!(!f.album_passes(&jazz90, ";", None));
    // Le menu des genres compte sans son propre filtre.
    assert!(f.album_passes(&jazz90, ";", Some(Facet::Genre)));
    f.genre = Some(NO_GENRE.into());
    f.years = None;
    assert!(f.album_passes(&bare, ";", None));
    assert!(!f.album_passes(&rock90, ";", None));
}

#[test]
fn tracks_take_the_year_of_their_album() {
    let albums = [album("a", Some(1994), None), album("b", Some(2003), None)];
    let tracks = [
        TrackListRow { album_id: Some("a".into()), filename: "1".into(), ..Default::default() },
        TrackListRow { album_id: Some("b".into()), filename: "2".into(), ..Default::default() },
        TrackListRow { year: Some("1998-04-01".into()), filename: "3".into(), ..Default::default() },
    ];
    let f = Facets { years: Some(YearSpan::Decade(1990)), ..Default::default() };
    let kept: Vec<&str> = filter_tracks(&f, &tracks, &albums).iter().map(|x| x.filename.as_str()).collect();
    assert_eq!(kept, ["1", "3"]);
}

#[test]
fn an_artist_carries_every_album_it_appears_on() {
    use super::list_filters::{Group, Traits};
    use crate::models::shared::ListFilters;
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
