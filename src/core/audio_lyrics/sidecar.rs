use std::path::{Path, PathBuf};

/// Extension des paroles ligne à ligne posées à côté du morceau.
pub const LRC_EXT: &str = "lrc";
/// Extension des paroles mot à mot posées à côté du morceau.
pub const LYRICSFILE_EXT: &str = "lyricsfile.yaml";

/// Cherche un fichier `.lrc` à côté du fichier audio.
/// Exemple : `Nirvana - Smells Like Teen Spirit.flac` → cherche
/// `Nirvana - Smells Like Teen Spirit.lrc` dans le même dossier.
///
/// Retourne le contenu brut du LRC (toutes lignes, timestamps inclus).
/// `None` si pas de fichier sidecar trouvé ou s'il est vide.
pub fn read_sidecar_lrc(audio_path: &str) -> Option<String> {
    read_text(&lrc_path(Path::new(audio_path)))
}

/// Le Lyricsfile posé à côté (`Chanson.lyricsfile.yaml`), s'il se lit.
pub fn read_sidecar_lyricsfile(audio_path: &str) -> Option<String> {
    read_text(&lyricsfile_path(Path::new(audio_path))).filter(|t| crate::helper::lyricsfile::parse_lyricsfile(t).is_some())
}

fn read_text(path: &Path) -> Option<String> {
    match std::fs::read_to_string(path) {
        Ok(content) if !content.trim().is_empty() => Some(content),
        _ => None,
    }
}

/// `Chanson.flac` → `Chanson.lrc`.
pub fn lrc_path(audio: &Path) -> PathBuf {
    audio.with_extension(LRC_EXT)
}

/// `Chanson.flac` → `Chanson.lyricsfile.yaml`.
pub fn lyricsfile_path(audio: &Path) -> PathBuf {
    audio.with_extension(LYRICSFILE_EXT)
}

/// Fichiers écrits à côté du morceau (réglage `lyrics_save_format`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveFormat {
    /// `.lrc` seul, lu par tous les lecteurs.
    Lrc,
    /// `.lyricsfile.yaml` quand il est mot à mot, sinon `.lrc`.
    Lyricsfile,
    /// Les deux : `.lrc`, plus le `.lyricsfile.yaml` quand il est mot à mot.
    Both,
}

impl SaveFormat {
    pub fn parse(value: &str) -> Self {
        match value {
            "lyricsfile" => Self::Lyricsfile,
            "both" => Self::Both,
            _ => Self::Lrc,
        }
    }
}

/// Les fichiers à écrire et leur contenu. `lrc` : le LRC synchronisé, sinon le texte brut ;
/// `lyricsfile` : un Lyricsfile mot à mot.
pub fn sidecar_files(audio: &Path, format: SaveFormat, lrc: Option<&str>, lyricsfile: Option<&str>) -> Vec<(PathBuf, String)> {
    let lrc = lrc.filter(|t| !t.trim().is_empty()).map(|t| (lrc_path(audio), t.to_string()));
    let words = lyricsfile.filter(|t| !t.trim().is_empty()).map(|t| (lyricsfile_path(audio), t.to_string()));
    match format {
        SaveFormat::Lrc => lrc.into_iter().collect(),
        SaveFormat::Lyricsfile => words.or(lrc).into_iter().collect(),
        SaveFormat::Both => lrc.into_iter().chain(words).collect(),
    }
}

/// Écrit chaque fichier qui n'existe pas encore ; rend ceux écrits. Un fichier déjà là
/// n'est jamais remplacé.
pub fn write_sidecars(files: &[(PathBuf, String)]) -> std::io::Result<Vec<PathBuf>> {
    use std::io::Write;
    let mut written = Vec::new();
    for (path, content) in files {
        let mut file = match std::fs::OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        if let Err(e) = file.write_all(content.as_bytes()) {
            drop(file);
            let _ = std::fs::remove_file(path);
            return Err(e);
        }
        written.push(path.clone());
    }
    Ok(written)
}

/// Heuristique : un contenu LRC contient au moins une ligne `[mm:ss.cs]…`
/// Sinon c'est probablement un .lrc "fake" qui ne contient que du texte brut.
pub fn has_synced_timestamps(content: &str) -> bool {
    content.lines().any(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with('[')
            && trimmed
                .chars()
                .nth(1)
                .map(|c| c.is_ascii_digit())
                .unwrap_or(false)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: &str = "version: '1.0'";

    fn names(files: &[(PathBuf, String)]) -> Vec<String> {
        files.iter().map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn each_format_writes_its_files() {
        let audio = Path::new("Artiste - Titre.v2.flac");
        let lrc = Some("[00:01.00] Un");
        assert_eq!(names(&sidecar_files(audio, SaveFormat::Lrc, lrc, Some(WORDS))), ["Artiste - Titre.v2.lrc"]);
        assert_eq!(names(&sidecar_files(audio, SaveFormat::Lyricsfile, lrc, Some(WORDS))), ["Artiste - Titre.v2.lyricsfile.yaml"]);
        assert_eq!(names(&sidecar_files(audio, SaveFormat::Both, lrc, Some(WORDS))), ["Artiste - Titre.v2.lrc", "Artiste - Titre.v2.lyricsfile.yaml"]);
    }

    #[test]
    fn without_word_sync_the_lrc_file_stands_in() {
        let audio = Path::new("a.mp3");
        assert_eq!(names(&sidecar_files(audio, SaveFormat::Lyricsfile, Some("Un"), None)), ["a.lrc"]);
        assert_eq!(names(&sidecar_files(audio, SaveFormat::Both, Some("Un"), Some(""))), ["a.lrc"]);
        assert!(sidecar_files(audio, SaveFormat::Lrc, None, Some(WORDS)).is_empty());
        assert_eq!(SaveFormat::parse("autre"), SaveFormat::Lrc);
    }

    #[test]
    fn an_existing_file_is_never_replaced() {
        let dir = std::env::temp_dir().join(format!("rm-lyrics-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let audio = dir.join("Titre.flac");
        std::fs::write(lrc_path(&audio), "ancien").unwrap();
        let files = sidecar_files(&audio, SaveFormat::Both, Some("[00:01.00] Un"), Some(WORDS));
        let written = write_sidecars(&files).unwrap();
        assert_eq!(written, vec![lyricsfile_path(&audio)]);
        assert_eq!(std::fs::read_to_string(lrc_path(&audio)).unwrap(), "ancien");
        assert_eq!(std::fs::read_to_string(lyricsfile_path(&audio)).unwrap(), WORDS);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
