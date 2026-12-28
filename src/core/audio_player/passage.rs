//! Lit une piste d'une feuille CUE comme si elle était seule dans son fichier : position zéro au
//! début du passage, fin de média à sa fin, durée du passage. Les bornes tombent à l'échantillon près.
//!
//! Vers l'extérieur, tout est compté en échantillons par canal, quelle que soit l'unité du conteneur.

use std::num::NonZero;

use symphonia::core::codecs::audio::well_known::CODEC_ID_OPUS;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::errors::{Error, Result, SeekErrorKind};
use symphonia::core::formats::{FormatInfo, FormatReader, MediaInfo, SeekMode, SeekTo, SeekedTo, Track};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::Metadata;
use symphonia::core::packet::Packet;
use symphonia::core::units::{Duration, TimeBase, Timestamp};

use crate::core::audio_player::pipeline_info::is_lossless_integer;
use crate::core::cue::passage::{position, Passage};

pub struct PassageReader {
    inner: Box<dyn FormatReader>,
    /// La piste audio du fichier, présentée avec la durée du passage.
    tracks: Vec<Track>,
    rate: u32,
    /// Unité de temps du conteneur.
    time_base: TimeBase,
    /// Bornes du passage, en échantillons depuis le début du fichier.
    start: i64,
    end: i64,
    /// Ce qui précède est décodé sans être entendu (amorce du codec, saut précis).
    from: i64,
    /// Amorce relue par les codecs avec perte pour repartir juste au milieu du fichier ; les autres
    /// décodent chaque paquet seul.
    preroll: i64,
}

impl PassageReader {
    pub fn open(inner: Box<dyn FormatReader>, passage: &Passage) -> Result<Self> {
        let mut track = inner
            .tracks()
            .iter()
            .find(|t| t.codec_params.as_ref().and_then(|c| c.audio()).is_some_and(|a| a.sample_rate.is_some()))
            .cloned()
            .ok_or(Error::Unsupported("no audio track"))?;
        let params = track.codec_params.as_ref().and_then(|c| c.audio()).ok_or(Error::Unsupported("no audio track"))?;
        let rate = params.sample_rate.and_then(NonZero::new).ok_or(Error::Unsupported("no sample rate"))?;
        let samples = TimeBase::new(NonZero::<u32>::MIN, rate);
        let time_base = track.time_base.unwrap_or(samples);
        let preroll = if is_lossless_integer(params.codec) { 0 } else { i64::from(rate.get() / 4) };

        let whole = track.duration.map(|d| convert(d.get() as i64, time_base, rate.get())).or(track.num_frames.map(|n| n as i64));
        let start = position(passage.start, rate.get().into()) as i64;
        let end = passage.end.map(|e| position(e, rate.get().into()) as i64);
        // Feuille plus longue que le fichier : le fichier décide.
        let known_end = match (end, whole) {
            (Some(e), Some(w)) => Some(e.min(w)),
            (e, w) => e.or(w),
        };
        if known_end.is_some_and(|e| e <= start) {
            return Err(Error::SeekError(SeekErrorKind::OutOfRange));
        }
        let length = known_end.map(|e| (e - start) as u64);
        forget_opus_preskip(&mut track);
        track.time_base = Some(samples);
        track.num_frames = length;
        track.duration = length.map(Duration::from);
        track.start_ts = Timestamp::ZERO;
        track.delay = None;
        track.padding = None;

        let mut reader = Self {
            inner,
            tracks: vec![track],
            rate: rate.get(),
            time_base,
            start,
            end: end.unwrap_or(i64::MAX),
            from: start,
            preroll,
        };
        if start > 0 {
            reader.go_to(start)?;
        }
        Ok(reader)
    }

    fn samples(&self, ticks: i64) -> i64 {
        convert(ticks, self.time_base, self.rate)
    }

    fn go_to(&mut self, sample: i64) -> Result<()> {
        let wanted = (sample - self.preroll).max(0) as i128;
        let ticks = wanted * i128::from(self.time_base.denom.get()) / (i128::from(self.time_base.numer.get()) * i128::from(self.rate));
        let to = SeekTo::Timestamp { ts: Timestamp::new(ticks as i64), track_id: self.tracks[0].id };
        self.inner.seek(SeekMode::Accurate, to)?;
        self.from = sample;
        Ok(())
    }
}

