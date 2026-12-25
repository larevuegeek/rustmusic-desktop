//! Point d'entrée public de l'écriture de tags, sur karbon-audio : `read_tags` relit le
//! fichier, le [`TagEdit`] y est appliqué, puis `write_tags` réécrit les tags au format natif.
//!
//! # Ce que ce module garantit à l'appelant
//! - **Rien n'est écrit si rien ne change** (cf. [`TagEdit::is_empty`]).
//! - **Un format non géré échoue proprement**, sans jamais toucher au fichier.
//! - **Une image inconnue est refusée** avant toute écriture.
//! - **Le remplacement est atomique** quand le fichier est réécrit (karbon-audio : fichier
//!   temporaire, synchronisation, renommage relancé si un indexeur tient le fichier).

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use karbon_audio::analyser::read_audio_file;
use karbon_audio::source::format::{AudioFileFormat, AudioFormatResult};
use karbon_audio::tags::{
    load_picture, read_tags, write_tags, Id3v2Version, Picture, PictureData, PictureKind, TagKey, Tags, WriteOptions,
};

use crate::core::audio_metadata::injector::edit::{ExistingImage, FieldEdit, ImageSource, TagEdit, PICTURE_TYPE_COVER_FRONT};
use crate::core::audio_metadata::injector::image_prep;
use crate::core::cue::virtual_path::is_virtual_path;

/// Formats dont on sait réécrire les métadonnées.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WritableFormat {
    Mp3,
    Dsf,
    Dff,
    Flac,
    /// M4A, M4B (AAC, ALAC) : tags iTunes.
    Mp4,
    /// APE, WavPack, TTA, Musepack (APEv2), WMA, DTS et AC-3 : reconnus par karbon-audio.
    Other,
    /// Reconnu mais pas encore réinscriptible — le message dit lequel.
    Unsupported,
}

/// Échecs possibles d'une écriture de tags.
#[derive(Debug)]
pub enum InjectError {
    /// Le format du fichier ne sait pas encore recevoir de tags.
    UnsupportedFormat(String),
    /// Le fichier est illisible, mal formé, ou son bloc de tags est invalide.
    Malformed(String),
    /// La modification demandée est incohérente — typiquement une image
    /// référencée qui n'existe pas dans le fichier. Faute de l'appelant, pas
    /// du fichier : on refuse plutôt que d'écrire un résultat approximatif.
    InvalidRequest(String),
    /// Piste d'une feuille CUE : écrire toucherait le fichier de tout l'album.
    CueTrack,
    /// Échec d'entrée/sortie (droits, disque plein, fichier verrouillé…).
    Io(String),
}

impl From<InjectError> for crate::helper::error::app_error::AppError {
    fn from(e: InjectError) -> Self {
        match e {
            InjectError::Io(m) => Self::File(std::io::ErrorKind::Other, m),
            InjectError::UnsupportedFormat(_) => Self::Code(crate::helper::error::app_error::ErrorCode::TagsUnsupportedFormat),
            InjectError::CueTrack => Self::Code(crate::helper::error::app_error::ErrorCode::CueTrackReadOnly),
            InjectError::Malformed(m) => Self::File(std::io::ErrorKind::InvalidData, m),
            InjectError::InvalidRequest(m) => Self::Text(m),
        }
    }
}

impl std::fmt::Display for InjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InjectError::UnsupportedFormat(m) => {
                write!(f, "tag writing not supported for this format: {m}")
            }
            InjectError::Malformed(m) => write!(f, "unreadable or malformed file: {m}"),
            InjectError::InvalidRequest(m) => write!(f, "edit refused: {m}"),
            InjectError::CueTrack => write!(f, "CUE track: tags are read-only"),
            InjectError::Io(m) => write!(f, "write error: {m}"),
        }
    }
}

impl std::error::Error for InjectError {}

/// « Accès refusé » dit sans quoi faire : sur un partage réseau, une lecture en cours suffit.
const PERMISSION_DENIED: &str = "le fichier est ouvert par une autre application, ou protégé en \
     écriture. Sur un partage réseau, une lecture en cours suffit à \
     empêcher son remplacement.";

impl From<std::io::Error> for InjectError {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::PermissionDenied => InjectError::Io(PERMISSION_DENIED.to_string()),
            std::io::ErrorKind::Unsupported => InjectError::UnsupportedFormat(e.to_string()),
            std::io::ErrorKind::InvalidData | std::io::ErrorKind::UnexpectedEof => InjectError::Malformed(e.to_string()),
            _ => InjectError::Io(e.to_string()),
        }
    }
}

