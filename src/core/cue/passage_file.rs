//! Une piste d'une feuille CUE pour un lecteur réseau : il lit des fichiers entiers, on lui en
//! écrit un dans le cache, WAV sans perte (16 ou 24 bits) ou DSF pour du DSD, sans conversion.
//! Un format qu'il ne lit pas (APE, WMA…) passe par le même WAV, en stéréo.
//! L'album d'origine n'est jamais touché. Décodage et découpe par karbon-audio.

use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use karbon_audio::decoder::{open_audio_decoder, AudioDecoder, AudioPlanes, DecoderOptions, RangeDecoder, SampleFormat};
use karbon_audio::dsp::DownmixedDecoder;
use karbon_audio::metadata::read_metadata;
use karbon_audio::source::codec::AudioCodec;

use crate::core::cue::passage::{self, Passage};
use crate::core::cue::virtual_path;
use crate::core::subsonic::stream::{data_dir, touch};
use crate::helper::error::app_error::ErrorCode;
use crate::helper::files::audio_formats::is_converted_for_network;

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

/// Le lecteur reçoit-il un extrait au lieu du fichier lui-même ?
pub fn needs_extract(path: &Path) -> bool {
    virtual_path::is_virtual_path(path) || is_converted_for_network(path)
}

/// Canaux du fichier servi : un format converti est réduit en stéréo.
pub fn served_channels(path: &Path, channels: u32) -> u32 {
    if is_converted_for_network(&virtual_path::real_file(path)) { channels.min(2) } else { channels }
}

/// L'extension du fichier que [`servable`] rendra, connue sans l'écrire.
pub fn served_extension(path: &Path) -> String {
    let audio = virtual_path::real_file(path);
    match needs_extract(path) {
        true if is_dsd(&audio) => "dsf".into(),
        true => "wav".into(),
        false => audio.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase(),
    }
}

