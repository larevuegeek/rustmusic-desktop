//! Les échantillons d'un fichier pour un lecteur réseau qui ne le lit pas : décodés depuis
//! n'importe quelle image, réduits en stéréo au-delà de deux canaux (ITU-R BS.775).

use std::path::Path;

use karbon_audio::decoder::{open_audio_decoder, AudioDecoder, AudioPlanes, DecoderOptions, SampleFormat};
use karbon_audio::dsp::DownmixedDecoder;
use karbon_audio::metadata::read_metadata;

use crate::core::player_engine::pipeline::{format_label, source_bits};

pub struct PcmSource {
    decoder: Box<dyn AudioDecoder>,
    /// « ALAC », « FLAC »…
    pub codec: String,
    pub rate: u32,
    /// `None` pour un format avec perte.
    pub bits: Option<u32>,
    pub source_channels: usize,
    /// Canaux rendus : deux au plus.
    pub channels: usize,
}

impl PcmSource {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut decoder = open_audio_decoder(path, DecoderOptions::default()).map_err(|e| format!("opening: {e}"))?;
        let source = decoder.spec();
        if source.format == SampleFormat::Dsd {
            return Err("DSD is never converted here".into());
        }
        let codec = read_metadata(path).ok().map(|m| m.properties.codec);
        if source.channels > 2 {
            decoder = Box::new(DownmixedDecoder::new(decoder, 2).map_err(|e| format!("downmix: {e}"))?);
        }
        Ok(Self {
            channels: decoder.spec().channels.into(),
            decoder,
            codec: format_label(codec, source, path),
            rate: source.sample_rate,
            bits: Some(source_bits(codec, source)).filter(|b| *b > 0),
            source_channels: source.channels.into(),
        })
    }

    /// Images du fichier : annoncées par le conteneur, sinon comptées en le lisant.
    pub fn total_frames(&mut self) -> Result<u64, String> {
        if let Some(frames) = self.decoder.total_frames() {
            return Ok(frames);
        }
        let mut frames = 0;
        while let Some(block) = self.decoder.next_block().map_err(|e| format!("reading: {e}"))? {
            frames += block.frames as u64;
        }
        Ok(frames)
    }

    /// La prochaine image rendue sera `frame`, exactement.
    pub fn seek(&mut self, frame: u64) -> Result<(), String> {
        self.decoder.seek(frame).map(|_| ()).map_err(|e| format!("seek: {e}"))
    }

    /// Bloc suivant, canaux entrelacés ; `None` à la fin.
    pub fn next(&mut self) -> Result<Option<Vec<f32>>, String> {
        let channels = self.channels;
        loop {
            let Some(block) = self.decoder.next_block().map_err(|e| format!("reading: {e}"))? else { return Ok(None) };
            if block.frames == 0 {
                continue;
            }
            let mut samples = vec![0.0; block.frames * channels];
            for c in 0..channels {
                let out = samples.iter_mut().skip(c).step_by(channels);
                match block.planes {
                    AudioPlanes::Int(planes) => {
                        let SampleFormat::Int { bits } = block.spec.format else { return Err("unexpected samples".into()) };
                        let scale = 1.0 / (1u64 << (bits - 1)) as f32;
                        out.zip(&planes[c]).for_each(|(to, from)| *to = *from as f32 * scale);
                    }
                    AudioPlanes::Float(planes) => out.zip(&planes[c]).for_each(|(to, from)| *to = *from),
                    AudioPlanes::Dsd(_) => return Err("DSD is never converted here".into()),
                }
            }
            return Ok(Some(samples));
        }
    }
}
