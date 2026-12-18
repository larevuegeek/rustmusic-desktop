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
    let (window, commands) = plan(args);
    log::info!("🔁 Relance de RustMusic : {window:?} {commands:?}");
    if let Some(request) = window {
        app.window(request);
    }
    for command in commands {
        let _ = app.emit("cli-command", command);
    }
}

/// Sans commande, la fenêtre est montrée ; `/next` seul la laisse où elle est.
fn plan(args: &[String]) -> (Option<WindowRequest>, Vec<&'static str>) {
    let mut commands = launch_args::parse(args);
    let window = match commands.iter().rfind(|c| launch_args::is_window_command(c)) {
        Some(&"hide") => Some(WindowRequest::Hide),
        Some(&"showhide") => Some(WindowRequest::Toggle),
        Some(_) => Some(WindowRequest::Show),
        None => commands.is_empty().then_some(WindowRequest::Show),
    };
    commands.retain(|c| !launch_args::is_window_command(c));
    (window, commands)
}

#[cfg(test)]
mod tests {
    use super::{key, plan, WindowRequest};
    use std::path::Path;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_plain_relaunch_shows_the_window() {
        assert_eq!(plan(&[]), (Some(WindowRequest::Show), vec![]));
        assert_eq!(plan(&args(&["C:\\Musique\\a.flac"])), (Some(WindowRequest::Show), vec![]));
        assert_eq!(plan(&args(&["/show", "/play"])), (Some(WindowRequest::Show), vec!["play"]));
    }

    #[test]
    fn a_command_alone_leaves_the_window_alone() {
        assert_eq!(plan(&args(&["/next"])), (None, vec!["next"]));
        assert_eq!(plan(&args(&["--pause", "/stop"])), (None, vec!["pause", "stop"]));
    }

    #[test]
    fn a_relaunch_can_hide_or_toggle_the_window() {
        assert_eq!(plan(&args(&["/showhide"])), (Some(WindowRequest::Toggle), vec![]));
        assert_eq!(plan(&args(&["/play", "/hide"])), (Some(WindowRequest::Hide), vec!["play"]));
    }

    #[test]
    fn each_data_folder_has_its_own_key() {
        assert_ne!(key(Path::new("/a/com.larevuegeek.rustmusic")), key(Path::new("/b/com.larevuegeek.rustmusic")));
        assert_eq!(key(Path::new("/a")), key(Path::new("/a")));
    }
}
