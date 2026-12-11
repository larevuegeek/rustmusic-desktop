//! Bibliothèques et sources : à laquelle appartient une bibliothèque, où importer (#97).
use crate::entity::library::library::Library;

/// `source` : `None` toutes, `Some(0)` cet ordinateur, sinon l'id du serveur.
pub(crate) fn in_source(server_id: Option<i64>, source: Option<i64>) -> bool {
    match source {
        None => true,
        Some(0) => server_id.is_none(),
        Some(id) => server_id == Some(id),
    }
}

/// La bibliothèque à ouvrir dans une source : l'ouverte si elle en est, sinon sa
/// bibliothèque par défaut, sinon sa première ; aucune si la source est vide.
pub(crate) fn library_in_source(libraries: &[Library], open: Option<i64>, source: Option<i64>) -> Option<i64> {
    let mut own = libraries.iter().filter(|l| in_source(l.server_id, source));
    if let Some(open) = own.clone().find(|l| Some(l.id) == open) {
        return Some(open.id);
    }
    own.clone().find(|l| l.is_default).or_else(|| own.next()).map(|l| l.id)
}

/// Où importer des fichiers locaux : jamais dans une bibliothèque serveur.
pub(crate) fn import_target(libraries: &[Library], open: Option<i64>) -> Option<i64> {
    library_in_source(libraries, open, Some(0))
}
