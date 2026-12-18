//! Listes .m3u / .m3u8 : lecture des chemins (relatifs, absolus ou `file://`) et écriture étendue (#EXTINF).

use std::path::{Component, Path, PathBuf};

use crate::core::cue::virtual_path;

/// Un morceau à écrire : chemin, durée en secondes, « Artiste - Titre ».
pub struct M3uEntry {
    pub path: String,
    pub duration: Option<f64>,
    pub label: String,
    /// Piste d'une feuille CUE : `path` est alors le fichier qui la porte.
    pub part: Option<CuePart>,
}

/// Passage d'un fichier, en secondes ; `end` absente : jusqu'au bout.
#[derive(Debug, Clone, PartialEq)]
pub struct CuePart {
    pub number: u32,
    pub start: f64,
    pub end: Option<f64>,
}

/// Commentaire ignoré des autres lecteurs : la piste CUE du fichier de la ligne suivante.
const CUE_TAG: &str = "#RUSTMUSIC-CUE:";

/// Chemins des morceaux d'une liste, dans l'ordre ; les relatifs sont résolus depuis `base` (son dossier).
/// Les adresses web (radios) sont ignorées.
pub fn parse(text: &str, base: &Path) -> Vec<PathBuf> {
    let mut part: Option<u32> = None;
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter_map(|l| {
            if l.starts_with('#') {
                if let Some(number) = l.strip_prefix(CUE_TAG) {
                    part = number.trim().parse().ok();
                }
                return None;
            }
            Some((l, part.take()))
        })
        .filter_map(|(l, part)| {
            let path = resolve(l, base)?;
            Some(match (part, path.to_str()) {
                (Some(number), Some(audio)) => PathBuf::from(virtual_path::build(audio, number)),
                _ => path,
            })
        })
        .collect()
}

/// Une ligne de chemin ; `None` pour une adresse web.
pub(super) fn resolve(l: &str, base: &Path) -> Option<PathBuf> {
    if let Some(rest) = l.strip_prefix("file:") {
        return Some(file_url(rest));
    }
    if l.contains("://") {
        return None;
    }
    let p = PathBuf::from(l.replace(['\\', '/'], std::path::MAIN_SEPARATOR_STR));
    Some(if p.is_absolute() || has_drive(l) { p } else { base.join(p) })
}

/// Les `%20` d'une adresse ; laissés tels quels s'ils ne forment pas de l'UTF-8.
pub(super) fn percent_decode(s: &str) -> String {
    urlencoding::decode(s).map(|d| d.into_owned()).unwrap_or_else(|_| s.to_string())
}

/// « C:/… » ou « C:\… ».
pub(super) fn has_drive(p: &str) -> bool {
    matches!(p.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic())
}

/// Chemin d'une adresse `file:` : `///C:/a%20b.flac`, `///home/a.flac`, `//serveur/partage/a.flac`.
fn file_url(rest: &str) -> PathBuf {
    let decoded = percent_decode(rest);
    let path = match decoded.strip_prefix("//") {
        Some(p) if p.starts_with('/') || has_drive(p) => p.to_string(),
        Some(p) => p.strip_prefix("localhost/").map_or_else(|| format!("//{p}"), |p| format!("/{p}")),
        None => decoded,
    };
    let path = path.strip_prefix('/').filter(|p| has_drive(p)).unwrap_or(&path);
    PathBuf::from(if cfg!(windows) { path.replace('/', "\\") } else { path.to_string() })
}

/// Le chemin à comparer : sans « .. » ni casse, avec les séparateurs du système.
pub fn exact_key(path: &str) -> String {
    let mut clean = PathBuf::new();
    for part in Path::new(path).components() {
        match part {
            Component::ParentDir => {
                clean.pop();
            }
            Component::CurDir => {}
            part => clean.push(part),
        }
    }
    clean.to_string_lossy().to_lowercase()
}

