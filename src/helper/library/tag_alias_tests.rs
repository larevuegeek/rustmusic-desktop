use super::*;
use serde_json::json;

#[test]
fn old_and_new_names_share_one_canonical_name() {
    for name in ["TPUB", "Label", "label", "ORGANIZATION", "Publisher", "com.apple.iTunes:LABEL", "©pub"] {
        assert_eq!(canonical(name), "LABEL", "{name}");
    }
    assert_eq!(canonical("TSOP"), "ARTISTSORT");
    assert_eq!(canonical("TXXX:Discogs_Release_Id"), "DISCOGS_RELEASE_ID");
    // L'ancien « TXXX » sans description ne désigne rien de connu.
    assert_eq!(canonical("TXXX"), "TXXX");
}

#[test]
fn a_dedicated_field_and_its_old_free_tag_are_one_tag() {
    let both = |key: &str| match lookup(key) {
        TagRef::Custom { field, name, .. } => (field, name),
        other => panic!("{key} : {other:?}"),
    };
    assert_eq!(both("custom:Label"), (Some("publisher"), "LABEL".into()));
    assert_eq!(both("publisher"), (Some("publisher"), "LABEL".into()));
    assert_eq!(both("custom:TMED"), (Some("media_type"), "MEDIA".into()));
    assert_eq!(both("custom:Discogs"), (None, "DISCOGS".into()));
    assert_eq!(lookup("composer"), TagRef::Field("composer".into()));
}

#[test]
fn read_finds_an_old_track_and_a_reread_one() {
    let old = json!({"publisher": null, "custom_tags": [["TPUB", "Sub Pop"]]});
    let new = json!({"publisher": "Sub Pop", "custom_tags": []});
    for key in ["custom:Label", "custom:LABEL", "publisher", "custom:organization"] {
        assert_eq!(read(&old, key).as_deref(), Some("Sub Pop"), "ancien, {key}");
        assert_eq!(read(&new, key).as_deref(), Some("Sub Pop"), "relu, {key}");
    }
    let mixed_case = json!({"custom_tags": [["Asin", "B000"]]});
    assert_eq!(read(&mixed_case, "custom:ASIN").as_deref(), Some("B000"));
}

#[test]
fn proposals_fold_old_names_into_new_ones() {
    assert_eq!(proposal_key("custom:TPUB"), "publisher");
    assert_eq!(proposal_key("custom:LABEL"), "publisher");
    assert_eq!(proposal_key("publisher"), "publisher");
    assert_eq!(proposal_key("custom:TSOP"), proposal_key("custom:ArtistSort"));
    assert_eq!(proposal_key("custom:Asin"), proposal_key("custom:ASIN"));
}

#[test]
fn only_known_names_reach_the_sql_text() {
    let (sql, bind) = sql_value("custom:Label");
    assert!(sql.contains("'$.publisher'") && sql.contains("'TPUB'"), "{sql}");
    assert_eq!(bind, "LABEL");
    assert_eq!(sql.matches('?').count(), 1);

    let hostile = "x'; DROP TABLE library_tracks; --";
    let (sql, bind) = sql_value(&format!("custom:{hostile}"));
    assert!(!sql.to_ascii_uppercase().contains(&hostile.to_ascii_uppercase()), "{sql}");
    assert_eq!(bind, hostile.to_ascii_uppercase());
}
