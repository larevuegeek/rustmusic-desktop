//! Analyse d'un fichier (propriétés, tags, pochettes) sur karbon-audio.
//! Même interface que l'analyseur Symphonia de la 0.5 : les appelants n'ont pas changé.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::entity::audio::audio_file::{AudioFile, AudioFormat};
use crate::entity::audio::audio_tags::{AttachedImage, AudioTags, ImageType};
use crate::helper::string::string::normalize_year;
use base64::engine::general_purpose;
use base64::Engine;
use karbon_audio::decoder::SampleFormat;
use karbon_audio::metadata::{read_metadata, AudioProperties};
use karbon_audio::source::codec::AudioCodec;
use karbon_audio::source::format::AudioFileFormat;
use karbon_audio::tags::{load_picture, Picture, TagKey, Tags};

pub struct AudioAnalyser;

/// Clé, dans `custom_tags`, de chaque nom du tag `ARTISTS`.
pub const ARTISTS_TAG: &str = "ARTISTS";

/// Feuille CUE intégrée au fichier.
const CUE_SHEET_TAG: &str = "CUESHEET";

/// Notes POPM (`POPM:adresse`) : lues par `Tags::rating`, pas des tags libres.
const POPM_PREFIX: &str = "POPM:";

impl AudioAnalyser {
    pub fn analyse_audio_file(
        file_path: &PathBuf,
    ) -> Result<AudioFile, Box<dyn std::error::Error>> {
        Self::analyse_inner(file_path, false, true)
    }

    /// Pour le scan : seule la première image sert (la pochette), sans base64.
    /// Un livret de 30 scans par morceau, huit morceaux à la fois, saturait la mémoire.
    pub fn analyse_for_scan(
        file_path: &PathBuf,
    ) -> Result<AudioFile, Box<dyn std::error::Error>> {
        Self::analyse_inner(file_path, true, true)
    }

    /// Comme `analyse_for_scan`, sans chercher la pochette du dossier : l'import la
    /// cherche une seule fois par dossier, au lieu de la relire pour chaque morceau.
    pub fn analyse_for_import(
        file_path: &PathBuf,
    ) -> Result<AudioFile, Box<dyn std::error::Error>> {
        Self::analyse_inner(file_path, true, false)
    }

