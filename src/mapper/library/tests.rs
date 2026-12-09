use super::collection_menu::reveal_target;

#[test]
fn an_album_reveals_its_first_track() {
    let paths = ["/music/Nirvana/Nevermind/01.flac", "/music/Nirvana/Nevermind/02.flac"];
    assert_eq!(reveal_target(&paths, &["/music"]).as_deref(), Some("/music/Nirvana/Nevermind/01.flac"));
}

#[test]
fn an_artist_reveals_the_folder_of_its_albums() {
    let paths = ["/music/Nirvana/Nevermind/01.flac", "/music/Nirvana/In Utero/01.flac", "/music/Nirvana/Bleach/CD1/01.flac"];
    let target = reveal_target(&paths, &["/music"]).unwrap();
    assert_eq!(std::path::Path::new(&target), std::path::Path::new("/music/Nirvana"));
}

#[test]
fn an_artist_spread_over_the_library_reveals_its_first_track() {
    // Le dossier commun serait la racine : le premier morceau, plus utile.
    let paths = ["/music/Nirvana/Nevermind/01.flac", "/music/Compilations/Grunge/03.flac"];
    assert_eq!(reveal_target(&paths, &["/music"]).as_deref(), Some("/music/Nirvana/Nevermind/01.flac"));
    assert_eq!(reveal_target(&[], &["/music"]), None);
}
