//! Le WAV servi comparé au fichier d'origine, octet par octet, depuis n'importe quel point.

use super::*;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name)
}

fn from(plan: &WavPlan, offset: u64) -> Vec<u8> {
    let mut all = Vec::new();
    plan.write(offset, |block| {
        all.extend(block);
        true
    })
    .unwrap();
    all
}

#[test]
fn lossless_files_come_out_sample_for_sample() {
    for (name, raw, rate, bits) in [
        ("alac16.m4a", "ref16.raw", 44_100, 16),
        ("alac24.m4a", "ref24.raw", 96_000, 24),
        ("flac16.flac", "ref16.raw", 44_100, 16),
        ("flac24.flac", "ref24.raw", 96_000, 24),
        ("aiff24.aiff", "ref24.raw", 96_000, 24),
    ] {
        let plan = WavPlan::new(&fixture(name), None).unwrap();
        assert_eq!((plan.rate, plan.bits, plan.channels, plan.step), (rate, bits, 2, 1), "{name}");
        assert_eq!((plan.source_rate, plan.source_bits), (rate, Some(bits)), "{name}");
        let wav = from(&plan, 0);
        assert_eq!(wav.len() as u64, plan.size(), "{name}");
        assert!(wav[44..] == std::fs::read(fixture(raw)).unwrap(), "{name}");
        assert_eq!(wav[4..8], (wav.len() as u32 - 8).to_le_bytes());
        assert_eq!(wav[40..44], (wav.len() as u32 - 44).to_le_bytes());
        assert!((plan.seconds() - 0.3).abs() < 1e-9, "{name}");
    }
}

#[test]
fn any_offset_gives_the_same_bytes() {
    let plans = [
        WavPlan::new(&fixture("alac24.m4a"), None).unwrap(),
        WavPlan::new(&fixture("alac_long.m4a"), None).unwrap(),
        // Fréquence réduite : le filtre rend la même chose d'où qu'on parte.
        WavPlan::new(&fixture("alac24.m4a"), Some(48_000)).unwrap(),
    ];
    for plan in &plans {
        let whole = from(plan, 0);
        assert_eq!(whole.len() as u64, plan.size());
        let end = plan.size();
        for at in [1, 10, 43, 44, 45, 47, 50, 1_001, end / 3, end / 2 + 1, end - 700, end - 1, end] {
            assert!(from(plan, at) == whole[at as usize..], "{} depuis {at}", plan.path.display());
        }
    }
}

#[test]
fn a_lossy_file_becomes_sixteen_bits() {
    let plan = WavPlan::new(&fixture("opus.opus"), None).unwrap();
    assert_eq!((plan.rate, plan.bits, plan.source_bits, plan.codec.as_str()), (48_000, 16, None, "Opus"));
    for at in [0, 5_001, plan.size() / 2] {
        assert_eq!(from(&plan, at).len() as u64, plan.size() - at);
    }
}

#[test]
fn the_rate_and_depth_drop_only_when_they_must() {
    let hours = |h: u64, rate: u32| h * 3600 * u64::from(rate);
    // Trois heures en 24/48, une heure en 24/192, deux en 24/96 : rien à réduire.
    assert_eq!(fit(hours(3, 48_000), 48_000, 2, true, None), (1, 3));
    assert_eq!(fit(hours(1, 192_000), 192_000, 2, true, None), (1, 3));
    assert_eq!(fit(hours(2, 96_000), 96_000, 2, true, None), (1, 3));
    // Au-delà de 4 Go.
    assert_eq!(fit(hours(2, 192_000), 192_000, 2, true, None), (2, 3));
    assert_eq!(fit(hours(3, 96_000), 96_000, 2, true, None), (1, 2));
    assert_eq!(fit(hours(3, 192_000), 192_000, 2, true, None), (2, 2));
    assert_eq!(fit(hours(8, 44_100), 44_100, 2, false, None), (2, 2));
    // Limite du lecteur, jamais sous 44,1 kHz.
    assert_eq!(fit(1_000, 192_000, 2, true, Some(96_000)), (2, 3));
    assert_eq!(fit(1_000, 176_400, 2, true, Some(48_000)), (4, 3));
    assert_eq!(fit(1_000, 96_000, 2, true, Some(96_000)), (1, 3));
    assert_eq!(fit(1_000, 48_000, 2, true, Some(44_100)), (1, 3));
}

#[test]
fn a_lower_rate_keeps_what_can_be_heard_and_drops_the_rest() {
    // 1 kHz, et 40 kHz qui n'existe plus à 48 kHz et reviendrait en sifflement à 8 kHz.
    let tone = |hz: f64, rate: f64, n: usize| (std::f64::consts::TAU * hz * n as f64 / rate).sin();
    let data: Vec<u8> = (0..48_000)
        .flat_map(|n| (((tone(1_000., 96_000., n) + tone(40_000., 96_000., n)) * 3_000_000.) as i32).to_le_bytes()[..3].to_vec())
        .collect();
    let path = std::env::temp_dir().join(format!("rustmusic-96-{}.wav", std::process::id()));
    std::fs::write(&path, [&header(96_000, 1, 3, data.len() as u32)[..], &data].concat()).unwrap();
    let plan = WavPlan::new(&path, Some(48_000)).unwrap();
    assert_eq!((plan.rate, plan.bits, plan.source_rate, plan.seconds()), (48_000, 24, 96_000, 0.5));
    let wav = from(&plan, 0);
    for n in 1_000..23_000 {
        let at = 44 + n * 3;
        let heard = f64::from(i32::from_le_bytes([0, wav[at], wav[at + 1], wav[at + 2]]) >> 8) / 3_000_000.;
        assert!((heard - tone(1_000., 48_000., n)).abs() < 0.001, "{n} : {heard}");
    }
    let _ = std::fs::remove_file(path);
}

#[test]
fn surround_is_folded_to_stereo() {
    // Une seconde de 5.1 : le centre seul, puis un canal gauche seul.
    let mut data = Vec::new();
    for n in 0..8_000 {
        let image = if n < 4_000 { [0i16, 0, 16_384, 0, 0, 0] } else { [16_384, 0, 0, 0, 0, 0] };
        data.extend(image.iter().flat_map(|s| s.to_le_bytes()));
    }
    let path = std::env::temp_dir().join(format!("rustmusic-51-{}.wav", std::process::id()));
    std::fs::write(&path, [&header(8_000, 6, 2, data.len() as u32)[..], &data].concat()).unwrap();
    let plan = WavPlan::new(&path, None).unwrap();
    assert_eq!((plan.channels, plan.source_channels, plan.size()), (2, 6, 44 + 8_000 * 4));
    let wav = from(&plan, 0);
    let at = |n: usize| [0, 2].map(|c| i16::from_le_bytes([wav[44 + n * 4 + c], wav[45 + n * 4 + c]]));
    let (center, left) = (at(2_000), at(6_000));
    assert!(center[0] > 3_000 && (center[0] - center[1]).abs() <= 1, "{center:?}");
    assert!(left[0] > center[0] && left[1] == 0, "{left:?}");
    let _ = std::fs::remove_file(path);
}

#[test]
fn a_shorter_file_ends_in_silence_or_stops() {
    let mut plan = WavPlan::new(&fixture("alac16.m4a"), None).unwrap();
    let real = plan.size() as usize;
    plan.frames += 44_100;
    let wav = from(&plan, 0);
    assert_eq!(wav.len() as u64, plan.size());
    assert!(wav[real..].iter().all(|b| *b == 0));
    plan.frames += 3 * 44_100;
    assert!(plan.write(0, |_| true).is_err());
}
