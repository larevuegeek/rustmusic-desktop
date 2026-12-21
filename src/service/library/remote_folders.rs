//! Vue Dossiers d'une bibliothèque distante : un arbre virtuel bâti des chemins sur le serveur.

use crate::entity::library::dir_entry::DirEntry;
use crate::mapper::albums::natural_cmp;
use crate::repository::library::library_track_repository::{FolderTrackRow, LibraryTrackRepository, RemoteFolderRow};

/// Les pistes d'une bibliothèque distante, chacune à son chemin relatif (« Artiste/Album/01.flac »).
#[derive(Default, Debug)]
pub struct RemoteTree {
    files: Vec<(String, RemoteFolderRow)>,
}

/// Les éléments d'un chemin du serveur, et s'il est absolu (« /data/… », « D:\… »).
fn components(raw: &str) -> (Vec<&str>, bool) {
    let raw = raw.trim();
    let parts: Vec<&str> = raw.split(['/', '\\']).map(str::trim).filter(|p| !p.is_empty() && *p != "." && *p != "..").collect();
    let absolute = raw.starts_with(['/', '\\']) || parts.first().is_some_and(|p| p.ends_with(':'));
    (parts, absolute)
}

/// Un nom de tag devenu nom de dossier : sans séparateur.
fn folder_name(name: Option<&str>) -> Option<String> {
    let name = name?.trim().replace(['/', '\\'], "-");
    (!name.is_empty()).then_some(name)
}

/// Sans dossier connu : « Artiste de l'album/Album/fichier ».
fn by_album(row: &RemoteFolderRow, file: &str) -> String {
    let artist = folder_name(row.album_artist.as_deref()).or_else(|| folder_name(row.artist.as_deref()));
    let mut parts: Vec<String> = artist.into_iter().chain(folder_name(row.album.as_deref())).collect();
    parts.push(file.replace(['/', '\\'], "-"));
    parts.join("/")
}

impl RemoteTree {
    pub fn build(rows: Vec<RemoteFolderRow>) -> Self {
        let split: Vec<(Vec<String>, bool)> = rows
            .iter()
            .map(|r| {
                let (parts, absolute) = components(r.server_path.as_deref().unwrap_or(""));
                (parts.into_iter().map(str::to_string).collect(), absolute)
            })
            .collect();
        // Chemins absolus (Jellyfin, anciens serveurs) : le dossier commun à tous retiré.
        let mut common: Option<Vec<String>> = None;
        for (parts, _) in split.iter().filter(|(p, absolute)| *absolute && p.len() > 1) {
            let dir = &parts[..parts.len() - 1];
            common = Some(match common {
                None => dir.to_vec(),
                Some(c) => c.into_iter().zip(dir).take_while(|(a, b)| a == *b).map(|(a, _)| a).collect(),
            });
        }
        let common = common.map_or(0, |c| c.len());
        let files = rows
            .into_iter()
            .zip(split)
            .map(|(row, (parts, absolute))| {
                let rel = match parts.len() {
                    0 => by_album(&row, &row.filename),
                    1 => by_album(&row, &parts[0]),
                    _ if absolute => parts[common..].join("/"),
                    _ => parts.join("/"),
                };
                (rel, row)
            })
            .collect();
        Self { files }
    }

    pub async fn load(pool: &sqlx::SqlitePool, library_id: i64) -> Result<Self, sqlx::Error> {
        Ok(Self::build(LibraryTrackRepository::find_remote_folder_rows(pool, library_id).await?))
    }

    /// Nombre de pistes.
    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    fn prefix(dir: &str) -> String {
        let dir = dir.trim_matches('/');
        if dir.is_empty() { String::new() } else { format!("{dir}/") }
    }

    /// Le contenu d'un dossier (`""` : la racine) : sous-dossiers d'abord, ordre naturel.
    pub fn list(&self, dir: &str) -> Vec<DirEntry> {
        let prefix = Self::prefix(dir);
        let mut dirs: Vec<String> = Vec::new();
        let mut files: Vec<DirEntry> = Vec::new();
        let mut under: Vec<FolderTrackRow> = Vec::new();
        for (rel, row) in &self.files {
            let Some(rest) = rel.strip_prefix(prefix.as_str()) else { continue };
            match rest.split_once('/') {
                Some((child, _)) => {
                    if !dirs.iter().any(|d| d == child) {
                        dirs.push(child.to_string());
                    }
                    under.push(FolderTrackRow {
                        path: rel.clone(),
                        album_id: row.album_id.clone(),
                        cover: row.cover.clone(),
                        audio_format: row.audio_format.clone(),
                        bits_per_sample: row.bits_per_sample,
                        sample_rate: row.sample_rate,
                    });
                }
                None => files.push(DirEntry {
                    name: rest.to_string(),
                    path: row.path.clone(),
                    is_dir: false,
                    size: row.size.unwrap_or(0).max(0) as u64,
                    extension: row.extension.clone().filter(|e| !e.is_empty()).map(|e| e.to_lowercase()),
                    title: row.title.clone(),
                    artist: row.artist.clone(),
                    duration: row.duration,
                    thumbnail_path: row.thumbnail_path.clone(),
                    track_id: Some(row.track_id.clone()),
                    preview: None,
                }),
            }
        }
        let mut previews = super::folder_preview::summarize(&prefix, under);
        dirs.sort_by(|a, b| natural_cmp(&a.to_lowercase(), &b.to_lowercase()));
        files.sort_by(|a, b| natural_cmp(&a.name.to_lowercase(), &b.name.to_lowercase()).then(natural_cmp(&a.path, &b.path)));
        dirs.into_iter()
            .map(|name| DirEntry {
                path: format!("{prefix}{name}"),
                preview: previews.remove(&name),
                name,
                is_dir: true,
                size: 0,
                extension: None,
                title: None,
                artist: None,
                duration: None,
                thumbnail_path: None,
                track_id: None,
            })
            .chain(files)
            .collect()
    }

