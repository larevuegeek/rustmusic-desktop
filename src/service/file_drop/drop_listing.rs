//! Ce qui est déposé sur la fenêtre (#116) : morceaux dans l'ordre, feuilles CUE, listes.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::core::cue::{resolve, sheet};
use crate::helper::files::audio_formats::is_audio_path;
use crate::helper::files::reader::{is_cue, is_playlist, read_dir_deep_with_progress, Listing};
use crate::mapper::albums::natural_cmp;

#[derive(Default)]
pub struct Dropped {
    /// `files` dans l'ordre naturel, dossier par dossier.
    pub listing: Listing,
    /// Dossiers déposés tels quels, pour les ajouter à la bibliothèque.
    pub folders: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropKind {
    Tracks,
    /// Des listes sans aucun morceau à côté.
    Playlists,
    Nothing,
}

impl Dropped {
    pub fn kind(&self) -> DropKind {
        match (self.listing.files.is_empty(), self.listing.playlists.is_empty()) {
            (false, _) => DropKind::Tracks,
            (true, false) => DropKind::Playlists,
            (true, true) => DropKind::Nothing,
        }
    }
}

/// `keep_going` reçoit le nombre de morceaux trouvés ; faux arrête là, avec ce qui est déjà lu.
pub fn list(paths: &[PathBuf], keep_going: &mut dyn FnMut(usize) -> bool) -> Dropped {
    let mut out = Dropped::default();
    let mut loose: Vec<PathBuf> = Vec::new();
    for path in paths {
        if path.is_dir() {
            out.folders.push(path.clone());
            if !read_dir_deep_with_progress(&path.to_string_lossy(), &mut out.listing, keep_going) {
                break;
            }
        } else if is_audio_path(path) {
            loose.push(path.clone());
        } else if is_cue(path) {
            loose.extend(files_of_sheet(path));
        } else if is_playlist(path) {
            out.listing.playlists.push(path.clone());
        }
    }
    out.listing.sheets.extend(sheets_beside(&loose));
    out.listing.files.append(&mut loose);

    let mut seen = HashSet::new();
    out.listing.files.retain(|f| seen.insert(f.clone()));
    let mut seen = HashSet::new();
    out.listing.sheets.retain(|f| seen.insert(f.clone()));
    out.listing.files.sort_by(|a, b| path_cmp(a, b));
    out.listing.playlists.sort_by(|a, b| path_cmp(a, b));
    out
}

/// « 2 » avant « 10 », dossier par dossier.
fn path_cmp(a: &Path, b: &Path) -> Ordering {
    let text = |p: Option<&Path>| p.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    natural_cmp(&text(a.parent()), &text(b.parent())).then_with(|| natural_cmp(&text(a.file_name().map(Path::new)), &text(b.file_name().map(Path::new))))
}

fn names_in(folder: &Path, keep: fn(&Path) -> bool) -> Vec<String> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|e| e.path()).filter(|p| keep(p)).filter_map(|p| p.file_name()?.to_str().map(str::to_string)).collect()
}

/// Les feuilles CUE du dossier de fichiers déposés un à un.
fn sheets_beside(files: &[PathBuf]) -> Vec<PathBuf> {
    let folders: HashSet<&Path> = files.iter().filter_map(|f| f.parent()).collect();
    folders.into_iter().flat_map(|dir| names_in(dir, is_cue).into_iter().map(move |name| dir.join(name))).collect()
}

/// Une feuille CUE déposée seule : les fichiers audio qu'elle nomme, dans son dossier.
fn files_of_sheet(path: &Path) -> Vec<PathBuf> {
    let (Some(dir), Some(cue_name), Ok(bytes)) = (path.parent(), path.file_name().and_then(|n| n.to_str()), std::fs::read(path)) else { return Vec::new() };
    let sheet = sheet::parse_bytes(&bytes);
    let audio = names_in(dir, is_audio_path);
    let written: Vec<&str> = sheet.files.iter().map(|f| f.rsplit(['/', '\\']).next().unwrap_or(f)).collect();
    let split = resolve::split_files(&sheet, cue_name, &audio);
    audio
        .iter()
        .filter(|name| written.iter().any(|w| w.eq_ignore_ascii_case(name)) || split.iter().any(|(_, s)| s == *name))
        .map(|name| dir.join(name))
        .collect()
}
