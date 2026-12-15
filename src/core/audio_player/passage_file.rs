//! Une piste d'une feuille CUE pour un lecteur réseau : il lit des fichiers entiers, on lui en
//! écrit un dans le cache, WAV sans perte (16 ou 24 bits) ou DSF pour du DSD, sans conversion.
//! L'album d'origine n'est jamais touché.

use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use crate::core::audio_decoder::dsd::dff_decoder::DffDecoder;
use crate::core::audio_decoder::dsd::dsd_container::DsdContainerReader;
use crate::core::audio_decoder::dsd::dsd_passage::DsdPassage;
use crate::core::audio_decoder::dsd::dsf_decoder::DsfDecoder;
use crate::core::audio_player::audio_utils::convert_audio_buffer_to_interleaved;
use crate::core::audio_player::codecs::codec_registry;
use crate::core::audio_player::output::samples::{to_i16, to_i24};
use crate::core::audio_player::passage::{cut, PassageReader};
use crate::core::audio_player::pipeline_info::source_bit_depth;
use crate::core::cue::passage::{self, Passage};
use crate::core::cue::virtual_path;
use crate::core::subsonic::stream::{data_dir, touch};
use crate::helper::error::app_error::ErrorCode;

/// Au-delà, les extraits les plus anciennement servis sont effacés.
const CACHE_MAX: u64 = 1024 * 1024 * 1024;
const HEADER: u32 = 44;
const DSF_HEADER: u64 = 92;
/// Octets par canal d'un bloc DSF, fixés par le format.
const DSF_BLOCK: usize = 4096;

/// Un extrait à la fois : deux demandes du même morceau ne l'écrivent pas deux fois.
static RENDERING: Mutex<()> = Mutex::new(());

fn cache_dir() -> PathBuf {
    data_dir().join("cue-cache")
}

fn is_dsd(audio: &Path) -> bool {
    audio.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("dsf") || e.eq_ignore_ascii_case("dff"))
}

/// L'extension du fichier que [`servable`] rendra, connue sans l'écrire.
pub fn served_extension(path: &Path) -> String {
    let audio = virtual_path::real_file(path);
    match virtual_path::is_virtual_path(path) {
        true if is_dsd(&audio) => "dsf".into(),
        true => "wav".into(),
        false => audio.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase(),
    }
}

/// Le fichier à servir pour `path` : lui-même, ou l'extrait d'une piste CUE. Bloquant.
pub fn servable(path: &Path) -> Result<PathBuf, String> {
    if !virtual_path::is_virtual_path(path) {
        return Ok(path.to_path_buf());
    }
    let passage = passage::of(path).ok_or_else(|| ErrorCode::CueTrackNotPlayable.legacy().to_string())?;
    let audio = virtual_path::real_file(path);
    let _guard = RENDERING.lock().unwrap_or_else(|e| e.into_inner());
    let file = cache_dir().join(format!("{:016x}.{}", fingerprint(&audio, &passage)?, served_extension(path)));
    if file.is_file() {
        touch(&file);
        return Ok(file);
    }
    std::fs::create_dir_all(cache_dir()).map_err(|e| e.to_string())?;
    let part = file.with_extension("part");
    let rendered = if is_dsd(&audio) { render_dsf(&audio, &passage, &part) } else { render(&audio, &passage, &part) };
    let written = rendered.and_then(|()| std::fs::rename(&part, &file).map_err(|e| e.to_string()));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    prune(&cache_dir(), &file, CACHE_MAX);
    Ok(file)
}

/// Change avec le fichier d'origine et les bornes : une feuille corrigée donne un nouvel extrait.
fn fingerprint(audio: &Path, passage: &Passage) -> Result<u64, String> {
    let meta = std::fs::metadata(audio).map_err(|e| format!("opening: {e}"))?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (audio, meta.len(), meta.modified().ok(), passage.start, passage.end).hash(&mut hasher);
    Ok(hasher.finish())
}

pub(super) fn open(audio: &Path, passage: &Passage) -> Result<PassageReader, String> {
    let mut hint = Hint::new();
    if let Some(ext) = audio.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let file = File::open(audio).map_err(|e| format!("opening: {e}"))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let inner = symphonia::default::get_probe()
        .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|_| ErrorCode::PlayerUnsupportedFormat.legacy().to_string())?;
    PassageReader::open(inner, passage).map_err(|e| format!("cue: {e}"))
}

fn render(audio: &Path, passage: &Passage, to: &Path) -> Result<(), String> {
    let mut reader = open(audio, passage)?;
    let params = reader.tracks()[0].codec_params.as_ref().and_then(|c| c.audio()).cloned().ok_or("missing codec parameters")?;
    let rate = params.sample_rate.ok_or("no sample rate")?;
    let channels = params.channels.as_ref().ok_or("no channel info")?.count();
    let bytes: u16 = if source_bit_depth(&params).is_some_and(|b| b > 16) { 3 } else { 2 };
    let mut decoder = codec_registry()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .map_err(|e| format!("decoder creation: {e:?}"))?;

    let io = |e: std::io::Error| e.to_string();
    let mut out = BufWriter::new(File::create(to).map_err(io)?);
    out.write_all(&[0; HEADER as usize]).map_err(io)?;
    let mut data_len: u64 = 0;
    // Une erreur de lecture annule l'extrait : mieux vaut aucun fichier qu'un morceau tronqué.
    while let Some(packet) = reader.next_packet().map_err(|e| format!("reading: {e}"))? {
        // Paquet abîmé : ignoré, comme à la lecture locale.
        let Ok(buffer) = decoder.decode(&packet) else { continue };
        let mut samples = convert_audio_buffer_to_interleaved(&buffer, channels);
        cut(&mut samples, channels, &packet);
        for s in &samples {
            if bytes == 2 {
                out.write_all(&to_i16(*s).to_le_bytes()).map_err(io)?;
            } else {
                out.write_all(&to_i24(*s).to_le_bytes()[..3]).map_err(io)?;
            }
        }
        data_len += samples.len() as u64 * u64::from(bytes);
    }
    let data_len = u32::try_from(data_len).ok().filter(|n| *n > 0 && *n < u32::MAX - HEADER).ok_or("cue: passage size")?;
    out.seek(SeekFrom::Start(0)).map_err(io)?;
    out.write_all(&header(rate, channels as u16, bytes, data_len)).map_err(io)?;
    out.flush().map_err(io)
}

