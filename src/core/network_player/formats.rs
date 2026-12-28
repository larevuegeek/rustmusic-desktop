//! Quel format donner à un lecteur : ce qu'il annonce (`GetProtocolInfo`), les autres noms d'un
//! même format, et ceux qu'il a refusés pendant cette session alors qu'il les annonçait.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

/// Noms du WAV, le plus courant d'abord.
const WAV: &[&str] = &["audio/wav", "audio/wave", "audio/vnd.wave", "audio/pn-wav"];

/// Type d'une entrée de la liste (`http-get:*:audio/flac:*`), sans ses paramètres.
fn mime(sink: &str) -> Option<&str> {
    sink.split(':').nth(2).map(|m| m.split(';').next().unwrap_or(m).trim())
}

/// `audio/x-flac` vaut `audio/flac`.
fn plain(mime: &str) -> String {
    mime.to_ascii_lowercase().replace("/x-", "/")
}

/// Liste vide : le lecteur ne dit rien, on essaie.
pub fn supports(sinks: &[String], mime: &str) -> bool {
    let norm = |m: &str| plain(m.trim());
    let wanted = norm(mime);
    sinks.is_empty()
        || sinks.iter().any(|p| p.split(':').nth(2).is_some_and(|m| m == "*" || norm(m) == wanted))
}

/// Le premier de `names` que le lecteur annonce, écrit comme il l'écrit.
fn announced(sinks: &[String], names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| sinks.iter().filter_map(|s| mime(s)).find(|m| plain(m) == *name)).map(str::to_string)
}

/// Le format réel d'un fichier : son extension, et pour un `.m4a` ce qu'il contient. Bloquant.
pub fn format_of(path: &Path) -> String {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(), "m4a" | "m4b" | "mp4") {
        return ext;
    }
    let alac = super::pcm_source::PcmSource::open(path).is_ok_and(|s| s.codec == "ALAC");
    if alac { "alac" } else { "m4a" }.to_string()
}

/// Le même format sous un autre nom, si le lecteur l'annonce ainsi.
pub fn other_name(sinks: &[String], format: &str) -> Option<String> {
    let names: &[&str] = match format {
        "alac" => &["audio/alac", "audio/m4a", "audio/apple-lossless"],
        "m4a" => &["audio/m4a"],
        "aac" => &["audio/aac", "audio/aacp", "audio/vnd.dlna.adts"],
        "mp3" => &["audio/mp3", "audio/mpeg3", "audio/mpg"],
        "flac" => &["application/flac"],
        "aiff" | "aif" => &["audio/aif"],
        "ogg" => &["application/ogg", "audio/vorbis"],
        "opus" => &["audio/opus"],
        "wma" => &["audio/wma"],
        "wav" => WAV,
        _ => &[],
    };
    announced(sinks, names)
}

/// Le nom du WAV pour ce lecteur ; `None` : il annonce des formats, mais pas celui-là.
pub fn wav_name(sinks: &[String]) -> Option<String> {
    let anything = sinks.is_empty() || sinks.iter().any(|s| mime(s) == Some("*"));
    announced(sinks, WAV).or_else(|| anything.then(|| WAV[0].to_string()))
}

/// La fréquence la plus haute qu'il accepte en WAV, quand chaque entrée WAV en donne une.
pub fn wav_max_rate(sinks: &[String]) -> Option<u32> {
    let rate = |sink: &String| {
        let full = sink.split(':').nth(2)?;
        full.split(';').find_map(|p| p.trim().to_ascii_lowercase().strip_prefix("rate=")?.trim().parse::<u32>().ok())
    };
    let wav = sinks.iter().filter(|s| mime(s).is_some_and(|m| WAV.contains(&plain(m).as_str())));
    wav.map(rate).collect::<Option<Vec<_>>>()?.into_iter().max()
}

/// Un DSD n'est jamais converti en silence, un WAV n'a rien à y gagner.
pub fn convertible(format: &str) -> bool {
    !matches!(format, "dsf" | "dff" | "iso" | "wav" | "")
}

/// Le refus d'une commande peut-il tenir au format ? Jamais un lecteur injoignable, occupé ou
/// verrouillé ; 501, 701 et 716 sont ce que répondent les lecteurs peu bavards.
pub fn refuses_format(error: &str) -> bool {
    let code = error.split_once("): ").and_then(|(head, rest)| head.contains(" refused (").then(|| rest.split(' ').next().unwrap_or("")));
    code.is_some_and(|c| ["501", "701", "704", "714", "716"].contains(&c))
}

/// (lecteur, format) à convertir d'emblée : le lecteur a échoué dessus depuis le lancement.
static FAILED: Mutex<Option<HashSet<(String, String)>>> = Mutex::new(None);

