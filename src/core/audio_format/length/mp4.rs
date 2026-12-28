//! MP4 en fragments (DASH, enregistrement diffusé) : l'en-tête n'annonce rien, ou seulement le
//! premier fragment. Le dernier porte son heure de fin.

use symphonia::core::io::MediaSource;

use crate::core::audio_format::length::{be32, be64};
use crate::core::audio_format::open::{read_at, Repair};
use crate::core::audio_format::patched_source::Patch;

/// Boîtes parcourues une à une, au plus.
const MAX_BOXES: usize = 2000;
/// Plus grandes boîtes d'en-tête lues.
const MAX_BOX: u64 = 16 << 20;
/// Fin du fichier où chercher le dernier fragment, en deux essais.
const TAILS: [u64; 2] = [512 * 1024, 4 << 20];

struct Header {
    kind: [u8; 4],
    at: u64,
    body: u64,
    end: u64,
}

fn header(source: &mut dyn MediaSource, at: u64, len: u64) -> Option<Header> {
    let mut head = [0; 16];
    let read = read_at(source, at, &mut head).ok()?;
    if read < 8 {
        return None;
    }
    let kind = [head[4], head[5], head[6], head[7]];
    let (body, end) = match be32(&head, 0)? {
        0 => (at + 8, len),
        1 => (at + 16, at.checked_add(be64(&head[..read], 8)?)?),
        size => (at + 8, at + u64::from(size)),
    };
    (end >= body).then_some(Header { kind, at, body, end })
}

fn content(source: &mut dyn MediaSource, h: &Header) -> Option<Vec<u8>> {
    let size = h.end - h.body;
    if size > MAX_BOX {
        return None;
    }
    let mut out = vec![0; size as usize];
    (read_at(source, h.body, &mut out).ok()? == out.len()).then_some(out)
}

/// L'en-tête annonce des fragments ; seules les tailles de ses boîtes sont lues.
fn fragmented(source: &mut dyn MediaSource, moov: &Header) -> bool {
    let mut at = moov.body;
    while let Some(h) = (at < moov.end).then(|| header(source, at, moov.end)).flatten() {
        if &h.kind == b"mvex" {
            return true;
        }
        if h.end <= at {
            return false;
        }
        at = h.end;
    }
    false
}

/// Les boîtes contenues dans une autre.
fn boxes(mut bytes: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    std::iter::from_fn(move || {
        let size = be32(bytes, 0)? as usize;
        if size < 8 || size > bytes.len() {
            return None;
        }
        let (this, rest) = bytes.split_at(size);
        bytes = rest;
        Some((&this[4..8], &this[8..]))
    })
}

fn child<'a>(bytes: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(bytes).find(|(k, _)| k == kind).map(|(_, body)| body)
}

/// La piste audio d'un fichier en fragments.
struct Audio {
    id: u32,
    timescale: u32,
    /// Durée d'un échantillon quand le fragment ne la redit pas.
    default_duration: u32,
}

fn audio(moov: &[u8]) -> Option<Audio> {
    let extends = child(moov, b"mvex")?;
    boxes(moov).filter(|(kind, _)| kind == b"trak").find_map(|(_, trak)| {
        let media = child(trak, b"mdia")?;
        if child(media, b"hdlr")?.get(8..12)? != b"soun" {
            return None;
        }
        let (track, info) = (child(trak, b"tkhd")?, child(media, b"mdhd")?);
        let after_dates = |body: &[u8]| if body.first() == Some(&1) { 20 } else { 12 };
        let id = be32(track, after_dates(track))?;
        let default_duration = boxes(extends).filter(|(kind, _)| kind == b"trex").find(|(_, body)| be32(body, 4) == Some(id)).and_then(|(_, body)| be32(body, 12));
        Some(Audio { id, timescale: be32(info, after_dates(info)).filter(|t| *t > 0)?, default_duration: default_duration.unwrap_or(0) })
    })
}

