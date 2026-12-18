//! Le programme de RustMusic : son fichier, encore valable après une mise à jour, et sa relance.
use std::path::{Path, PathBuf};

/// Suffixe du chemin donné par Linux quand le fichier du programme a été remplacé.
const DELETED: &str = " (deleted)";

/// Programme à lancer : l'AppImage elle-même (pas son point de montage temporaire), sinon
/// l'exécutable courant.
pub fn path() -> Result<PathBuf, String> {
    if let Some(appimage) = std::env::var_os("APPIMAGE").filter(|p| !p.is_empty()) {
        return Ok(appimage.into());
    }
    let exe = std::env::current_exe().map_err(|e| format!("current executable: {e}"))?;
    Ok(replaced(exe, Path::exists))
}

/// Retire « (deleted) » si ce chemin n'existe pas et que le nom sans suffixe existe.
fn replaced(path: PathBuf, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let clean = path.to_str().and_then(|text| text.strip_suffix(DELETED)).map(PathBuf::from);
    match clean {
        Some(clean) if !exists(&path) && exists(&clean) => clean,
        _ => path,
    }
}

/// Ouvre une nouvelle instance ; un échec est écrit dans le journal.
pub fn relaunch() {
    let started = path().and_then(|program| {
        std::process::Command::new(&program).spawn().map_err(|e| format!("{}: {e}", program.display()))
    });
    if let Err(e) = started {
        log::error!("Relance de RustMusic impossible, à rouvrir à la main : {e}");
    }
}

#[cfg(test)]
mod tests;
