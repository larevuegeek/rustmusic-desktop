use super::quality_list::{albums_by_group, albums_by_tier};
use super::quality_tier::{album_group, album_mixed, album_tier};
use crate::models::quality::{QualityPick, QualityTier};
use crate::query::album::album_list_row::AlbumListRow;

fn album(id: &str, min: Option<i64>, max: Option<i64>, formats: &str) -> AlbumListRow {
    AlbumListRow { id: id.into(), quality_min: min, quality_max: max, formats: Some(formats.into()), ..Default::default() }
}

#[test]
fn the_weakest_track_sets_the_tier() {
    let a = album("a", Some(4), Some(5), "FLAC");
    assert_eq!(album_tier(&a), QualityTier::Cd);
    assert!(album_mixed(&a));
    assert!(!album_mixed(&album("b", Some(5), Some(5), "FLAC")));
    assert_eq!(album_tier(&album("c", None, None, "")), QualityTier::Unknown);
    assert_eq!(album_tier(&album("d", Some(6), Some(6), "DSF")), QualityTier::Dsd);
}

#[test]
fn groups_name_the_resolution_or_the_format() {
    let hires = AlbumListRow { min_bits: Some(24), min_sample_rate: Some(44_100), ..album("a", Some(5), Some(5), "FLAC") };
    assert_eq!(album_group(&hires, QualityTier::HiRes).0, "24/44.1");
    let dsd = AlbumListRow { min_sample_rate: Some(5_644_800), ..album("b", Some(6), Some(6), "DSF") };
    assert_eq!(album_group(&dsd, QualityTier::Dsd).0, "DSD128");
    let mp3 = AlbumListRow { lossy_bitrate: Some(245.), ..album("c", Some(3), Some(3), "MP3") };
    assert_eq!(album_group(&mp3, QualityTier::High).0, "MP3 256");
    assert_eq!(album_group(&album("d", Some(4), Some(4), "MP3,ALAC"), QualityTier::Cd).0, "ALAC");
}

#[test]
fn tiers_go_from_best_to_worst_without_empty_ones() {
    let albums = [album("a", Some(2), Some(2), "MP3"), album("b", Some(6), Some(6), "DSF"), album("c", Some(2), Some(3), "MP3")];
    let tiers: Vec<(QualityTier, usize)> = albums_by_tier(&albums).iter().map(|(t, l)| (*t, l.len())).collect();
    assert_eq!(tiers, [(QualityTier::Dsd, 1), (QualityTier::Standard, 2)]);
}

#[test]
fn higher_resolutions_come_first() {
    let r = |id: &str, bits, rate| AlbumListRow { min_bits: Some(bits), min_sample_rate: Some(rate), ..album(id, Some(5), Some(5), "FLAC") };
    let albums = [r("a", 24, 48_000), r("b", 24, 192_000), r("c", 24, 48_000)];
    let refs: Vec<&AlbumListRow> = albums.iter().collect();
    let groups: Vec<(String, usize)> = albums_by_group(&refs, QualityTier::HiRes).into_iter().map(|(g, l)| (g, l.len())).collect();
    assert_eq!(groups, [("24/192".to_string(), 1), ("24/48".to_string(), 2)]);
}

#[test]
fn a_pick_filters_by_tier_then_group() {
    let a = AlbumListRow { min_bits: Some(24), min_sample_rate: Some(96_000), ..album("a", Some(5), Some(5), "FLAC") };
    assert!(QualityPick { tier: QualityTier::HiRes, group: None }.matches(&a));
    assert!(QualityPick { tier: QualityTier::HiRes, group: Some("24/96".into()) }.matches(&a));
    assert!(!QualityPick { tier: QualityTier::HiRes, group: Some("24/192".into()) }.matches(&a));
    assert!(!QualityPick { tier: QualityTier::Cd, group: None }.matches(&a));
}
