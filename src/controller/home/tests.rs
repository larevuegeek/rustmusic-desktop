use karbon_ui::platform::headless::HeadlessApp;
use karbon_ui::ui::runtime::UiEvent;
use karbon_ui::ui::scene::{DrawCommand, PointF, RectF};

use crate::app::music_app::MusicApp;
use crate::controller::shared::section_windows::tests::{open, run};
use crate::entity::library::library::Library;
use crate::mapper::home::{widget_label, Size};
use crate::models::albums::ViewMode;
use crate::models::app::{Msg, Route};
use crate::models::home::HomeMsg;

/// Boîte de la plus haute occurrence d'un texte (pastille ou bouton du bloc du haut).
fn text_box(app: &HeadlessApp<MusicApp>, wanted: &str) -> RectF {
    app.scene()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text { rect, text, .. } | DrawCommand::FontText { rect, text, .. } | DrawCommand::FormattedText { rect, text, .. }
                if **text == *wanted => Some(*rect),
            _ => None,
        })
        .min_by(|a, b| a.top.total_cmp(&b.top))
        .unwrap_or_else(|| panic!("texte {wanted}"))
}

/// Début de la pastille d'un bloc.
fn pill(app: &HeadlessApp<MusicApp>, key: &str) -> PointF {
    let r = text_box(app, &widget_label(key));
    PointF { x: r.left + 4., y: (r.top + r.bottom) / 2. }
}

/// L'accueil d'une bibliothèque non vide, en mode Personnaliser.
fn customizing() -> HeadlessApp<MusicApp> {
    let mut app = open(ViewMode::Grid, Route::Home, |m| {
        m.data.libraries.push(Library {
            id: 1, profile_id: 1, name: "b".into(), description: None, cover: None, position: 1,
            total_tracks: 10, total_albums: 1, total_artists: 1, is_default: true,
            created_at: String::new(), updated_at: None, server_id: None, server_name: None,
        });
        m.data.library_id = Some(1);
    });
    app.send(Msg::Home(HomeMsg::Customize(true))).unwrap();
    for _ in 0..5 {
        app.advance(std::time::Duration::from_millis(100)).unwrap();
    }
    app
}

/// Glisse le premier bloc depuis `grab(pastille)` sur la moitié basse du troisième.
fn drag_first_block(grab: fn(PointF) -> PointF) {
    run(move || {
        let mut app = customizing();
        let before = app.app().data.home_order();
        let a = grab(pill(&app, before[0]));
        let b = pill(&app, before[2]);
        app.event(UiEvent::PointerDown(a)).unwrap();
        app.event(UiEvent::PointerMove(PointF { x: a.x, y: a.y + 10. })).unwrap();
        // Moitié basse du bloc visé, encore dans la zone visible.
        let down = PointF { x: b.x, y: b.y + 20. };
        app.event(UiEvent::PointerMove(down)).unwrap();
        app.event(UiEvent::PointerUp(down)).unwrap();
        let after = app.app().data.home_order();
        assert_eq!(&after[..3], [before[1], before[2], before[0]], "le bloc passe après sa cible");
    });
}

#[test]
fn dragging_a_block_by_its_pill_moves_it() {
    drag_first_block(|p| p);
}

#[test]
fn dragging_a_block_from_its_middle_moves_it() {
    // #126 : on saisit le bloc où l'on veut, pas seulement par sa pastille.
    drag_first_block(|p| PointF { x: p.x + 400., y: p.y + 30. });
}

#[test]
fn size_buttons_still_answer_on_a_draggable_block() {
    run(|| {
        let mut app = customizing();
        let first = app.app().data.home_order()[0];
        let r = text_box(&app, Size::S.key());
        app.click_at(PointF { x: (r.left + r.right) / 2., y: (r.top + r.bottom) / 2. }).unwrap();
        assert_eq!(app.app().data.home_sizes().get(first), Some(&Size::S));
    });
}

#[test]
fn a_drag_survives_the_playback_clock() {
    run(|| {
        let mut app = customizing();
        let before = app.app().data.home_order();
        let (a, b) = (pill(&app, before[0]), pill(&app, before[2]));
        let down = PointF { x: b.x, y: b.y + 20. };
        app.event(UiEvent::PointerDown(a)).unwrap();
        app.event(UiEvent::PointerMove(PointF { x: a.x, y: a.y + 10. })).unwrap();
        // La lecture avance : la vue est reconstruite pendant le glisser.
        app.update_app(|m| m.data.player.position += 1.).unwrap();
        app.event(UiEvent::PointerMove(down)).unwrap();
        app.update_app(|m| m.data.player.position += 1.).unwrap();
        app.event(UiEvent::PointerUp(down)).unwrap();
        let after = app.app().data.home_order();
        assert_eq!(&after[..3], [before[1], before[2], before[0]], "le bloc passe après sa cible");
    });
}
