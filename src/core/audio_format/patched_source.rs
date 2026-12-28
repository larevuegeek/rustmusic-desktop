//! Un fichier lu avec quelques octets remplacés ou ajoutés, sans que rien ne soit écrit sur le disque.

use std::io::{Read, Result, Seek, SeekFrom};

use symphonia::core::io::MediaSource;

pub struct Patch {
    pub at: u64,
    pub bytes: Vec<u8>,
    /// Ajoutés avant `at` ; sinon ils remplacent ce qui s'y trouve.
    pub insert: bool,
}

/// Un morceau du fichier présenté : des octets à nous, ou ceux du fichier depuis `from`.
struct Segment {
    start: u64,
    len: u64,
    from: u64,
    bytes: Option<Vec<u8>>,
}

pub struct PatchedSource {
    inner: Box<dyn MediaSource>,
    segments: Vec<Segment>,
    len: u64,
    pos: u64,
    /// Position réelle du fichier, pour ne pas se replacer à chaque lecture.
    inner_pos: Option<u64>,
}

impl PatchedSource {
    /// `inner` a une longueur connue ; les retouches ne se chevauchent pas.
    pub fn new(inner: Box<dyn MediaSource>, mut patches: Vec<Patch>) -> Self {
        let size = inner.byte_len().unwrap_or(0);
        patches.sort_by_key(|p| p.at);
        let (mut segments, mut start, mut from) = (Vec::new(), 0, 0);
        let mut push = |len: u64, from: u64, bytes: Option<Vec<u8>>| {
            if len > 0 {
                segments.push(Segment { start, len, from, bytes });
                start += len;
            }
        };
        for patch in patches {
            let len = patch.bytes.len() as u64;
            push(patch.at.saturating_sub(from), from, None);
            push(len, 0, Some(patch.bytes));
            from = if patch.insert { patch.at } else { patch.at + len };
        }
        push(size.saturating_sub(from), from, None);
        Self { inner, segments, len: start, pos: 0, inner_pos: None }
    }
}

impl Read for PatchedSource {
    fn read(&mut self, out: &mut [u8]) -> Result<usize> {
        let index = self.segments.partition_point(|s| s.start + s.len <= self.pos);
        let Some(segment) = self.segments.get(index) else { return Ok(0) };
        let inside = self.pos - segment.start;
        let n = (segment.len - inside).min(out.len() as u64) as usize;
        let n = match &segment.bytes {
            Some(bytes) => {
                let inside = inside as usize;
                out[..n].copy_from_slice(&bytes[inside..inside + n]);
                n
            }
            None => {
                let at = segment.from + inside;
                if self.inner_pos != Some(at) {
                    self.inner_pos = None;
                    self.inner.seek(SeekFrom::Start(at))?;
                }
                let read = self.inner.read(&mut out[..n]);
                self.inner_pos = read.as_ref().ok().map(|n| at + *n as u64);
                read?
            }
        };
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for PatchedSource {
    fn seek(&mut self, to: SeekFrom) -> Result<u64> {
        let wanted = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::Current(by) => self.pos.checked_add_signed(by),
            SeekFrom::End(by) => self.len.checked_add_signed(by),
        };
        self.pos = wanted.ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
        Ok(self.pos)
    }
}

impl MediaSource for PatchedSource {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn replaced_and_added_bytes_are_seen_in_place() {
        let inner = Box::new(Cursor::new(b"0123456789".to_vec()));
        let patch = |at, bytes: &[u8], insert| Patch { at, bytes: bytes.to_vec(), insert };
        let mut source = PatchedSource::new(inner, vec![patch(7, b"++", true), patch(2, b"ab", false)]);
        assert_eq!(source.byte_len(), Some(12));
        let mut all = String::new();
        source.read_to_string(&mut all).unwrap();
        assert_eq!(all, "01ab456++789");
        source.seek(SeekFrom::Start(8)).unwrap();
        let mut end = String::new();
        source.read_to_string(&mut end).unwrap();
        assert_eq!(end, "+789");
    }
}
