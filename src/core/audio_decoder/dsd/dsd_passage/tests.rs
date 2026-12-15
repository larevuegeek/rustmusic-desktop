use super::DsdPassage;
use crate::core::audio_decoder::dsd::dsd_container::DsdContainerReader;
use crate::core::audio_decoder::error::DecodeError;
use crate::core::cue::passage::Passage;

const RATE: u32 = 2_822_400;
/// Octets par canal et par trame CUE en DSD64.
const FRAME: usize = 4704;
const BLOCK: usize = 4096;
const TOTAL: usize = FRAME * 20 + 1000;

/// Deux canaux dont chaque octet dit sa place, sautant au bloc comme un DSF.
struct Fake {
    block: usize,
}

fn byte(channel: usize, at: usize) -> u8 {
    (at.wrapping_mul(31) >> 3) as u8 ^ (channel as u8 * 0x55)
}

impl DsdContainerReader for Fake {
    fn sample_rate(&self) -> u32 {
        RATE
    }
    fn channel_count(&self) -> u8 {
        2
    }
    fn duration_seconds(&self) -> f64 {
        (TOTAL * 8) as f64 / RATE as f64
    }
    fn read_next_blocks(&mut self) -> Result<Option<Vec<Vec<u8>>>, DecodeError> {
        let from = self.block * BLOCK;
        if from >= TOTAL {
            return Ok(None);
        }
        self.block += 1;
        Ok(Some((0..2).map(|c| (from..from + BLOCK).map(|i| byte(c, i)).collect()).collect()))
    }
    fn seek_to_seconds(&mut self, seconds: f64) -> Result<f64, DecodeError> {
        self.block = (seconds * RATE as f64) as usize / 8 / BLOCK;
        Ok((self.block * BLOCK * 8) as f64 / RATE as f64)
    }
}

fn passage(start: u64, end: Option<u64>) -> DsdPassage {
    DsdPassage::open(Box::new(Fake { block: 0 }), &Passage { start, end, ..Passage::default() }).unwrap()
}

fn read(reader: &mut DsdPassage) -> [Vec<u8>; 2] {
    let mut out = [Vec::new(), Vec::new()];
    while let Some(blocks) = reader.read_next_blocks().unwrap() {
        assert_eq!(blocks[0].len() % 2, 0, "une trame DoP serait coupée en deux");
        for (all, block) in out.iter_mut().zip(blocks) {
            all.extend(block);
        }
    }
    out
}

fn expected(from: usize, to: usize) -> [Vec<u8>; 2] {
    [0, 1].map(|c| (from..to).map(|i| byte(c, i)).collect())
}

#[test]
fn each_track_gets_its_own_bytes() {
    for (start, end) in [(0, Some(3)), (3, Some(4)), (4, Some(17)), (17, None)] {
        let mut reader = passage(start, end);
        let to = end.map_or(TOTAL, |e| e as usize * FRAME);
        let from = start as usize * FRAME;
        assert!((reader.duration_seconds() - ((to - from) * 8) as f64 / RATE as f64).abs() < 1e-9);
        assert!(read(&mut reader) == expected(from, to), "piste {start}-{end:?}");
    }
}

#[test]
fn seeking_counts_from_the_start_of_the_track() {
    let mut reader = passage(5, Some(12));
    read(&mut reader);
    let reached = reader.seek_to_seconds(2.0 / 75.0).unwrap();
    assert!((reached - 2.0 / 75.0).abs() < 1e-5);
    let from = 5 * FRAME + (reached * f64::from(RATE / 8)).round() as usize;
    assert!(read(&mut reader) == expected(from, 12 * FRAME));
    // Au-delà de la fin : plus rien, sans déborder sur la piste suivante.
    reader.seek_to_seconds(60.0).unwrap();
    assert!(read(&mut reader)[0].is_empty());
}

#[test]
fn a_passage_outside_the_file_is_refused() {
    assert!(DsdPassage::open(Box::new(Fake { block: 0 }), &Passage { start: 400, end: None, ..Passage::default() }).is_err());
}
