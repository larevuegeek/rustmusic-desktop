//! Un morceau servi en WAV sans l'écrire sur le disque : sa taille est connue d'avance et chaque
//! plage d'octets demandée est décodée à la volée. Ni attente avant le premier son, ni fichier
//! temporaire, ni morceau entier en mémoire.

use std::future::{ready, Ready};
use std::io::{self, SeekFrom};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::task::{ready, Context, Poll};
use std::time::SystemTime;

use tokio::io::{AsyncRead, AsyncSeek, ReadBuf};
use tokio::sync::mpsc;
use tower_http::services::fs::{Backend, File, Metadata};

use super::pcm_source::PcmSource;
use crate::core::audio_player::passage_file::header;

const HEADER: u64 = 44;
/// Les tailles d'un WAV tiennent sur 32 bits.
const MAX_DATA: u64 = u32::MAX as u64 - HEADER;
const CHUNK: usize = 64 * 1024;
/// Blocs décodés d'avance ; au-delà, le décodage attend le lecteur.
const AHEAD: usize = 8;
/// Fin manquante complétée par du silence ; davantage, le fichier est tronqué et l'envoi s'arrête.
const MISSING_SECONDS: u64 = 2;

/// Le WAV à servir, connu avant d'en décoder le premier son.
#[derive(Debug, Clone, PartialEq)]
pub struct WavPlan {
    path: PathBuf,
    /// « ALAC », « Opus »… et ce que porte le fichier.
    pub codec: String,
    pub source_rate: u32,
    pub source_bits: Option<u32>,
    pub source_channels: usize,
    pub rate: u32,
    pub bits: u32,
    pub channels: usize,
    /// Images du WAV, et images du fichier pour chacune (1 : fréquence d'origine).
    frames: u64,
    step: u32,
    modified: Option<SystemTime>,
}

impl WavPlan {
    /// Même fréquence et même profondeur que le fichier (16 bits s'il est avec perte), stéréo au
    /// plus ; réduit seulement au-delà de `max_rate` ou des 4 Go d'un WAV. Bloquant.
    pub fn new(path: &Path, max_rate: Option<u32>) -> Result<Self, String> {
        let mut source = PcmSource::open(path)?;
        let (rate, channels) = (source.rate, source.channels);
        let total = source.total_frames()?;
        let deep = source.bits.is_some_and(|b| b > 16);
        let (step, bytes) = fit(total, rate, channels, deep, max_rate);
        if total == 0 {
            return Err("empty track".into());
        }
        let plan = Self {
            path: path.to_path_buf(),
            codec: source.codec,
            source_rate: rate,
            source_bits: source.bits,
            source_channels: source.source_channels,
            rate: rate / step,
            bits: bytes * 8,
            channels,
            frames: total.div_ceil(step.into()),
            step,
            modified: std::fs::metadata(path).and_then(|m| m.modified()).ok(),
        };
        if step > 1 || source.bits.is_some_and(|b| b > plan.bits) {
            log::warn!(
                "📡 {} : {} Hz {} bits réduit à {} Hz {} bits (limite du lecteur ou des 4 Go d'un WAV)",
                path.display(), rate, source.bits.unwrap_or(16), plan.rate, plan.bits
            );
        }
        Ok(plan)
    }

    fn frame_bytes(&self) -> u64 {
        self.channels as u64 * u64::from(self.bits / 8)
    }

    /// Taille du WAV, en-tête compris.
    pub fn size(&self) -> u64 {
        HEADER + self.frames * self.frame_bytes()
    }

    pub fn seconds(&self) -> f64 {
        self.frames as f64 / f64::from(self.rate)
    }

    fn header(&self) -> [u8; HEADER as usize] {
        header(self.rate, self.channels as u16, (self.bits / 8) as u16, (self.size() - HEADER) as u32)
    }

