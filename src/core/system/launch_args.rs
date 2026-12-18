//! Commandes de lancement, à la foobar2000 : `RustMusic /play`, `--next`, `-pause`…
//!
//! Au premier lancement, elles attendent que l'interface les réclame (`take_launch_commands`) ;
//! si l'appli tourne déjà, la seconde instance les lui transmet (`cli-command`) puis se ferme.

use std::sync::Mutex;

/// Nom accepté → commande transmise à l'interface. Le reste (chemins, `-psn_…` de macOS) est ignoré.
const COMMANDS: &[(&str, &str)] = &[
    ("play", "play"),
    ("pause", "pause"),
    ("playpause", "toggle"),
    ("toggle", "toggle"),
    ("stop", "stop"),
    ("next", "next"),
    ("prev", "previous"),
    ("previous", "previous"),
    ("show", "show"),
    ("hide", "hide"),
    ("showhide", "showhide"),
    ("exit", "quit"),
    ("quit", "quit"),
];

static PENDING: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// Commandes reconnues dans `args`, dans l'ordre et sans doublon.
pub fn parse<S: AsRef<str>>(args: impl IntoIterator<Item = S>) -> Vec<&'static str> {
    let mut out = Vec::new();
    for arg in args {
        let arg = arg.as_ref();
        let Some(name) = arg.strip_prefix("--").or_else(|| arg.strip_prefix('-')).or_else(|| arg.strip_prefix('/')) else { continue };
        let name = name.to_ascii_lowercase();
        if let Some((_, cmd)) = COMMANDS.iter().find(|(n, _)| *n == name) {
            if !out.contains(cmd) {
                out.push(*cmd);
            }
        }
    }
    out
}

/// Garde les commandes du lancement, le temps que l'interface soit prête.
pub fn remember_startup() {
    let cmds = parse(std::env::args().skip(1));
    if !cmds.is_empty() {
        log::info!("⌨️  Commandes de lancement : {cmds:?}");
    }
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = cmds;
}

/// Commande de la fenêtre, pas de la lecture.
pub fn is_window_command(command: &str) -> bool {
    matches!(command, "show" | "hide" | "showhide")
}

/// `/hide` au lancement : RustMusic s'ouvre dans la barre système.
pub fn starts_hidden() -> bool {
    hidden_by(&PENDING.lock().unwrap_or_else(|e| e.into_inner()))
}

fn hidden_by(commands: &[&str]) -> bool {
    commands.iter().rfind(|c| is_window_command(c)) == Some(&"hide")
}

/// Commandes de lecture, une seule fois : l'interface les exécute à la fin de son démarrage.
pub fn take_launch_commands() -> Vec<String> {
    std::mem::take(&mut *PENDING.lock().unwrap_or_else(|e| e.into_inner()))
        .into_iter()
        .filter(|c| !is_window_command(c))
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{hidden_by, parse};

    #[test]
    fn windows_and_unix_styles_are_both_understood() {
        assert_eq!(parse(["/play"]), vec!["play"]);
        assert_eq!(parse(["--next", "-PAUSE", "/PlayPause"]), vec!["next", "pause", "toggle"]);
        assert_eq!(parse(["/prev", "/previous"]), vec!["previous"], "deux alias, une commande");
    }

    #[test]
    fn paths_and_unknown_options_are_ignored() {
        // macOS ajoute `-psn_0_1234` quand l'appli vient du Finder.
        assert!(parse(["C:\\Musique\\a.flac", "-psn_0_1234", "--inconnu", "play"]).is_empty());
        assert_eq!(parse(["/exit"]), vec!["quit"]);
    }

    #[test]
    fn hide_at_launch_starts_in_the_tray() {
        assert!(hidden_by(&parse(["/play", "/hide"])));
        assert!(!hidden_by(&parse(["/play"])) && !hidden_by(&parse(["/showhide"])));
        assert!(!hidden_by(&parse(["/hide", "/show"])), "la dernière commande l'emporte");
    }
}
