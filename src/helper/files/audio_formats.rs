//! Les formats audio que le lecteur sait décoder : une seule liste pour l'ouverture d'un
//! fichier, l'import, le scan, l'explorateur de dossiers et le serveur DLNA.

use std::path::Path;

/// Extensions lues (ALAC est dans le .m4a ; les images SACD ne sont pas encore découpées).
pub const AUDIO_EXTENSIONS: [&str; 20] = [
    "mp3", "flac", "wav", "ogg", "opus", "m4a", "aac", "aiff", "aif", "dsf", "dff", "ape", "wv", "tta", "mpc", "wma", "dts", "ac3", "eac3", "ec3",
];

/// Formats que les lecteurs réseau ne lisent pas ou mal : on leur envoie un WAV.
const CONVERTED_FOR_NETWORK: [&str; 9] = ["ape", "wv", "tta", "mpc", "wma", "dts", "ac3", "eac3", "ec3"];

pub fn is_converted_for_network(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| CONVERTED_FOR_NETWORK.iter().any(|known| known.eq_ignore_ascii_case(ext)))
}

/// L'extension (sans le point, casse indifférente) d'un format lu ? « .FLAC » ou « .Mp3 »
/// de vieux rips comptent aussi.
pub fn is_audio_extension(ext: &str) -> bool {
    AUDIO_EXTENSIONS.iter().any(|known| known.eq_ignore_ascii_case(ext))
}

/// Le fichier porte-t-il l'extension d'un format lu ?
pub fn is_audio_path(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()).is_some_and(is_audio_extension)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_decoded_format_is_listed_whatever_its_case() {
        for ext in ["wav", "WAV", "Flac", "opus", "aiff", "aif", "aac", "dff", "ape", "wv", "tta", "mpc", "wma", "WMA", "dts", "ac3", "eac3"] {
            assert!(is_audio_extension(ext), "{ext}");
        }
        assert!(is_audio_path(Path::new("C:/Musique/Album/01 - Intro.WAV")));
        assert!(!is_audio_path(Path::new("C:/Musique/Album/Album.cue")));
        assert!(!is_audio_path(Path::new("C:/Musique/Album/sans_extension")));
        assert!(!is_audio_extension("iso"));
    }

    #[test]
    fn network_players_get_a_wav_of_what_they_cannot_read() {
        assert!(is_converted_for_network(Path::new("/m/a.APE")));
        assert!(!is_converted_for_network(Path::new("/m/a.flac")));
        assert!(!is_converted_for_network(Path::new("/m/a.dsf")));
    }
}
