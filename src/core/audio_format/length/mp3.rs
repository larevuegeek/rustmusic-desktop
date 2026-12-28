//! MP3 : l'index de tête (Xing, Info, VBRI) manque, est resté à zéro, ou décrit un autre fichier
//! collé devant celui-ci. Une soixantaine de points lus dans le fichier donnent alors sa durée.

use symphonia::core::io::MediaSource;

use crate::core::audio_format::length::be32;
use crate::core::audio_format::open::{read_at, Curve, Repair};
use crate::core::audio_format::patched_source::Patch;

/// Points lus dans un fichier sans index fiable, et leur taille.
const POINTS: usize = 64;
const POINT: u64 = 16 * 1024;
/// Fichier assez petit pour être lu en entier.
const SMALL: u64 = 4 << 20;
/// Où chercher la première trame.
const HEAD: usize = 64 * 1024;

/// En-tête d'une trame de couche III.
#[derive(Clone, Copy, PartialEq)]
struct Frame {
    /// Version, couche et fréquence : les mêmes d'un bout à l'autre d'un morceau.
    kind: u32,
    size: usize,
    samples: u32,
    rate: u32,
    side: usize,
}

fn frame(bytes: &[u8]) -> Option<Frame> {
    let word = be32(bytes, 0)?;
    let (version, layer) = (word >> 19 & 3, word >> 17 & 3);
    let (bitrate, rate) = ((word >> 12 & 15) as usize, (word >> 10 & 3) as usize);
    if word >> 21 != 0x7FF || version == 1 || layer != 1 || !(1..15).contains(&bitrate) || rate == 3 {
        return None;
    }
    let mpeg1 = version == 3;
    let kbps = if mpeg1 {
        [32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320][bitrate - 1]
    } else {
        [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160][bitrate - 1]
    };
    let rate = [44_100, 48_000, 32_000][rate] >> [2, 0, 1, 0][version as usize];
    let samples = if mpeg1 { 1152 } else { 576 };
    let mono = word >> 6 & 3 == 3;
    let side = match (mpeg1, mono) {
        (true, false) => 32,
        (false, true) => 9,
        _ => 17,
    };
    Some(Frame { kind: word & 0xFFFE_0C00, size: (samples * 125 * kbps / rate + (word >> 9 & 1)) as usize, samples, rate, side })
}

/// Trames à la suite depuis `at` : octets et échantillons, jusqu'au bout ou à la première rupture.
fn chain(bytes: &[u8], mut at: usize, kind: Option<u32>) -> (usize, u64, usize) {
    let (start, mut samples, mut count) = (at, 0, 0);
    while let Some(f) = bytes.get(at..).and_then(frame).filter(|f| kind.is_none_or(|k| k == f.kind) && at + f.size <= bytes.len()) {
        at += f.size;
        samples += u64::from(f.samples);
        count += 1;
    }
    (at - start, samples, count)
}

/// Première suite d'au moins trois trames.
fn first_chain(bytes: &[u8], kind: Option<u32>) -> Option<usize> {
    (0..bytes.len().saturating_sub(4)).find(|&at| {
        let Some(f) = frame(&bytes[at..]) else { return false };
        kind.is_none_or(|k| k == f.kind) && chain(&bytes[at..bytes.len().min(at + 6 * 1024)], 0, Some(f.kind)).2 >= 3
    })
}

/// Ce que l'index annonce : trames et octets.
struct Index {
    frames: Option<u32>,
    bytes: Option<u32>,
}

fn index(bytes: &[u8], f: Frame) -> Option<Index> {
    let tag = 4 + f.side;
    if matches!(bytes.get(tag..tag + 4)?, b"Xing" | b"Info") {
        let flags = be32(bytes, tag + 4)?;
        let frames = (flags & 1 != 0).then(|| be32(bytes, tag + 8)).flatten();
        let at = tag + 8 + if flags & 1 != 0 { 4 } else { 0 };
        return Some(Index { frames, bytes: (flags & 2 != 0).then(|| be32(bytes, at)).flatten() });
    }
    (bytes.get(36..40)? == b"VBRI").then(|| Index { frames: be32(bytes, 50), bytes: be32(bytes, 46) })
}

