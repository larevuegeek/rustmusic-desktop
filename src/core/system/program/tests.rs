use super::*;

/// Chemin retenu quand seuls `files` existent.
fn resolve(path: &str, files: &[&str]) -> PathBuf {
    replaced(path.into(), |file| files.iter().any(|f| Path::new(f) == file))
}

#[test]
fn an_untouched_program_keeps_its_path() {
    assert_eq!(resolve("/usr/bin/rustmusic", &["/usr/bin/rustmusic"]), Path::new("/usr/bin/rustmusic"));
}

#[test]
fn a_replaced_program_is_the_new_file() {
    assert_eq!(resolve("/usr/bin/rustmusic (deleted)", &["/usr/bin/rustmusic"]), Path::new("/usr/bin/rustmusic"));
}

#[test]
fn a_removed_program_keeps_the_path_of_the_system() {
    assert_eq!(resolve("/usr/bin/rustmusic (deleted)", &[]), Path::new("/usr/bin/rustmusic (deleted)"));
}

#[test]
fn a_file_really_named_that_way_is_kept() {
    let files = ["/opt/rustmusic (deleted)", "/opt/rustmusic"];
    assert_eq!(resolve("/opt/rustmusic (deleted)", &files), Path::new("/opt/rustmusic (deleted)"));
}
