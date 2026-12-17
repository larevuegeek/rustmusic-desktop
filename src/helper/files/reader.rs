use std::{collections::HashSet, fs::{self}, path::{Path, PathBuf}};

use super::audio_formats::is_audio_path as is_audio;

pub fn read_dir_deep(
    directory: &str,
    files: &mut Vec<PathBuf>
) {
    read_dir_deep_with_progress(directory, files, &mut Vec::new(), &mut Vec::new(), &mut |_| true);
}

/// `on_progress` reçoit le nombre de fichiers trouvés ; faux arrête le parcours.
/// `sheets` reçoit les feuilles CUE ; `unreadable`, les dossiers lus en partie ou pas du tout : leurs fichiers manquent au listage.
/// Sans récursion, et chaque dossier n'est lu qu'une fois : une jonction qui boucle
/// (vieux disque système, « Application Data ») ne fait plus tourner le scan sans fin.
pub fn read_dir_deep_with_progress(
    directory: &str,
    files: &mut Vec<PathBuf>,
    sheets: &mut Vec<PathBuf>,
    unreadable: &mut Vec<PathBuf>,
    on_progress: &mut dyn FnMut(usize) -> bool,
) -> bool {
    read_dir_deep_inner(directory, files, sheets, None, unreadable, on_progress)
}

/// Variante qui recueille aussi les listes `.xspf` (VLC) trouvées lors du parcours.
pub fn read_dir_deep_with_playlists(
    directory: &str,
    files: &mut Vec<PathBuf>,
    sheets: &mut Vec<PathBuf>,
    playlists: &mut Vec<PathBuf>,
    unreadable: &mut Vec<PathBuf>,
    on_progress: &mut dyn FnMut(usize) -> bool,
) -> bool {
    read_dir_deep_inner(directory, files, sheets, Some(playlists), unreadable, on_progress)
}

fn read_dir_deep_inner(
    directory: &str,
    files: &mut Vec<PathBuf>,
    sheets: &mut Vec<PathBuf>,
    mut playlists: Option<&mut Vec<PathBuf>>,
    unreadable: &mut Vec<PathBuf>,
    on_progress: &mut dyn FnMut(usize) -> bool,
) -> bool {
    let mut visited: HashSet<PathBuf> = HashSet::new();
    let mut stack: Vec<PathBuf> = vec![PathBuf::from(directory)];

    while let Some(dir) = stack.pop() {
        let real = fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
        if !visited.insert(real) {
            continue;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) => {
                log::warn!("Impossible de lire le dir {:?}: {}", dir, e);
                unreadable.push(dir);
                continue;
            }
        };

        let mut subdirs: Vec<PathBuf> = Vec::new();
        let mut partial = false;
        for entry in entries {
            let Ok(entry) = entry else { partial = true; continue };
            let path: PathBuf = entry.path();
            let Ok(kind) = entry.file_type() else { partial = true; continue };
            // Un lien vers un dossier est suivi ; `visited` coupe les boucles.
            let is_dir_entry = kind.is_dir() || (kind.is_symlink() && path.is_dir());

            if is_dir_entry {
                if !is_system_dir(&path) {
                    subdirs.push(path);
                }
            } else if is_audio(&path) {
                files.push(path);
                if !on_progress(files.len()) {
                    return false;
                }
            } else if is_cue(&path) {
                sheets.push(path);
            } else if is_xspf(&path) {
                if let Some(list) = playlists.as_deref_mut() {
                    list.push(path);
                }
            }
        }
        if partial {
            unreadable.push(dir.clone());
        }
        // Pile : à l'envers pour garder l'ordre de lecture.
        stack.extend(subdirs.into_iter().rev());
    }

    on_progress(files.len())
}

pub fn is_cue(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("cue"))
}

pub fn is_xspf(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("xspf"))
}

/// Corbeille et données système Windows : jamais de musique, parfois des milliers d'entrées.
fn is_system_dir(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("$RECYCLE.BIN") || n.eq_ignore_ascii_case("System Volume Information"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rustmusic-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("A/B")).unwrap();
        fs::write(d.join("A/un.flac"), b"").unwrap();
        fs::write(d.join("A/B/deux.MP3"), b"").unwrap();
        fs::write(d.join("A/note.txt"), b"").unwrap();
        fs::create_dir_all(d.join("$RECYCLE.BIN")).unwrap();
        fs::write(d.join("$RECYCLE.BIN/efface.flac"), b"").unwrap();
        d
    }

    #[test]
    fn finds_audio_and_skips_recycle_bin() {
        let d = test_dir("parcours");
        let mut files = Vec::new();
        read_dir_deep(d.to_str().unwrap(), &mut files);
        let mut names: Vec<_> = files.iter().map(|f| f.file_name().unwrap().to_string_lossy().to_string()).collect();
        names.sort();
        assert_eq!(names, ["deux.MP3", "un.flac"]);
        let _ = fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[test]
    fn looping_junction_does_not_recurse_forever() {
        let d = test_dir("boucle");
        // A/B/retour → A : sans garde, A/B/retour/B/retour/… à l'infini.
        let ok = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(d.join("A").join("B").join("retour"))
            .arg(d.join("A"))
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        assert!(ok, "mklink /J indisponible");
        let mut files = Vec::new();
        read_dir_deep(d.to_str().unwrap(), &mut files);
        assert_eq!(files.len(), 2);
        let _ = fs::remove_dir(d.join("A").join("B").join("retour"));
        let _ = fs::remove_dir_all(&d);
    }
}
