//! Instance unique, par dossier de données : relancer RustMusic montre la fenêtre déjà
//! ouverte et lui passe les commandes (`/next`…) au lieu d'ouvrir un second lecteur (#101).

use std::sync::{Mutex, MutexGuard};

use karbon_ui::instance::{Claim, SingleInstance};

use crate::app::platform::paths;
use crate::app::{AppHandle, WindowRequest};
use crate::core::system::launch_args;

static GUARD: Mutex<Option<SingleInstance>> = Mutex::new(None);

/// `Ok(false)` : une autre instance tourne sur ce dossier et a reçu nos arguments.
pub fn claim(app: &AppHandle) -> std::io::Result<bool> {
    let app = app.clone();
    match SingleInstance::claim(&key(&paths::app_data_dir()), move |args| forward(&app, &args))? {
        Claim::Primary(guard) => {
            *guard_lock() = Some(guard);
            Ok(true)
        }
        Claim::Secondary => Ok(false),
    }
}

/// Libère la place : avant de relancer l'exécutable, sinon la relance se croirait seconde.
pub fn release() {
    if let Some(guard) = guard_lock().take() {
        guard.release();
    }
}

fn guard_lock() -> MutexGuard<'static, Option<SingleInstance>> {
    GUARD.lock().unwrap_or_else(|e| e.into_inner())
}

/// Une clé par dossier de données (`RUSTMUSIC_DATA_DIR`).
fn key(data_dir: &std::path::Path) -> String {
    let dir = data_dir.to_string_lossy();
    // Windows : chemins insensibles à la casse.
    let dir = if cfg!(windows) { dir.to_lowercase() } else { dir.into_owned() };
    format!("{}|{dir}", paths::IDENTIFIER)
}

/// Thread de l'instance : relaie la relance vers l'interface.
fn forward(app: &AppHandle, args: &[String]) {
    let (show, commands) = plan(args);
    log::info!("🔁 Relance de RustMusic : {commands:?}");
    if show {
        app.window(WindowRequest::Show);
    }
    for command in commands {
        let _ = app.emit("cli-command", command);
    }
}

/// Sans commande (ou avec `/show`), la fenêtre est montrée ; `/next` seul la laisse où elle est.
fn plan(args: &[String]) -> (bool, Vec<&'static str>) {
    let mut commands = launch_args::parse(args);
    let show = commands.is_empty() || commands.contains(&"show");
    commands.retain(|c| *c != "show");
    (show, commands)
}

#[cfg(test)]
mod tests {
    use super::{key, plan};
    use std::path::Path;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_plain_relaunch_shows_the_window() {
        assert_eq!(plan(&[]), (true, vec![]));
        assert_eq!(plan(&args(&["C:\\Musique\\a.flac"])), (true, vec![]));
        assert_eq!(plan(&args(&["/show", "/play"])), (true, vec!["play"]));
    }

    #[test]
    fn a_command_alone_leaves_the_window_alone() {
        assert_eq!(plan(&args(&["/next"])), (false, vec!["next"]));
        assert_eq!(plan(&args(&["--pause", "/stop"])), (false, vec!["pause", "stop"]));
    }

    #[test]
    fn each_data_folder_has_its_own_key() {
        assert_ne!(key(Path::new("/a/com.larevuegeek.rustmusic")), key(Path::new("/b/com.larevuegeek.rustmusic")));
        assert_eq!(key(Path::new("/a")), key(Path::new("/a")));
    }
}