/// Liste étendue en UTF-8, chemins absolus.
pub fn build(entries: &[M3uEntry]) -> String {
    let mut out = String::from("#EXTM3U\n");
    for e in entries {
        let secs = e.duration.map(|d| d.round() as i64).unwrap_or(-1);
        out.push_str(&format!("#EXTINF:{secs},{}\n", e.label.replace(['\r', '\n'], " ")));
        if let Some(part) = &e.part {
            // Bornes comprises de VLC ; le numéro, de RustMusic.
            out.push_str(&format!("#EXTVLCOPT:start-time={:.3}\n", part.start));
            if let Some(end) = part.end {
                out.push_str(&format!("#EXTVLCOPT:stop-time={end:.3}\n"));
            }
            out.push_str(&format!("{CUE_TAG}{}\n", part.number));
        }
        out.push_str(&format!("{}\n", e.path));
    }
    out
}

/// Chemin de `target` vu depuis le dossier `from`, avec des `/` (lus partout : Android, clés USB, Windows).
/// `None` si les deux ne partagent pas de racine (autre lecteur) : il faut alors le chemin complet.
/// Lettre de lecteur et casse ignorées sous Windows.
pub fn relative_path(from: &str, target: &str) -> Option<String> {
    fn parts(p: &str) -> Vec<String> {
        p.split(['\\', '/']).filter(|s| !s.is_empty() && *s != ".").map(str::to_string).collect()
    }
    // Éléments qui font la racine : « C: » (lecteur), « serveur/partage » (UNC), rien sous Linux/macOS (« / »).
    let root = |p: &str| if p.as_bytes().get(1) == Some(&b':') { 1 } else if p.starts_with(r"\\") { 2 } else { 0 };
    let windows = root(from) > 0;
    let same = |a: &str, b: &str| if windows { a.eq_ignore_ascii_case(b) } else { a == b };
    let (base, dest) = (parts(from), parts(target));
    // Racines différentes (C: et S:, autre partage…) : pas de chemin relatif possible.
    let n = root(from);
    if n != root(target) || base.len() < n || dest.len() < n || (0..n).any(|i| !same(&base[i], &dest[i])) {
        return None;
    }
    let common = base.iter().zip(&dest).take_while(|(a, b)| same(a, b)).count();
    let mut out: Vec<&str> = vec![".."; base.len() - common];
    out.extend(dest[common..].iter().map(String::as_str));
    Some(out.join("/"))
}

