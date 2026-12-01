//! Écoutes suivies par le serveur (Jellyfin, Emby) : début, avancée et fin d'un même morceau
//! portent le même identifiant de session. Le serveur peut ainsi dire où l'écoute s'est
//! arrêtée (module « Playback Reporting » d'Emby, historique de Jellyfin).
//!
//! Une seule écoute à la fois : la suivante clôt la précédente. Rien n'est gardé sur disque.

use std::sync::Mutex;

/// L'écoute en cours côté serveur.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub server_id: i64,
    pub song_id: String,
    pub id: String,
    /// Dernière position transmise, en secondes : celle de la fin si l'écoute est interrompue.
    pub position: f64,
}

static CURRENT: Mutex<Option<Session>> = Mutex::new(None);

/// Ouvre l'écoute de ce morceau ; rend la précédente, à clore.
pub fn open(server_id: i64, song_id: &str) -> (Session, Option<Session>) {
    let session = Session { server_id, song_id: song_id.to_string(), id: uuid::Uuid::new_v4().simple().to_string(), position: 0. };
    let previous = CURRENT.lock().ok().and_then(|mut c| c.replace(session.clone()));
    (session, previous)
}

/// Note la position de l'écoute en cours, si c'est bien ce morceau ; rend la session.
pub fn advance(server_id: i64, song_id: &str, position: f64) -> Option<Session> {
    let mut current = CURRENT.lock().ok()?;
    let s = current.as_mut().filter(|s| s.server_id == server_id && s.song_id == song_id)?;
    s.position = position;
    Some(s.clone())
}

/// Ferme l'écoute en cours ; rend la session, à clore côté serveur.
pub fn close() -> Option<Session> {
    CURRENT.lock().ok().and_then(|mut c| c.take())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_listening_at_a_time() {
        let _ = close();
        let (first, before) = open(1, "a");
        assert_eq!(before, None);
        assert_eq!(advance(1, "a", 12.).map(|s| s.position), Some(12.));
        assert_eq!(advance(1, "b", 3.), None, "un autre morceau n'avance pas cette écoute");
        let (second, previous) = open(1, "b");
        assert_eq!(previous.map(|p| (p.id, p.position)), Some((first.id.clone(), 12.)));
        assert_ne!(first.id, second.id);
        assert_eq!(close().map(|s| s.song_id), Some("b".into()));
        assert_eq!(close(), None);
    }
}
