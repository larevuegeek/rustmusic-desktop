//! Identifiants de session de lecture pour Jellyfin/Emby.
//!
//! Le serveur associe `Sessions/Playing`, `Sessions/Playing/Progress` et
//! `Sessions/Playing/Stopped` via le **même** `PlaySessionId`. Sans cela, le
//! plugin Playback Reporting ne sait pas où finit la lecture et se contente du
//! `PlayedItems` envoyé au bout d'une minute par le compteur d'écoutes.
//!
//! Registre en mémoire, par serveur et par morceau : une session ne vit que le
//! temps d'une lecture, il n'y a rien à persister.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

fn sessions() -> &'static Mutex<HashMap<String, String>> {
    static SESSIONS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn key(server_id: i64, song_id: &str) -> String {
    format!("{server_id}:{song_id}")
}

/// Ouvre une session pour ce morceau et rend son identifiant.
pub fn begin(server_id: i64, song_id: &str) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    if let Ok(mut map) = sessions().lock() {
        map.insert(key(server_id, song_id), id.clone());
    }
    id
}

/// Identifiant de la session en cours, s'il y en a une.
pub fn current(server_id: i64, song_id: &str) -> Option<String> {
    sessions().lock().ok().and_then(|map| map.get(&key(server_id, song_id)).cloned())
}

/// Clôt la session et rend son identifiant (pour le `Stopped` final).
pub fn finish(server_id: i64, song_id: &str) -> Option<String> {
    sessions().lock().ok().and_then(|mut map| map.remove(&key(server_id, song_id)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_keeps_its_id_until_finished() {
        let id = begin(7, "song");
        assert_eq!(current(7, "song").as_deref(), Some(id.as_str()));
        // Un autre serveur, ou un autre morceau, n'utilise pas la même session.
        assert_eq!(current(8, "song"), None);
        assert_eq!(current(7, "autre"), None);
        assert_eq!(finish(7, "song").as_deref(), Some(id.as_str()));
        assert_eq!(current(7, "song"), None);
        assert_eq!(finish(7, "song"), None);
    }

    #[test]
    fn reopening_replaces_the_previous_session() {
        let first = begin(1, "s");
        let second = begin(1, "s");
        assert_ne!(first, second);
        assert_eq!(current(1, "s").as_deref(), Some(second.as_str()));
        let _ = finish(1, "s");
    }
}
