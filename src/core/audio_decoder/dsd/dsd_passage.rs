//! Une piste d'une feuille CUE dans un fichier DSD : le même lecteur, borné au passage.

use crate::core::audio_decoder::dsd::dsd_container::DsdContainerReader;
use crate::core::audio_decoder::error::DecodeError;
use crate::core::cue::passage::{position, Passage};

pub struct DsdPassage {
    inner: Box<dyn DsdContainerReader + Send>,
    /// Bornes et prochain octet à rendre, par canal, depuis le début du fichier.
    start: u64,
    end: u64,
    next: u64,
    /// Octets déjà lus par `inner`.
    read: u64,
}

impl DsdPassage {
    pub fn open(inner: Box<dyn DsdContainerReader + Send>, passage: &Passage) -> Result<Self, DecodeError> {
        let bytes_per_second = u64::from(inner.sample_rate() / 8);
        // Nombre pair d'octets : une trame DoP en porte deux par canal.
        let even = |frames: u64| position(frames, bytes_per_second) & !1;
        let total = (inner.duration_seconds() * bytes_per_second as f64).round() as u64;
        let start = even(passage.start);
        let end = passage.end.map_or(total, even).min(total);
        if end <= start {
            return Err(DecodeError::InvalidFormat("CUE: passage outside the file".into()));
        }
        let mut reader = Self { inner, start, end, next: start, read: 0 };
        reader.go_to(start)?;
        Ok(reader)
    }

    fn bytes_per_second(&self) -> f64 {
        f64::from(self.inner.sample_rate() / 8)
    }

    fn go_to(&mut self, byte: u64) -> Result<(), DecodeError> {
        // Un demi-octet de marge : l'arrondi des secondes ne retombe pas sur l'octet d'avant.
        let reached = self.inner.seek_to_seconds((byte as f64 + 0.5) / self.bytes_per_second())?;
        self.read = (reached * self.bytes_per_second()).round() as u64;
        self.next = byte;
        Ok(())
    }
}

impl DsdContainerReader for DsdPassage {
    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn channel_count(&self) -> u8 {
        self.inner.channel_count()
    }

    fn duration_seconds(&self) -> f64 {
        (self.end - self.start) as f64 / self.bytes_per_second()
    }

    fn read_next_blocks(&mut self) -> Result<Option<Vec<Vec<u8>>>, DecodeError> {
        while self.next < self.end {
            let Some(mut blocks) = self.inner.read_next_blocks()? else { return Ok(None) };
            let len = blocks.first().map_or(0, Vec::len) as u64;
            let from = self.next.saturating_sub(self.read).min(len) as usize;
            let to = (self.end - self.read).min(len) as usize;
            self.read += len;
            if from >= to {
                continue;
            }
            for block in &mut blocks {
                block.truncate(to);
                block.drain(..from);
            }
            self.next += (to - from) as u64;
            return Ok(Some(blocks));
        }
        Ok(None)
    }

    fn seek_to_seconds(&mut self, seconds: f64) -> Result<f64, DecodeError> {
        let length = self.end - self.start;
        let offset = ((seconds.max(0.0) * self.bytes_per_second()) as u64).min(length) & !1;
        self.go_to(self.start + offset)?;
        Ok(offset as f64 / self.bytes_per_second())
    }
}

#[cfg(test)]
mod tests;
