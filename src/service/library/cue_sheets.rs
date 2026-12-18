//! Les fichiers `.cue` d'un scan, rattachés aux fichiers audio qu'ils découpent.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::core::cue::model::Sheet;
use crate::core::cue::{resolve, sheet};
use crate::service::library::library_service::modified_secs;

/// Une feuille pèse quelques Ko ; au-delà, ce n'en est pas une.
const MAX_BYTES: u64 = 2 * 1024 * 1024;

/// Une feuille qui découpe un fichier audio, à confirmer par sa durée.
pub struct Candidate {
    pub sheet: Sheet,
    /// Rang de la ligne FILE de ce fichier audio.
    pub file: usize,
    /// Date du `.cue`, en secondes.
    pub modified: String,
}

pub enum Lookup<'a> {
    None,
    /// Une feuille du dossier n'a pas pu être lue : ce qui est en base reste.
    Unread,
    Found(&'a Candidate),
}

#[derive(Default)]
struct Folder {
    sheets: Vec<PathBuf>,
    audio: Vec<String>,
    read: OnceLock<FolderSheets>,
}

#[derive(Default)]
struct FolderSheets {
    by_audio: HashMap<String, Candidate>,
    failed: bool,
}

pub struct CueSheets {
    folders: HashMap<PathBuf, Folder>,
    unreadable: HashSet<PathBuf>,
}

impl CueSheets {
    /// Rien n'est lu ici : les feuilles d'un dossier le sont à son premier fichier audio.
    pub fn new(files: &[PathBuf], sheets: &[PathBuf], unreadable: &[PathBuf]) -> Self {
        let mut folders: HashMap<PathBuf, Folder> = HashMap::new();
        for path in sheets {
            if let Some(dir) = path.parent() {
                folders.entry(dir.to_path_buf()).or_default().sheets.push(path.clone());
            }
        }
        for path in files {
            if let (Some(folder), Some(name)) = (path.parent().and_then(|d| folders.get_mut(d)), name_of(path)) {
                folder.audio.push(name.to_string());
            }
        }
        for folder in folders.values_mut() {
            folder.sheets.sort();
            folder.audio.sort();
        }
        Self { folders, unreadable: unreadable.iter().cloned().collect() }
    }

    pub fn lookup(&self, audio: &Path) -> Lookup<'_> {
        let Some(dir) = audio.parent() else { return Lookup::None };
        let read = self.folders.get(dir).map(|f| f.read.get_or_init(|| read_folder(f)));
        if let Some(found) = read.zip(name_of(audio)).and_then(|(r, name)| r.by_audio.get(name)) {
            return Lookup::Found(found);
        }
        if read.is_some_and(|r| r.failed) || self.unreadable.contains(dir) { Lookup::Unread } else { Lookup::None }
    }
}

impl CueSheets {
    /// La feuille qui découpe ce fichier, s'il y en a une de lisible.
    pub fn candidate(&self, audio: &Path) -> Option<&Candidate> {
        match self.lookup(audio) {
            Lookup::Found(candidate) => Some(candidate),
            _ => None,
        }
    }
}

fn name_of(path: &Path) -> Option<&str> {
    path.file_name().and_then(|n| n.to_str())
}

fn read_folder(folder: &Folder) -> FolderSheets {
    let mut out = FolderSheets::default();
    for path in &folder.sheets {
        let Some(cue_name) = name_of(path) else { continue };
        let (sheet, modified) = match read_sheet(path) {
            Ok(Some(read)) => read,
            Ok(None) => continue,
            Err(e) => {
                log::warn!("💿 Feuille CUE illisible {} : {e}", path.display());
                out.failed = true;
                continue;
            }
        };
        for (file, audio) in resolve::split_files(&sheet, cue_name, &folder.audio) {
            // Plusieurs feuilles pour un fichier : celle qui porte son nom, sinon la première.
            let namesake = resolve::stem(cue_name) == resolve::stem(&audio);
            if namesake || !out.by_audio.contains_key(&audio) {
                out.by_audio.insert(audio, Candidate { sheet: sheet.clone(), file, modified: modified.clone() });
            }
        }
    }
    out
}

fn read_sheet(path: &Path) -> std::io::Result<Option<(Sheet, String)>> {
    let metadata = std::fs::metadata(path)?;
    if metadata.len() > MAX_BYTES {
        return Ok(None);
    }
    let bytes = std::fs::read(path)?;
    Ok(Some((sheet::parse_bytes(&bytes), modified_secs(&metadata).unwrap_or_default())))
}