    fn analyse_inner(
        file_path: &PathBuf,
        scan: bool,
        folder_cover: bool,
    ) -> Result<AudioFile, Box<dyn std::error::Error>> {
        // Un panic sur un fichier abîmé tuerait tout le lot rayon du scan.
        let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read_metadata(file_path)));
        let metadata = match read {
            Ok(result) => result?,
            Err(_) => return Err(format!("panic while reading {file_path:?} (corrupted or truncated)").into()),
        };
        let (mut tags, properties) = (metadata.tags, metadata.properties);

        let audio_format = map_format(&properties);
        if matches!(audio_format, AudioFormat::Unknown) {
            return Err(format!("unsupported audio format: {:?} / {:?}", properties.format, properties.codec).into());
        }
        let path_str: &str = file_path.to_str().ok_or("non-UTF-8 path")?;

        let duration: f32 = properties.duration().map_or(0.0, |d| d.as_secs_f32());
        let dsd = properties.sample_format == SampleFormat::Dsd;
        let bits_per_sample: u32 = if dsd { 1 } else { properties.bits_per_sample().map_or(0, u32::from) };

        // MP3 et Ogg Vorbis : débit nominal de l'en-tête ; sinon, taille sur durée.
        let header_bitrate: Option<u32> = match audio_format {
            AudioFormat::MP3 | AudioFormat::OGG => Self::read_audio_header_bitrate(path_str)?,
            _ => None,
        };
        let bitrate: u32 = header_bitrate.unwrap_or_else(|| properties.bitrate().map_or(0, |bps| (bps as f64 / 1000.0).round() as u32));

        let cue_sheet = take_cue_sheet(&mut tags);
        let mut audio_tags = to_audio_tags(&tags);
        // ID3 et chunks INFO peuvent être en code page Windows sous l'étiquette ISO-8859-1.
        if matches!(audio_format, AudioFormat::MP3 | AudioFormat::WAV | AudioFormat::AIFF | AudioFormat::DSF | AudioFormat::DFF | AudioFormat::TTA | AudioFormat::DTS | AudioFormat::AC3 | AudioFormat::EAC3) {
            crate::helper::string::legacy_codepage::repair_tags(&mut audio_tags);
        }
        // DSD rippé sans tag : le nom du fichier plutôt que « Titre inconnu » (0.5).
        if dsd && audio_tags.title.as_deref().is_none_or(|t| t.trim().is_empty()) {
            audio_tags.title = file_path.file_stem().and_then(|s| s.to_str()).map(str::to_string);
        }

        audio_tags.attached_images = embedded_images(file_path, &tags, scan);
        if audio_tags.attached_images.is_empty() && folder_cover {
            if let Some(cover_filepath) = file_path.parent().and_then(Self::find_folder_cover) {
                if let Ok(attached_image) = Self::visual_file_reader(&cover_filepath, !scan) {
                    audio_tags.attached_images.push(attached_image);
                }
            }
        }

        Ok(AudioFile {
            path: file_path.to_string_lossy().to_string(),
            audio_format,
            file_size: properties.file_size,
            duration,
            bits_per_sample,
            bitrate,
            sample_rate: properties.sample_rate,
            channels: properties.channels as usize,
            track_id: None,
            tags: audio_tags,
            cue_sheet,
        })
    }

    /// Pochette posée à côté des morceaux (cover.jpg, folder.png…), par ordre de
    /// préférence. Le dossier est lu une fois, au lieu de tester chaque nom : sur un
    /// disque réseau ou le portail Flatpak, chaque test est un aller-retour. La casse
    /// exacte d'abord, puis sans tenir compte de la casse (COVER.JPG, disque FAT).
    pub fn find_folder_cover(folder: &Path) -> Option<PathBuf> {
        const COVER_NAMES: [&str; 5] = ["cover", "folder", "Cover", "Folder", "front"];
        const COVER_EXTS: [&str; 5] = ["jpg", "jpeg", "png", "webp", "avif"];

        let names: Vec<String> = std::fs::read_dir(folder)
            .ok()?
            .filter_map(Result::ok)
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        let candidates = || {
            COVER_NAMES
                .iter()
                .flat_map(|name| COVER_EXTS.iter().map(move |ext| format!("{name}.{ext}")))
        };
        let found = candidates()
            .find(|c| names.iter().any(|n| n == c))
            .or_else(|| candidates().find_map(|c| names.iter().find(|n| n.eq_ignore_ascii_case(&c)).cloned()))?;
        Some(folder.join(found))
    }

    /// Lit une pochette de dossier (sans base64), pour l'import.
    pub fn read_cover_file(file: &PathBuf) -> Result<AttachedImage, std::io::Error> {
        Self::visual_file_reader(file, false)
    }

    fn visual_file_reader(file: &PathBuf, with_base64: bool) -> Result<AttachedImage, std::io::Error> {
        let data: Vec<u8> = std::fs::read(file)?;

        // Déterminer le type MIME à partir de l’extension
        let mime_type: String = match file.extension().and_then(|ext| ext.to_str()) {
            Some("jpg") | Some("jpeg") => "image/jpeg",
            Some("png") => "image/png",
            Some("webp") => "image/webp",
            Some("avif") | Some("aviff") => "image/avif",
            _ => "image/unknown",
        }
        .to_string();

        let image_src: String = if with_base64 {
            format!("data:{};base64,{}", mime_type, general_purpose::STANDARD.encode(&data))
        } else {
            String::new()
        };

        let attached_image: AttachedImage = AttachedImage {
            image_type: Some(ImageType::CoverFront),
            mime_type,
            description: None,
            image_data: data,
            image_src,
        };

        Ok(attached_image)
    }

    pub fn read_audio_header_bitrate(path: &str) -> io::Result<Option<u32>> {
        let mut file: File = File::open(path)?;

        // Lecture des 4 premiers octets pour identifier le format
        let mut signature = [0u8; 4];
        file.read_exact(&mut signature)?;
        file.seek(SeekFrom::Start(0))?;

        let is_ogg: bool = &signature == b"OggS";
        let is_mp3: bool = &signature[0..2] == b"ID" || signature[0] == 0xFF;

        // Si ce n’est ni OGG ni MP3, on sort directement
        if !is_ogg && !is_mp3 {
            return Ok(None);
        }

        // ====== OGG (Vorbis uniquement) ======
        if is_ogg {
            let mut header: Vec<u8> = vec![0u8; 128];
            file.read_exact(&mut header)?;

            // Vérifie la présence de "vorbis" dans le paquet d'identification
            if header.windows(6).any(|w| w == b"vorbis") {
                // Les bitrates sont stockés dans le header Vorbis : [min][nominal][max]
                if let Some(pos) = header.windows(6).position(|w| w == b"vorbis") {
                    if pos + 18 <= header.len() {
                        let nominal = u32::from_le_bytes([
                            header[pos + 10],
                            header[pos + 11],
                            header[pos + 12],
                            header[pos + 13],
                        ]);
                        if nominal > 0 {
                            return Ok(Some(nominal / 1000)); // convertit en kb/s
                        }
                    }
                }
            }

            return Ok(None);
        }

        // ====== MP3 ======
        let mut id3_header: [u8; 10] = [0u8; 10];
        file.read_exact(&mut id3_header)?;
        let mut start_offset = 0u64;

        // Saute un éventuel tag ID3v2
        if &id3_header[0..3] == b"ID3" {
            let size: u32 = ((id3_header[6] as u32 & 0x7F) << 21)
                | ((id3_header[7] as u32 & 0x7F) << 14)
                | ((id3_header[8] as u32 & 0x7F) << 7)
                | (id3_header[9] as u32 & 0x7F);
            start_offset = 10 + size as u64;
            file.seek(SeekFrom::Start(start_offset))?;
        } else {
            file.seek(SeekFrom::Start(0))?;
        }

        let mut buffer: [u8; 4] = [0u8; 4];
        while file.read_exact(&mut buffer).is_ok() {
            let header: u32 = u32::from_be_bytes(buffer);

            // Vérifie la frame sync (11 bits à 1)
            if (header >> 21) & 0x7FF != 0x7FF {
                start_offset += 1;
                file.seek(SeekFrom::Start(start_offset))?;
                continue;
            }

            // Extraction des champs MPEG
            let version_id: u32 = (header >> 19) & 0b11;
            let layer_index: u32 = (header >> 17) & 0b11;
            let bitrate_index: u32 = (header >> 12) & 0b1111;
            let sample_rate_index: u32 = (header >> 10) & 0b11;

            if version_id == 0b01
                || layer_index == 0b00
                || bitrate_index == 0b1111
                || sample_rate_index == 0b11
            {
                start_offset += 1;
                file.seek(SeekFrom::Start(start_offset))?;
                continue;
            }

            // Tables officielles MPEG (Layer III)
            const TABLE_MPEG1: [u32; 16] = [
                0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0,
            ];
            const TABLE_MPEG2: [u32; 16] = [
                0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0,
            ];

            let bitrate = match (version_id, layer_index) {
                (0b11, 0b01) => TABLE_MPEG1[bitrate_index as usize], // MPEG1 Layer III
                (0b10, 0b01) => TABLE_MPEG2[bitrate_index as usize], // MPEG2 Layer III
                (0b00, 0b01) => TABLE_MPEG2[bitrate_index as usize], // MPEG2.5 Layer III
                _ => 0,
            };

            if bitrate > 0 {
                return Ok(Some(bitrate));
            }

            start_offset += 1;
            file.seek(SeekFrom::Start(start_offset))?;
        }

        Ok(None)
    }
}

