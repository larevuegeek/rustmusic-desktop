use super::in_front;
use karbon_ui::window::WindowState;

#[test]
fn only_a_window_in_front_is_hidden() {
    let front = WindowState { visible: true, focused: true, ..WindowState::default() };
    assert!(in_front(&front));
    assert!(!in_front(&WindowState { visible: false, ..front }));
    assert!(!in_front(&WindowState { minimized: true, ..front }));
    assert!(!in_front(&WindowState { focused: false, ..front }), "derrière une autre : ramenée");
}
