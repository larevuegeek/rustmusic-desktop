//! Ouvre un fichier audio en rétablissant la longueur que son en-tête tait ou annonce de travers :
//! sans elle, un long morceau n'a ni durée ni saut (#132). Quelques lectures bornées, jamais tout.

use std::io::{Read, Seek, SeekFrom};

use symphonia::core::errors::{Error, Result, SeekErrorKind};
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{Attachment, FormatInfo, FormatReader, MediaInfo, SeekMode, SeekTo, SeekedTo, Track};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::{ChapterGroup, Metadata};
use symphonia::core::packet::Packet;
use symphonia::core::units::{Duration, Timestamp};
use symphonia::default::get_probe;

use crate::core::audio_format::length;
use crate::core::audio_format::patched_source::{Patch, PatchedSource};

/// Ce qu'il faut corriger à l'ouverture.
#[derive(Default)]
pub struct Repair {
    pub patches: Vec<Patch>,
    /// Durée que le conteneur ne peut pas porter lui-même.
    pub seconds: Option<f64>,
    /// Débit variable sans index : place réelle des instants dans le fichier.
    pub curve: Option<Curve>,
}

/// Part du temps écoulé à des points régulièrement espacés du fichier (de 0 à 1).
#[derive(Debug, Clone)]
pub struct Curve(pub Vec<f64>);

impl Curve {
    /// Part du temps → part des octets.
    pub fn place(&self, time: f64) -> f64 {
        let last = self.0.len() - 1;
        let i = self.0.partition_point(|t| *t <= time).clamp(1, last);
        let (a, b) = (self.0[i - 1], self.0[i]);
        let inside = if b > a { ((time - a) / (b - a)).clamp(0.0, 1.0) } else { 0.0 };
        (i as f64 - 1.0 + inside) / last as f64
    }

    /// Part des octets → part du temps.
    pub fn time(&self, place: f64) -> f64 {
        let last = self.0.len() - 1;
        let at = place.clamp(0.0, 1.0) * last as f64;
        let i = (at as usize).min(last - 1);
        self.0[i] + (self.0[i + 1] - self.0[i]) * (at - i as f64)
    }
}

/// Un fichier complet. Un téléchargement en cours ou un flux passe par `probe` directement.
pub fn open(mut source: Box<dyn MediaSource>, hint: &Hint) -> Result<Box<dyn FormatReader>> {
    let repair = match source.byte_len().filter(|_| source.is_seekable()) {
        Some(len) => length::repair(&mut *source, len).unwrap_or_default(),
        None => return probe(source, hint),
    };
    source.seek(SeekFrom::Start(0)).map_err(Error::IoError)?;
    if !repair.patches.is_empty() {
        source = Box::new(PatchedSource::new(source, repair.patches));
    }
    let inner = probe(source, hint)?;
    if repair.seconds.is_none() && repair.curve.is_none() {
        return Ok(inner);
    }
    Ok(Box::new(Resized::new(inner, repair.seconds, repair.curve)))
}

pub fn probe(source: Box<dyn MediaSource>, hint: &Hint) -> Result<Box<dyn FormatReader>> {
    let mss = MediaSourceStream::new(source, Default::default());
    get_probe().probe(hint, mss, Default::default(), Default::default())
}

