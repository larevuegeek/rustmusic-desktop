//! DSD multicanal ramené en DSD stéréo, pour le DoP d'un DAC stéréo.
//!
//! Des bits DSD ne se mélangent pas : la source passe en PCM (décimation par 16),
//! ses canaux sont mélangés en stéréo (ITU-R BS.775, comme le repli PCM), puis un
//! modulateur sigma-delta d'ordre 5 la réencode au même débit DSD. Le DAC reçoit du
//! DSD, mais ce n'est plus le flux d'origine : ce n'est pas du bit-perfect.
//!
//! Se présente comme un `DsdContainerReader` stéréo : le moteur DoP, la recherche et
//! la durée n'y voient qu'une source DSD à deux canaux. Octets rendus en LSB-first,
//! comme les lecteurs DSF et DFF.

use crate::core::audio_decoder::dsd::dsd_container::DsdContainerReader;
use crate::core::audio_decoder::dsd::dsd_converter::DsdToPcmConverter;
use crate::core::audio_decoder::error::DecodeError;
use crate::core::audio_player::audio_utils::adapt_channels;

/// Bits DSD par échantillon PCM intermédiaire (PCM à DSD/16 : 176,4 kHz pour du DSD64).
const FACTOR: usize = 16;
/// Ordre du modulateur.
const ORDER: usize = 5;
/// Gain maximal de la fonction de transfert du bruit : au-delà, un quantificateur
/// 1 bit d'ordre 5 devient instable (règle de Lee).
const NTF_MAX_GAIN: f64 = 1.5;
/// Amplitude maximale admise en entrée : un 0 dB SACD vaut 0,5.
const INPUT_LIMIT: f64 = 0.6;

#[derive(Clone, Copy)]
struct Complex(f64, f64);

