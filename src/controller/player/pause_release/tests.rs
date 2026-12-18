use super::resume_position;

#[test]
fn resumes_at_the_engine_position() {
    assert_eq!(resume_position(61.8, 62.1), 62.1);
}

#[test]
fn a_seek_made_while_paused_wins() {
    assert_eq!(resume_position(180.0, 62.1), 180.0);
    assert_eq!(resume_position(0.0, 62.1), 0.0);
}
