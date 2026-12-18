//! Listes .xspf (VLC, Audacious, Strawberry…) : chemins des morceaux et nom de la liste.

use std::path::{Path, PathBuf};

use super::m3u;
use crate::helper::xml;

#[derive(Debug, Default, PartialEq)]
pub struct Xspf {
    /// Absent des listes de VLC, qui les nomme toutes « Playlist ».
    pub title: Option<String>,
    pub paths: Vec<PathBuf>,
}

/// Reconnu au contenu : un envoi ou une liste renommée n'ont pas toujours la bonne extension.
pub fn is_xspf(text: &str) -> bool {
    text.trim_start_matches('\u{feff}').trim_start().starts_with('<')
}

/// Les morceaux dans l'ordre de `<trackList>`, celui de lecture ; ceux d'un fichier coupé sont gardés
/// jusqu'à la coupure. Les adresses web sont ignorées.
pub fn parse(text: &str, base: &Path) -> Xspf {
    let root = text.find("<playlist").map_or("", |i| text[i..].split_inclusive('>').next().unwrap_or(""));
    let base = match xml::attr(root, "xml:base") {
        Some(url) => base_dir(&url, base),
        None => Some(base.to_path_buf()),
    };
    let paths = xml::elements(text, "track")
        .into_iter()
        .filter_map(|track| xml::elements(track, "location").into_iter().find_map(|raw| resolve(xml::decode(raw).trim(), base.as_deref())))
        .collect();
    let title = if root.contains("videolan.org") { None } else { title(text) };
    Xspf { title, paths }
}

/// Le nom de la liste, jamais celui d'un morceau.
fn title(text: &str) -> Option<String> {
    let outside = xml::without(text, "trackList");
    let outside = outside.split("<trackList").next()?;
    let title = xml::text(outside, "title")?.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(title).filter(|t| !t.is_empty())
}

/// Dossier désigné par `xml:base` ; `None` pour une adresse web.
fn base_dir(url: &str, list_dir: &Path) -> Option<PathBuf> {
    let folder = &url[..url.rfind(['/', '\\']).map_or(0, |i| i + 1)];
    if folder.is_empty() { Some(list_dir.to_path_buf()) } else { resolve(folder, Some(list_dir)) }
}

/// Un chemin relatif est une adresse (`a%20b.flac`) ; un chemin Windows écrit tel quel n'en est pas une.
fn resolve(location: &str, base: Option<&Path>) -> Option<PathBuf> {
    if location.is_empty() {
        return None;
    }
    if location.contains("://") || location.starts_with("file:") || m3u::has_drive(location) {
        return m3u::resolve(location, Path::new(""));
    }
    m3u::resolve(&m3u::percent_decode(location), base?)
}