impl Complex {
    fn mul(self, o: Complex) -> Complex {
        Complex(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
    fn div(self, o: Complex) -> Complex {
        let d = o.0 * o.0 + o.1 * o.1;
        Complex((self.0 * o.0 + self.1 * o.1) / d, (self.1 * o.0 - self.0 * o.1) / d)
    }
}

/// Dénominateur (unitaire) d'un Butterworth numérique d'ordre `ORDER`, coupure `fc`
/// (fraction de la fréquence d'échantillonnage), par transformation bilinéaire.
fn butterworth_denominator(fc: f64) -> [f64; ORDER + 1] {
    let wa = (std::f64::consts::PI * fc).tan();
    let mut poly = vec![Complex(1.0, 0.0)];
    for k in 0..ORDER {
        let angle = std::f64::consts::PI * (2 * k + ORDER + 1) as f64 / (2 * ORDER) as f64;
        let p = Complex(wa * angle.cos(), wa * angle.sin());
        let z = Complex(1.0 + p.0, p.1).div(Complex(1.0 - p.0, -p.1));
        // Multiplie le polynôme en z⁻¹ par (1 - z·z⁻¹).
        let mut next = vec![Complex(0.0, 0.0); poly.len() + 1];
        for (i, c) in poly.iter().enumerate() {
            next[i].0 += c.0;
            next[i].1 += c.1;
            let m = c.mul(z);
            next[i + 1].0 -= m.0;
            next[i + 1].1 -= m.1;
        }
        poly = next;
    }
    let mut d = [0.0; ORDER + 1];
    for (i, c) in poly.iter().enumerate() {
        d[i] = c.0;
    }
    d
}

/// Fonction de transfert du bruit : zéros au continu, pôles de Butterworth, gain
/// maximal (à Nyquist) réglé à `NTF_MAX_GAIN`. Rend (numérateur, dénominateur).
fn design_ntf() -> ([f64; ORDER + 1], [f64; ORDER + 1]) {
    let mut n = [0.0; ORDER + 1];
    for (k, c) in n.iter_mut().enumerate() {
        let binom = (0..k).fold(1.0, |acc, i| acc * (ORDER - i) as f64 / (i + 1) as f64);
        *c = if k % 2 == 0 { binom } else { -binom };
    }
    let gain_at_nyquist = |d: &[f64; ORDER + 1]| {
        let num: f64 = n.iter().enumerate().map(|(k, c)| if k % 2 == 0 { *c } else { -*c }).sum();
        let den: f64 = d.iter().enumerate().map(|(k, c)| if k % 2 == 0 { *c } else { -*c }).sum();
        (num / den).abs()
    };
    let (mut lo, mut hi) = (1e-5, 0.24);
    for _ in 0..80 {
        let mid = (lo + hi) / 2.0;
        if gain_at_nyquist(&butterworth_denominator(mid)) > NTF_MAX_GAIN {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    (n, butterworth_denominator(lo))
}

/// Modulateur sigma-delta 1 bit, structure à rétroaction d'erreur : y = x + NTF·e.
struct SigmaDelta {
    /// Coefficients de NTF - 1 : numérateur (n - d) et dénominateur d, d'indice 1 à ORDER.
    b: [f64; ORDER],
    a: [f64; ORDER],
    errors: [f64; ORDER],
    filtered: [f64; ORDER],
    seed: u32,
}

impl SigmaDelta {
    fn new(n: &[f64; ORDER + 1], d: &[f64; ORDER + 1], seed: u32) -> Self {
        let mut b = [0.0; ORDER];
        let mut a = [0.0; ORDER];
        for k in 0..ORDER {
            b[k] = n[k + 1] - d[k + 1];
            a[k] = d[k + 1];
        }
        Self { b, a, errors: [0.0; ORDER], filtered: [0.0; ORDER], seed }
    }

    fn reset(&mut self) {
        self.errors = [0.0; ORDER];
        self.filtered = [0.0; ORDER];
    }

    /// Un échantillon d'entrée (pleine échelle ±1) : le bit de sortie.
    fn step(&mut self, x: f64) -> bool {
        let mut w = 0.0;
        for k in 0..ORDER {
            w += self.b[k] * self.errors[k] - self.a[k] * self.filtered[k];
        }
        // Infime bruit de fond : évite les sifflements d'un signal parfaitement constant.
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let dither = ((self.seed >> 8) as f64 / (1u32 << 24) as f64 - 0.5) * 1e-5;
        let u = x + w + dither;
        let bit = u >= 0.0;
        let e = if bit { 1.0 } else { -1.0 } - u;
        // Garde-fou : un modulateur d'ordre 5 emballé ne revient pas seul.
        if !e.is_finite() || e.abs() > 8.0 {
            self.reset();
            return bit;
        }
        self.errors.copy_within(0..ORDER - 1, 1);
        self.errors[0] = e;
        self.filtered.copy_within(0..ORDER - 1, 1);
        self.filtered[0] = w;
        bit
    }
}

/// Canaux envoyés en DoP : tous si le DAC les prend, sinon la stéréo réencodée d'une
/// source multicanale. `None` : le DAC refuse.
pub fn dop_channels(channels: u8, accepts: impl Fn(u16) -> bool) -> Option<u8> {
    if accepts(channels as u16) {
        return Some(channels);
    }
    (channels > 2 && accepts(2)).then_some(2)
}

/// La source telle que le DoP l'envoie : réencodée en stéréo quand `channels` est
/// inférieur à ses canaux.
pub fn dop_source(decoder: Box<dyn DsdContainerReader + Send>, channels: u8) -> Result<Box<dyn DsdContainerReader + Send>, DecodeError> {
    if channels < decoder.channel_count() {
        Ok(Box::new(StereoRemodulator::new(decoder)?))
    } else {
        Ok(decoder)
    }
}

/// Lecteur DSD multicanal rendu en DSD stéréo.
pub struct StereoRemodulator {
    inner: Box<dyn DsdContainerReader + Send>,
    channels: usize,
    converter: DsdToPcmConverter,
    modulators: [SigmaDelta; 2],
    /// Dernier échantillon PCM de chaque canal, pour l'interpolation.
    previous: [f64; 2],
}

impl StereoRemodulator {
    pub fn new(inner: Box<dyn DsdContainerReader + Send>) -> Result<Self, DecodeError> {
        let channels = inner.channel_count() as usize;
        let converter = DsdToPcmConverter::new(inner.sample_rate(), inner.sample_rate() / FACTOR as u32, inner.channel_count())?;
        let (n, d) = design_ntf();
        log::info!(
            "🎚️  DSD {} canaux → stéréo : PCM {} Hz, mélange, modulateur sigma-delta d'ordre {ORDER}",
            channels,
            inner.sample_rate() / FACTOR as u32
        );
        Ok(Self { inner, channels, converter, modulators: [SigmaDelta::new(&n, &d, 1), SigmaDelta::new(&n, &d, 2)], previous: [0.0; 2] })
    }

    /// PCM stéréo entrelacé → octets DSD LSB-first par canal, les deux canaux en parallèle.
    fn modulate(&mut self, stereo: &[f32]) -> Vec<Vec<u8>> {
        let [left, right] = &mut self.modulators;
        let [prev_left, prev_right] = &mut self.previous;
        let (l, r) = rayon::join(|| modulate_channel(left, prev_left, stereo, 0), || modulate_channel(right, prev_right, stereo, 1));
        vec![l, r]
    }
}

/// Un canal de PCM stéréo entrelacé : interpolé linéairement jusqu'au débit DSD, modulé.
fn modulate_channel(modulator: &mut SigmaDelta, prev: &mut f64, stereo: &[f32], ch: usize) -> Vec<u8> {
    let frames = stereo.len() / 2;
    let bytes_per_frame = FACTOR / 8;
    let mut out = Vec::with_capacity(frames * bytes_per_frame);
    for f in 0..frames {
        let target = (stereo[f * 2 + ch] as f64).clamp(-INPUT_LIMIT, INPUT_LIMIT);
        for byte_index in 0..bytes_per_frame {
            let mut byte = 0u8;
            for bit in 0..8 {
                let i = byte_index * 8 + bit + 1;
                let x = *prev + (target - *prev) * i as f64 / FACTOR as f64;
                if modulator.step(x) {
                    byte |= 1 << bit;
                }
            }
            out.push(byte);
        }
        *prev = target;
    }
    out
}

impl DsdContainerReader for StereoRemodulator {
    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn channel_count(&self) -> u8 {
        2
    }

    fn duration_seconds(&self) -> f64 {
        self.inner.duration_seconds()
    }

    fn read_next_blocks(&mut self) -> Result<Option<Vec<Vec<u8>>>, DecodeError> {
        let Some(blocks) = self.inner.read_next_blocks()? else { return Ok(None) };
        let pcm = self.converter.process_blocks(&blocks);
        let frames = pcm.iter().map(Vec::len).min().unwrap_or(0);
        let mut interleaved = vec![0.0f32; frames * self.channels];
        for (ch, samples) in pcm.iter().enumerate() {
            for f in 0..frames {
                interleaved[f * self.channels + ch] = samples[f];
            }
        }
        let mut stereo = vec![0.0f32; frames * 2];
        adapt_channels(&interleaved, self.channels, &mut stereo, 2);
        Ok(Some(self.modulate(&stereo)))
    }

    fn seek_to_seconds(&mut self, seconds: f64) -> Result<f64, DecodeError> {
        let at = self.inner.seek_to_seconds(seconds)?;
        self.converter.reset();
        for m in self.modulators.iter_mut() {
            m.reset();
        }
        self.previous = [0.0; 2];
        Ok(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ones_density(bytes: &[u8]) -> f64 {
        bytes.iter().map(|b| b.count_ones() as f64).sum::<f64>() / (bytes.len() * 8) as f64
    }

    #[test]
    fn ntf_respects_the_stability_limit() {
        let (n, d) = design_ntf();
        assert_eq!(n[0], 1.0);
        assert!((d[0] - 1.0).abs() < 1e-9, "dénominateur unitaire");
        let num: f64 = n.iter().enumerate().map(|(k, c)| if k % 2 == 0 { *c } else { -*c }).sum();
        let den: f64 = d.iter().enumerate().map(|(k, c)| if k % 2 == 0 { *c } else { -*c }).sum();
        assert!(((num / den).abs() - NTF_MAX_GAIN).abs() < 1e-3);
    }

    #[test]
    fn a_constant_level_comes_back_as_its_bit_density() {
        let (n, d) = design_ntf();
        for level in [0.0, 0.25, -0.4, 0.5] {
            let mut m = SigmaDelta::new(&n, &d, 7);
            let bits: Vec<bool> = (0..200_000).map(|_| m.step(level)).collect();
            let mean = bits.iter().map(|b| if *b { 1.0 } else { -1.0 }).sum::<f64>() / bits.len() as f64;
            assert!((mean - level).abs() < 2e-3, "niveau {level} rendu {mean}");
        }
    }

    #[test]
    fn a_loud_sine_stays_stable_and_decodes_back() {
        // Sinus 1 kHz à 0 dB SACD (0,5), modulé en DSD64 puis redécodé par le convertisseur.
        let (n, d) = design_ntf();
        let mut m = SigmaDelta::new(&n, &d, 3);
        let rate = 2_822_400.0;
        let samples = 2_822_400;
        let mut bytes = Vec::with_capacity(samples / 8);
        let mut byte = 0u8;
        for i in 0..samples {
            let x = 0.5 * (2.0 * std::f64::consts::PI * 1000.0 * i as f64 / rate).sin();
            if m.step(x) {
                byte |= 1 << (i % 8);
            }
            if i % 8 == 7 {
                bytes.push(byte);
                byte = 0;
            }
        }
        assert!((ones_density(&bytes) - 0.5).abs() < 0.01);
        let mut conv = DsdToPcmConverter::new(2_822_400, 88_200, 1).unwrap();
        let pcm = conv.process_block(0, &bytes);
        // Bande audible seulement (le DSD repousse son bruit au-delà de 20 kHz) :
        // spectre par DFT sur une fenêtre de Hann, raies de 50 Hz.
        let window: Vec<f64> = pcm[4000..4000 + 88_200 / 50 * 20].iter().map(|v| *v as f64).collect();
        let len = window.len();
        let power = |freq: f64| {
            let (mut re, mut im) = (0.0, 0.0);
            for (k, v) in window.iter().enumerate() {
                let hann = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * k as f64 / len as f64).cos();
                let phase = 2.0 * std::f64::consts::PI * freq * k as f64 / 88_200.0;
                re += v * hann * phase.cos();
                im -= v * hann * phase.sin();
            }
            re * re + im * im
        };
        let signal: f64 = [950.0, 1000.0, 1050.0].iter().map(|f| power(*f)).sum();
        let noise: f64 = (1..=400).map(|i| i as f64 * 50.0).filter(|f| (f - 1000.0).abs() > 150.0).map(power).sum();
        let snr_db = 10.0 * (signal / noise).log10();
        assert!(snr_db > 100.0, "rapport signal/bruit 20 Hz-20 kHz : {snr_db:.1} dB");
        eprintln!("SNR 20 Hz-20 kHz : {snr_db:.1} dB");
    }
}

#[cfg(test)]
mod real_file {
    use super::*;
    use crate::core::audio_decoder::dsd::dsf_decoder::DsfDecoder;

    /// Un vrai SACD multicanal (chemin en variable d'environnement) : le DSD stéréo
    /// réencodé, redécodé, doit retrouver le mélange direct en PCM.
    #[test]
    #[ignore]
    fn remodulated_stereo_matches_the_direct_mix() {
        let path = std::env::var("RUSTMUSIC_DSD_TEST").expect("RUSTMUSIC_DSD_TEST");
        let path = std::path::Path::new(&path);
        let seconds = 6.0;

        // Référence : DSD 5 canaux → PCM 88,2 kHz → mélange stéréo.
        let mut direct = DsfDecoder::open(path).unwrap();
        direct.seek_to_seconds(60.0).unwrap();
        let channels = direct.channel_count() as usize;
        let mut conv = DsdToPcmConverter::new(direct.sample_rate(), 88_200, direct.channel_count()).unwrap();
        let mut reference: Vec<f32> = Vec::new();
        while reference.len() < (88_200.0 * seconds) as usize * 2 {
            let blocks = direct.read_next_blocks().unwrap().unwrap();
            let pcm = conv.process_blocks(&blocks);
            let frames = pcm.iter().map(Vec::len).min().unwrap();
            let mut inter = vec![0.0f32; frames * channels];
            for (ch, s) in pcm.iter().enumerate() {
                for f in 0..frames {
                    inter[f * channels + ch] = s[f];
                }
            }
            let mut stereo = vec![0.0f32; frames * 2];
            adapt_channels(&inter, channels, &mut stereo, 2);
            reference.extend(stereo);
        }

        // Réencodé : DSD stéréo → PCM 88,2 kHz.
        let started = std::time::Instant::now();
        let mut remod = StereoRemodulator::new(Box::new(DsfDecoder::open(path).unwrap())).unwrap();
        remod.seek_to_seconds(60.0).unwrap();
        let mut conv2 = DsdToPcmConverter::new(remod.sample_rate(), 88_200, 2).unwrap();
        let mut out: Vec<f32> = Vec::new();
        let mut dsd_seconds = 0.0;
        while out.len() < reference.len() {
            let blocks = remod.read_next_blocks().unwrap().unwrap();
            dsd_seconds += blocks[0].len() as f64 * 8.0 / remod.sample_rate() as f64;
            let pcm = conv2.process_blocks(&blocks);
            for f in 0..pcm[0].len().min(pcm[1].len()) {
                out.push(pcm[0][f]);
                out.push(pcm[1][f]);
            }
        }
        let elapsed = started.elapsed().as_secs_f64();
        eprintln!("réencodage : {dsd_seconds:.1} s de musique en {elapsed:.2} s");

        // Meilleur alignement (le réencodage ajoute un retard de filtre).
        let n = reference.len().min(out.len()) / 2;
        let mut best = (f64::MAX, 0usize, 0.0);
        for delay in 0..400usize {
            let (mut e, mut s) = (0.0f64, 0.0f64);
            for f in 2000..n - 400 {
                for ch in 0..2 {
                    let want = reference[f * 2 + ch] as f64;
                    let got = out[(f + delay) * 2 + ch] as f64;
                    e += (got - want).powi(2);
                    s += want.powi(2);
                }
            }
            if e < best.0 {
                best = (e, delay, s);
            }
        }
        let snr = 10.0 * (best.2 / best.0).log10();
        eprintln!("écart réencodé / mélange direct : {snr:.1} dB (retard {} échantillons)", best.1);
        assert!(snr > 40.0);
    }
}
