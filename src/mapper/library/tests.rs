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

use super::library_scope::{import_target, in_source, library_in_source};
use crate::entity::library::library::Library;

fn library(id: i64, server_id: Option<i64>, is_default: bool) -> Library {
    Library {
        id,
        profile_id: 1,
        name: format!("b{id}"),
        description: None,
        cover: None,
        position: id,
        total_tracks: 0,
        total_albums: 0,
        total_artists: 0,
        is_default,
        created_at: String::new(),
        updated_at: None,
        server_id,
        server_name: None,
    }
}

#[test]
fn a_library_belongs_to_its_own_source_only() {
    assert!(in_source(None, Some(0)));
    assert!(!in_source(Some(2), Some(0)));
    assert!(in_source(Some(2), Some(2)));
    assert!(!in_source(Some(2), Some(3)));
    assert!(!in_source(None, Some(2)));
    assert!(in_source(None, None) && in_source(Some(2), None));
}

#[test]
fn local_files_never_go_to_a_server_library() {
    let local = library(1, None, false);
    let emby = library(3, Some(2), true);
    // Ouverte et locale : elle.
    assert_eq!(import_target(&[local.clone(), emby.clone()], Some(1)), Some(1));
    // Ouverte sur un serveur : la bibliothèque locale.
    assert_eq!(import_target(&[local.clone(), emby.clone()], Some(3)), Some(1));
    // Serveur seul : aucune, la page d'import en crée une.
    assert_eq!(import_target(&[emby.clone()], Some(3)), None);
    assert_eq!(import_target(&[], None), None);
}

#[test]
fn the_default_local_library_comes_before_the_first() {
    let libraries = [library(1, None, false), library(2, None, true), library(3, Some(9), false)];
    assert_eq!(import_target(&libraries, Some(3)), Some(2));
    assert_eq!(import_target(&libraries, None), Some(2));
}

#[test]
fn choosing_a_source_keeps_or_closes_the_open_library() {
    let libraries = [library(1, None, true), library(3, Some(2), false), library(4, Some(2), false)];
    // L'ouverte reste si elle est de la source, et sous « Toutes ».
    assert_eq!(library_in_source(&libraries, Some(4), Some(2)), Some(4));
    assert_eq!(library_in_source(&libraries, Some(4), None), Some(4));
    // Sinon la première de la source, et aucune pour une source vide.
    assert_eq!(library_in_source(&libraries, Some(1), Some(2)), Some(3));
    assert_eq!(library_in_source(&libraries, Some(1), Some(7)), None);
}
