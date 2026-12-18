use super::quality_list::{albums_by_group, albums_by_tier};
use super::quality_tier::{album_mixed, track_tier};
use crate::models::quality::{AlbumQualities, QualityPick, QualityTier};
use crate::query::album::album_list_row::AlbumListRow;
use crate::query::track::track_list_row::TrackListRow;

/// `qualities` : « rang|format|bits|fréquence|débit|titres ».
fn album(id: &str, qualities: &str) -> AlbumListRow {
    AlbumListRow { id: id.into(), qualities: AlbumQualities::from(qualities.to_string()), ..Default::default() }
}

fn track(format: &str, bits: i32, rate: i32, kbps: i32) -> TrackListRow {
    TrackListRow { audio_format: Some(format.into()), bits_per_sample: Some(bits), sample_rate: Some(rate), bitrate: Some(kbps), ..Default::default() }
}

fn pick(tier: QualityTier, group: Option<&str>) -> QualityPick {
    QualityPick { tier, group: group.map(String::from) }
}

fn groups(a: &AlbumListRow) -> Vec<(QualityTier, String, i64)> {
    a.qualities.0.iter().map(|q| (q.tier, q.group.clone(), q.tracks)).collect()
}

/// « In Utero » en 24/96 et en CD : présent aux deux niveaux, chacun avec ses titres.
#[test]
fn an_album_counts_at_every_tier_where_it_has_tracks() {
    let albums = [album("utero", "4|FLAC|16|44100|900|12;5|FLAC|24|96000|2800|12")];
    let tiers: Vec<(QualityTier, usize)> = albums_by_tier(&albums).iter().map(|(t, l)| (*t, l.len())).collect();
    assert_eq!(tiers, [(QualityTier::HiRes, 1), (QualityTier::Cd, 1)]);
    assert_eq!(pick(QualityTier::HiRes, None).tracks(&albums[0]), 12);
    assert!(album_mixed(&albums[0]) && !album_mixed(&album("b", "5|FLAC|24|96000|0|9")));
}

#[test]
fn groups_name_the_resolution_or_the_format() {
    assert_eq!(groups(&album("a", "5|FLAC|24|44100|0|3")), [(QualityTier::HiRes, "24/44.1".into(), 3)]);
    assert_eq!(groups(&album("b", "6|DSF|1|5644800|0|3")), [(QualityTier::Dsd, "DSD128".into(), 3)]);
    assert_eq!(groups(&album("d", "4|ALAC|16|44100|0|3")), [(QualityTier::Cd, "ALAC".into(), 3)]);
    // Avec perte : le débit moyen des titres du format, quelle que soit leur fréquence.
    assert_eq!(groups(&album("c", "3|MP3|0|44100|230|1;3|MP3|0|48000|250|3")), [(QualityTier::High, "MP3 256".into(), 4)]);
}

#[test]
fn unknown_tracks_only_place_an_album_that_has_nothing_else() {
    assert_eq!(album("a", "0||0|0|0|2;4|FLAC|16|44100|0|9").qualities.tiers(), [QualityTier::Cd]);
    assert_eq!(album("b", "0|AAC|0|0|0|2").qualities.tiers(), [QualityTier::Unknown]);
    assert!(album("vide", "").qualities.has_tier(QualityTier::Unknown));
}

#[test]
fn higher_resolutions_come_first() {
    let albums = [album("a", "5|FLAC|24|48000|0|1"), album("b", "5|FLAC|24|192000|0|1;5|FLAC|24|48000|0|1"), album("c", "5|WAV|24|48000|0|1;5|FLAC|24|48000|0|1")];
    let refs: Vec<&AlbumListRow> = albums.iter().collect();
    let groups: Vec<(String, usize)> = albums_by_group(&refs, QualityTier::HiRes).into_iter().map(|(g, l)| (g, l.len())).collect();
    assert_eq!(groups, [("24/192".to_string(), 1), ("24/48".to_string(), 3)]);
}

#[test]
fn a_pick_keeps_its_albums_and_only_its_tracks() {
    let a = album("a", "5|FLAC|24|96000|0|12;3|MP3|0|44100|245|1");
    assert!(pick(QualityTier::HiRes, None).matches(&a) && pick(QualityTier::HiRes, Some("24/96")).matches(&a));
    assert!(!pick(QualityTier::HiRes, Some("24/192")).matches(&a) && !pick(QualityTier::Cd, None).matches(&a));
    let (hires, mp3) = (track("FLAC", 24, 96_000, 2800), track("MP3", 0, 44_100, 240));
    assert!(pick(QualityTier::HiRes, Some("24/96")).keeps(&hires, Some(&a)) && !pick(QualityTier::HiRes, None).keeps(&mp3, Some(&a)));
    assert!(pick(QualityTier::High, Some("MP3 256")).keeps(&mp3, Some(&a)) && !pick(QualityTier::High, Some("MP3 320")).keeps(&mp3, Some(&a)));
}

#[test]
fn a_track_has_the_tier_of_its_own_file() {
    let tiers = [track("DSF", 1, 2_822_400, 0), track("FLAC", 16, 96_000, 0), track("FLAC", 24, 44_100, 0), track("FLAC", 16, 48_000, 0), track("MP3", 0, 44_100, 224), track("AAC", 0, 44_100, 128), track("AAC", 0, 44_100, 0)];
    assert_eq!(
        tiers.iter().map(track_tier).collect::<Vec<_>>(),
        [QualityTier::Dsd, QualityTier::HiRes, QualityTier::HiRes, QualityTier::Cd, QualityTier::High, QualityTier::Standard, QualityTier::Unknown]
    );
}
