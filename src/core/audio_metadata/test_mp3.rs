//! Petits MP3 fabriqués pour les tests : trames muettes et blocs de tags à assembler.

pub fn audio_frames() -> Vec<u8> {
    let mut frame = vec![0u8; 417];
    frame[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
    frame.repeat(10)
}

fn synchsafe(n: usize) -> [u8; 4] {
    [21, 14, 7, 0].map(|shift| (n >> shift) as u8 & 0x7F)
}

/// ID3v2.4, textes en UTF-8.
pub fn id3v2(fields: &[(&str, &str)]) -> Vec<u8> {
    let mut frames = Vec::new();
    for (id, text) in fields {
        frames.extend_from_slice(id.as_bytes());
        frames.extend(synchsafe(text.len() + 1));
        frames.extend([0, 0, 3]);
        frames.extend_from_slice(text.as_bytes());
    }
    let mut tag = b"ID3\x04\0\0".to_vec();
    tag.extend(synchsafe(frames.len()));
    tag.extend(frames);
    tag
}

pub fn id3v1(title: &str, artist: &str, album: &str, year: &str, track: u8, genre: u8) -> Vec<u8> {
    let mut tag = vec![0u8; 128];
    tag[..3].copy_from_slice(b"TAG");
    for (start, text) in [(3, title), (33, artist), (63, album), (93, year)] {
        tag[start..start + text.len()].copy_from_slice(text.as_bytes());
    }
    tag[126] = track;
    tag[127] = genre;
    tag
}

/// APEv2 avec en-tête et pied.
pub fn apev2(items: &[(&str, &str)]) -> Vec<u8> {
    let mut body = Vec::new();
    for (key, value) in items {
        body.extend((value.len() as u32).to_le_bytes());
        body.extend([0; 4]);
        body.extend_from_slice(key.as_bytes());
        body.push(0);
        body.extend_from_slice(value.as_bytes());
    }
    let edge = |flags: u32| {
        let mut edge = b"APETAGEX".to_vec();
        for value in [2000, body.len() as u32 + 32, items.len() as u32, flags] {
            edge.extend(value.to_le_bytes());
        }
        edge.extend([0; 8]);
        edge
    };
    [edge(0xA000_0000), body.clone(), edge(0x8000_0000)].concat()
}
