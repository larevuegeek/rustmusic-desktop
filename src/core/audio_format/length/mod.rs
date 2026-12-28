//! La vraie longueur d'un fichier dont l'en-tête l'omet ou se trompe.

pub mod flac;
pub mod mp3;
pub mod mp4;
pub mod wav;

use symphonia::core::io::MediaSource;

use crate::core::audio_format::open::{read_at, Repair};

/// `None` : l'en-tête suffit, ou rien de mieux n'a été trouvé.
pub fn repair(source: &mut dyn MediaSource, len: u64) -> Option<Repair> {
    let start = after_id3(source, len)?;
    let mut magic = [0; 12];
    if read_at(source, start, &mut magic).ok()? < magic.len() {
        return None;
    }
    match &magic {
        [b'f', b'L', b'a', b'C', ..] => flac::repair(source, start, len),
        [b'R', b'I', b'F', b'F', .., b'W', b'A', b'V', b'E'] | [b'R', b'F', b'6', b'4', .., b'W', b'A', b'V', b'E'] => {
            wav::repair(source, start, len)
        }
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => mp4::repair(source, start, len),
        [b'O', b'g', b'g', b'S', ..] | [b'F', b'O', b'R', b'M', ..] => None,
        _ => mp3::repair(source, start, len),
    }
}

/// Fin des tags ID3v2 placés en tête.
fn after_id3(source: &mut dyn MediaSource, len: u64) -> Option<u64> {
    let mut at = 0;
    let mut head = [0; 10];
    while read_at(source, at, &mut head).ok()? == head.len() && head.starts_with(b"ID3") {
        let size = head[6..].iter().fold(0u64, |n, b| (n << 7) | u64::from(b & 0x7f));
        at += 10 + size + if head[5] & 0x10 != 0 { 10 } else { 0 };
        if at >= len {
            return None;
        }
    }
    Some(at)
}

pub fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

pub fn be64(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}
