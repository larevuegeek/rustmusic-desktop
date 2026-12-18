use karbon_ui::platform::headless::HeadlessApp;
use karbon_ui::ui::prelude::ElementId;

use crate::app::music_app::MusicApp;
use crate::controller::shared::section_windows::tests::{open, run};
use crate::models::albums::ViewMode;
use crate::models::app::{Msg, Route};

/// Repliée, sans bouton, onglets en haut, sans section Playlists.
fn bare(m: &mut MusicApp) {
    m.sidebar_collapsed = true;
    for k in ["show_collapsed_library", "show_collapsed_folders", "show_collapsed_rescan", "show_collapsed_profile", "show_sidebar_playlists"] {
        m.data.settings.insert(k.into(), "false".into());
    }
    m.data.settings.insert("library_tabs_position".into(), "top".into());
}

fn set(m: &mut MusicApp, key: &str, value: &str) {
    m.data.settings.insert(key.into(), value.into());
}

fn bare_app() -> HeadlessApp<MusicApp> {
    open(ViewMode::Grid, Route::Home, bare)
}

fn shown(app: &HeadlessApp<MusicApp>) -> bool {
    app.bounds(ElementId::named("sidebar")).is_some()
}

#[test]
fn an_empty_folded_sidebar_is_gone() {
    run(|| {
        let mut app = bare_app();
        app.update_app(|m| {
            assert!(m.sidebar_empty_when_collapsed());
            assert!(m.sidebar_gone());
            assert_eq!(m.main_width(), 1440.);
            m.sidebar_collapsed = false;
            assert!(m.sidebar_empty_when_collapsed(), "le même réglage, dépliée");
            assert!(!m.sidebar_gone(), "dépliée, elle reste");
        })
        .unwrap();
    });
}

#[test]
fn anything_left_to_show_keeps_the_folded_sidebar() {
    run(|| {
        let cases: [(&str, fn(&mut MusicApp)); 6] = [
            ("bouton du haut masqué (#89)", |m| set(m, "show_top_sidebar_toggle", "false")),
            ("onglets dans la barre", |m| set(m, "library_tabs_position", "sidebar")),
            ("bouton dossiers", |m| set(m, "show_collapsed_folders", "true")),
            ("bouton profil", |m| set(m, "show_collapsed_profile", "true")),
            ("playlists affichées", |m| set(m, "show_sidebar_playlists", "true")),
            ("radios", |m| set(m, "radios", "true")),
        ];
        for (name, change) in cases {
            let mut app = bare_app();
            app.update_app(|m| {
                change(m);
                assert!(!m.sidebar_empty_when_collapsed(), "{name}");
                assert!(!m.sidebar_gone(), "{name}");
                assert_eq!(m.main_width(), 1440. - 77., "{name}");
            })
            .unwrap();
        }
    });
}

#[test]
fn a_playlists_section_with_no_row_shows_nothing() {
    run(|| {
        let mut app = bare_app();
        app.update_app(|m| {
            set(m, "show_sidebar_playlists", "true");
            set(m, "show_liked_in_playlists", "false");
            set(m, "show_recent_in_playlists", "false");
            assert!(m.sidebar_gone());
        })
        .unwrap();
    });
}

#[test]
fn the_top_button_brings_the_sidebar_back_unfolded() {
    run(|| {
        let mut app = bare_app();
        assert!(!shown(&app), "repliée et vide, elle disparaît");
        app.send(Msg::ToggleSidebar).unwrap();
        assert!(shown(&app));
        assert!(!app.app().sidebar_collapsed);
        // Un bouton coché : la colonne repliée revient.
        app.update_app(|m| set(m, "show_collapsed_rescan", "true")).unwrap();
        app.send(Msg::ToggleSidebar).unwrap();
        assert!(app.app().sidebar_collapsed);
        assert!(shown(&app));
    });
}

#[test]
fn the_settings_say_the_folded_sidebar_disappears() {
    run(|| {
        let empty = karbon_ui::intl::t("settings.buttons_collapsed_empty");
        let desc = |m: &MusicApp| {
            m.settings_appearance().into_iter().flat_map(|g| g.rows).find(|r| r.key == "buttons_collapsed").map(|r| r.desc).unwrap()
        };
        let mut app = bare_app();
        app.update_app(|m| {
            assert_eq!(desc(m), empty);
            set(m, "show_collapsed_folders", "true");
            assert_ne!(desc(m), empty);
        })
        .unwrap();
    });
}
