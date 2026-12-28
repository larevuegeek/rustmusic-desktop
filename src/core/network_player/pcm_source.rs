//! Les échantillons d'un fichier pour un lecteur réseau qui ne le lit pas : décodés depuis
//! n'importe quelle image, réduits en stéréo au-delà de deux canaux (ITU-R BS.775).

use std::fs::File;
use std::path::{Path, PathBuf};

use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Timestamp;

use crate::core::audio_player::audio_utils::convert_audio_buffer_to_interleaved;
use crate::core::audio_player::codecs::codec_registry;
use crate::core::audio_player::passage::{cut, PassageReader};
use crate::core::audio_player::pipeline_info::{source_bit_depth, symphonia_format_label};
use crate::core::cue::passage::Passage;

pub struct PcmSource {
    path: PathBuf,
    reader: PassageReader,
    decoder: Box<dyn AudioDecoder>,
    /// « ALAC », « FLAC »…
    pub codec: String,
    pub rate: u32,
    /// `None` pour un format avec perte.
    pub bits: Option<u32>,
    pub source_channels: usize,
    /// Canaux rendus : deux au plus.
    pub channels: usize,
    /// Images à passer avant la première demandée (fichier où l'on ne peut pas sauter).
    skip: u64,
}

impl PcmSource {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let file = File::open(path).map_err(|e| format!("opening: {e}"))?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let inner = symphonia::default::get_probe()
            .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
            .map_err(|e| format!("probe: {e}"))?;
        let reader = PassageReader::open(inner, &Passage::default()).map_err(|e| format!("reading: {e}"))?;
        let params = reader.tracks()[0].codec_params.as_ref().and_then(|c| c.audio()).cloned().ok_or("missing codec parameters")?;
        let rate = params.sample_rate.ok_or("no sample rate")?;
        let source_channels = params.channels.as_ref().ok_or("no channel info")?.count();
        let decoder = codec_registry()
            .make_audio_decoder(&params, &AudioDecoderOptions::default())
            .map_err(|e| format!("decoder creation: {e:?}"))?;
        Ok(Self {
            path: path.to_path_buf(),
            reader,
            decoder,
            codec: symphonia_format_label(params.codec).to_string(),
            rate,
            bits: source_bit_depth(&params),
            source_channels,
            channels: source_channels.min(2),
            skip: 0,
        })
    }

    /// Images du fichier : annoncées par le conteneur, sinon comptées sans rien décoder.
    pub fn total_frames(&mut self) -> Result<u64, String> {
        if let Some(frames) = self.reader.tracks()[0].num_frames {
            return Ok(frames);
        }
        let mut frames = 0;
        while let Some(packet) = self.reader.next_packet().map_err(|e| format!("reading: {e}"))? {
            frames += packet.dur.get();
        }
        Ok(frames)
    }

    /// La prochaine image rendue sera `frame`, exactement.
    pub fn seek(&mut self, frame: u64) -> Result<(), String> {
        let to = SeekTo::Timestamp { ts: Timestamp::new(frame as i64), track_id: self.reader.tracks()[0].id };
        if self.reader.seek(SeekMode::Accurate, to).is_err() {
            *self = Self { skip: frame, ..Self::open(&self.path)? };
        }
        self.decoder.reset();
        Ok(())
    }

    /// Bloc suivant, canaux entrelacés ; `None` à la fin.
    pub fn next(&mut self) -> Result<Option<Vec<f32>>, String> {
        loop {
            let Some(packet) = self.reader.next_packet().map_err(|e| format!("reading: {e}"))? else { return Ok(None) };
            let mut samples = match self.decoder.decode(&packet) {
                Ok(buffer) => convert_audio_buffer_to_interleaved(&buffer, self.source_channels),
                // Paquet abîmé : du silence à sa place, la suite reste à l'heure.
                Err(_) => vec![0.0; packet.dur.get() as usize * self.source_channels],
            };
            cut(&mut samples, self.source_channels, &packet);
            let frames = (samples.len() / self.source_channels) as u64;
            let skipped = self.skip.min(frames);
            self.skip -= skipped;
            samples.drain(..skipped as usize * self.source_channels);
            if samples.is_empty() {
                continue;
            }
            return Ok(Some(if self.source_channels > 2 { fold(&samples, self.source_channels) } else { samples }));
        }
    }
}

/// Part de chaque canal à gauche et à droite, dans l'ordre WAVE, sans écrêter ; comme la 0.6.
fn stereo_shares(channels: usize) -> Vec<(f32, f32)> {
    const SIDE: f32 = std::f32::consts::FRAC_1_SQRT_2;
    const L: (f32, f32) = (1.0, 0.0);
    const R: (f32, f32) = (0.0, 1.0);
    const C: (f32, f32) = (SIDE, SIDE);
    const LFE: (f32, f32) = (0.0, 0.0);
    const LS: (f32, f32) = (SIDE, 0.0);
    const RS: (f32, f32) = (0.0, SIDE);
    const BC: (f32, f32) = (0.5, 0.5);
    let roles: &[(f32, f32)] = match channels {
        3 => &[L, R, C],
        4 => &[L, R, LS, RS],
        5 => &[L, R, C, LS, RS],
        7 => &[L, R, C, LFE, BC, LS, RS],
        8 => &[L, R, C, LFE, LS, RS, LS, RS],
        _ => &[L, R, C, LFE, LS, RS],
    };
    let full: f32 = roles.iter().map(|r| r.0).sum();
    (0..channels).map(|c| roles.get(c).map_or(LFE, |r| (r.0 / full, r.1 / full))).collect()
}

fn fold(samples: &[f32], channels: usize) -> Vec<f32> {
    let shares = stereo_shares(channels);
    samples
        .chunks_exact(channels)
        .flat_map(|image| image.iter().zip(&shares).fold([0.0, 0.0], |[l, r], (s, share)| [l + s * share.0, r + s * share.1]))
        .collect()
}
