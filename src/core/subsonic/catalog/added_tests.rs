use super::*;

fn get_lucky() -> RemoteSong {
    RemoteSong {
        id: "s1".into(),
        album_id: Some("al9".into()),
        title: "Get Lucky".into(),
        artist: Some("Daft Punk".into()),
        year: Some(2013),
        track: Some(8),
        duration: Some(369.0),
        bit_depth: Some(24),
        suffix: Some("flac".into()),
        starred: true,
        ..Default::default()
    }
}

#[test]
fn the_fingerprint_of_a_known_song_does_not_move() {
    // Valeur d'avant la date d'ajout : la changer réécrirait tous les morceaux des serveurs.
    assert_eq!(get_lucky().fingerprint(), "6b54b165822d8935798b8129097c2667");
}

#[test]
fn the_added_date_stays_out_of_the_fingerprint() {
    let mut dated = get_lucky();
    dated.added_at = Some("2021-06-01 10:00:00".into());
    assert_eq!(dated.fingerprint(), get_lucky().fingerprint());
}

#[test]
fn server_dates_are_written_in_utc_in_the_database_format() {
    // Navidrome, Jellyfin (7 décimales), décalage horaire, sans fuseau (pris pour UTC).
    assert_eq!(added_date("2023-04-05T10:11:12.345Z").as_deref(), Some("2023-04-05 10:11:12"));
    assert_eq!(added_date("2019-11-28T06:07:13.0000000Z").as_deref(), Some("2019-11-28 06:07:13"));
    assert_eq!(added_date("2023-04-05T12:11:12+02:00").as_deref(), Some("2023-04-05 10:11:12"));
    assert_eq!(added_date("2023-04-05T10:11:12").as_deref(), Some("2023-04-05 10:11:12"));
    assert_eq!(added_date(" 2023-04-05 10:11:12 ").as_deref(), Some("2023-04-05 10:11:12"));
    // Date inconnue (Jellyfin), à venir, illisible : aucune.
    assert_eq!(added_date("0001-01-01T00:00:00.0000000Z"), None);
    assert_eq!(added_date("2999-01-01T00:00:00Z"), None);
    assert_eq!(added_date("hier"), None);
    assert_eq!(added_date(""), None);
}

#[test]
fn reads_the_created_date_of_a_subsonic_song() {
    let song = parse_song(&serde_json::json!({ "id": "a", "title": "A", "created": "2023-04-05T10:11:12.345Z" })).unwrap();
    assert_eq!(song.added_at.as_deref(), Some("2023-04-05 10:11:12"));
    let undated = parse_song(&serde_json::json!({ "id": "b", "title": "B" })).unwrap();
    assert_eq!(undated.added_at, None);
}
