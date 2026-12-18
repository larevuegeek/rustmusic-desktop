use karbon_ui::platform::headless::HeadlessApp;
use karbon_ui::ui::prelude::ElementId;
use karbon_ui::ui::runtime::UiEvent;
use karbon_ui::ui::scene::PointF;

use crate::app::music_app::MusicApp;
use crate::controller::shared::section_windows::tests::{open, run};
use crate::mapper::sidebar::tab_grip;
use crate::models::albums::ViewMode;
use crate::models::app::{Route, SettingsPage};
use crate::models::layout::TabsMsg;
use crate::models::tracks::TrackMenuAt;

const TABS: &str = r#"["tracks","albums","years","playlists"]"#;

fn at() -> TrackMenuAt {
    TrackMenuAt::Point(10., 10.)
}

fn app(route: Route) -> HeadlessApp<MusicApp> {
    open(ViewMode::Grid, route, |m| {
        m.data.settings.insert("library_tabs".into(), TABS.into());
    })
}

fn keys(app: &HeadlessApp<MusicApp>) -> Vec<&'static str> {
    app.app().library_tab_keys()
}

fn grip(app: &HeadlessApp<MusicApp>, key: &str) -> PointF {
    let r = app.bounds(ElementId::named(&tab_grip(key))).unwrap_or_else(|| panic!("poignée {key}"));
    PointF { x: (r.left + r.right) / 2., y: (r.top + r.bottom) / 2. }
}

fn organize() -> HeadlessApp<MusicApp> {
    let mut app = app(Route::Home);
    organize_from(&mut app);
    app
}

/// Le réglage ouvert, la page arrivée au bout de son glissement.
fn organize_from(app: &mut HeadlessApp<MusicApp>) {
    app.send(crate::models::app::Msg::Tabs(TabsMsg::Organize)).unwrap();
    for _ in 0..10 {
        app.advance(std::time::Duration::from_millis(100)).unwrap();
    }
}

#[test]
fn the_menu_moves_a_tab_and_stops_at_both_ends() {
    run(|| {
        let mut app = app(Route::Home);
        app.update_app(|m| {
            for (msg, want) in [
                (TabsMsg::Shift("years", true), ["tracks", "years", "albums", "playlists"]),
                (TabsMsg::Shift("tracks", true), ["tracks", "years", "albums", "playlists"]),
                (TabsMsg::Shift("albums", false), ["tracks", "years", "playlists", "albums"]),
                (TabsMsg::Shift("albums", false), ["tracks", "years", "playlists", "albums"]),
            ] {
                m.tabs_update(TabsMsg::Menu(Some("years"), at()));
                m.tabs_update(msg);
                assert_eq!(m.library_tab_keys(), want);
                assert!(m.views.tab_menu.is_none(), "le menu se referme");
            }
            m.tabs_update(TabsMsg::Sort);
            assert_eq!(m.library_tab_keys(), ["tracks", "albums", "years", "playlists"], "les onglets masqués le restent");
            assert!(!m.tabs_reordered());
        })
        .unwrap();
    });
}

#[test]
fn a_hidden_tab_comes_back_at_its_place_with_undo() {
    run(|| {
        let mut app = app(Route::Home);
        app.update_app(|m| {
            m.tabs_update(TabsMsg::Hide("albums"));
            assert_eq!(m.library_tab_keys(), ["tracks", "years", "playlists"]);
            let id = m.views.toasts.list[0].id;
            m.toast_act(id);
            assert_eq!(m.library_tab_keys(), ["tracks", "albums", "years", "playlists"]);
            // Il reste toujours une section de bibliothèque.
            m.tabs_update(TabsMsg::Toggle("albums"));
            m.tabs_update(TabsMsg::Toggle("years"));
            assert!(!m.tab_hideable("tracks") && m.tab_hideable("playlists"));
            m.tabs_update(TabsMsg::Hide("tracks"));
            assert_eq!(m.library_tab_keys(), ["tracks", "playlists"]);
            assert!(m.views.toasts.list.is_empty(), "rien de masqué, rien à annuler");
        })
        .unwrap();
    });
}

#[test]
fn organize_opens_the_setting_on_screen_even_when_folded() {
    run(|| {
        let mut app = app(Route::Home);
        app.update_app(|m| {
            m.views.settings.replies.insert("settings.library_nav");
            m.views.settings.search = "contraste".into();
        })
        .unwrap();
        organize_from(&mut app);
        assert_eq!(*app.app().route(), Route::Settings(SettingsPage::Appearance));
        let y = grip(&app, "tracks").y;
        assert!((100. ..700.).contains(&y), "le réglage est à l'écran : {y}");
    });
}

#[test]
fn a_tab_dragged_in_the_setting_takes_its_new_place() {
    run(|| {
        let mut app = organize();
        // Par la poignée, puis par le nom.
        for (from, along, to, want) in [
            ("years", 0., "tracks", ["years", "tracks", "albums", "playlists"]),
            ("years", 45., "playlists", ["tracks", "albums", "years", "playlists"]),
        ] {
            let (mut a, b) = (grip(&app, from), grip(&app, to));
            a.x += along;
            app.event(UiEvent::PointerDown(a)).unwrap();
            app.event(UiEvent::PointerMove(PointF { x: a.x + 10., y: a.y })).unwrap();
            app.event(UiEvent::PointerMove(b)).unwrap();
            app.event(UiEvent::PointerUp(b)).unwrap();
            assert_eq!(keys(&app), want);
            assert!(app.app().views.tab_menu.is_none(), "glisser n'ouvre pas le menu");
        }
        // Sans glisser, la poignée ouvre le menu : c'est l'accès au clavier.
        app.click(ElementId::named(&tab_grip("albums"))).unwrap();
        assert_eq!(app.app().views.tab_menu.as_ref().and_then(|m| m.key), Some("albums"));
    });
}

#[test]
fn a_right_click_on_a_tab_opens_its_menu() {
    run(|| {
        let mut app = app(Route::Home);
        app.event(UiEvent::PointerMove(PointF { x: 480., y: 88. })).unwrap();
        app.event(UiEvent::ContextMenu(Some(PointF { x: 480., y: 88. }))).unwrap();
        assert_eq!(app.app().views.tab_menu.as_ref().map(|m| m.key), Some(Some("tracks")));
        let organize = karbon_ui::intl::t("settings.tabs_organize");
        assert!(app.texts().iter().any(|t| *t == organize));
    });
}