/// Formats que RustMusic importe ; les autres restent `Unknown`.
fn map_format(properties: &AudioProperties) -> AudioFormat {
    use AudioFileFormat as F;
    match (properties.codec, properties.format) {
        (AudioCodec::Mp3, F::MpegAudio) => AudioFormat::MP3,
        (AudioCodec::Flac, F::Flac | F::Ogg) => AudioFormat::FLAC,
        (AudioCodec::Alac, F::Mpeg4) => AudioFormat::ALAC,
        (AudioCodec::Aac, F::Mpeg4 | F::RawAac) => AudioFormat::AAC,
        (AudioCodec::Vorbis | AudioCodec::Opus, F::Ogg) => AudioFormat::OGG,
        (AudioCodec::Pcm, F::Wave | F::W64) => AudioFormat::WAV,
        // DTS-CD en WAV : importé comme en 0.5, le lecteur l'envoie tel quel (passthrough).
        (AudioCodec::Dts, F::Wave) => AudioFormat::WAV,
        (AudioCodec::Pcm, F::Aiff) => AudioFormat::AIFF,
        (AudioCodec::Dsd, F::Dsf) => AudioFormat::DSF,
        (AudioCodec::Dsd | AudioCodec::Dst, F::Dff) => AudioFormat::DFF,
        (AudioCodec::Ape, _) => AudioFormat::APE,
        (AudioCodec::WavPack, _) => AudioFormat::WavPack,
        (AudioCodec::Tta, _) => AudioFormat::TTA,
        (AudioCodec::Musepack, _) => AudioFormat::Musepack,
        (AudioCodec::Wma, _) => AudioFormat::WMA,
        (AudioCodec::Dts, _) => AudioFormat::DTS,
        (AudioCodec::Ac3, _) => AudioFormat::AC3,
        (AudioCodec::Eac3, _) => AudioFormat::EAC3,
        _ => AudioFormat::Unknown,
    }
}

