use super::*;
use crate::app::AppHandle;
use crate::commands::audio::device_command::AudioDeviceInfo;
use crate::models::player::{LyricLine, LyricWord, LyricsOffsetMsg};

#[test]
fn the_offset_is_kept_per_output_and_forgotten_at_zero() {
    let saved = with_offset("", "Casque", 250);
    let saved = with_offset(&saved, "net:tv", -100);
    assert_eq!((offset_of(&saved, "Casque"), offset_of(&saved, "net:tv"), offset_of(&saved, "Autre")), (250, -100, 0));
    assert_eq!(with_offset(&with_offset(&saved, "Casque", 0), "net:tv", 0), "{}");
    assert_eq!(offset_of("n'importe quoi", "Casque"), 0);
}

#[test]
fn the_offset_moves_by_steps_and_stays_in_range() {
    assert_eq!([rounded(24.), rounded(26.), rounded(-130.), rounded(9_999.), rounded(-9_999.)], [0, 50, -150, 2_000, -2_000]);
}

#[test]
fn a_positive_offset_shows_the_lyrics_later() {
    assert_eq!(shown_ms(5_000., 0, None), 5_000.);
    assert_eq!(shown_ms(5_000., 300, None), 4_700.);
    assert_eq!(shown_ms(5_000., -300, None), 5_300.);
}

#[test]
fn a_clicked_line_lights_up_at_once_and_is_heard_from_its_start() {
    // Son en retard : on va à la ligne, elle reste allumée sans attendre.
    assert_eq!(seek_target(8_000., 300), 8_000.);
    assert_eq!(shown_ms(8_000., 300, Some(8_000.)), 8_000.);
    assert_eq!(shown_ms(9_000., 300, Some(8_000.)), 8_700.);
    // Paroles avancées : la ligne se chante avant son instant.
    assert_eq!(seek_target(8_000., -300), 7_700.);
    assert_eq!(shown_ms(7_700., -300, Some(8_000.)), 8_000.);
    assert_eq!(seek_target(100., -300), 0.);
    // Reculer avant la ligne la libère.
    assert_eq!(shown_ms(2_000., 300, Some(8_000.)), 1_700.);
}

fn device(name: &str, is_default: bool, is_selected: bool) -> AudioDeviceInfo {
    AudioDeviceInfo {
        name: name.into(),
        display_name: name.into(),
        manufacturer: None,
        driver: None,
        is_default,
        sample_rates: vec![48_000],
        sample_formats: Vec::new(),
        max_channels: 2,
        min_buffer_frames: None,
        max_buffer_frames: None,
        is_hires: false,
        probe_id: None,
        bus: None,
        dop_rates: Vec::new(),
        is_selected,
    }
}

/// Ligne active, mot à mot et clic passent tous par le même instant.
#[test]
fn the_active_line_follows_the_offset_of_the_playing_output() {
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let _guard = runtime.enter();
    let (handle, events) = AppHandle::new();
    let mut app = MusicApp::new(handle, events);
    let line = |at: f64| LyricLine {
        at,
        text: "la".into(),
        words: vec![LyricWord { at, end: at + 500., text: "la".into() }],
        ..Default::default()
    };
    app.views.lyrics.lines = vec![line(1_000.), line(2_000.)];
    app.views.lyrics.words = app.views.lyrics.lines.clone();
    app.data.devices = vec![device("Casque", true, false), device("Télé", false, false)];
    app.data.player.duration = 60.;
    app.data.player.position = 2.1;
    assert_eq!(app.lyrics_active(), Some(1));

    app.lyrics_offset_update(LyricsOffsetMsg::Set(300.));
    assert_eq!((app.lyrics_offset(), app.lyrics_active()), (300, Some(0)));
    assert!((app.lyrics_ms() - 1_800.).abs() < 1e-6);

    // Une autre sortie garde le sien.
    app.data.devices[1].is_selected = true;
    assert_eq!((app.lyrics_offset(), app.lyrics_active()), (0, Some(1)));
    app.data.devices[1].is_selected = false;

    app.lyrics_seek(1_000.);
    assert_eq!((app.data.player.position, app.lyrics_active()), (1., Some(0)));
    app.lyrics_seek(2_000.);
    assert_eq!(app.lyrics_active(), Some(1), "ligne cliquée allumée tout de suite");
    // Un autre déplacement oublie la ligne cliquée.
    app.seek(2.);
    assert_eq!(app.lyrics_active(), Some(0));
}