fn failed<R>(f: impl FnOnce(&mut HashSet<(String, String)>) -> R) -> R {
    f(FAILED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}

pub fn remember_failure(player: &str, format: &str) {
    failed(|all| all.insert((player.to_string(), format.to_string())));
}

/// Le WAV n'a pas fait mieux : le format n'était pas en cause.
pub fn forget_failure(player: &str, format: &str) {
    failed(|all| all.remove(&(player.to_string(), format.to_string())));
}

pub fn has_failed(player: &str, format: &str) -> bool {
    failed(|all| all.contains(&(player.to_string(), format.to_string())))
}

/// Au moins un format en échec sur ce lecteur : inutile de regarder le fichier sinon.
pub fn any_failure(player: &str) -> bool {
    failed(|all| all.iter().any(|(p, _)| p == player))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sinks(mimes: &[&str]) -> Vec<String> {
        mimes.iter().map(|m| format!("http-get:*:{m}:*")).collect()
    }

    #[test]
    fn checks_formats_against_the_renderer_list() {
        let sinks = vec!["http-get:*:audio/x-flac:*".to_string(), "http-get:*:audio/mpeg:DLNA.ORG_PN=MP3".to_string()];
        assert!(supports(&sinks, "audio/flac"));
        assert!(supports(&sinks, "audio/mpeg"));
        assert!(!supports(&sinks, "audio/x-dsd"));
        assert!(supports(&[], "audio/x-dsd"));
    }

    #[test]
    fn the_same_format_is_found_under_its_other_names() {
        let name = |mimes: &[&str], format: &str| other_name(&sinks(mimes), format);
        assert_eq!(name(&["audio/x-m4a"], "alac").as_deref(), Some("audio/x-m4a"));
        assert_eq!(name(&["audio/x-m4a", "audio/x-ALAC;rate=96000"], "alac").as_deref(), Some("audio/x-ALAC"));
        // Un lecteur d'ALAC seul ne lit pas l'AAC, et l'AAC brut n'est pas du MP4.
        assert_eq!(name(&["audio/alac", "audio/aac"], "m4a"), None);
        assert_eq!(name(&["audio/vnd.dlna.adts"], "aac").as_deref(), Some("audio/vnd.dlna.adts"));
        assert_eq!(name(&["application/ogg"], "ogg").as_deref(), Some("application/ogg"));
        assert_eq!(name(&["application/ogg"], "opus"), None);
        assert_eq!(name(&["audio/mpeg"], "dsf"), None);
    }

    #[test]
    fn wav_is_offered_only_to_a_player_that_may_read_it() {
        assert_eq!(wav_name(&sinks(&["audio/mpeg", "audio/x-wav"])).as_deref(), Some("audio/x-wav"));
        assert_eq!(wav_name(&sinks(&["*"])).as_deref(), Some("audio/wav"));
        assert_eq!(wav_name(&[]).as_deref(), Some("audio/wav"));
        // Le PCM brut n'est pas du WAV.
        assert_eq!(wav_name(&sinks(&["audio/L16;rate=44100;channels=2"])), None);
        assert_eq!(wav_max_rate(&sinks(&["audio/wav;rate=48000", "audio/x-wav;rate=96000", "audio/L16;rate=44100"])), Some(96_000));
        assert_eq!(wav_max_rate(&sinks(&["audio/wav", "audio/x-wav;rate=96000"])), None);
        assert_eq!(wav_max_rate(&sinks(&["audio/L16;rate=44100"])), None);
    }

    #[test]
    fn only_a_refusal_of_the_content_calls_for_another_format() {
        for code in ["714 Illegal MIME-type", "716 Resource not found", "501 Action Failed", "701 Transition not available"] {
            assert!(refuses_format(&format!("SetAVTransportURI refused (500 Internal Server Error): {code}")), "{code}");
        }
        for other in [
            "SetAVTransportURI refused (500 Internal Server Error): 705 Transport is locked",
            "Play refused (500 Internal Server Error): 715 Content busy",
            "Play refused (401 Unauthorized): ",
            "SetAVTransportURI: connection failed (os error 10061): 714",
            "Play: timed out",
        ] {
            assert!(!refuses_format(other), "{other}");
        }
    }

    #[test]
    fn failures_are_kept_per_player_and_format() {
        remember_failure("uuid:a", "alac");
        assert!(has_failed("uuid:a", "alac") && any_failure("uuid:a"));
        assert!(!has_failed("uuid:a", "flac") && !any_failure("uuid:b"));
        forget_failure("uuid:a", "alac");
        assert!(!any_failure("uuid:a"));
    }
}
