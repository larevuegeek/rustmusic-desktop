use super::*;

/// Sortie choisie dans le système pendant une lecture exclusive (#123).
#[test]
fn a_yielded_output_plays_shared_until_exclusive_is_chosen_again() {
    let Some(exclusive) = AudioBackend::platform_exclusive() else { return };
    set_wasapi_exclusive(true);
    assert!(current_preference() == exclusive);
    set_output_yielded(true);
    assert!(current_preference() == AudioBackend::CpalShared);
    set_wasapi_exclusive(true);
    assert!(current_preference() == exclusive);
    set_wasapi_exclusive(false);
}
