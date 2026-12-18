use super::folder_list::sort_library_dirs;
use crate::controller::shared::section_windows::tests::{open, run, shown};
use crate::entity::library::dir_entry::DirEntry;
use crate::entity::library::library_dirs::LibraryDir;
use crate::models::albums::ViewMode;
use crate::models::app::{Route, Section};
use crate::models::folders::FoldersPage;

fn dir(name: &str, files: i64, size: i64) -> LibraryDir {
    LibraryDir { name: name.into(), total_files: files, total_size: size, ..Default::default() }
}

#[test]
fn library_folders_follow_the_chosen_sort() {
    let dirs = [dir("Musique", 10, 300), dir("Archives", 50, 100), dir("Concerts", 20, 900)];
    let names = |sort| {
        let mut l: Vec<&LibraryDir> = dirs.iter().collect();
        sort_library_dirs(&mut l, sort);
        l.iter().map(|d| d.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(names("name"), ["Archives", "Concerts", "Musique"]);
    assert_eq!(names("files"), ["Archives", "Concerts", "Musique"]);
    assert_eq!(names("size"), ["Concerts", "Musique", "Archives"]);
}

fn entry(name: &str, is_dir: bool) -> DirEntry {
    DirEntry {
        name: name.into(),
        path: format!("/music/album/{name}"),
        is_dir,
        size: 1,
        extension: (!is_dir).then(|| "flac".into()),
        title: Some(name.into()),
        artist: None,
        duration: None,
        thumbnail_path: None,
        track_id: None,
        preview: None,
    }
}

/// Un dossier ouvert : ses `files` morceaux et ses `dirs` sous-dossiers, filtrés par `search`.
fn page(files: usize, dirs: usize, search: &str) -> FoldersPage {
    let files = (0..files).map(|i| entry(&format!("Titre {i}."), false));
    let dirs = (0..dirs).map(|i| entry(&format!("CD{i}"), true));
    FoldersPage {
        path: Some("/music/album".into()),
        breadcrumb: vec![("album".into(), "/music/album".into())],
        entries: files.chain(dirs).collect(),
        search: search.into(),
        sort: "name",
        ..Default::default()
    }
}

/// Ticket #115 : en grille, un dossier sans sous-dossier annonçait « Aucun élément ne correspond ».
#[test]
fn a_folder_holding_only_files_shows_them() {
    run(|| {
        for mode in [ViewMode::Grid, ViewMode::List] {
            let app = open(mode, Route::Library(Section::Folders), |m| m.views.folders = Some(page(8, 0, "")));
            assert_eq!(shown(&app), (0..8).collect::<Vec<_>>(), "{mode:?}");
        }
    });
}

#[test]
fn nothing_matches_only_when_neither_folder_nor_file_does() {
    run(|| {
        for mode in [ViewMode::Grid, ViewMode::List] {
            for (files, dirs, search, expected) in [(2, 0, "", false), (2, 1, "titre 0", false), (0, 2, "cd1", false), (2, 2, "zzz", true), (0, 0, "", false)] {
                let app = open(mode, Route::Library(Section::Folders), |m| m.views.folders = Some(page(files, dirs, search)));
                let view = app.app().folders_view().unwrap();
                assert_eq!(view.no_match, expected, "{mode:?}, {files} fichiers, {dirs} dossiers, « {search} »");
            }
        }
    });
}
