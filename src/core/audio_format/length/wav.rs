//! WAV : tailles laissées à 0 ou à 0xFFFFFFFF par un enregistrement diffusé, fichiers de plus de
//! 4 Go dont la taille ne tient pas dans l'en-tête, et RF64 qui l'écrit ailleurs.

use symphonia::core::io::MediaSource;

use crate::core::audio_format::open::{read_at, Repair};
use crate::core::audio_format::patched_source::Patch;

/// « Inconnue » : la lecture va jusqu'au bout du fichier.
const UNKNOWN: u32 = u32::MAX;
/// Blocs parcourus avant `data`.
const MAX_CHUNKS: usize = 64;

pub fn repair(source: &mut dyn MediaSource, start: u64, len: u64) -> Option<Repair> {
    let mut head = [0; 12];
    read_at(source, start, &mut head).ok()?;
    let rf64 = head.starts_with(b"RF64");
    let riff = le32(&head, 4);
    let (mut bytes_per_second, mut block, mut data64) = (0u32, 1u64, None);
    let mut at = start + 12;
    for _ in 0..MAX_CHUNKS {
        let mut chunk = [0; 8];
        if read_at(source, at, &mut chunk).ok()? < chunk.len() {
            return None;
        }
        let (size, body) = (le32(&chunk, 4), at + 8);
        match &chunk[..4] {
            b"fmt " => {
                let mut fmt = [0; 16];
                read_at(source, body, &mut fmt).ok()?;
                bytes_per_second = le32(&fmt, 8);
                block = u64::from(u16::from_le_bytes([fmt[12], fmt[13]])).max(1);
            }
            b"ds64" => {
                let mut sizes = [0; 16];
                read_at(source, body, &mut sizes).ok()?;
                data64 = Some(u64::from(le32(&sizes, 8)) | u64::from(le32(&sizes, 12)) << 32).filter(|n| *n > 0);
            }
            b"data" => {
                let present = len.saturating_sub(body);
                let unknown = size == 0 || size == UNKNOWN;
                // Taille écrite modulo 4 Go : il manque un nombre rond de fois 4 Go (à un bloc final près).
                let wrapped = present > u64::from(size) && present - u64::from(size) >= 1 << 32 && (present - u64::from(size)) % (1 << 32) < 1 << 20;
                let real = match data64.filter(|_| rf64) {
                    Some(n) => n.min(present),
                    None if unknown => present,
                    None if wrapped => present - (present - u64::from(size)) % (1 << 32),
                    None if riff >= 4 && !rf64 => return None,
                    None => u64::from(size),
                } / block * block;
                if real == 0 || bytes_per_second == 0 {
                    return None;
                }
                let fits = |n: u64| if n < u64::from(UNKNOWN) { n as u32 } else { UNKNOWN };
                let mut patches = vec![Patch { at: start + 4, bytes: fits(len - start - 8).to_le_bytes().to_vec(), insert: false }];
                if rf64 {
                    patches.push(Patch { at: start, bytes: b"RIFF".to_vec(), insert: false });
                }
                patches.push(Patch { at: at + 4, bytes: fits(real).to_le_bytes().to_vec(), insert: false });
                let seconds = (fits(real) == UNKNOWN).then(|| real as f64 / f64::from(bytes_per_second));
                return Some(Repair { patches, seconds, curve: None });
            }
            _ => {}
        }
        at = body + u64::from(size) + u64::from(size & 1);
    }
    None
}

fn le32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}
