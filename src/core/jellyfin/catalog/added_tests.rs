use super::*;

#[test]
fn reads_the_date_created_of_a_jellyfin_song() {
    // Sans `DateCreated` dans les champs demandés, Jellyfin et Emby ne la renvoient pas.
    assert!(FIELDS.split(',').any(|f| f == "DateCreated"));
    let song = parse_song(&json!({ "Id": "a79", "Name": "Bend", "DateCreated": "2019-11-28T06:07:13.0000000Z" })).unwrap();
    assert_eq!(song.added_at.as_deref(), Some("2019-11-28 06:07:13"));
    let unknown = parse_song(&json!({ "Id": "a80", "Name": "Bend", "DateCreated": "0001-01-01T00:00:00.0000000Z" })).unwrap();
    assert_eq!(unknown.added_at, None);
    assert_eq!(parse_song(&json!({ "Id": "a81", "Name": "Bend" })).unwrap().added_at, None);
}