    /// Les octets du WAV à partir de `offset`, par blocs, jusqu'à la fin ou au refus de `send`
    /// (lecteur parti). Bloquant.
    fn write(&self, offset: u64, mut send: impl FnMut(Vec<u8>) -> bool) -> Result<(), String> {
        if offset < HEADER && !send(self.header()[offset as usize..].to_vec()) {
            return Ok(());
        }
        let frame = self.frame_bytes();
        let at = offset.saturating_sub(HEADER);
        let mut left = (self.size() - HEADER).saturating_sub(at);
        // Une plage peut commencer au milieu d'une image.
        let mut skip = (at % frame) as usize;
        let mut pcm = Resized::open(self, at / frame)?;
        let mut out = Vec::with_capacity(CHUNK * 2);
        while left > 0 {
            match pcm.next()? {
                Some(samples) => self.encode(&samples, &mut out),
                None if left + skip as u64 <= MISSING_SECONDS * u64::from(self.rate) * frame => out.resize(out.len() + left as usize + skip, 0),
                None => return Err(format!("{}: shorter than announced", self.path.display())),
            }
            out.drain(..skip.min(out.len()));
            skip = 0;
            while out.len() as u64 >= left || out.len() >= CHUNK {
                let rest = out.split_off((CHUNK as u64).min(left).min(out.len() as u64) as usize);
                left -= out.len() as u64;
                if !send(std::mem::replace(&mut out, rest)) || left == 0 {
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    /// Exact pour des échantillons venus d'entiers de cette profondeur ou moins.
    fn encode(&self, samples: &[f32], out: &mut Vec<u8>) {
        let (scale, bytes) = if self.bits == 16 { (32_768.0, 2) } else { (8_388_608.0, 3) };
        for s in samples {
            let value = (s * scale).round().clamp(-scale, scale - 1.0) as i32;
            out.extend_from_slice(&value.to_le_bytes()[..bytes]);
        }
    }
}

/// Une image gardée sur combien, et octets par échantillon, pour tenir sous `max_rate` et 4 Go.
fn fit(total: u64, rate: u32, channels: usize, deep: bool, max_rate: Option<u32>) -> (u32, u32) {
    let (mut step, mut bytes) = (1, if deep { 3 } else { 2 });
    while max_rate.is_some_and(|max| rate / step > max) && rate / step > 48_000 {
        step *= 2;
    }
    let size = |step: u32, bytes: u32| total.div_ceil(step.into()) * u64::from(bytes) * channels as u64;
    while size(step, bytes) > MAX_DATA {
        // Le moins audible d'abord : au-delà de 96 kHz, puis la profondeur, puis la fréquence.
        match bytes {
            3 if rate / step <= 96_000 => bytes = 2,
            _ => step *= 2,
        }
    }
    (step, bytes)
}

/// Les échantillons du WAV depuis une image donnée : ceux du fichier, ou une image sur `step`
/// après un filtre passe-bas.
struct Resized {
    source: PcmSource,
    channels: usize,
    step: usize,
    /// Filtre (vide : rien à réduire) et échantillons qu'il attend.
    taps: Vec<f32>,
    window: Vec<f32>,
    ended: bool,
}

impl Resized {
    fn open(plan: &WavPlan, frame: u64) -> Result<Self, String> {
        let mut source = PcmSource::open(&plan.path)?;
        let step = plan.step as usize;
        let taps = if step > 1 { low_pass(step) } else { Vec::new() };
        // Le filtre est centré sur l'image : la moitié de sa longueur avant, l'autre après.
        let half = (taps.len() / 2) as u64;
        let center = frame * step as u64;
        let first = center.saturating_sub(half);
        if first > 0 {
            source.seek(first)?;
        }
        let window = vec![0.0; (half - (center - first)) as usize * plan.channels];
        Ok(Self { source, channels: plan.channels, step, taps, window, ended: false })
    }

    fn next(&mut self) -> Result<Option<Vec<f32>>, String> {
        if self.step == 1 {
            return self.source.next();
        }
        loop {
            let waiting = self.window.len() / self.channels;
            if waiting >= self.taps.len() {
                let count = (waiting - self.taps.len()) / self.step + 1;
                let mut out = vec![0.0; count * self.channels];
                for (n, image) in out.chunks_exact_mut(self.channels).enumerate() {
                    let from = &self.window[n * self.step * self.channels..];
                    for (tap, input) in self.taps.iter().zip(from.chunks_exact(self.channels)) {
                        for (sum, sample) in image.iter_mut().zip(input) {
                            *sum += tap * sample;
                        }
                    }
                }
                self.window.drain(..count * self.step * self.channels);
                return Ok(Some(out));
            }
            if self.ended {
                return Ok(None);
            }
            match self.source.next()? {
                Some(samples) => self.window.extend(samples),
                None => {
                    self.ended = true;
                    self.window.resize(self.window.len() + self.taps.len() / 2 * self.channels, 0.0);
                }
            }
        }
    }
}

/// Passe-bas (sinus cardinal, fenêtre de Blackman) avant de ne garder qu'une image sur `step`.
fn low_pass(step: usize) -> Vec<f32> {
    use std::f64::consts::PI;
    let half = 48 * step as i64;
    let cutoff = 0.471 / step as f64;
    let taps: Vec<f64> = (-half..=half)
        .map(|n| {
            let x = n as f64;
            let ideal = if n == 0 { 2.0 * cutoff } else { (2.0 * PI * cutoff * x).sin() / (PI * x) };
            let turn = PI * (x + half as f64) / half as f64;
            ideal * (0.42 - 0.5 * turn.cos() + 0.08 * (2.0 * turn).cos())
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    taps.into_iter().map(|t| (t / sum) as f32).collect()
}

/// Le WAV présenté à tower-http comme un fichier : plages, `HEAD` et dates traités comme pour un vrai.
impl Backend for WavPlan {
    type File = WavFile;
    type Metadata = Size;
    type OpenFuture = Ready<io::Result<WavFile>>;
    type MetadataFuture = Ready<io::Result<Size>>;

    fn open(&self, _: PathBuf) -> Self::OpenFuture {
        ready(Ok(WavFile { plan: self.clone(), position: 0, blocks: None, block: Vec::new(), read: 0 }))
    }

    fn metadata(&self, _: PathBuf) -> Self::MetadataFuture {
        ready(Ok(Size { bytes: self.size(), modified: self.modified }))
    }
}

pub struct Size {
    bytes: u64,
    modified: Option<SystemTime>,
}

impl Metadata for Size {
    fn is_dir(&self) -> bool {
        false
    }

    fn modified(&self) -> io::Result<SystemTime> {
        self.modified.ok_or_else(|| io::ErrorKind::Unsupported.into())
    }

    fn len(&self) -> u64 {
        self.bytes
    }
}

pub struct WavFile {
    plan: WavPlan,
    position: u64,
    /// Décodage en cours dans son fil ; il s'arrête dès que cette réception disparaît.
    blocks: Option<mpsc::Receiver<io::Result<Vec<u8>>>>,
    block: Vec<u8>,
    read: usize,
}

impl WavFile {
    fn decode(&self) -> mpsc::Receiver<io::Result<Vec<u8>>> {
        let (sender, receiver) = mpsc::channel(AHEAD);
        let (plan, from) = (self.plan.clone(), self.position);
        tokio::task::spawn_blocking(move || {
            if let Err(e) = plan.write(from, |block| sender.blocking_send(Ok(block)).is_ok()) {
                log::warn!("📡 Conversion en WAV interrompue : {e}");
                let _ = sender.blocking_send(Err(io::Error::other(e)));
            }
        });
        receiver
    }
}

impl AsyncRead for WavFile {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        if self.position >= self.plan.size() || buf.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        if self.read == self.block.len() {
            if self.blocks.is_none() {
                self.blocks = Some(self.decode());
            }
            let received = ready!(self.blocks.as_mut().unwrap().poll_recv(cx));
            self.block = received.unwrap_or_else(|| Err(io::ErrorKind::UnexpectedEof.into()))?;
            self.read = 0;
        }
        let count = buf.remaining().min(self.block.len() - self.read);
        buf.put_slice(&self.block[self.read..self.read + count]);
        self.read += count;
        self.position += count as u64;
        Poll::Ready(Ok(()))
    }
}

impl AsyncSeek for WavFile {
    fn start_seek(mut self: Pin<&mut Self>, to: SeekFrom) -> io::Result<()> {
        let position = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::Current(by) => self.position.checked_add_signed(by),
            SeekFrom::End(by) => self.plan.size().checked_add_signed(by),
        };
        self.position = position.ok_or(io::ErrorKind::InvalidInput)?;
        (self.blocks, self.read) = (None, 0);
        self.block.clear();
        Ok(())
    }

    fn poll_complete(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<u64>> {
        Poll::Ready(Ok(self.position))
    }
}

impl File for WavFile {
    type Metadata = Size;
    type MetadataFuture<'a> = Ready<io::Result<Size>>;

    fn metadata(&self) -> Self::MetadataFuture<'_> {
        ready(Ok(Size { bytes: self.plan.size(), modified: self.plan.modified }))
    }
}

#[cfg(test)]
mod tests;