/// Retire la feuille CUE des tags (Vorbis, TXXX, APE, champ libre MP4 : même nom).
fn take_cue_sheet(tags: &mut Tags) -> Option<String> {
    let key = tags.items().iter().map(|item| &item.key).find(|key| is_native(key, CUE_SHEET_TAG))?.clone();
    let text = tags.get(&key).map(str::to_string);
    tags.remove(&key);
    text.filter(|t| !t.trim().is_empty())
}

fn is_native(key: &TagKey, name: &str) -> bool {
    matches!(key, TagKey::Native(native) if native.eq_ignore_ascii_case(name))
}

/// Les tags karbon au format de la 0.5 ; ce qui n'a pas de champ part dans `custom_tags`.
fn to_audio_tags(tags: &Tags) -> AudioTags {
    let mut out = AudioTags::new();
    let mut used: Vec<TagKey> = Vec::new();
    let mut first = |key: TagKey| {
        let value = tags.get(&key).map(str::to_string).filter(|v| !v.trim().is_empty());
        used.push(key);
        value
    };

    out.title = first(TagKey::Title);
    out.album = first(TagKey::Album);
    out.comment = first(TagKey::Comment);
    out.composer = first(TagKey::Composer);
    out.encoded_by = first(TagKey::EncodedBy).or_else(|| first(TagKey::Encoder));
    out.encoding_settings = first(TagKey::EncoderSettings);
    out.copyright = first(TagKey::Copyright);
    out.bpm = first(TagKey::Bpm);
    out.publisher = first(TagKey::Label);
    out.language = first(TagKey::Language);
    out.media_type = first(TagKey::Media);
    out.conductor = first(TagKey::Conductor);
    out.lyricist = first(TagKey::Lyricist);
    out.remix_artist = first(TagKey::Remixer);
    out.arranged_by = first(TagKey::Arranger);
    out.interpreted_by = first(TagKey::Performer);
    out.mood = first(TagKey::Mood);
    out.isrc = first(TagKey::Isrc);
    out.subtitle = first(TagKey::Subtitle);
    out.key = first(TagKey::InitialKey);
    out.lyrics = first(TagKey::Lyrics);
    out.compilation = first(TagKey::Compilation).map(|v| matches!(v.trim(), "1" | "true" | "TRUE" | "yes"));
    out.year = normalize_year(first(TagKey::Date));

    // Valeurs multiples : réunies par « ; », que split_artists sait séparer.
    let joined = |key: &TagKey| {
        let values: Vec<&str> = tags.get_all(key).iter().map(|v| v.trim()).filter(|v| !v.is_empty()).collect();
        (!values.is_empty()).then(|| values.join("; "))
    };
    out.artist = joined(&TagKey::Artist);
    out.album_artist = joined(&TagKey::AlbumArtist);
    // Plusieurs champs GENRE : réunis si le point-virgule sépare les genres.
    let delimiters = crate::helper::library::genre_split::delimiters();
    for genre in tags.get_all(&TagKey::Genre).iter().filter(|g| !g.trim().is_empty()) {
        out.genre = Some(crate::helper::library::genre_split::add_genre_value(out.genre.take(), genre, &delimiters));
    }
    let number = |value: Option<u32>| value.and_then(|n| u16::try_from(n).ok());
    out.track_number = number(tags.track_number());
    out.total_tracks = number(tags.track_total());
    out.disc_number = number(tags.disc_number());
    out.total_discs = number(tags.disc_total());
    // Note de 0 à 1 : arrondie à la demi-étoile.
    out.rating = tags.rating().map(|r| (f64::from(r) * 10.0).round().clamp(0.0, 10.0) / 2.0);

    used.extend([
        TagKey::Artist,
        TagKey::AlbumArtist,
        TagKey::Genre,
        TagKey::TrackNumber,
        TagKey::TrackTotal,
        TagKey::DiscNumber,
        TagKey::DiscTotal,
    ]);
    for item in tags.items() {
        if used.contains(&item.key) {
            continue;
        }
        if is_native(&item.key, ARTISTS_TAG) {
            // Liste exacte des artistes (Picard, Mp3tag) : chacun séparément.
            let names = item.values.iter().flat_map(|v| v.split(['\0', '\n'])).map(str::trim).filter(|n| !n.is_empty());
            out.custom_tags.extend(names.map(|n| (ARTISTS_TAG.to_string(), n.to_string())));
            continue;
        }
        if matches!(&item.key, TagKey::Native(name) if name.starts_with(POPM_PREFIX)) {
            continue;
        }
        let name = item.key.name();
        out.custom_tags.extend(item.values.iter().filter(|v| !v.trim().is_empty()).map(|v| (name.to_string(), v.clone())));
    }
    out
}