/// Début et fin de la piste dans un fragment.
fn span(moof: &[u8], audio: &Audio) -> Option<(u64, u64)> {
    let traf = boxes(moof).filter(|(kind, _)| kind == b"traf").map(|(_, body)| body).find(|t| child(t, b"tfhd").and_then(|h| be32(h, 4)) == Some(audio.id))?;
    let head = child(traf, b"tfhd")?;
    let flags = be32(head, 0)?;
    let at = 8 + if flags & 1 != 0 { 8 } else { 0 } + if flags & 2 != 0 { 4 } else { 0 };
    let default = if flags & 8 != 0 { be32(head, at)? } else { audio.default_duration };
    let time = child(traf, b"tfdt")?;
    let start = if time.first() == Some(&1) { be64(time, 4)? } else { u64::from(be32(time, 4)?) };
    let mut length = 0;
    for (_, run) in boxes(traf).filter(|(kind, _)| kind == b"trun") {
        let (flags, count) = (be32(run, 0)?, be32(run, 4)? as usize);
        let has = |flag: u32| flags & flag != 0;
        if !has(0x100) {
            length += count as u64 * u64::from(default);
            continue;
        }
        let first = 8 + if has(1) { 4 } else { 0 } + if has(4) { 4 } else { 0 };
        let stride = 4 * [0x100, 0x200, 0x400, 0x800].iter().filter(|f| has(**f)).count();
        if first + count * stride > run.len() {
            return None;
        }
        length += (0..count).filter_map(|i| be32(run, first + i * stride)).map(u64::from).sum::<u64>();
    }
    Some((start, start + length))
}

/// Un index qui décrit le fichier jusqu'au bout.
fn covers(body: &[u8], end: u64, len: u64) -> Option<bool> {
    let (first, at) = if body.first() == Some(&1) { (be64(body, 20)?, 28) } else { (u64::from(be32(body, 16)?), 20) };
    let count = usize::from(u16::from_be_bytes(body.get(at + 2..at + 4)?.try_into().ok()?));
    let size: u64 = (0..count).filter_map(|i| be32(body, at + 4 + i * 12)).map(|n| u64::from(n & 0x7FFF_FFFF)).sum();
    Some(end + first + size >= len - len / 50)
}

pub fn repair(source: &mut dyn MediaSource, start: u64, len: u64) -> Option<Repair> {
    let (mut found, mut patches, mut whole) = (None, Vec::new(), false);
    let mut at = start;
    // Tout ce qui précède le premier fragment.
    let first = loop {
        let h = header(source, at, len)?;
        match &h.kind {
            b"moov" => {
                if !fragmented(source, &h) {
                    return None;
                }
                found = Some(audio(&content(source, &h)?)?);
            }
            b"sidx" => {
                whole |= covers(&content(source, &h)?, h.end, len)?;
                patches.push(Patch { at: h.at + 4, bytes: b"free".to_vec(), insert: false });
            }
            b"moof" => break h,
            _ => {}
        }
        if h.end <= at || h.end >= len {
            return None;
        }
        at = h.end;
    };
    let audio = found?;
    if whole {
        return None;
    }
    let begins = span(&content(source, &first)?, &audio)?.0;
    let ends = TAILS.iter().find_map(|size| tail_end(source, *size, len, &audio)).or_else(|| walk_end(source, first.at, len, &audio))?;
    let seconds = ends.checked_sub(begins)? as f64 / f64::from(audio.timescale);
    (seconds > 0.0).then_some(Repair { patches, seconds: Some(seconds), curve: None })
}

/// Fin du dernier fragment trouvé dans les derniers `size` octets.
fn tail_end(source: &mut dyn MediaSource, size: u64, len: u64, audio: &Audio) -> Option<u64> {
    let from = len.saturating_sub(size);
    let mut tail = vec![0; (len - from) as usize];
    let read = read_at(source, from, &mut tail).ok()?;
    tail.truncate(read);
    (4..tail.len().saturating_sub(12)).rev().find_map(|i| {
        if &tail[i..i + 4] != b"moof" || &tail[i + 8..i + 12] != b"mfhd" {
            return None;
        }
        let size = be32(&tail, i - 4)? as usize;
        span(tail.get(i + 4..i - 4 + size)?, audio).map(|(_, end)| end)
    })
}

/// Longs fragments : on suit les boîtes une à une.
fn walk_end(source: &mut dyn MediaSource, mut at: u64, len: u64, audio: &Audio) -> Option<u64> {
    let mut last = None;
    for _ in 0..MAX_BOXES {
        let Some(h) = header(source, at, len) else { return last };
        if &h.kind == b"moof" {
            last = content(source, &h).and_then(|body| span(&body, audio)).map(|(_, end)| end).or(last);
        }
        if h.end <= at || h.end >= len {
            return last;
        }
        at = h.end;
    }
    None
}
