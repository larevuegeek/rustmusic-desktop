use crate::controller::shared::section_windows::tests::{artist_with_open_albums, open, run};
use crate::models::albums::ViewMode;
use crate::models::app::{Route, Section};

#[test]
fn an_artist_too_long_to_unfold_is_folded_instead_of_closing_the_window() {
    run(|| {
        let mut app = open(ViewMode::List, Route::Artist("x".into()), |m| {
            artist_with_open_albums(m, 800);
            m.views.artist.as_mut().unwrap().open_items.clear();
        });
        app.update_app(|m| {
            let keys = m.artist_groups().into_iter().map(|g| g.key).collect();
            m.views.artist.as_mut().unwrap().open_items = keys;
        })
        .unwrap();
        app.update_app(|m| {
            assert_eq!(m.views.artist.as_ref().unwrap().open_items.len(), 1);
            assert_eq!(m.views.toasts.list.len(), 1);
        })
        .unwrap();
        let title = karbon_ui::intl::t("errors.page_refused_title");
        assert!(app.texts().iter().any(|t| *t == title), "l'avis est à l'écran");
    });
}

#[test]
fn a_refused_page_is_left_for_the_previous_one_then_for_home() {
    run(|| {
        let mut app = open(ViewMode::List, Route::Library(Section::Mixes), |m| {
            m.history.push(Route::Library(Section::Quality));
        });
        let error = || karbon_ui::Error::InvalidInput { reason: "trop long".into() };
        app.update_app(|m| {
            assert!(m.leave_refused_page(&error()));
            assert_eq!(*m.route(), Route::Library(Section::Mixes));
            assert!(m.leave_refused_page(&error()));
            assert_eq!(*m.route(), Route::Home);
            assert!(!m.leave_refused_page(&error()), "rien derrière l'accueil");
            assert_eq!(m.views.toasts.list.len(), 2);
        })
        .unwrap();
    });
}
