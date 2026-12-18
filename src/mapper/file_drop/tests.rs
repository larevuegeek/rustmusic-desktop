use std::path::PathBuf;

use crate::mapper::file_drop::file_drop::{dropped_name, quality};
use crate::models::tracks::Tier;
use crate::service::file_drop::drop_preview::DropSound;

#[test]
fn the_screen_names_the_folder_or_the_file() {
    let name = |l: &[&str]| dropped_name(&l.iter().map(PathBuf::from).collect::<Vec<_>>());
    assert_eq!(name(&["/m/Californication"]), "Californication");
    assert_eq!(name(&["/m/Vol. 2"]), "Vol. 2", "un dossier garde ses points");
    assert_eq!(name(&["/m/Album/01 Around.flac"]), "01 Around");
    assert_eq!(name(&["/m/Route 66.xspf"]), "Route 66");
    assert_eq!(name(&["/m/Album/1.flac", "/m/Album/2.flac"]), "Album");
    assert_eq!(name(&[]), "");
}

#[test]
fn the_badge_gives_the_level_then_the_figures() {
    let badge = |format: &str, bits, rate, kbps| quality(&DropSound { format: format.into(), bits, rate, kbps });
    // Le nom du niveau vient des traductions, absentes ici.
    assert!(matches!(badge("FLAC", 24, 96_000, 2800), Some((Tier::Hires, text)) if text.ends_with(" 24/96")));
    assert_eq!(badge("DSF", 1, 2_822_400, 5645).map(|b| b.0), Some(Tier::Dsd));
    assert_eq!(badge("MP3", 16, 44_100, 320).map(|b| b.0), Some(Tier::Lossy));
}
