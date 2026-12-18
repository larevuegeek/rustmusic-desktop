use super::title_key;
use crate::models::app::Data;
use crate::models::quality::{AlbumVersions, VersionPolicy};
use crate::query::album::album_list_row::AlbumListRow;
use crate::query::track::track_list_row::TrackListRow;
use crate::query::track::version_row::VersionRow;

const HIRES: (&str, i64, i64) = ("FLAC", 24, 96_000);
const CD: (&str, i64, i64) = ("FLAC", 16, 44_100);
const MP3: (&str, i64, i64) = ("MP3", 0, 44_100);

/// Un fichier : fiche, piste, titre, durée, son. Le chemin dit tout cela.
fn file(album: &str, n: i64, title: &str, duration: f64, sound: (&str, i64, i64)) -> VersionRow {
    let folder = format!("{album} {}-{}", sound.0, sound.1);
    VersionRow {
        id: format!("{folder}/{n}"),
        path: format!("{folder}/{n}"),
        title: title.into(),
        album_id: album.into(),
        title_normalized: "album".into(),
        artist_id: "artiste".into(),
        disc_number: 1,
        track_number: Some(n),
        duration,
        size: sound.1 * sound.2 / 1000 + 100,
        audio_format: sound.0.into(),
        bits_per_sample: sound.1,
        sample_rate: sound.2,
        bitrate: if sound.0 == "MP3" { 320 } else { 900 },
        ..Default::default()
    }
}

/// Les mêmes titres dans chacun de ces sons, sur la même fiche.
fn album(titles: &[&str], sounds: &[(&str, i64, i64)]) -> Vec<VersionRow> {
    sounds
        .iter()
        .flat_map(|s| titles.iter().enumerate().map(|(i, t)| file("a", i as i64 + 1, t, 100. + 20. * i as f64, *s)))
        .collect()
}

fn build(rows: &[VersionRow]) -> AlbumVersions {
    AlbumVersions::build(rows, VersionPolicy::Best)
}

fn row(x: &VersionRow) -> TrackListRow {
    TrackListRow {
        id: x.id.clone(),
        path: x.path.clone(),
        album_id: Some(x.album_id.clone()),
        audio_format: Some(x.audio_format.clone()),
        bits_per_sample: Some(x.bits_per_sample as i32),
        sample_rate: Some(x.sample_rate as i32),
        bitrate: Some(x.bitrate as i32),
        ..Default::default()
    }
}

fn shown(v: &AlbumVersions, rows: &[VersionRow]) -> Vec<String> {
    v.shown(rows.iter().map(row).collect(), None).into_iter().map(|x| x.path).collect()
}

fn names(v: &AlbumVersions, id: &str) -> Vec<String> {
    v.album(id).map(|g| g.offers.iter().map(|o| o.sound.short()).collect()).unwrap_or_default()
}

const UTERO: [&str; 4] = ["Serve the Servants", "Scentless Apprentice", "Heart-Shaped Box", "All Apologies"];

#[test]
fn titles_lose_their_number_case_and_accents() {
    assert_eq!(title_key("03 - Été à la mer"), "etealamer");
    assert_eq!(title_key("A1. Help!"), "help");
    assert_eq!(title_key("99 Luftballons"), "99luftballons");
    assert_eq!(title_key("7"), "7");
    assert_eq!(title_key("Creep"), "creep");
}

#[test]
fn an_album_in_two_qualities_lists_each_song_once() {
    let rows = album(&UTERO, &[CD, HIRES]);
    let v = build(&rows);
    assert_eq!((v.songs.len(), v.albums[0].songs), (4, 4));
    assert_eq!(v.albums[0].offers.iter().map(|o| o.sound.key()).collect::<Vec<_>>(), ["5|FLAC|24|96000", "4|FLAC|16|44100"]);
    assert!(shown(&v, &rows).iter().all(|p| p.starts_with("a FLAC-24/")));
    assert_eq!(shown(&v, &rows).len(), 4);
}

