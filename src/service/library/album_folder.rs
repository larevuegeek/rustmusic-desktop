//! Le dossier qui identifie un album, disques multiples rassemblés.
//!
//! L'artiste ne peut pas servir d'identité : une compilation sans tag
//! « artiste de l'album » fondait un album par piste. Le dossier, lui, ne
//! ment pas — à condition de remonter d'un cran sur les `CD1`, `CD2`…

use crate::core::cue::virtual_path::real_path;
use regex::Regex;
use std::sync::LazyLock;

/// Un sous-dossier qui ne porte qu'un numéro de disque.
static DISC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(cd|disc|disque|disk|vol)[\s._-]*\d{1,2}$").expect("motif de disque")
});

/// Sépare un chemin sur le dernier séparateur, quel qu'il soit.
fn split_path(path_part: &str) -> (&str, &str) {
    match path_part.rfind(['/', '\\']) {
        Some(i) => (&path_part[..i], &path_part[i + 1..]),
        None => ("", path_part),
    }
}

/// Un album séparé d'un autre du même dossier (#108) : `<dossier>#split/2`.
pub const SPLIT_MARKER: &str = "#split/";

/// (dossier, suffixe) ; suffixe vide pour un album ordinaire.
pub fn split_dir(album_dir: &str) -> (&str, &str) {
    match album_dir.rfind(SPLIT_MARKER) {
        Some(i) if album_dir[i + SPLIT_MARKER.len()..].parse::<u32>().is_ok() => album_dir.split_at(i),
        _ => (album_dir, ""),
    }
}

/// Le dossier de l'album pour le fichier donné. Vide si le chemin n'en a pas.
pub fn album_root(path_part: &str) -> String {
    let (folder, _) = split_path(real_path(path_part));
    if folder.is_empty() {
        return String::new();
    }
    let (parent, name) = split_path(folder);
    if !parent.is_empty() && DISC.is_match(name) {
        parent.to_string()
    } else {
        folder.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ordinary_album_keeps_its_folder() {
        assert_eq!(
            album_root(r"S:\Musique\Daft Punk\1997 - Homework\01.flac"),
            r"S:\Musique\Daft Punk\1997 - Homework"
        );
    }

    #[test]
    fn a_split_album_remembers_its_folder() {
        assert_eq!(split_dir(r"S:\M\Hits#split/2"), (r"S:\M\Hits", "#split/2"));
        assert_eq!(split_dir(r"S:\M\Hits"), (r"S:\M\Hits", ""));
        assert_eq!(split_dir("/m/a#split/b"), ("/m/a#split/b", ""));
    }

    #[test]
    fn box_set_discs_come_together() {
        let un = album_root(r"S:\Musique\NRJ\2019 - Hits\CD1\01.flac");
        let two = album_root(r"S:\Musique\NRJ\2019 - Hits\CD3\04.flac");
        assert_eq!(un, r"S:\Musique\NRJ\2019 - Hits");
        assert_eq!(un, two);
    }

    #[test]
    fn disc_number_spellings() {
        for name in ["CD 1", "cd2", "Disc 3", "Disque 1", "disk4", "Vol. 2", "CD10"] {
            assert_eq!(
                album_root(&format!(r"S:\A\Album\{name}\01.flac")),
                r"S:\A\Album",
                "« {name} » aurait dû être reconnu"
            );
        }
    }

    #[test]
    fn a_cue_track_belongs_to_the_folder_of_its_audio_file() {
        assert_eq!(album_root("/home/d/Album/CD2/album.flac#cue/3"), "/home/d/Album");
        assert_eq!(album_root(r"S:\A\Album\album.flac#cue/3"), r"S:\A\Album");
    }

    #[test]
    fn a_folder_that_looks_like_a_disc_but_is_not() {
        // Un vrai titre d'album, pas un numéro de disque.
        assert_eq!(
            album_root(r"S:\A\CD Single Collection\01.flac"),
            r"S:\A\CD Single Collection"
        );
    }

    #[test]
    fn forward_slashes_work_too() {
        assert_eq!(album_root("/home/d/Musique/Album/CD2/01.flac"), "/home/d/Musique/Album");
    }

    #[test]
    fn a_path_without_folder_gives_nothing() {
        assert_eq!(album_root("01.flac"), "");
    }

    #[test]
    fn a_disc_at_the_root_stays_where_it_is() {
        // Remonter donnerait une chaîne vide : on préfère garder le dossier.
        assert_eq!(album_root(r"CD1\01.flac"), "CD1");
    }
}
