use super::proposal::{propose, year_of, SplitTags, SplitVerdict};

fn tag<'a>(album_artist: Option<&'a str>, artist: &'a str, year: Option<&'a str>, number: i32) -> SplitTags<'a> {
    SplitTags { artist: Some(artist), album_artist, year, disc: 1, number: Some(number) }
}

#[test]
fn two_greatest_hits_in_one_folder_are_told_apart() {
    let tracks = [
        tag(Some("Eurythmics"), "Eurythmics", Some("1991"), 1),
        tag(Some("Queen"), "Queen", Some("1981"), 1),
        tag(Some("Queen; Queen"), "Queen feat. David Bowie", Some("1981-10-26"), 2),
        tag(Some("Eurythmics"), "Eurythmics", Some("1991"), 2),
    ];
    let p = propose(&tracks);
    assert_eq!(p.verdict, SplitVerdict::Sure { doubled: true });
    assert_eq!(p.groups, vec![vec![1, 2], vec![0, 3]], "le plus ancien d'abord, « Queen; Queen » vaut « Queen »");
}

#[test]
fn a_shared_or_missing_year_is_never_sure() {
    let same = [tag(Some("Zucchero"), "Zucchero", Some("2007"), 1), tag(Some("Zucchero & Pavarotti"), "Zucchero", Some("2007"), 2)];
    assert_eq!(propose(&same).verdict, SplitVerdict::SameYear);
    let none = [tag(Some("Queen"), "Queen", None, 1), tag(Some("Eurythmics"), "Eurythmics", Some("1991"), 1)];
    assert_eq!(propose(&none).verdict, SplitVerdict::NoYear);
    assert_eq!(propose(&none).groups.len(), 2, "le découpage par artiste reste proposé");
}

#[test]
fn a_compilation_without_album_artist_is_left_alone() {
    // Chaque piste a son artiste, son année et son numéro : une compilation.
    let compilation = [tag(None, "ABBA", Some("1976"), 1), tag(None, "Toto", Some("1982"), 2), tag(None, "a-ha", Some("1985"), 3)];
    assert_eq!(propose(&compilation).verdict, SplitVerdict::Unclear);
    // Deux artistes, deux titres chacun, numéros en double : deux albums.
    let two = [
        tag(None, "Queen", Some("1981"), 1),
        tag(None, "Queen", Some("1981"), 2),
        tag(None, "Eurythmics", Some("1991"), 1),
        tag(None, "Eurythmics", Some("1991"), 2),
    ];
    assert_eq!(propose(&two).verdict, SplitVerdict::Sure { doubled: true });
}

#[test]
fn a_half_tagged_album_is_not_sure() {
    let half = [tag(Some("Queen"), "Queen", Some("1981"), 1), tag(None, "Eurythmics", Some("1991"), 1)];
    assert_eq!(propose(&half).verdict, SplitVerdict::Unclear);
}

#[test]
fn one_artist_or_no_track_proposes_nothing() {
    let one = [tag(Some("Queen"), "Queen", Some("1981"), 1), tag(Some("Queen"), "Queen", Some("2011"), 1)];
    assert_eq!(propose(&one).verdict, SplitVerdict::OneArtist);
    assert_eq!(propose(&[]).verdict, SplitVerdict::OneArtist);
}

#[test]
fn years_are_read_from_full_dates() {
    assert_eq!(year_of(Some(" 1981-10-26 ")), Some(1981));
    assert_eq!(year_of(Some("81")), None);
    assert_eq!(year_of(Some("0000")), None);
}
