use crate::models::tags::{WorkshopFile, WorkshopPage};

fn file(i: usize) -> WorkshopFile {
    WorkshopFile {
        path: format!("C:/musique/{i:05}.flac"),
        original: Default::default(),
        edits: Default::default(),
        readable: true,
        cover: None,
        pending_cover: None,
    }
}

#[test]
fn a_whole_library_builds_only_a_slice_of_the_workshop() {
    let mut page = WorkshopPage { files: (0..14_231).map(file).collect(), ..Default::default() };
    assert_eq!(page.window_lines().len(), page.window.initial);
    assert_eq!(page.window_lines()[0].path, "C:/musique/00000.flac");
    // La grille demande les lignes autour de la vue : seules celles-ci sont bâties.
    page.window.requested(10_000..10_150, false);
    let later = page.window_lines();
    assert_eq!(later.len(), 150);
    assert_eq!(later[0].path, "C:/musique/10000.flac");
}