pub fn repair(source: &mut dyn MediaSource, start: u64, len: u64) -> Option<Repair> {
    let mut head = vec![0; HEAD];
    let read = read_at(source, start, &mut head).ok()?;
    head.truncate(read);
    let first = first_chain(&head, None)?;
    let bytes = &head[first..];
    let f = frame(bytes)?;
    let audio = start + first as u64;
    let end = audio_end(source, len)?;
    let size = end.checked_sub(audio)?;
    let index = index(bytes, f);
    if let Some(Index { frames: Some(1..), bytes: Some(announced) }) = index {
        if u64::from(announced).abs_diff(size) <= size / 20 + POINT {
            return None;
        }
    }
    if index.is_none() && constant(source, audio, size, f)? {
        return None;
    }
    let curve = measure(source, audio, size, f)?;
    let samples = *curve.last()?;
    if let Some(Index { frames: Some(n @ 1..), .. }) = index {
        // Index juste malgré tout (tags en fin de fichier, trames d'un autre outil).
        if (f64::from(n) * f64::from(f.samples) / samples - 1.0).abs() < 0.05 {
            return None;
        }
    }
    let frames = (samples / f64::from(f.samples)).round() as u32;
    if frames == 0 {
        return None;
    }
    let curve = Curve(curve.iter().map(|t| t / samples).collect());
    let patch = match index {
        Some(_) => Patch { at: audio, bytes: info(&bytes[..4], f.size, f, frames), insert: false },
        None => {
            // Trame la plus grande de la même famille, sans somme de contrôle : l'index y tient toujours.
            let word = [bytes[0], bytes[1] | 1, 14 << 4 | bytes[2] & 0x0C, bytes[3]];
            Patch { at: audio, bytes: info(&word, frame(&word)?.size, f, frames), insert: true }
        }
    };
    Some(Repair { patches: vec![patch], seconds: None, curve: Some(curve) })
}

/// Une trame muette qui porte le nombre de trames du morceau.
fn info(word: &[u8], size: usize, f: Frame, frames: u32) -> Vec<u8> {
    let mut out = vec![0; size];
    out[..4].copy_from_slice(word);
    let tag = 4 + f.side;
    if let Some(slot) = out.get_mut(tag..tag + 12) {
        slot[..4].copy_from_slice(b"Info");
        slot[7] = 1;
        slot[8..].copy_from_slice(&frames.to_be_bytes());
    }
    out
}

/// Fin du son : les tags de fin ne comptent pas.
fn audio_end(source: &mut dyn MediaSource, len: u64) -> Option<u64> {
    let mut end = len;
    let mut tag = [0; 32];
    if end > 128 && read_at(source, end - 128, &mut tag).ok()? == 32 && tag.starts_with(b"TAG") {
        end -= 128;
    }
    if end > 32 && read_at(source, end - 32, &mut tag).ok()? == 32 && tag.starts_with(b"APETAGEX") {
        let size = u64::from(u32::from_le_bytes([tag[12], tag[13], tag[14], tag[15]]));
        end = end.checked_sub(size + if tag[23] & 0x80 != 0 { 32 } else { 0 })?;
    }
    Some(end)
}

/// Même débit partout : la durée se déduit déjà de la taille.
fn constant(source: &mut dyn MediaSource, audio: u64, size: u64, f: Frame) -> Option<bool> {
    let mut buffer = vec![0; POINT as usize];
    let mut first = None;
    for i in 0..8 {
        let at = audio + size.saturating_sub(POINT) * i / 7;
        let read = read_at(source, at, &mut buffer).ok()?;
        let Some(from) = first_chain(&buffer[..read], Some(f.kind)) else { return Some(false) };
        let (bytes, samples, _) = chain(&buffer[..read], from, Some(f.kind));
        let density = samples as f64 / bytes as f64;
        if (density / *first.get_or_insert(density) - 1.0).abs() > 0.02 {
            return Some(false);
        }
    }
    Some(true)
}

/// Échantillons cumulés à des points réguliers du fichier ; exact pour un petit fichier.
fn measure(source: &mut dyn MediaSource, audio: u64, size: u64, f: Frame) -> Option<Vec<f64>> {
    if size <= SMALL {
        return walk(source, audio, size, f);
    }
    let step = size as f64 / POINTS as f64;
    let mut buffer = vec![0; POINT as usize];
    let mut total = 0.0;
    let mut curve = vec![0.0];
    for i in 0..POINTS {
        let read = read_at(source, audio + (step * (i as f64 + 0.5)) as u64 - POINT / 2, &mut buffer).ok()?;
        // Point sans trame (image, octets effacés) : il ne compte pas dans la durée.
        if let Some(from) = first_chain(&buffer[..read], Some(f.kind)) {
            let (len, samples, _) = chain(&buffer[..read], from, Some(f.kind));
            total += samples as f64 / len as f64 * step;
        }
        curve.push(total);
    }
    (total > 0.0).then_some(curve)
}

/// Petit fichier : toutes ses trames, une à une.
fn walk(source: &mut dyn MediaSource, audio: u64, size: u64, f: Frame) -> Option<Vec<f64>> {
    let mut bytes = vec![0; size as usize];
    let read = read_at(source, audio, &mut bytes).ok()?;
    bytes.truncate(read);
    let (mut at, mut total) = (0, 0.0);
    let mut curve = vec![0.0];
    while at < bytes.len() {
        match frame(&bytes[at..]).filter(|next| next.kind == f.kind) {
            Some(next) => {
                total += f64::from(next.samples);
                at += next.size;
            }
            None => match first_chain(&bytes[at..], Some(f.kind)) {
                Some(skip) => at += skip,
                None => break,
            },
        }
        while curve.len() <= POINTS && at * POINTS >= bytes.len() * curve.len() {
            curve.push(total);
        }
    }
    curve.resize(POINTS + 1, total);
    (total > 0.0).then_some(curve)
}