/// Fichier en lecture seule écrit quand même (comme en 0.5), version ID3v2 d'origine gardée.
fn write_options() -> WriteOptions {
    WriteOptions { id3v2_version: Id3v2Version::Original, write_read_only: true, ..WriteOptions::default() }
}

/// Applique `edit` au fichier `path`.
///
/// Ne fait rien — et ne renvoie pas d'erreur — quand `edit` ne demande aucune
/// modification : c'est le cas courant quand l'utilisateur ouvre la fenêtre
/// d'édition et la referme sans rien changer.
pub fn apply(path: &Path, edit: &TagEdit) -> Result<(), InjectError> {
    if edit.is_empty() {
        log::debug!("🏷  Aucune modification demandée sur {}", path.display());
        return Ok(());
    }

    if is_virtual_path(path) {
        return Err(InjectError::CueTrack);
    }
    if !path.is_file() {
        return Err(InjectError::Io(format!(
            "file not found: {}",
            path.display()
        )));
    }
    if detect_writable(path) == WritableFormat::Unsupported {
        // Refus explicite plutôt qu'échec silencieux : l'utilisateur doit
        // savoir que son édition n'a pas été enregistrée.
        return Err(InjectError::UnsupportedFormat(
            path.extension().and_then(|e| e.to_str()).unwrap_or("unknown").to_string(),
        ));
    }

    let mut tags = read_tags(path)?;

    set_text(&mut tags, TagKey::Title, &edit.title);
    set_text(&mut tags, TagKey::Artist, &edit.artist);
    set_text(&mut tags, TagKey::Album, &edit.album);
    set_text(&mut tags, TagKey::AlbumArtist, &edit.album_artist);
    set_text(&mut tags, TagKey::Date, &edit.year);
    set_text(&mut tags, TagKey::Genre, &edit.genre);
    set_text(&mut tags, TagKey::Comment, &edit.comment);
    set_text(&mut tags, TagKey::Composer, &edit.composer);
    let (track, total) = (tags.track_number(), tags.track_total());
    set_pair(&mut tags, (TagKey::TrackNumber, track, &edit.track_number), (TagKey::TrackTotal, total, &edit.total_tracks));
    let (disc, discs) = (tags.disc_number(), tags.disc_total());
    set_pair(&mut tags, (TagKey::DiscNumber, disc, &edit.disc_number), (TagKey::DiscTotal, discs, &edit.total_discs));

    if edit.images.is_change() {
        set_pictures(path, &mut tags, edit)?;
    }

    write_tags(path, &tags, &write_options())?;
    Ok(())
}

fn set_text(tags: &mut Tags, key: TagKey, edit: &FieldEdit<String>) {
    match edit {
        FieldEdit::Keep => {}
        FieldEdit::Clear => tags.remove(&key),
        FieldEdit::Set(value) => tags.set(key, value.trim()),
    }
}

type NumberEdit<'a> = (TagKey, Option<u32>, &'a FieldEdit<u16>);

/// Numéro et total réécrits ensemble : « 3/12 » démêlé, la moitié non touchée gardée.
fn set_pair(tags: &mut Tags, (number_key, number, number_edit): NumberEdit, (total_key, total, total_edit): NumberEdit) {
    if !number_edit.is_change() && !total_edit.is_change() {
        return;
    }
    let current = |value: Option<u32>| value.and_then(|n| u16::try_from(n).ok());
    let number = number_edit.clone().apply(current(number));
    let total = total_edit.clone().apply(current(total));
    tags.remove(&number_key);
    tags.remove(&total_key);
    if let Some(n) = number {
        tags.set(number_key, n.to_string());
    }
    if let Some(t) = total {
        tags.set(total_key, t.to_string());
    }
}

/// Liste finale des images, d'après le plan et les images du fichier.
fn set_pictures(path: &Path, tags: &mut Tags, edit: &TagEdit) -> Result<(), InjectError> {
    let loaded = loaded_pictures(path, tags)?;
    let existing: Vec<ExistingImage> = loaded
        .iter()
        .map(|(id, picture)| ExistingImage { id: id.clone(), picture_type: picture.kind.code(), description: picture.description.clone() })
        .collect();
    let Some(slots) = edit.images.resolve(&existing) else { return Ok(()) };

    let mut pictures = Vec::with_capacity(slots.len());
    // Une seule pochette avant : les suivantes deviennent « autre ».
    let mut cover_taken = false;
    for slot in slots {
        let mut code = slot.picture_type;
        if code == PICTURE_TYPE_COVER_FRONT {
            if cover_taken {
                code = 0;
            }
            cover_taken = true;
        }
        let kind = PictureKind::from_code(u32::from(code));
        let picture = match slot.source {
            ImageSource::Existing(id) => {
                let (_, found) = loaded
                    .iter()
                    .find(|(known, _)| *known == id)
                    .ok_or_else(|| InjectError::InvalidRequest(format!("image {id} is not in the file")))?;
                Picture { kind, description: slot.description, ..found.clone() }
            }
            ImageSource::New { data, mime_type, .. } => Picture { kind, mime: mime_type, description: slot.description, data: PictureData::Loaded(data) },
        };
        pictures.push(picture);
    }
    tags.pictures = pictures;
    Ok(())
}

