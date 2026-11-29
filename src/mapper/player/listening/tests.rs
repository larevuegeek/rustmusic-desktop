use super::*;

#[test]
fn a_listen_counts_at_half_capped_at_one_minute_or_at_the_chosen_share() {
    assert_eq!(listen_threshold(80., "auto"), 40.);
    assert_eq!(listen_threshold(600., "auto"), 60.);
    assert_eq!(listen_threshold(200., "75"), 150.);
    assert_eq!(listen_threshold(0., "auto"), 60.);
    assert_eq!(listen_threshold(200., "abc"), 60.);
}

#[test]
fn a_scrobble_needs_thirty_seconds_then_half_or_four_minutes() {
    assert_eq!(scrobble_threshold(20.), None);
    assert_eq!(scrobble_threshold(180.), Some(90.));
    assert_eq!(scrobble_threshold(1200.), Some(240.));
}

#[test]
fn playback_resumes_neither_at_the_very_start_nor_at_the_very_end() {
    assert_eq!(resume_point(3., Some(200.)), None);
    assert_eq!(resume_point(90., Some(200.)), Some(90.));
    assert_eq!(resume_point(197., Some(200.)), None);
    assert_eq!(resume_point(90., None), Some(90.));
}
