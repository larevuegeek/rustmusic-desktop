//! Les albums qui ont le plus à corriger : ceux que l'atelier vide propose.

use std::collections::HashMap;

use super::audit::{AuditGroup, Severity};

/// L'album d'un morceau.
#[derive(Debug, Clone, Default)]
pub struct AlbumOf {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<String>,
}

/// Un album à revoir : ses constats, et le plus fréquent.
#[derive(Debug, Clone)]
pub struct WorstAlbum {
    pub album: AlbumOf,
    pub count: usize,
    pub kind: &'static str,
    pub severity: Severity,
}

/// Rang d'une gravité : ce qui empêche de retrouver un morceau d'abord.
fn rank(s: Severity) -> u8 {
    match s {
        Severity::Essential => 0,
        Severity::Coherence => 1,
        Severity::Duplicate => 2,
        Severity::Incomplete => 3,
        Severity::Blocked => 4,
    }
}

/// Les `n` albums aux constats les plus nombreux (`albums` : par chemin). Un format non
/// réinscriptible ne se corrige pas : il ne compte pas.
pub fn worst_albums(groups: &[AuditGroup], albums: &HashMap<String, AlbumOf>, n: usize) -> Vec<WorstAlbum> {
    let mut found: HashMap<&str, (&AlbumOf, usize, Vec<(&'static str, Severity, usize)>)> = HashMap::new();
    for g in groups.iter().filter(|g| g.severity != Severity::Blocked) {
        for path in &g.paths {
            let Some(album) = albums.get(path).filter(|a| !a.id.is_empty() && !a.title.trim().is_empty()) else { continue };
            let entry = found.entry(album.id.as_str()).or_insert_with(|| (album, 0, Vec::new()));
            entry.1 += 1;
            match entry.2.iter_mut().find(|k| k.0 == g.kind) {
                Some(k) => k.2 += 1,
                None => entry.2.push((g.kind, g.severity, 1)),
            }
        }
    }
    let mut out: Vec<WorstAlbum> = found
        .into_values()
        .filter_map(|(album, count, mut kinds)| {
            kinds.sort_by(|a, b| b.2.cmp(&a.2).then(rank(a.1).cmp(&rank(b.1))).then(a.0.cmp(b.0)));
            let (kind, severity, _) = *kinds.first()?;
            Some(WorstAlbum { album: album.clone(), count, kind, severity })
        })
        .collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.album.title.to_lowercase().cmp(&b.album.title.to_lowercase())));
    out.truncate(n);
    out
}
