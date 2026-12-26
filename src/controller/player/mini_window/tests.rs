use karbon_ui::platform::headless::HeadlessApp;
use karbon_ui::window::{TopmostSupport, WindowAction, WindowChange, WindowCommand};

use crate::app::music_app::MusicApp;
use crate::controller::shared::section_windows::tests::{open, run};
use crate::models::albums::ViewMode;
use crate::models::app::Route;
use crate::models::player::MiniMsg;

fn mini(topmost: TopmostSupport) -> HeadlessApp<MusicApp> {
    let mut app = open(ViewMode::Grid, Route::Home, |m| m.views.mini.topmost = Some(topmost));
    app.update_app(|m| {
        m.mini_update(MiniMsg::Toggle);
        m.window_commands.clear();
    })
    .unwrap();
    app
}

/// L'épingle et celle du menu de fenêtre : clé, ou texte si un autre test a posé les traductions.
const PINS: [(&str, [&str; 3]); 2] = [
    ("pin", ["mini.pin", "Always on top", "Toujours au-dessus"]),
    ("pin_menu", ["mini.pin_menu", "Always on top (window menu)", "Toujours au-dessus (menu de la fenêtre)"]),
];

/// Les épingles que lit un lecteur d'écran.
fn pins(app: &HeadlessApp<MusicApp>) -> Vec<&'static str> {
    let names: Vec<String> = app.accessibility().into_iter().map(|e| e.name).collect();
    PINS.iter().filter(|(_, texts)| names.iter().any(|n| texts.contains(&n.as_str()))).map(|(pin, _)| *pin).collect()
}

#[test]
fn the_pin_opens_the_window_menu_under_wayland() {
    run(|| {
        let mut app = mini(TopmostSupport::WindowMenu);
        assert_eq!(pins(&app), ["pin_menu"]);
        app.update_app(|m| {
            m.mini_update(MiniMsg::Pin);
            assert!(m.views.mini.pinned, "l'état choisi dans le menu n'est pas connu");
            assert!(matches!(m.window_commands[..], [WindowCommand::Action(_, WindowAction::WindowMenu)]));
        })
        .unwrap();
    });
}

#[test]
fn the_pin_toggles_elsewhere_and_hides_without_window_menu() {
    run(|| {
        let mut app = mini(TopmostSupport::Direct);
        assert_eq!(pins(&app), ["pin"]);
        app.update_app(|m| {
            m.mini_update(MiniMsg::Pin);
            assert!(!m.views.mini.pinned);
            assert!(matches!(m.window_commands[..], [WindowCommand::Change(_, WindowChange::Topmost(false))]));
        })
        .unwrap();
        assert!(pins(&mini(TopmostSupport::None)).is_empty());
    });
}