/// Les images du fichier, chargées, avec leur identifiant de contenu.
fn loaded_pictures(path: &Path, tags: &Tags) -> Result<Vec<(String, Picture)>, InjectError> {
    let mut source = BufReader::new(File::open(path)?);
    tags.pictures
        .iter()
        .map(|picture| {
            let data = load_picture(&mut source, picture)?;
            let id = image_prep::image_id(&data);
            Ok((id, Picture { data: PictureData::Loaded(data), ..picture.clone() }))
        })
        .collect()
}

/// Le fichier est-il réinscriptible, et dans quel format ?
///
/// Extension puis octets magiques : l'extension oriente, les octets tranchent.
/// Un fichier renommé en `.mp3` mais qui n'en est pas un doit être refusé
/// **avant** qu'on n'y écrive quoi que ce soit.
pub fn detect_writable(path: &Path) -> WritableFormat {
    if is_virtual_path(path) {
        return WritableFormat::Unsupported;
    }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase());

    match ext.as_deref() {
        Some("mp3") if looks_like_mp3(path) => WritableFormat::Mp3,
        Some("dsf") if starts_with(path, b"DSD ") => WritableFormat::Dsf,
        Some("dff") if starts_with(path, b"FRM8") => WritableFormat::Dff,
        Some("flac") if starts_with(path, b"fLaC") => WritableFormat::Flac,
        // `.aac` est de l'ADTS brut, sans conteneur MP4 : pas de tags iTunes.
        Some("m4a" | "m4b" | "mp4") if is_mp4(path) => WritableFormat::Mp4,
        Some(ext) if expected_format(ext).is_some_and(|format| is_really(path, format)) => WritableFormat::Other,
        _ => WritableFormat::Unsupported,
    }
}

fn expected_format(ext: &str) -> Option<AudioFileFormat> {
    Some(match ext {
        "ape" => AudioFileFormat::Ape,
        "wv" => AudioFileFormat::WavPack,
        "tta" => AudioFileFormat::Tta,
        "mpc" => AudioFileFormat::Musepack,
        "wma" => AudioFileFormat::Asf,
        "dts" => AudioFileFormat::Dts,
        "ac3" => AudioFileFormat::Ac3,
        "eac3" | "ec3" => AudioFileFormat::Eac3,
        _ => return None,
    })
}

/// Le contenu est-il de ce format ? (ID3v2 en tête sauté par karbon-audio.)
fn is_really(path: &Path, expected: AudioFileFormat) -> bool {
    matches!(read_audio_file(path), Ok(AudioFormatResult::Detected(found) | AudioFormatResult::Candidate(found)) if found == expected)
}

/// Le fichier commence-t-il par cette signature ?
fn starts_with(path: &Path, magic: &[u8; 4]) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 4];
    file.read_exact(&mut head).is_ok() && &head == magic
}

/// Un MP4 s'ouvre sur son atome `ftyp`, après les 4 octets de taille.
fn is_mp4(path: &Path) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 8];
    file.read_exact(&mut head).is_ok() && &head[4..8] == b"ftyp"
}

/// Un MP3 commence soit par un tag ID3v2 (`ID3`), soit directement par une
/// trame audio, dont les onze premiers bits sont à 1 (`0xFF` puis `0xEx`/`0xFx`).
fn looks_like_mp3(path: &Path) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 3];
    if file.read_exact(&mut head).is_err() {
        return false;
    }
    &head == b"ID3" || (head[0] == 0xFF && (head[1] & 0xE0) == 0xE0)
}

/// Sert à l'interface : ne pas proposer « Modifier les tags » sur un fichier
/// qu'on ne saura pas réenregistrer.
pub fn is_writable(path: &Path) -> bool {
    detect_writable(path) != WritableFormat::Unsupported
}

#[cfg(test)]
#[path = "injector_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tail_tags_tests.rs"]
mod tail_tags_tests;
