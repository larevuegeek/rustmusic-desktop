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
    let first = page.window_lines().len();
    assert!(first <= page.window.capacity);
    assert_eq!(page.window_lines()[0].path, "C:/musique/00000.flac");
    // Près du bas : la tranche suivante arrive, la fenêtre reste bornée.
    for _ in 0..400 {
        let len = page.lines().len();
        let geometry = crate::models::shared::CarouselGeometry {
            offset: 10_000.,
            max: 10_100.,
            ..Default::default()
        };
        page.window.scrolled(geometry, len, true);
    }
    let later = page.window_lines();
    assert!(later.len() <= page.window.capacity + crate::controller::shared::list_window::SLICE);
    assert!(later[0].path.as_str() > "C:/musique/00000.flac");
}
