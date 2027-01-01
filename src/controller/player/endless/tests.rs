use std::time::Duration;

use karbon_ui::platform::headless::HeadlessApp;

use super::KEY;
use crate::app::music_app::MusicApp;
use crate::controller::shared::section_windows::tests::{open, run};
use crate::entity::library::library::Library;
use crate::entity::queue::queue_track::QueueTrack;
use crate::models::albums::ViewMode;
use crate::models::app::{Msg, Route, SleepTimer, Status};
use crate::repository::library::library_mix_repository::tests::library;
use crate::repository::profile::profile_repository::ProfileRepository;
use crate::repository::settings::settings_repository::SettingsRepository;

/// L'application au dernier titre d'une file de deux, l'option active.
fn app() -> HeadlessApp<MusicApp> {
    let (state, profiles, libraries) = tokio::runtime::Handle::current().block_on(async {
        let state = library().await;
        SettingsRepository::set(&state.pool, KEY, "true").await.unwrap();
        let profiles = ProfileRepository::find_all_active(&state.pool).await.unwrap();
        let libraries: Vec<Library> = sqlx::query_as("SELECT * FROM library").fetch_all(&state.pool).await.unwrap();
        (state, profiles, libraries)
    });
    let track = |path: &str| QueueTrack { queue_id: format!("q{path}"), profile_id: 1, position: 0, path: path.into(), title: path.into(), artist: None, duration: None, cover: None };
    let mut app = open(ViewMode::Grid, Route::Home, |m| {
        m.backend.app.manage(state);
    });
    // Ce que le démarrage relit de la base est posé d'abord.
    for turn in 0.. {
        app.run_tasks().unwrap();
        if turn >= 20 && app.app().data.flag(KEY) {
            break;
        }
        assert!(turn < 300, "réglages jamais lus");
        std::thread::sleep(Duration::from_millis(10));
    }
    app.update_app(|m| {
        m.data.profile = profiles.first().cloned();
        m.data.library_id = Some(1);
        m.data.libraries = libraries;
        m.data.queue.tracks = vec![track("/1"), track("/2")];
        m.data.queue.current_index = 1;
        m.data.player.path = Some("/2".into());
        m.data.player.status = Status::Playing;
    })
    .unwrap();
    app
}

/// Un battement de l'horloge, puis le temps d'une réponse ; rend la longueur de la file.
fn tick(app: &mut HeadlessApp<MusicApp>) -> usize {
    app.update_app(|m| {
        m.endless_sync();
    })
    .unwrap();
    wait(app)
}

fn wait(app: &mut HeadlessApp<MusicApp>) -> usize {
    for _ in 0..200 {
        app.run_tasks().unwrap();
        if !app.app().views.endless.pending {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!app.app().views.endless.pending, "réponse jamais reçue");
    app.app().data.queue.tracks.len()
}

#[test]
fn the_last_track_brings_what_follows() {
    run(|| {
        let mut app = app();
        assert_eq!(tick(&mut app), 22);
        assert_eq!(app.app().data.queue.current_index, 1, "le titre en cours continue");
        assert_eq!(app.app().data.following().map(|(i, _)| i), Some(2));
        assert_eq!(tick(&mut app), 22, "rien de plus avant le dernier");
        // Une suite vidée à la main ne revient pas aussitôt, seulement à la fin du titre.
        app.update_app(|m| {
            m.queue_clear_upcoming();
        })
        .unwrap();
        assert_eq!(tick(&mut app), 2);
        app.update_app(|m| m.on_track_ended("/2")).unwrap();
        assert_eq!(wait(&mut app), 22);
        let m = app.app();
        assert_eq!((m.data.queue.current_index, m.data.player.status), (2, Status::Playing), "la suite se lance");
    });
}

#[test]
fn nothing_is_added_when_the_queue_must_stop_or_loop() {
    run(|| {
        let mut app = app();
        for (repeat, sleep, on) in [("all", None, "true"), ("one", None, "true"), ("off", Some(SleepTimer::TrackEnd), "true"), ("off", None, "false")] {
            app.update_app(|m| {
                m.data.queue.repeat_mode = repeat.into();
                m.sleep_timer = sleep;
                m.data.settings.insert(KEY.into(), on.into());
            })
            .unwrap();
            assert_eq!(tick(&mut app), 2, "{repeat} {on}");
        }
        app.send(Msg::Next).unwrap();
        assert_eq!((wait(&mut app), app.app().data.player.status), (2, Status::Ended), "option coupée");
    });
}

/// Une autre musique lancée pendant la recherche garde sa file.
#[test]
fn a_queue_changed_meanwhile_is_left_alone() {
    run(|| {
        let mut app = app();
        app.update_app(|m| {
            m.endless_sync();
            assert!(m.views.endless.pending);
            m.data.queue.tracks.truncate(1);
            m.data.queue.current_index = 0;
        })
        .unwrap();
        assert_eq!(wait(&mut app), 1);
    });
}