/// Le fichier à servir pour `path` : lui-même, l'extrait d'une piste CUE ou sa conversion. Bloquant.
pub fn servable(path: &Path) -> Result<PathBuf, String> {
    if !needs_extract(path) {
        return Ok(path.to_path_buf());
    }
    let passage = match virtual_path::is_virtual_path(path) {
        true => passage::of(path).ok_or_else(|| ErrorCode::CueTrackNotPlayable.legacy().to_string())?,
        false => Passage::default(),
    };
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

/// Le décodeur du fichier, borné au passage et placé à son début.
fn open(audio: &Path, passage: &Passage) -> Result<RangeDecoder, String> {
    let decoder = open_audio_decoder(audio, DecoderOptions::default()).map_err(|e| match e.kind() {
        io::ErrorKind::Unsupported | io::ErrorKind::InvalidData => ErrorCode::PlayerUnsupportedFormat.legacy().to_string(),
        _ => format!("opening: {e}"),
    })?;
    RangeDecoder::new(decoder, passage.range()).map_err(|e| format!("cue: {e}"))
}

/// Octets par échantillon du WAV : 3 au-delà de 16 bits à la source (flottants PCM compris), 2 sinon.
fn wav_bytes(audio: &Path, format: SampleFormat) -> u16 {
    match format {
        SampleFormat::Int { bits } if bits > 16 => 3,
        SampleFormat::Float if read_metadata(audio).is_ok_and(|m| matches!(m.properties.codec, AudioCodec::Pcm | AudioCodec::WavPack)) => 3,
        _ => 2,
    }
}

fn render(audio: &Path, passage: &Passage, to: &Path) -> Result<(), String> {
    let mut decoder: Box<dyn AudioDecoder> = Box::new(open(audio, passage)?);
    let source = decoder.spec();
    if source.format == SampleFormat::Dsd {
        return Err(ErrorCode::PlayerUnsupportedFormat.legacy().to_string());
    }
    let bytes = wav_bytes(audio, source.format);
    if source.channels > 2 && is_converted_for_network(audio) {
        decoder = Box::new(DownmixedDecoder::new(decoder, 2).map_err(|e| format!("downmix: {e}"))?);
    }
    let spec = decoder.spec();
    let channels = usize::from(spec.channels);

    let io = |e: io::Error| e.to_string();
    let mut out = BufWriter::new(File::create(to).map_err(io)?);
    out.write_all(&[0; HEADER as usize]).map_err(io)?;
    let mut data_len: u64 = 0;
    let mut frame = Vec::with_capacity(channels * 3);
    // Une erreur de lecture annule l'extrait : mieux vaut aucun fichier qu'un morceau tronqué.
    while let Some(block) = decoder.next_block().map_err(|e| format!("reading: {e}"))? {
        for i in 0..block.frames {
            frame.clear();
            for c in 0..channels {
                let sample = match block.planes {
                    AudioPlanes::Int(planes) => int_sample(planes[c][i], spec.format, bytes),
                    AudioPlanes::Float(planes) => float_sample(planes[c][i], bytes),
                    AudioPlanes::Dsd(_) => return Err(ErrorCode::PlayerUnsupportedFormat.legacy().to_string()),
                };
                frame.extend_from_slice(&sample.to_le_bytes()[..usize::from(bytes)]);
            }
            out.write_all(&frame).map_err(io)?;
        }
        data_len += (block.frames * channels) as u64 * u64::from(bytes);
    }
    let data_len = u32::try_from(data_len).ok().filter(|n| *n > 0 && *n < u32::MAX - HEADER).ok_or("cue: passage size")?;
    out.seek(SeekFrom::Start(0)).map_err(io)?;
    out.write_all(&header(spec.sample_rate, spec.channels, bytes, data_len)).map_err(io)?;
    out.flush().map_err(io)
}

/// Entier de la source ramené à 16 ou 24 bits : décalage exact, arrondi seulement au-delà de 24 bits.
fn int_sample(value: i32, format: SampleFormat, bytes: u16) -> i32 {
    let SampleFormat::Int { bits } = format else { return value };
    let target = i32::from(bytes) * 8;
    let bits = i32::from(bits);
    if bits <= target {
        value << (target - bits)
    } else {
        let shift = bits - target;
        let max = (1i64 << (target - 1)) - 1;
        ((i64::from(value) + (1 << (shift - 1))) >> shift).clamp(-max - 1, max) as i32
    }
}

/// Flottant ramené à 16 ou 24 bits, comme la 0.5 : exact pour une valeur venue d'un entier.
fn float_sample(value: f32, bytes: u16) -> i32 {
    let scale = if bytes == 2 { 32_768.0 } else { 8_388_608.0 };
    (value * scale).round().clamp(-scale, scale - 1.0) as i32
}

fn render_dsf(audio: &Path, passage: &Passage, to: &Path) -> Result<(), String> {
    let mut decoder = open(audio, passage)?;
    let spec = decoder.spec();
    if spec.format != SampleFormat::Dsd {
        return Err(ErrorCode::PlayerUnsupportedFormat.legacy().to_string());
    }
    let channels = u8::try_from(spec.channels).map_err(|_| "cue: too many channels")?;

    let io = |e: io::Error| e.to_string();
    let mut out = BufWriter::new(File::create(to).map_err(io)?);
    out.write_all(&[0; DSF_HEADER as usize]).map_err(io)?;
    let mut waiting: Vec<Vec<u8>> = vec![Vec::new(); channels.into()];
    let (mut samples, mut written) = (0u64, 0u64);
    loop {
        let block = decoder.next_block().map_err(|e| format!("reading: {e}"))?;
        let last = block.is_none();
        if let Some(block) = block {
            let AudioPlanes::Dsd(planes) = block.planes else { return Err("cue: not DSD".into()) };
            let len = block.frames.div_ceil(8);
            // karbon rend du MSB-first, le DSF range le premier échantillon dans le bit de poids faible.
            for (all, plane) in waiting.iter_mut().zip(planes) {
                all.extend(plane[..len].iter().map(|b| b.reverse_bits()));
            }
            samples += block.frames as u64;
        }
        // Un bloc par canal à la fois ; le dernier est complété par des zéros.
        while waiting[0].len() >= DSF_BLOCK || (last && !waiting[0].is_empty()) {
            let len = waiting[0].len().min(DSF_BLOCK);
            for channel in &mut waiting {
                out.write_all(&channel[..len]).map_err(io)?;
                out.write_all(&vec![0; DSF_BLOCK - len]).map_err(io)?;
                channel.drain(..len);
            }
            written += (DSF_BLOCK * usize::from(channels)) as u64;
        }
        if last {
            break;
        }
    }
    if samples == 0 {
        return Err("cue: passage size".into());
    }
    out.seek(SeekFrom::Start(0)).map_err(io)?;
    out.write_all(&dsf_header(spec.sample_rate, channels, samples, written)).map_err(io)?;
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

/// En-tête d'un WAV PCM.
pub(crate) fn header(rate: u32, channels: u16, bytes: u16, data_len: u32) -> [u8; HEADER as usize] {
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