fn render_dsf(audio: &Path, passage: &Passage, to: &Path) -> Result<(), String> {
    let dsf = audio.extension().is_some_and(|e| e.eq_ignore_ascii_case("dsf"));
    let source: Box<dyn DsdContainerReader + Send> = if dsf {
        Box::new(DsfDecoder::open(audio).map_err(|e| e.to_string())?)
    } else {
        Box::new(DffDecoder::open(audio).map_err(|e| e.to_string())?)
    };
    let mut reader = DsdPassage::open(source, passage).map_err(|e| e.to_string())?;
    let (rate, channels) = (reader.sample_rate(), reader.channel_count());

    let io = |e: std::io::Error| e.to_string();
    let mut out = BufWriter::new(File::create(to).map_err(io)?);
    out.write_all(&[0; DSF_HEADER as usize]).map_err(io)?;
    let mut waiting: Vec<Vec<u8>> = vec![Vec::new(); channels.into()];
    let (mut bytes, mut written) = (0u64, 0u64);
    loop {
        let read = reader.read_next_blocks().map_err(|e| format!("reading: {e}"))?;
        let last = read.is_none();
        for (all, block) in waiting.iter_mut().zip(read.into_iter().flatten()) {
            all.extend(block);
        }
        // Un bloc par canal à la fois ; le dernier est complété par des zéros.
        while waiting[0].len() >= DSF_BLOCK || (last && !waiting[0].is_empty()) {
            let len = waiting[0].len().min(DSF_BLOCK);
            for channel in &mut waiting {
                out.write_all(&channel[..len]).map_err(io)?;
                out.write_all(&vec![0; DSF_BLOCK - len]).map_err(io)?;
                channel.drain(..len);
            }
            bytes += len as u64;
            written += (DSF_BLOCK * usize::from(channels)) as u64;
        }
        if last {
            break;
        }
    }
    if bytes == 0 {
        return Err("cue: passage size".into());
    }
    out.seek(SeekFrom::Start(0)).map_err(io)?;
    out.write_all(&dsf_header(rate, channels, bytes * 8, written)).map_err(io)?;
    out.flush().map_err(io)
}

/// En-tête DSF : bits rangés du plus ancien au plus récent (LSB), comme les rendent les lecteurs.
fn dsf_header(rate: u32, channels: u8, samples: u64, data_len: u64) -> Vec<u8> {
    // Disposition des canaux du format : mono, stéréo, 3.0, quadri, 5.0, 5.1.
    let layout: u32 = match channels {
        n @ 1..=4 => n.into(),
        n => u32::from(n) + 1,
    };
    let mut h = Vec::with_capacity(DSF_HEADER as usize);
    h.extend(b"DSD ");
    h.extend(28u64.to_le_bytes());
    h.extend((DSF_HEADER + data_len).to_le_bytes());
    h.extend(0u64.to_le_bytes());
    h.extend(b"fmt ");
    h.extend(52u64.to_le_bytes());
    for field in [1, 0, layout, channels.into(), rate, 1] {
        h.extend(u32::to_le_bytes(field));
    }
    h.extend(samples.to_le_bytes());
    h.extend((DSF_BLOCK as u32).to_le_bytes());
    h.extend(0u32.to_le_bytes());
    h.extend(b"data");
    h.extend((12 + data_len).to_le_bytes());
    h
}

fn header(rate: u32, channels: u16, bytes: u16, data_len: u32) -> [u8; HEADER as usize] {
    let frame = channels * bytes;
    let mut h = [0u8; HEADER as usize];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(HEADER - 8 + data_len).to_le_bytes());
    h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes());
    h[22..24].copy_from_slice(&channels.to_le_bytes());
    h[24..28].copy_from_slice(&rate.to_le_bytes());
    h[28..32].copy_from_slice(&(rate * u32::from(frame)).to_le_bytes());
    h[32..34].copy_from_slice(&frame.to_le_bytes());
    h[34..36].copy_from_slice(&(bytes * 8).to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&data_len.to_le_bytes());
    h
}

/// Retire les extraits les plus anciens au-delà de `max`, jamais celui qu'on vient d'écrire.
fn prune(dir: &Path, keep: &Path, max: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            Some((meta.modified().ok()?, meta.len(), e.path()))
        })
        .collect();
    files.sort();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    for (_, size, path) in files {
        if total <= max {
            break;
        }
        // En cours d'envoi, Windows refuse de l'effacer : ce sera pour la prochaine fois.
        if path != keep && std::fs::remove_file(&path).is_ok() {
            total -= size;
        }
    }
}

#[cfg(test)]
mod tests;
