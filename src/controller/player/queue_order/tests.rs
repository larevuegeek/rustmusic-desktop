use std::time::Duration;

use karbon_ui::platform::headless::{HeadlessApp, HeadlessOptions};
use karbon_ui::ui::runtime::{Key, UiEvent};
use karbon_ui::ui::scene::PointF;

use crate::app::music_app::MusicApp;
use crate::app::AppHandle;
use crate::entity::queue::queue_track::QueueTrack;
use crate::mapper::player::queue::{following_index, unshuffled};
use crate::mapper::player::queue_order::row_id;
use crate::models::app::{Menu, Msg};
use crate::models::player::{QueueMsg, QueuePast, QueueShift};
use crate::models::tracks::TrackMenuAt;

fn track(i: i32) -> QueueTrack {
    QueueTrack {
        queue_id: format!("q{i}"),
        profile_id: 1,
        position: i,
        path: format!("/music/{i}.flac"),
        title: format!("Titre {i}."),
        artist: None,
        duration: Some(200.),
        cover: None,
    }
}

/// Le volet de la file ouvert sur le titre `current` de `len`.
fn app(len: i32, current: i32) -> HeadlessApp<MusicApp> {
    let (handle, events) = AppHandle::new();
    let mut music = MusicApp::new(handle, events);
    music.export = true;
    music.booting = false;
    music.views.queue_past = QueuePast::new(false);
    music.data.queue.tracks = (0..len).map(track).collect();
    music.data.queue.current_index = current;
    let options = HeadlessOptions { width: 900., height: 860., ..Default::default() };
    let mut app = HeadlessApp::with_options(music, options).unwrap();
    app.send(Msg::Menu(Menu::File)).unwrap();
    settle(&mut app);
    app
}

fn settle(app: &mut HeadlessApp<MusicApp>) {
    for _ in 0..12 {
        app.advance(Duration::from_millis(100)).unwrap();
    }
}

fn order(app: &HeadlessApp<MusicApp>) -> Vec<i32> {
    app.app().data.queue.tracks.iter().map(|t| t.queue_id[1..].parse().unwrap()).collect()
}

/// Dans la ligne d'un titre à l'écran, un peu au-dessus ou au-dessous de son milieu.
fn at(app: &HeadlessApp<MusicApp>, i: i32, below: bool) -> PointF {
    let r = app.bounds(row_id(&format!("q{i}"))).unwrap();
    PointF { x: r.left + 60., y: (r.top + r.bottom) / 2. + if below { 12. } else { -12. } }
}

/// Une vue entière compilée sans optimisation demande une grande pile.
fn run(test: impl FnOnce() + Send + 'static) {
    let test = move || {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let _guard = runtime.enter();
        test();
    };
    std::thread::Builder::new().stack_size(64 << 20).spawn(test).unwrap().join().unwrap();
}

/// Saisit la ligne de `source` et l'amène sur celle de `target`, sans la lâcher.
fn drag(app: &mut HeadlessApp<MusicApp>, source: i32, target: i32, below: bool) -> PointF {
    let (from, to) = (at(app, source, false), at(app, target, below));
    app.event(UiEvent::PointerDown(from)).unwrap();
    app.event(UiEvent::PointerMove(PointF { x: from.x, y: from.y + 10. })).unwrap();
    app.event(UiEvent::PointerMove(to)).unwrap();
    to
}

#[test]
fn a_row_dragged_onto_another_moves_there_without_playing() {
    run(|| {
        let mut app = app(8, 2);
        let to = drag(&mut app, 6, 3, false);
        app.event(UiEvent::PointerUp(to)).unwrap();
        assert_eq!(order(&app), [0, 1, 2, 6, 3, 4, 5, 7]);
        assert_eq!(app.app().data.queue.current_index, 2, "aucune lecture lancée");
        settle(&mut app);
        assert!(at(&app, 6, false).y < at(&app, 3, false).y);
        let to = drag(&mut app, 6, 7, true);
        app.event(UiEvent::PointerUp(to)).unwrap();
        assert_eq!(order(&app), [0, 1, 2, 3, 4, 5, 7, 6]);
    });
}

