use std::time::{Duration, Instant};

use karbon_ui::platform::headless::{HeadlessApp, HeadlessOptions};
use karbon_ui::ui::runtime::UiEvent;
use karbon_ui::ui::scene::PointF;

use crate::app::music_app::MusicApp;
use crate::app::AppHandle;
use crate::entity::queue::queue_track::QueueTrack;
use crate::models::app::{Menu, Msg};
use crate::models::player::QueuePast;

/// L'application avec le volet de la file ouvert, au titre 100 de 200.
fn app() -> HeadlessApp<MusicApp> {
    let (handle, events) = AppHandle::new();
    let mut music = MusicApp::new(handle, events);
    music.export = true;
    music.booting = false;
    music.views.queue_past = QueuePast::new(false);
    music.data.queue.tracks = (0..200)
        .map(|i| QueueTrack {
            queue_id: format!("q{i}"),
            profile_id: 1,
            position: i,
            path: format!("/music/{i}.flac"),
            title: format!("Titre {i}."),
            artist: None,
            duration: Some(200.),
            cover: None,
        })
        .collect();
    music.data.queue.current_index = 100;
    let options = HeadlessOptions { width: 900., height: 860., ..Default::default() };
    let mut app = HeadlessApp::with_options(music, options).unwrap();
    app.send(Msg::Menu(Menu::File)).unwrap();
    app
}

/// Les rangs des titres de la file à l'écran, de haut en bas.
fn shown(app: &HeadlessApp<MusicApp>) -> Vec<i32> {
    app.texts().iter().filter_map(|t| t.strip_prefix("Titre ")?.strip_suffix('.')?.parse().ok()).collect()
}

fn settle(app: &mut HeadlessApp<MusicApp>) {
    for _ in 0..12 {
        app.advance(Duration::from_millis(100)).unwrap();
    }
}

/// Le volet entier, sur la pile qu'il faut à une vue compilée sans optimisation.
#[test]
fn the_panel_opens_on_the_current_track_and_goes_back_to_a_previous_one() {
    let test = || {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let _guard = runtime.enter();
        let mut app = app();
        settle(&mut app);
        assert_eq!(shown(&app)[..2], [100, 101], "section repliée");
        app.send(Msg::QueuePast).unwrap();
        settle(&mut app);
        assert_eq!(shown(&app)[..6], [96, 97, 98, 99, 100, 101], "quatre titres au-dessus");
        app.update_app(|a| a.queue_moved_to(101)).unwrap();
        settle(&mut app);
        assert_eq!(shown(&app)[..5], [97, 98, 99, 100, 101], "la vue suit le morceau suivant");
        // Vingt titres plus haut : la vue ne suit plus.
        app.update_app(|a| a.views.queue_past.placed = None).unwrap();
        app.event(UiEvent::Scroll { position: PointF { x: 600., y: 500. }, delta_x: 0., delta_y: -1160. }).unwrap();
        settle(&mut app);
        let browsed = shown(&app);
        assert_eq!(browsed[0], 77);
        app.update_app(|a| a.queue_moved_to(102)).unwrap();
        settle(&mut app);
        assert_eq!(shown(&app), browsed, "le morceau change, la vue reste");
        // Un clic sur le titre 80 : la vue revient sur lui.
        app.update_app(|a| {
            a.views.queue_past.moved = false;
            a.queue_moved_to(80);
        })
        .unwrap();
        settle(&mut app);
        assert_eq!(shown(&app)[..5], [76, 77, 78, 79, 80]);
    };
    std::thread::Builder::new().stack_size(64 << 20).spawn(test).unwrap().join().unwrap();
}

#[test]
fn the_view_follows_the_current_track_until_the_user_scrolls() {
    let start = Instant::now();
    let later = start + Duration::from_secs(5);
    let mut past = QueuePast::new(true);
    past.follow(start);
    // Le glissement vers le titre en cours n'est pas un geste de l'utilisateur.
    past.scrolled(400., start + Duration::from_millis(100));
    past.scrolled(4000., start + Duration::from_millis(450));
    assert!(!past.moved);
    past.scrolled(4010., later);
    assert!(!past.moved, "correction de quelques pixels");
    past.scrolled(3900., later);
    assert!(past.moved);
    past.follow(later);
    assert!(!past.moved);
}