/// Les deux derniers éléments d'un chemin (dossier/fichier), sans la casse : reconnaît un morceau
/// d'une liste écrite sur un autre ordinateur (autre lecteur, autre dossier racine).
pub fn tail_key(path: &str) -> String {
    // Piste CUE : la fin du chemin du fichier, puis la piste.
    if let Some((audio, number)) = virtual_path::parse(path) {
        return virtual_path::build(&tail_key(audio), number);
    }
    let parts: Vec<&str> = path.rsplit(['\\', '/']).filter(|s| !s.is_empty()).take(2).collect();
    parts.into_iter().rev().collect::<Vec<_>>().join("/").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_kind_of_line() {
        let base = Path::new("/home/david/Musique/Listes");
        let text = "\u{feff}#EXTM3U\n#EXTINF:120,A - B\n../Queen/01.flac\n\n/abs/02.mp3\nfile:///mnt/m/03%20x.flac\nhttps://radio.example/stream.mp3\n";
        let got = parse(text, base);
        assert_eq!(got.len(), 3);
        assert!(got[0].ends_with("01.flac") && got[0].starts_with("/home/david/Musique/Listes"));
        assert_eq!(got[2], PathBuf::from("/mnt/m/03 x.flac"));
    }

    #[test]
    fn windows_paths_and_file_urls() {
        let got = parse("C:\\Musique\\a.flac\nfile:///D:/Musique/b%C3%A9.flac\n", Path::new("E:\\Listes"));
        assert_eq!(got[0], PathBuf::from("C:\\Musique\\a.flac".replace('\\', std::path::MAIN_SEPARATOR_STR)));
        assert_eq!(got[1], PathBuf::from("D:/Musique/bé.flac"));
    }

    #[test]
    fn network_shares_and_paths_to_compare() {
        let got = |url: &str| resolve(url, Path::new("/l")).unwrap().to_string_lossy().replace('\\', "/");
        assert_eq!(got("file://nas/music/a%20b.flac"), "//nas/music/a b.flac");
        assert_eq!(got("file://localhost/C:/a.flac"), "C:/a.flac");
        assert_eq!(got("file://C:/a.flac"), "C:/a.flac");
        assert_eq!(exact_key("/m/Listes/../Queen/./01.FLAC"), exact_key("/m/queen/01.flac"));
        assert_ne!(exact_key("/m/Listes/../Queen/01.flac"), exact_key("/m/Listes/Queen/01.flac"));
        #[cfg(windows)]
        assert_eq!(exact_key(&resolve("file:///S:/Musique/a.flac", Path::new("")).unwrap().to_string_lossy()), exact_key(r"s:\musique\a.flac"));
        #[cfg(windows)]
        assert_eq!(exact_key(&resolve("file://nas/music/a.flac", Path::new("")).unwrap().to_string_lossy()), exact_key(r"\\NAS\music\a.flac"));
    }

    #[test]
    fn writes_extended_m3u() {
        let s = build(&[M3uEntry { path: "/m/a.flac".into(), duration: Some(201.6), label: "Queen - Bohemian\nRhapsody".into(), part: None }]);
        assert_eq!(s, "#EXTM3U\n#EXTINF:202,Queen - Bohemian Rhapsody\n/m/a.flac\n");
    }

    #[test]
    fn a_cue_track_goes_out_and_comes_back() {
        let part = |number, start, end| Some(CuePart { number, start, end });
        let entry = |path: &str, part| M3uEntry { path: path.into(), duration: Some(60.0), label: "A - B".into(), part };
        let text = build(&[entry("Album/a.flac", part(2, 2.0, Some(125.16))), entry("Album/a.flac", part(3, 125.16, None)), entry("b.flac", None)]);
        assert_eq!(
            text,
            "#EXTM3U\n#EXTINF:60,A - B\n#EXTVLCOPT:start-time=2.000\n#EXTVLCOPT:stop-time=125.160\n#RUSTMUSIC-CUE:2\nAlbum/a.flac\n\
             #EXTINF:60,A - B\n#EXTVLCOPT:start-time=125.160\n#RUSTMUSIC-CUE:3\nAlbum/a.flac\n\
             #EXTINF:60,A - B\nb.flac\n"
        );
        let names: Vec<String> = parse(&text, Path::new("/m")).iter().map(|p| tail_key(&p.to_string_lossy())).collect();
        assert_eq!(names, ["album/a.flac#cue/2", "album/a.flac#cue/3", "m/b.flac"]);
    }

    #[test]
    fn relative_paths_from_the_playlist_folder() {
        // Liste à la racine de la musique, liste dans un sous-dossier, même dossier.
        assert_eq!(relative_path(r"S:\Musique", r"S:\Musique\Muse\01.flac").as_deref(), Some("Muse/01.flac"));
        assert_eq!(relative_path(r"S:\Musique\Playlists", r"s:\musique\Muse\01.flac").as_deref(), Some("../Muse/01.flac"));
        assert_eq!(relative_path(r"/mnt/m/Listes", r"/mnt/m/Listes/a.flac").as_deref(), Some("a.flac"));
        assert_eq!(relative_path(r"/home/d/Listes", r"/mnt/nas/a.flac").as_deref(), Some("../../../mnt/nas/a.flac"));
        // Autre lecteur, ou casse différente sous Linux : impossible / distinct.
        assert_eq!(relative_path(r"C:\Listes", r"S:\Musique\a.flac"), None);
        assert_eq!(relative_path(r"/home/d", r"/Home/d/a.flac").as_deref(), Some("../../Home/d/a.flac"));
        assert_eq!(relative_path(r"\\nas\music\Listes", r"\\NAS\Music\Muse\a.flac").as_deref(), Some("../Muse/a.flac"));
        assert_eq!(relative_path(r"\\nas\music", r"\\nas\films\a.mkv"), None);
    }

    #[test]
    fn tail_keys_match_across_machines() {
        assert_eq!(tail_key("C:\\Musique\\Queen\\01.flac"), tail_key("/mnt/nas/music/queen/01.FLAC"));
    }
}