#[test]
fn escape_gives_the_drag_up() {
    run(|| {
        let mut app = app(8, 2);
        let to = drag(&mut app, 6, 3, false);
        app.press(Key::Escape).unwrap();
        app.event(UiEvent::PointerUp(to)).unwrap();
        assert_eq!(order(&app), [0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(app.app().data.queue.current_index, 2);
    });
}

/// Une longue file défile pendant le geste : la ligne saisie n'est plus bâtie, et le titre
/// suivant démarre avant le lâcher.
#[test]
fn a_drag_survives_a_long_scroll_and_the_next_track() {
    run(|| {
        let mut app = app(1_000, 0);
        let over = drag(&mut app, 2, 6, false);
        app.event(UiEvent::PointerMove(PointF { x: over.x, y: 850. })).unwrap();
        for _ in 0..400 {
            app.advance(Duration::from_millis(16)).unwrap();
        }
        app.event(UiEvent::PointerMove(over)).unwrap();
        assert_eq!(app.app().queue_grab_outside(), Some("q2"));
        app.update_app(|a| a.queue_moved_to(1)).unwrap();
        settle(&mut app);
        let shown = (20..1_000).find(|i| app.bounds(row_id(&format!("q{i}"))).is_some_and(|r| r.top > 300.)).unwrap();
        assert!(shown > 40, "{shown}");
        let to = at(&app, shown, true);
        app.event(UiEvent::PointerMove(to)).unwrap();
        app.event(UiEvent::PointerUp(to)).unwrap();
        let order = order(&app);
        let moved = order.iter().position(|i| *i == 2).unwrap();
        assert_eq!((order[moved - 1], order[moved + 1], order.len()), (shown, shown + 1, 1_000));
    });
}

#[test]
fn the_menu_moves_a_track_and_stays_open() {
    run(|| {
        let mut app = app(8, 2);
        app.send(Msg::Queue(QueueMsg::Menu(TrackMenuAt::Point(300., 300.), "q6".into()))).unwrap();
        app.send(Msg::Queue(QueueMsg::Shift(QueueShift::Up))).unwrap();
        app.send(Msg::Queue(QueueMsg::Shift(QueueShift::Up))).unwrap();
        assert_eq!(order(&app), [0, 1, 2, 3, 6, 4, 5, 7]);
        app.send(Msg::Queue(QueueMsg::Shift(QueueShift::Next))).unwrap();
        assert_eq!(order(&app), [0, 1, 2, 6, 3, 4, 5, 7]);
        assert!(app.app().queue_menu_view().is_some_and(|m| !m.can_rise && m.can_sink));
        app.send(Msg::Queue(QueueMsg::Remove)).unwrap();
        assert_eq!(order(&app), [0, 1, 2, 3, 4, 5, 7]);
        assert!(app.app().queue_menu_view().is_none());
    });
}

/// En aléatoire, l'ordre choisi à la main est celui qu'on entend ; en sortir rend l'ordre
/// d'origine, avec tous les titres.
#[test]
fn reordering_a_shuffled_queue_keeps_the_original_order_for_later() {
    run(|| {
        let mut app = app(6, 0);
        let original = app.app().data.queue.tracks.clone();
        app.update_app(|music| {
            music.data.queue.is_shuffled = true;
            music.views.queue_before_shuffle = Some(original);
            music.data.queue.tracks = [3, 1, 5, 0, 4, 2].map(track).to_vec();
        })
        .unwrap();
        app.send(Msg::Queue(QueueMsg::Menu(TrackMenuAt::Point(0., 0.), "q2".into()))).unwrap();
        app.send(Msg::Queue(QueueMsg::Shift(QueueShift::Next))).unwrap();
        assert_eq!(order(&app), [3, 2, 1, 5, 0, 4]);
        let next = following_index(0, 6, "off").unwrap();
        assert_eq!(app.app().data.queue.tracks[next].queue_id, "q2", "titre préparé d'avance");
        let back = unshuffled(app.app().views.queue_before_shuffle.as_ref().unwrap(), &app.app().data.queue.tracks);
        assert_eq!(back.iter().map(|t| t.queue_id.as_str()).collect::<Vec<_>>(), ["q0", "q1", "q2", "q3", "q4", "q5"]);
    });
}

#[test]
fn added_tracks_come_after_the_current_one_or_at_the_end() {
    run(|| {
        let mut app = app(4, 1);
        app.update_app(|music| {
            music.data.player.path = Some("/music/1.flac".into());
            music.queue_insert_next(vec![track(8), track(9)]);
        })
        .unwrap();
        let queue = &app.app().data.queue;
        let titles: Vec<_> = queue.tracks.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, ["Titre 0.", "Titre 1.", "Titre 8.", "Titre 9.", "Titre 2.", "Titre 3."]);
        assert_eq!(queue.current_index, 1);
    });
}
