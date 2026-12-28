//! Programmes du système lancés par RustMusic (gestionnaire de fichiers, navigateur, PipeWire).
use std::ffi::OsStr;
use std::process::Command;

/// Une commande du système. Depuis une AppImage, elle ne reçoit pas les bibliothèques embarquées,
/// qui font planter les programmes plus récents (#134).
pub fn command(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(target_os = "linux")]
    if let Ok(mount) = std::env::var("APPDIR") {
        // `vars_os` : une variable illisible ne doit pas arrêter l'application.
        for (name, value) in std::env::vars_os() {
            let Some(change) = value.to_str().and_then(|value| without_mount(value, &mount)) else { continue };
            match change {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
    }
    command
}

/// La valeur sans les chemins de l'AppImage montée : `None` si elle n'en contient pas,
/// `Some(None)` s'il ne reste rien.
#[cfg(any(target_os = "linux", test))]
fn without_mount(value: &str, mount: &str) -> Option<Option<String>> {
    let mount = mount.trim_end_matches('/');
    let embedded = |path: &str| path.strip_prefix(mount).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    if mount.is_empty() || !value.split(':').any(embedded) {
        return None;
    }
    let kept: Vec<&str> = value.split(':').filter(|path| !path.is_empty() && !embedded(path)).collect();
    Some((!kept.is_empty()).then(|| kept.join(":")))
}

#[cfg(test)]
mod tests;
