use super::saved_station;
use crate::entity::radio::radio::{RadioRecent, RadioView};
use crate::models::radios::RadioPhase;

const FIP: &str = "https://icecast.radiofrance.fr/fip-hifi.aac";

fn favorite(name: &str, stream_url: &str, logo: Option<&str>) -> RadioView {
    RadioView {
        id: 7,
        uuid: Some("fip".into()),
        name: name.into(),
        stream_url: stream_url.into(),
        homepage: None,
        favicon_url: None,
        logo_path: logo.map(String::from),
        country_code: None,
        tags: "jazz, rock".into(),
        codec: Some("AAC".into()),
        bitrate: Some(192),
        reduced_quality: false,
        position: 0,
        last_played_at: None,
        created_at: String::new(),
    }
}

fn heard(name: &str, stream_url: &str) -> RadioRecent {
    RadioRecent {
        id: 1,
        uuid: Some("fip".into()),
        name: name.into(),
        stream_url: stream_url.into(),
        homepage: None,
        favicon_url: None,
        logo_path: Some("logo.png".into()),
        country_code: None,
        tags: String::new(),
        codec: None,
        bitrate: None,
        reduced_quality: false,
        played_at: String::new(),
    }
}

#[test]
fn the_station_comes_back_stopped_from_the_recent_ones() {
    let r = saved_station(FIP, &[], &[heard("Autre", "https://autre"), heard("FIP", FIP)]).unwrap();
    assert_eq!((r.station.name.as_str(), r.logo.as_deref(), r.radio_id), ("FIP", Some("logo.png"), None));
    assert!(r.phase == RadioPhase::Stopped && !r.playing() && r.title.is_none());
}

#[test]
fn a_favorite_wins_with_its_own_name_and_borrows_a_missing_logo() {
    let r = saved_station(FIP, &[favorite("Ma FIP", FIP, None)], &[heard("FIP", FIP)]).unwrap();
    assert_eq!((r.station.name.as_str(), r.logo.as_deref(), r.radio_id, r.bitrate), ("Ma FIP", Some("logo.png"), Some(7), Some(192)));
}

#[test]
fn another_stream_of_a_favorite_keeps_the_stream_heard() {
    let r = saved_station("https://fip.mp3", &[favorite("FIP", FIP, None)], &[heard("FIP", "https://fip.mp3")]).unwrap();
    assert_eq!((r.station.stream_url.as_str(), r.radio_id), ("https://fip.mp3", Some(7)));
}

#[test]
fn a_forgotten_station_gives_the_music_back() {
    assert!(saved_station(FIP, &[], &[heard("Autre", "https://autre")]).is_none());
}
