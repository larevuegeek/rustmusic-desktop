//! D'une feuille à un fichier audio : lequel elle découpe, et si le découpage tient debout.

use std::collections::{HashMap, HashSet};

use super::model::{frames_to_seconds, CueTrack, Sheet, SheetTrack};

/// Les fichiers audio du dossier que la feuille découpe : rang de la ligne FILE → nom.
/// Une ligne FILE par piste n'en donne aucun : les pistes sont déjà séparées.
pub fn split_files(sheet: &Sheet, cue_name: &str, audio_names: &[String]) -> Vec<(usize, String)> {
    let mut counts: HashMap<usize, usize> = HashMap::new();
    for track in sheet.tracks.iter().filter(|t| t.audio) {
        *counts.entry(track.file).or_default() += 1;
    }
    let mut files: Vec<usize> = counts.iter().filter(|(_, n)| **n >= 2).map(|(f, _)| *f).collect();
    files.sort_unstable();
    // Un seul fichier dans la feuille : à défaut du nom écrit, l'audio du même nom que le `.cue`.
    let alone = counts.len() == 1;
    files
        .into_iter()
        .filter_map(|file| {
            let written = sheet.files.get(file).map(|name| base_name(name)).unwrap_or_default();
            find_audio(written, audio_names).or_else(|| alone.then(|| same_stem(cue_name, audio_names)).flatten()).map(|name| (file, name.clone()))
        })
        .collect()
}

/// Nom exact, puis sans la casse, puis même nom sous une autre extension (`.wav` écrit, `.flac` sur le disque).
fn find_audio<'a>(written: &str, audio_names: &'a [String]) -> Option<&'a String> {
    audio_names
        .iter()
        .find(|n| *n == written)
        .or_else(|| audio_names.iter().find(|n| n.to_lowercase() == written.to_lowercase()))
        .or_else(|| same_stem(written, audio_names))
}

fn same_stem<'a>(name: &str, audio_names: &'a [String]) -> Option<&'a String> {
    let wanted = stem(name).to_lowercase();
    audio_names.iter().find(|n| !wanted.is_empty() && stem(n).to_lowercase() == wanted)
}

pub fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}

/// La feuille écrit parfois un chemin entier (`C:\Rips\Album.wav`).
fn base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Feuille intégrée au fichier : le nom écrit ne compte pas, mais elle ne doit découper qu'un fichier.
pub fn embedded_file(sheet: &Sheet) -> Option<usize> {
    let files: HashSet<usize> = sheet.tracks.iter().filter(|t| t.audio).map(|t| t.file).collect();
    match files.into_iter().collect::<Vec<_>>().as_slice() {
        [file] => Some(*file),
        _ => None,
    }
}

/// Les pistes du fichier, ou `None` si la feuille ne tient pas : moins de deux pistes audio, un
/// début absent, en désordre ou hors du fichier, un numéro en double.
pub fn tracks_of(sheet: &Sheet, file: usize, duration: f64) -> Option<Vec<CueTrack>> {
    let all: Vec<&SheetTrack> = sheet.tracks.iter().filter(|t| t.file == file).collect();
    let starts: Vec<u64> = all.iter().map(|t| t.index1).collect::<Option<_>>()?;
    let mut numbers = HashSet::new();
    if !starts.windows(2).all(|w| w[0] < w[1])
        || frames_to_seconds(*starts.last()?) >= duration
        || !all.iter().all(|t| t.number > 0 && numbers.insert(t.number))
    {
        return None;
    }
    let tracks: Vec<CueTrack> = all
        .iter()
        .enumerate()
        .filter(|(_, t)| t.audio)
        .map(|(i, t)| {
            let (start, end) = (starts[i], starts.get(i + 1).copied());
            CueTrack {
                number: t.number,
                start,
                end,
                duration: end.map_or(duration, frames_to_seconds) - frames_to_seconds(start),
                title: t.title.clone(),
                performer: t.performer.clone(),
                songwriter: t.songwriter.clone(),
                isrc: t.isrc.clone(),
            }
        })
        .collect();
    (tracks.len() >= 2).then_some(tracks)
}