/// L'amorce d'un Opus est déjà ôtée par les bornes des paquets ; le décodeur l'ôterait une
/// seconde fois au premier paquet, et la première piste perdrait 6,5 ms.
fn forget_opus_preskip(track: &mut Track) {
    let Some(CodecParameters::Audio(params)) = track.codec_params.as_mut() else { return };
    if params.codec != CODEC_ID_OPUS {
        return;
    }
    if let Some(preskip) = params.extra_data.as_mut().and_then(|head| head.get_mut(10..12)) {
        preskip.fill(0);
    }
}

/// `ticks` du conteneur → échantillons, au plus proche ; exact quand l'unité est l'échantillon.
pub(super) fn convert(ticks: i64, time_base: TimeBase, rate: u32) -> i64 {
    let (numer, denom) = (i128::from(time_base.numer.get()) * i128::from(rate), i128::from(time_base.denom.get()));
    (i128::from(ticks) * numer + denom / 2).div_euclid(denom) as i64
}

impl FormatReader for PassageReader {
    fn format_info(&self) -> &FormatInfo {
        self.inner.format_info()
    }

    fn media_info(&self) -> &MediaInfo {
        self.inner.media_info()
    }

    fn metadata(&mut self) -> Metadata<'_> {
        self.inner.metadata()
    }

    fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    fn seek(&mut self, _mode: SeekMode, to: SeekTo) -> Result<SeekedTo> {
        let ts = match to {
            SeekTo::Timestamp { ts, .. } => ts.get(),
            SeekTo::Time { time, .. } => (time.as_secs_f64() * f64::from(self.rate)) as i64,
        }
        .max(0);
        let sample = self.start.saturating_add(ts);
        if sample > self.end {
            return Err(Error::SeekError(SeekErrorKind::OutOfRange));
        }
        self.go_to(sample)?;
        // Le découpage des paquets rend le saut exact.
        Ok(SeekedTo { track_id: self.tracks[0].id, required_ts: Timestamp::new(ts), actual_ts: Timestamp::new(ts) })
    }

    fn next_packet(&mut self) -> Result<Option<Packet>> {
        loop {
            let Some(mut packet) = self.inner.next_packet()? else { return Ok(None) };
            if packet.track_id != self.tracks[0].id {
                continue;
            }
            // Le bloc décodé commence à `pts` ; ce qui s'entend, après son amorce.
            let heard = packet.pts.get().saturating_add(packet.trim_start.get() as i64);
            let first = self.samples(heard);
            let last = self.samples(heard.saturating_add(packet.dur.get() as i64));
            let block_start = self.samples(packet.pts.get());
            let block_end = self.samples(heard.saturating_add((packet.dur.get() + packet.trim_end.get()) as i64));
            if first >= self.end {
                return Ok(None);
            }
            let keep_from = self.from.clamp(first, last);
            let keep_to = self.end.clamp(keep_from, last);
            packet.trim_start = Duration::from((keep_from - block_start).max(0) as u64);
            packet.trim_end = Duration::from((block_end - keep_to).max(0) as u64);
            packet.dur = Duration::from((keep_to - keep_from) as u64);
            packet.pts = Timestamp::new(keep_from.max(self.from) - self.start);
            packet.dts = packet.pts;
            return Ok(Some(packet));
        }
    }

    fn into_inner<'s>(self: Box<Self>) -> MediaSourceStream<'s>
    where
        Self: 's,
    {
        self.inner.into_inner()
    }
}

/// Coupe un bloc décodé aux bornes de son paquet : FLAC, ALAC, PCM et AAC ignorent ces bornes,
/// MP3, Vorbis et Opus les appliquent déjà (bloc alors à la bonne taille, laissé tel quel).
pub fn cut(samples: &mut Vec<f32>, channels: usize, packet: &Packet) {
    if packet.trim_start.is_zero() && packet.trim_end.is_zero() {
        return;
    }
    let frames = samples.len() / channels.max(1);
    let wanted = packet.dur.get() as usize;
    if frames <= wanted {
        return;
    }
    let skip = (packet.trim_start.get() as usize).min(frames);
    samples.drain(..skip * channels);
    samples.truncate(wanted * channels);
}

#[cfg(test)]
mod tests;