    /// Les pistes sous un dossier, sous-dossiers compris, dans l'ordre des chemins.
    pub fn files_under(&self, dir: &str) -> Vec<&RemoteFolderRow> {
        let prefix = Self::prefix(dir);
        let mut found: Vec<(&String, &RemoteFolderRow)> = self.files.iter().filter(|(rel, _)| rel.starts_with(&prefix)).map(|(r, f)| (r, f)).collect();
        found.sort_by(|a, b| natural_cmp(&a.0.to_lowercase(), &b.0.to_lowercase()));
        found.into_iter().map(|(_, f)| f).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, server_path: Option<&str>) -> RemoteFolderRow {
        RemoteFolderRow {
            path: format!("remote://1/al/{id}"),
            server_path: server_path.map(str::to_string),
            filename: format!("{id}.flac"),
            extension: Some("flac".into()),
            track_id: id.into(),
            title: Some(format!("Titre {id}")),
            artist: Some("Donald Fagen".into()),
            album: Some("Morph the Cat".into()),
            album_id: Some("al".into()),
            cover: Some(format!("cover-{id}")),
            audio_format: Some("FLAC".into()),
            bits_per_sample: Some(16),
            sample_rate: Some(44100),
            ..Default::default()
        }
    }

    fn names(entries: &[DirEntry]) -> Vec<(&str, bool)> {
        entries.iter().map(|e| (e.name.as_str(), e.is_dir)).collect()
    }

    #[test]
    fn nested_paths_make_folders_and_their_files() {
        let tree = RemoteTree::build(vec![
            row("a", Some("Donald Fagen/Morph the Cat/09_Morph_the_Cat_(reprise).flac")),
            row("b", Some("Donald Fagen/Morph the Cat/01_Morph_the_Cat.flac")),
            row("c", Some("Donald Fagen/Kamakiriad/CD1/01.flac")),
            row("d", Some("Air/Moon Safari/01.flac")),
        ]);
        assert_eq!(names(&tree.list("")), [("Air", true), ("Donald Fagen", true)]);
        let fagen = tree.list("Donald Fagen");
        assert_eq!(names(&fagen), [("Kamakiriad", true), ("Morph the Cat", true)]);
        assert_eq!(fagen[0].path, "Donald Fagen/Kamakiriad");
        assert_eq!(fagen[1].preview.as_ref().map(|p| p.track_count), Some(2));
        let album = tree.list("Donald Fagen/Morph the Cat/");
        assert_eq!(names(&album), [("01_Morph_the_Cat.flac", false), ("09_Morph_the_Cat_(reprise).flac", false)]);
        assert_eq!(album[0].path, "remote://1/al/b", "un fichier se lit par son chemin distant");
        assert_eq!(album[0].track_id.as_deref(), Some("b"));
        let all: Vec<&str> = tree.files_under("Donald Fagen").iter().map(|r| r.track_id.as_str()).collect();
        assert_eq!(all, ["c", "b", "a"]);
        assert_eq!(tree.files_under("").len(), 4);
        // « Donald » n'attrape pas « Donald Fagen ».
        assert!(tree.files_under("Donald").is_empty());
    }

    #[test]
    fn a_filename_or_no_path_falls_back_to_artist_and_album() {
        let mut bare = row("z", None);
        bare.album_artist = Some("AC/DC".into());
        bare.album = Some("Back in Black".into());
        let mut lone = row("y", Some("05 Lone.flac"));
        lone.artist = None;
        lone.album = None;
        let tree = RemoteTree::build(vec![row("x", Some("02 Only a name.flac")), bare, lone, row("w", Some(""))]);
        // Sans artiste ni album : à la racine.
        assert_eq!(names(&tree.list("")), [("AC-DC", true), ("Donald Fagen", true), ("05 Lone.flac", false)]);
        assert_eq!(names(&tree.list("Donald Fagen/Morph the Cat")), [("02 Only a name.flac", false), ("w.flac", false)]);
        assert_eq!(names(&tree.list("AC-DC/Back in Black")), [("z.flac", false)]);
    }

    #[test]
    fn absolute_paths_lose_their_common_root() {
        let tree = RemoteTree::build(vec![row("a", Some("/data/music/Air/Moon Safari/01.flac")), row("b", Some("/data/music/Muse/Drones/01.flac")), row("c", Some(r"D:\x\01.flac"))]);
        // Un chemin Windows n'a rien en commun avec les autres : la racine commune est vide.
        assert_eq!(names(&tree.list("")), [("D:", true), ("data", true)]);
        let tree = RemoteTree::build(vec![row("a", Some("/data/music/Air/Moon Safari/01.flac")), row("b", Some("/data/music/Muse/Drones/01.flac"))]);
        assert_eq!(names(&tree.list("")), [("Air", true), ("Muse", true)]);
    }

    #[test]
    fn folders_and_files_follow_natural_order() {
        let tree = RemoteTree::build(vec![
            row("a", Some("Disc 10/1.flac")),
            row("b", Some("disc 2/1.flac")),
            row("c", Some("Disc 1/1.flac")),
            row("d", Some("10 - Dix.flac")),
            row("e", Some("2 - Deux.flac")),
        ]);
        assert_eq!(names(&tree.list("")), [("Disc 1", true), ("disc 2", true), ("Disc 10", true), ("Donald Fagen", true)]);
        // Fichiers seuls : rangés sous artiste/album, dans l'ordre naturel.
        assert_eq!(names(&tree.list("Donald Fagen/Morph the Cat")), [("2 - Deux.flac", false), ("10 - Dix.flac", false)]);
    }
}
