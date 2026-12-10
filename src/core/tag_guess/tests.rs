use super::guess::{read, Hints, Origin};

const ROOTS: [&str; 2] = [r"S:\Mp3 - 320 kbits", r"S:\Musique HD\FLAC"];

fn best(h: &Hints, key: &str) -> String {
    h.best(key).map(|x| x.value.clone()).unwrap_or_default()
}

#[test]
fn artist_year_album_folders_and_a_numbered_file() {
    let h = read(r"S:\Mp3 - 320 kbits\Arctic Monkeys\Arctic Monkeys - 2006 - When the Sun Goes Down\02 Stickin' To The Floor.mp3", &ROOTS);
    assert_eq!(best(&h, "title"), "Stickin' To The Floor");
    assert_eq!(best(&h, "artist"), "Arctic Monkeys");
    assert_eq!(best(&h, "album"), "When the Sun Goes Down");
    assert_eq!(best(&h, "year"), "2006");
    assert_eq!(best(&h, "track_number"), "2");
    // Le nom brut et l'album restent proposés pour le titre.
    let titles: Vec<&str> = h.title.iter().map(|x| x.value.as_str()).collect();
    assert_eq!(titles, ["Stickin' To The Floor", "02 Stickin' To The Floor", "When the Sun Goes Down"]);
    assert_eq!(h.artist[0].origin, Origin::Folder);
}

#[test]
fn disc_folders_and_the_artist_repeated_in_the_file_name() {
    let h = read(r"S:\Mp3 - 320 kbits\Metallica\Metallica - 1998 - Garage Inc (2CD)\CD 2\15 Metallica - Stone Dead Forever.mp3", &ROOTS);
    assert_eq!(best(&h, "title"), "Stone Dead Forever");
    assert_eq!(best(&h, "album"), "Garage Inc");
    assert_eq!(best(&h, "disc_number"), "2");
    assert_eq!(best(&h, "track_number"), "15");
    let h = read(r"S:\Mp3 - 320 kbits\ZZ Top\ZZ Top - 2017 - Greatest Hits\CD2\08. Groovy Little Hippie Pad.mp3", &ROOTS);
    assert_eq!((best(&h, "disc_number"), best(&h, "track_number"), best(&h, "title")), ("2".into(), "8".into(), "Groovy Little Hippie Pad".into()));
}

#[test]
fn compilations_take_the_artist_from_the_file_name() {
    let h = read(r"S:\Mp3 - 320 kbits\VA\VA - 2014 - USA Top 50 Chart - 18 January 2014\21 - Macklemore & Ryan Lewis - White Walls.mp3", &ROOTS);
    assert_eq!(best(&h, "artist"), "Macklemore & Ryan Lewis");
    assert_eq!(best(&h, "title"), "White Walls");
    assert_eq!(best(&h, "album"), "USA Top 50 Chart - 18 January 2014");
    // « BO » n'est pas un artiste.
    let h = read(r"S:\Musique HD\FLAC\BO\BO - 1978 - Grease - The Soundtrack from the Motion Picture\15 Born to Hand Jive.wav", &ROOTS);
    assert!(h.artist.is_empty());
    assert_eq!(best(&h, "title"), "Born to Hand Jive");
    assert_eq!(best(&h, "album"), "Grease - The Soundtrack from the Motion Picture");
}

#[test]
fn format_words_and_vinyl_sides_are_left_out() {
    let h = read(r"S:\Musique HD\FLAC\Samantha Fox\Samantha Fox - 1989 - The Hits Collection - FLAC\Samantha Fox - The Hits Collection.flac", &ROOTS);
    assert_eq!(best(&h, "album"), "The Hits Collection");
    assert_eq!(best(&h, "title"), "The Hits Collection");
    let h = read(r"S:\Musique HD\DSD\Adele - 2015 - 25\B6.Sweetest Devotion.dff", &[r"S:\Musique HD\DSD"]);
    assert_eq!(best(&h, "title"), "Sweetest Devotion");
    assert!(h.track.is_empty());
    assert_eq!((best(&h, "artist"), best(&h, "album"), best(&h, "year")), ("Adele".into(), "25".into(), "2015".into()));
}

#[test]
fn other_folder_shapes() {
    let h = read("/music/Daft Punk/Discovery (2001)/1-03 Digital Love.flac", &["/music"]);
    assert_eq!((best(&h, "album"), best(&h, "year"), best(&h, "artist")), ("Discovery".into(), "2001".into(), "Daft Punk".into()));
    assert_eq!((best(&h, "disc_number"), best(&h, "track_number"), best(&h, "title")), ("1".into(), "3".into(), "Digital Love".into()));
    let h = read("/music/Air/1998 - Moon Safari/sexy_boy.mp3", &["/music"]);
    assert_eq!((best(&h, "album"), best(&h, "year"), best(&h, "title")), ("Moon Safari".into(), "1998".into(), "sexy boy".into()));
    // Sans dossier de bibliothèque connu, la racine du disque n'est jamais lue.
    let h = read(r"D:\Song.mp3", &[]);
    assert_eq!(best(&h, "title"), "Song");
    assert!(h.artist.is_empty() && h.album.is_empty());
}