/// « The Works » : 9 titres en DSD, 15 en FLAC ; les 6 autres restent dans la liste.
#[test]
fn songs_in_a_single_quality_stay() {
    let titles: Vec<String> = (1..=15).map(|i| format!("Chanson {}", "abcdefghijklmno".chars().nth(i - 1).unwrap())).collect();
    let titles: Vec<&str> = titles.iter().map(String::as_str).collect();
    let dsd = ("DSF", 1, 2_822_400);
    let mut rows = album(&titles, &[CD]);
    rows.extend(album(&titles[..9], &[dsd]));
    let v = build(&rows);
    assert_eq!((v.albums[0].songs, names(&v, "a").len()), (15, 2));
    let list = shown(&v, &rows);
    assert_eq!((list.len(), list.iter().filter(|p| p.contains("DSF")).count()), (15, 9));
    // Les neuf titres en double proposent un choix, les six autres disent leur qualité.
    let data = Data { versions: v, ..Default::default() };
    let marks: Vec<_> = rows.iter().filter(|r| list.contains(&r.path)).filter_map(|r| data.version_mark(&row(r))).collect();
    assert_eq!((marks.iter().filter(|m| m.several && !m.kept).count(), marks.iter().filter(|m| !m.several).count()), (9, 6));
}

/// Même titre, durée différente : la bonne place l'emporte ; un live trop long reste à part.
#[test]
fn another_take_is_not_the_same_song() {
    let rows = [file("a", 1, "All Apologies", 230., HIRES), file("a", 1, "All Apologies", 236., CD), file("a", 9, "All Apologies", 420., CD)];
    let v = build(&rows);
    assert_eq!((v.songs.len(), v.albums[0].songs), (1, 2));
    assert_eq!(v.songs[0].files[1].path, "a FLAC-16/1");
}

/// « Toxicity » : un disque numérote l'intro, l'autre non.
#[test]
fn renumbered_songs_pair_by_title_and_length() {
    let mut rows = album(&UTERO, &[HIRES]);
    rows.extend(UTERO.iter().enumerate().map(|(i, t)| file("a", i as i64 + 2, t, 101.5 + 20. * i as f64, CD)));
    let v = build(&rows);
    assert_eq!((v.songs.len(), v.albums[0].songs), (4, 4));
}

/// « Florescent Adolescent » : mal écrit d'un côté, même place et même durée dans un autre dossier.
#[test]
fn the_same_slot_forgives_a_typo() {
    let rows = [file("a", 5, "Fluorescent Adolescent", 180., HIRES), file("a", 5, "Florescent Adolescent", 180.4, CD)];
    assert_eq!(build(&rows).songs.len(), 1);
    let rows = [file("a", 5, "Fluorescent Adolescent", 180., HIRES), file("a", 5, "Autre chose", 190., CD)];
    assert!(build(&rows).songs.is_empty());
}

/// Un seul titre en double : sa pastille, mais pas de choix pour l'album.
#[test]
fn a_stray_duplicate_gives_no_album_choice() {
    let mut rows = album(&UTERO, &[CD]);
    rows.push(file("a", 2, "Scentless Apprentice", 120., MP3));
    let v = build(&rows);
    assert_eq!((v.songs.len(), v.albums[0].songs), (1, 4));
    assert!(names(&v, "a").is_empty());
    assert_eq!(shown(&v, &rows).len(), 4);
}

#[test]
fn a_mixed_album_without_duplicates_is_left_alone() {
    let rows = [file("a", 1, "Un", 100., HIRES), file("a", 2, "Deux", 200., CD), file("a", 3, "Trois", 300., MP3)];
    let v = build(&rows);
    assert!(v.albums.is_empty() && v.songs.is_empty());
    assert_eq!(shown(&v, &rows).len(), 3);
}

/// Deux copies du même son restent deux fichiers.
#[test]
fn the_same_sound_twice_is_not_two_qualities() {
    let mut rows = album(&UTERO, &[CD]);
    rows.extend(UTERO.iter().enumerate().map(|(i, t)| file("b", i as i64 + 1, t, 100. + 20. * i as f64, CD)));
    assert!(build(&rows).songs.is_empty());
}

#[test]
fn two_cards_of_the_same_album_become_one() {
    let mut rows = album(&UTERO, &[CD]);
    rows.extend(UTERO.iter().enumerate().map(|(i, t)| file("b", i as i64 + 1, t, 100. + 20. * i as f64, HIRES)));
    let v = build(&rows);
    assert_eq!((v.main_of("a"), v.cards_of("a").len()), ("b", 2));
    let card = |id: &str| AlbumListRow { id: id.into(), total_tracks: 4, ..Default::default() };
    let list = v.group_albums(vec![card("a"), card("b"), card("c")]);
    assert_eq!(list.iter().map(|a| (a.id.as_str(), a.total_tracks, a.versions.len())).collect::<Vec<_>>(), [("b", 4, 2), ("c", 4, 0)]);
    assert!(v.shown(rows.iter().map(row).collect(), None).iter().all(|x| x.album_id.as_deref() == Some("b")));
}