/// Lit autant que possible depuis `at`.
pub fn read_at(source: &mut (impl Read + Seek + ?Sized), at: u64, out: &mut [u8]) -> std::io::Result<usize> {
    source.seek(SeekFrom::Start(at))?;
    let mut done = 0;
    while done < out.len() {
        match source.read(&mut out[done..]) {
            Ok(0) => break,
            Ok(n) => done += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(done)
}

/// Un lecteur dont la durée est connue d'ailleurs.
struct Resized {
    inner: Box<dyn FormatReader>,
    tracks: Vec<Track>,
    curve: Option<Curve>,
    /// Écart entre l'heure vraie et celle du lecteur, depuis le dernier saut.
    shift: i64,
}

impl Resized {
    fn new(inner: Box<dyn FormatReader>, seconds: Option<f64>, curve: Option<Curve>) -> Self {
        let mut tracks = inner.tracks().to_vec();
        for track in &mut tracks {
            let Some(audio) = track.codec_params.as_ref().and_then(|c| c.audio()) else { continue };
            let (Some(seconds), Some(rate)) = (seconds, audio.sample_rate) else { continue };
            track.num_frames = Some((seconds * f64::from(rate)).round() as u64);
            track.duration = match track.time_base {
                Some(tb) => Some(Duration::from((seconds * f64::from(tb.denom.get()) / f64::from(tb.numer.get())).round() as u64)),
                None => track.num_frames.map(Duration::from),
            };
        }
        Self { inner, tracks, curve, shift: 0 }
    }

    fn seek_by_curve(&mut self, track_id: u32, wanted: i64, total: f64) -> Result<SeekedTo> {
        let Some(curve) = &self.curve else { return Err(Error::SeekError(SeekErrorKind::Unseekable)) };
        let place = curve.place(wanted as f64 / total);
        let ts = Timestamp::new((place * total) as i64);
        let reached = self.inner.seek(SeekMode::Coarse, SeekTo::Timestamp { ts, track_id })?.actual_ts.get();
        let actual = (curve.time(reached as f64 / total) * total) as i64;
        // Quelques images d'amorce avant la cible : jamais après elle.
        let actual = actual.min(wanted).max(0);
        self.shift = actual - reached;
        Ok(SeekedTo { track_id, required_ts: Timestamp::new(wanted), actual_ts: Timestamp::new(actual) })
    }
}

impl FormatReader for Resized {
    fn format_info(&self) -> &FormatInfo {
        self.inner.format_info()
    }

    fn media_info(&self) -> &MediaInfo {
        self.inner.media_info()
    }

    fn attachments(&self) -> &[Attachment] {
        self.inner.attachments()
    }

    fn chapters(&self) -> Option<&ChapterGroup> {
        self.inner.chapters()
    }

    fn metadata(&mut self) -> Metadata<'_> {
        self.inner.metadata()
    }

    fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    fn seek(&mut self, mode: SeekMode, to: SeekTo) -> Result<SeekedTo> {
        let SeekTo::Timestamp { ts, track_id } = to else { return self.inner.seek(mode, to) };
        let total = self.tracks.iter().find(|t| t.id == track_id).and_then(|t| t.duration).map(|d| d.get() as i64);
        let wanted = total.map_or(ts.get(), |total| ts.get().min(total - 1)).max(0);
        if let (Some(total), Some(_)) = (total, &self.curve) {
            // Après un saut estimé, le lecteur ne sait plus l'heure exacte : il reste sur la courbe.
            if wanted > 0 && (mode == SeekMode::Coarse || self.shift != 0) {
                return self.seek_by_curve(track_id, wanted, total as f64);
            }
        }
        self.shift = 0;
        self.inner.seek(mode, SeekTo::Timestamp { ts: Timestamp::new(wanted), track_id })
    }

    fn next_packet(&mut self) -> Result<Option<Packet>> {
        let Some(mut packet) = self.inner.next_packet()? else { return Ok(None) };
        if self.curve.is_some() {
            // Longueur estimée : aucun paquet n'est rogné en son nom.
            packet.dur = packet.dur.checked_add(packet.trim_end).unwrap_or(packet.dur);
            packet.trim_end = Duration::ZERO;
            packet.pts = Timestamp::new(packet.pts.get().saturating_add(self.shift));
            packet.dts = packet.pts;
        }
        Ok(Some(packet))
    }

    fn into_inner<'s>(self: Box<Self>) -> MediaSourceStream<'s>
    where
        Self: 's,
    {
        self.inner.into_inner()
    }
}

#[cfg(test)]
mod tests;
