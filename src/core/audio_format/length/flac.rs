//! FLAC : nombre d'échantillons resté à 0 (encodage diffusé) ou impossible (fichiers mis bout à
//! bout) ; la dernière trame porte le sien.

use symphonia::core::io::MediaSource;

use crate::core::audio_format::open::{read_at, Repair};
use crate::core::audio_format::patched_source::Patch;

/// Fin du fichier où chercher la dernière trame.
const TAIL: u64 = 256 * 1024;
/// Blocs de métadonnées parcourus.
const MAX_BLOCKS: usize = 128;

pub fn repair(source: &mut dyn MediaSource, start: u64, len: u64) -> Option<Repair> {
    let mut head = [0; 42];
    if read_at(source, start, &mut head).ok()? < head.len() || head[4] & 0x7f != 0 {
        return None;
    }
    let info = &head[8..42];
    let packed = u64::from_be_bytes(info[10..18].try_into().ok()?);
    let (rate, channels, bits) = ((packed >> 44) as u32, (packed >> 41 & 7) + 1, (packed >> 36 & 31) + 1);
    let total = packed & 0xF_FFFF_FFFF;
    if total > 0 {
        // Plus gros que le même son sans compression : le total ne vaut que pour le début.
        let audio = len.saturating_sub(audio_start(source, start)?);
        let raw = total * channels * bits.div_ceil(8);
        if audio <= raw + raw / 20 + 64 * 1024 {
            return None;
        }
    }
    let real = last_sample(source, start + 42, len, rate, u64::from(u16::from_be_bytes([info[2], info[3]])))?;
    if real <= total || real > 0xF_FFFF_FFFF {
        return None;
    }
    let bytes = (packed & !0xF_FFFF_FFFF | real).to_be_bytes().to_vec();
    Some(Repair { patches: vec![Patch { at: start + 18, bytes, insert: false }], ..Repair::default() })
}

fn audio_start(source: &mut dyn MediaSource, start: u64) -> Option<u64> {
    let mut at = start + 4;
    for _ in 0..MAX_BLOCKS {
        let mut block = [0; 4];
        if read_at(source, at, &mut block).ok()? < block.len() {
            return None;
        }
        at += 4 + (u64::from(block[1]) << 16 | u64::from(block[2]) << 8 | u64::from(block[3]));
        if block[0] & 0x80 != 0 {
            return Some(at);
        }
    }
    None
}

/// Une trame : son premier échantillon et sa taille.
struct Frame {
    at: usize,
    first: u64,
    len: u64,
}

fn last_sample(source: &mut dyn MediaSource, from: u64, len: u64, rate: u32, block: u64) -> Option<u64> {
    let tail_at = len.saturating_sub(TAIL).max(from);
    let mut tail = vec![0; len.saturating_sub(tail_at) as usize];
    let read = read_at(source, tail_at, &mut tail).ok()?;
    tail.truncate(read);
    let frames: Vec<Frame> = (0..tail.len()).filter_map(|at| frame(&tail, at, rate, block)).collect();
    // Vraie trame : elle prolonge une précédente, ou sa somme de contrôle tombe juste en fin de fichier.
    frames.iter().rev().find(|f| {
        frames.iter().any(|p| p.at < f.at && p.first + p.len == f.first) || crc16(&tail[f.at..]) == 0
    }).map(|f| f.first + f.len)
}

fn frame(tail: &[u8], at: usize, rate: u32, block: u64) -> Option<Frame> {
    let head = tail.get(at..(at + 16).min(tail.len()))?;
    if head.len() < 6 || head[0] != 0xFF || head[1] & 0xFE != 0xF8 {
        return None;
    }
    let by_sample = head[1] & 1 == 1;
    let (size_code, rate_code) = (head[2] >> 4, head[2] & 15);
    if size_code == 0 || rate_code == 15 || head[3] >> 4 > 10 || head[3] & 1 != 0 {
        return None;
    }
    // Numéro codé comme de l'UTF-8 allongé.
    let (extra, first) = match head[4].leading_ones() {
        0 => (0, u64::from(head[4])),
        n @ 2..=7 => (n as usize - 1, u64::from(head[4]) & ((1 << (7 - n)) - 1)),
        _ => return None,
    };
    let mut number = first;
    let mut next = 5;
    for _ in 0..extra {
        let byte = *head.get(next)?;
        if byte & 0xC0 != 0x80 {
            return None;
        }
        number = number << 6 | u64::from(byte & 0x3F);
        next += 1;
    }
    let mut field = |bytes: usize| -> Option<u64> {
        let value = head.get(next..next + bytes)?.iter().fold(0, |n, b| n << 8 | u64::from(*b));
        next += bytes;
        Some(value)
    };
    let len = match size_code {
        1 => 192,
        2..=5 => 576 << (size_code - 2),
        6 => field(1)? + 1,
        7 => field(2)? + 1,
        _ => 256 << (size_code - 8),
    };
    let real_rate = match rate_code {
        12 => field(1)? * 1000,
        13 => field(2)?,
        14 => field(2)? * 10,
        code => [0, 88_200, 176_400, 192_000, 8_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 96_000][code as usize],
    };
    if real_rate != 0 && real_rate != u64::from(rate) || crc8(head.get(..next)?) != *head.get(next)? {
        return None;
    }
    Some(Frame { at, first: if by_sample { number } else { number * block }, len })
}

pub fn crc8(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |crc, b| (0..8).fold(crc ^ b, |c, _| if c & 0x80 != 0 { c << 1 ^ 0x07 } else { c << 1 }))
}

pub fn crc16(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0, |crc, b| (0..8).fold(crc ^ u16::from(*b) << 8, |c, _| if c & 0x8000 != 0 { c << 1 ^ 0x8005 } else { c << 1 }))
}