/// « Hits 1 » et « Hits 2 » portent le même nom d'album : rien en commun, deux fiches.
#[test]
fn volumes_under_the_same_name_stay_apart() {
    let mut rows = album(&UTERO, &[CD]);
    rows.extend(["Polly", "Breed", "Lithium", "Heart-Shaped Box"].iter().enumerate().map(|(i, t)| file("b", i as i64 + 1, t, 90. + 33. * i as f64, HIRES)));
    let v = build(&rows);
    assert_eq!((v.main_of("a"), v.main_of("b")), ("a", "b"));
}

#[test]
fn an_album_split_by_hand_stays_apart() {
    let mut rows = album(&UTERO, &[CD]);
    rows.extend(UTERO.iter().enumerate().map(|(i, t)| VersionRow { album_dir: "S:/Nirvana#split/1".into(), ..file("b", i as i64 + 1, t, 100. + 20. * i as f64, HIRES) }));
    assert!(build(&rows).albums.is_empty());
}

#[test]
fn a_pick_wins_over_the_album_and_the_album_over_the_setting() {
    let mut rows = album(&UTERO, &[HIRES, CD, MP3]);
    let path = "a FLAC-24/1";
    let chosen = |rows: &[VersionRow], policy| AlbumVersions::build(rows, policy).chosen(path).unwrap().path.clone();
    assert_eq!(chosen(&rows, VersionPolicy::Best), path);
    assert_eq!(chosen(&rows, VersionPolicy::Cd), "a FLAC-16/1");
    assert_eq!(chosen(&rows, VersionPolicy::Light), "a MP3-0/1");
    rows.iter_mut().for_each(|r| r.version_sound = Some("4|FLAC|16|44100".into()));
    assert_eq!(chosen(&rows, VersionPolicy::Best), "a FLAC-16/1");
    rows.iter_mut().find(|r| r.path == "a MP3-0/1").unwrap().version_pick = true;
    assert_eq!(chosen(&rows, VersionPolicy::Best), "a MP3-0/1");
    // Une qualité retenue puis disparue du disque : la préférée reprend.
    rows.iter_mut().for_each(|r| (r.version_pick, r.version_sound) = (false, Some("6|DSF|1|2822400".into())));
    assert_eq!(chosen(&rows, VersionPolicy::Best), path);
}

#[test]
fn a_forced_file_and_a_partial_list_keep_what_they_hold() {
    let rows = album(&UTERO, &[HIRES, CD]);
    let v = build(&rows);
    let list = v.shown(rows.iter().map(row).collect(), Some("a FLAC-16/3"));
    assert_eq!(list.iter().filter(|x| x.path.starts_with("a FLAC-16/")).map(|x| x.path.as_str()).collect::<Vec<_>>(), ["a FLAC-16/3"]);
    let only_cd: Vec<VersionRow> = rows.iter().filter(|r| r.bits_per_sample == 16).cloned().collect();
    assert_eq!(shown(&v, &only_cd).len(), 4);
}

#[test]
fn a_like_and_a_rating_hold_for_every_quality() {
    let rows = album(&UTERO, &[HIRES, CD]);
    let v = build(&rows);
    let mut list: Vec<TrackListRow> = rows.iter().map(row).collect();
    list.iter_mut().find(|x| x.path == "a FLAC-16/2").unwrap().rating = Some(4.);
    assert_eq!(v.shown(list, None).iter().find(|x| x.path == "a FLAC-24/2").unwrap().rating, Some(4.));
    let mut data = Data { versions: v, ..Default::default() };
    data.liked.insert("a FLAC-16/2".into());
    assert!(data.is_liked("a FLAC-24/2") && !data.is_liked("a FLAC-24/1"));
    data.player.path = Some("a FLAC-16/2".into());
    let list: Vec<TrackListRow> = rows.iter().filter(|r| r.bits_per_sample == 24).map(row).collect();
    assert_eq!(data.playing_in(&list), Some("a FLAC-24/2"));
}