/// Images du fichier : toutes avec base64, ou la seule pochette sans base64 (scan).
fn embedded_images(path: &Path, tags: &Tags, scan: bool) -> Vec<AttachedImage> {
    let mut pictures: Vec<&Picture> = tags.pictures.iter().collect();
    if let Some(front) = tags.front_cover().filter(|_| scan) {
        pictures.sort_by_key(|p| !std::ptr::eq(*p, front));
    }
    if pictures.is_empty() {
        return Vec::new();
    }
    let Ok(file) = File::open(path) else { return Vec::new() };
    let mut source = BufReader::new(file);
    pictures
        .into_iter()
        .filter_map(|picture| {
            let data = load_picture(&mut source, picture).ok()?;
            // Sans image lisible, la suivante ou la pochette du dossier prend la suite.
            if scan && crate::helper::library::image_fetch::readable_image(&data).is_none() {
                return None;
            }
            let mime_type = if picture.mime.is_empty() { "image/unknown".to_string() } else { picture.mime.clone() };
            let image_src = if scan { String::new() } else { format!("data:{};base64,{}", mime_type, general_purpose::STANDARD.encode(&data)) };
            Some(AttachedImage {
                image_type: Some(image_type(picture.kind.code())),
                mime_type,
                description: Some(picture.description.clone()).filter(|d| !d.is_empty()),
                image_data: data,
                image_src,
            })
        })
        .take(if scan { 1 } else { usize::MAX })
        .collect()
}

/// Type d'image d'après le code APIC : `ImageType` suit l'ordre d'ID3.
fn image_type(code: u8) -> ImageType {
    use ImageType::*;
    const ALL: [ImageType; 21] = [
        Other,
        Icon32x32PNG,
        IconOther,
        CoverFront,
        CoverBack,
        LeafletPage,
        MediaLabel,
        LeadArtist,
        Artist,
        Conductor,
        BandOrchestra,
        Composer,
        LyricistTextWriter,
        RecordingLocation,
        DuringRecording,
        DuringPerformance,
        MovieVideoScreenCapture,
        ABrightColouredFish,
        Illustration,
        BandArtistLogo,
        PublisherStudioLogo,
    ];
    ALL.get(usize::from(code)).cloned().unwrap_or(Other)
}

#[cfg(test)]
mod tests {
    use super::AudioAnalyser;

    fn folder(name: &str, files: &[&str]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rustmusic-pochette-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for f in files {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        dir
    }

    #[test]
    fn folder_cover_follows_preference_order() {
        // « cover » passe avant « folder », et .jpg avant .png.
        let dir = folder("ordre", &["folder.jpg", "cover.png", "cover.jpg", "01.flac"]);
        assert_eq!(AudioAnalyser::find_folder_cover(&dir), Some(dir.join("cover.jpg")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn folder_cover_ignores_case_as_a_fallback() {
        let dir = folder("casse", &["COVER.JPG", "01.flac"]);
        assert_eq!(AudioAnalyser::find_folder_cover(&dir), Some(dir.join("COVER.JPG")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ALAC et AIFF étaient « Unknown », donc affichés avec perte (issue #8).
    #[test]
    fn lossless_containers_get_their_format() {
        let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        for (file, format, bits) in [("alac16.m4a", "ALAC", 16), ("alac24.m4a", "ALAC", 24), ("aiff24.aiff", "AIFF", 24), ("wav24.wav", "WAV", 24)] {
            let audio = AudioAnalyser::analyse_for_import(&fixtures.join(file)).unwrap();
            assert_eq!((format!("{:?}", audio.audio_format).as_str(), audio.bits_per_sample), (format, bits), "{file}");
        }
    }

    #[test]
    fn folder_without_cover_gives_none() {
        let dir = folder("vide", &["01.flac", "livret.pdf"]);
        assert_eq!(AudioAnalyser::find_folder_cover(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
#[path = "analyser_tests.rs"]
mod karbon_tests;
