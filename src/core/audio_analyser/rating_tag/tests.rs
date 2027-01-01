use symphonia::core::meta::{RawTag, RawTagSubField, StandardTag, Tag};

use super::stars;

fn free(key: &str, value: &str) -> Tag {
    Tag::new(RawTag::new(key, value.to_string()))
}

fn standard(key: &str, value: &str, ppm: u32) -> Tag {
    Tag::new_from_parts(key, value.to_string(), Some(StandardTag::Rating(ppm)))
}

#[test]
fn rating_is_out_of_five_or_out_of_a_hundred() {
    let read = |value: &str| stars([free("RATING", value)].iter());
    for (value, expected) in [("1", 1.0), ("2", 2.0), ("3", 3.0), ("4", 4.0), ("5", 5.0), ("4.5", 4.5), ("3,5", 3.5), (" 4 ", 4.0), ("20", 1.0), ("60", 3.0), ("90", 4.5), ("100", 5.0)] {
        assert_eq!(read(value), Some(expected), "RATING={value}");
    }
    for value in ["0", "", "101", "500", "-1", "NaN", "cinq"] {
        assert_eq!(read(value), None, "RATING={value}");
    }
}

/// Symphonia l'a déjà converti sur 100 : le texte du fichier passe devant.
#[test]
fn the_text_of_the_file_wins_over_the_conversion() {
    assert_eq!(stars([standard("rating", "5", 50_000)].iter()), Some(5.0));
}

#[test]
fn every_container_spells_it_its_own_way() {
    let txxx = Tag::new(RawTag::new_with_sub_fields("TXXX", "4".to_string(), vec![RawTagSubField::new("DESCRIPTION", "RATING".to_string())].into_boxed_slice()));
    assert_eq!(stars([txxx].iter()), Some(4.0));
    assert_eq!(stars([free("----:com.apple.iTunes:RATING", "3")].iter()), Some(3.0));
    assert_eq!(stars([free("FMPS_Rating", "0.8")].iter()), Some(4.0));
}

/// Le `rate` d'un MP4 est toujours sur 100, et POPM garde sa conversion.
#[test]
fn other_ratings_keep_their_scale() {
    assert_eq!(stars([standard("rate", "80", 800_000)].iter()), Some(4.0));
    assert_eq!(stars([standard("rate", "10", 100_000)].iter()), Some(0.5));
    assert_eq!(stars([free("RATING", "2"), standard("POPM", "255", 1_000_000)].iter()), Some(5.0));
    assert_eq!(stars([standard("POPM", "0", 0), free("RATING", "2")].iter()), Some(2.0));
    assert_eq!(stars([free("CONTENTRATING", "5")].iter()), None);
    assert_eq!(stars([].iter()), None);
}
