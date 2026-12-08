use super::settings_shortcuts::{binding_text, defaults, ACTIONS};
use karbon_ui::hotkeys::Hotkey;

#[test]
fn every_default_shortcut_parses() {
    for (action, _, _) in ACTIONS {
        for binding in defaults(action) {
            assert!(Hotkey::parse(binding).is_some(), "{action} : {binding}");
        }
    }
}

#[test]
fn binding_text_round_trips() {
    for text in ["Mod+Shift+M", "Mod+Alt+P", "Alt+ArrowRight", "Mod+Alt+Shift+F9", "Space"] {
        let hotkey = Hotkey::parse(text).unwrap();
        assert_eq!(binding_text(hotkey), text);
        assert_eq!(Hotkey::parse(&binding_text(hotkey)), Some(hotkey));
    }
    let meta = Hotkey::parse("Win+Ctrl+F13").unwrap();
    assert_eq!(Hotkey::parse(&binding_text(meta)), Some(meta));
}
