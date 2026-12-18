use std::sync::Arc;

use symphonia::core::meta::well_known::{METADATA_ID_FLAC, METADATA_ID_ID3V2};
use symphonia::core::meta::{MetadataBuilder, MetadataId, MetadataInfo, StandardTag, Tag};

use super::AudioAnalyser;
use crate::entity::audio::audio_tags::AudioTags;

fn year_of(id: MetadataId, tags: Vec<(&str, &str, StandardTag)>) -> Option<String> {
    let mut builder = MetadataBuilder::new(MetadataInfo { metadata: id, short_name: "test", long_name: "test" });
    for (key, value, std) in tags {
        builder.add_tag(Tag::new_from_parts(key, value.to_string(), Some(std)));
    }
    AudioAnalyser::tags_reader(AudioTags::new(), &builder.build(), false).year
}

fn date(v: &str) -> StandardTag {
    StandardTag::RecordingDate(Arc::new(v.to_string()))
}

/// Picard en ID3v2.3 : TDAT « 2802 » (28 février) n'est pas l'année (#99).
#[test]
fn tdat_before_tyer_keeps_the_year() {
    let year = year_of(METADATA_ID_ID3V2, vec![("TDAT", "2802", date("2802")), ("TYER", "1983", StandardTag::RecordingYear(1983))]);
    assert_eq!(year.as_deref(), Some("1983"));
}

#[test]
fn tyer_before_tdat_keeps_the_year() {
    let year = year_of(METADATA_ID_ID3V2, vec![("TYER", "1983", StandardTag::RecordingYear(1983)), ("TDAT", "2802", date("2802"))]);
    assert_eq!(year.as_deref(), Some("1983"));
}

#[test]
fn tdat_alone_gives_no_year() {
    assert_eq!(year_of(METADATA_ID_ID3V2, vec![("TDAT", "2802", date("2802"))]), None);
}

/// Certains logiciels rangent la date entière dans TDAT.
#[test]
fn a_full_date_in_tdat_gives_the_year() {
    assert_eq!(year_of(METADATA_ID_ID3V2, vec![("TDAT", "2019-08-23", date("2019-08-23"))]).as_deref(), Some("2019"));
}

#[test]
fn full_dates_give_their_year() {
    let id3v24 = year_of(METADATA_ID_ID3V2, vec![("TDRC", "1983-02-28", date("1983-02-28"))]);
    let flac = year_of(METADATA_ID_FLAC, vec![("DATE", "1983-02-28", date("1983-02-28"))]);
    assert_eq!((id3v24.as_deref(), flac.as_deref()), (Some("1983"), Some("1983")));
}
