use std::time::Duration;

use karbon_ui::platform::headless::HeadlessApp;

use super::*;
use crate::app::platform::app_state::AppState;
use crate::controller::shared::section_windows::tests::{click_text, open, run};
use crate::entity::queue::queue_track::QueueTrack;
use crate::models::albums::ViewMode;
use crate::models::app::{Msg, Route};
use crate::repository::library::library_mix_repository::tests::library;
use crate::repository::playlist::playlist_repository::PlaylistRepository;
use crate::repository::profile::profile_repository::ProfileRepository;
use crate::repository::settings::settings_repository::SettingsRepository;

const NAMES: [&str; 10] =
    ["Soirée", "Pour la route", "Jazz du soir", "Grunge", "Sport", "Années 80", "Concentration", "Été", "Route de nuit", "Piano"];

/// La bibliothèque d'essai et `count` playlists (1, 2, 3…), « Grunge » étant la dernière utilisée.
async fn library_with(count: usize) -> AppState {
    let state = library().await;
    for (i, name) in NAMES[..count].iter().enumerate() {
        let id = i as i64 + 1;
        sqlx::query("INSERT INTO playlists (id, profil_id, name, color, icon, position, created_at, updated_at) VALUES (?1, 1, ?2, '#22c55e', '', ?1, '2026-01-01 10:00:00', ?3)")
            .bind(id)
            .bind(name)
            .bind((*name == "Grunge").then_some("2026-12-31 10:00:00"))
            .execute(&state.pool)
            .await
            .unwrap();
    }
    state
}

/// Le lecteur affiche le morceau « /5 », le menu est ouvert par le bouton.
fn app_with(count: usize) -> (HeadlessApp<MusicApp>, sqlx::SqlitePool) {
    crate::app::resources::translations::set_language("fr");
    let (state, profiles, playlists) = tokio::runtime::Handle::current().block_on(async {
        let state = library_with(count).await;
        SettingsRepository::set(&state.pool, "show_player_add", "true").await.unwrap();
        let profiles = ProfileRepository::find_all_active(&state.pool).await.unwrap();
        let playlists = PlaylistRepository::find_all_by_profile_id(&state.pool, 1, None).await.unwrap();
        (state, profiles, playlists)
    });
    let pool = state.pool.clone();
    let mut app = open(ViewMode::Grid, Route::Home, |m: &mut MusicApp| {
        m.backend.app.manage(state);
    });
    // Ce que le démarrage relit de la base est posé d'abord.
    for _ in 0..20 {
        app.run_tasks().unwrap();
        std::thread::sleep(Duration::from_millis(10));
    }
    wait(&mut app, |m| m.data.flag("show_player_add"));
    app.update_app(|m| {
        m.data.profile = profiles.first().cloned();
        m.data.library_id = Some(1);
        m.data.player.path = Some("/5".into());
        m.data.queue.current_index = 0;
        m.data.queue.tracks =
            vec![QueueTrack { queue_id: "q".into(), profile_id: 1, position: 0, path: "/5".into(), title: "Bad Guy".into(), artist: None, duration: None, cover: None }];
        m.data.playlists = playlists.into_iter().filter(|p| !p.is_smart).collect();
    })
    .unwrap();
    app.send(Msg::PlayerAddToPlaylist("/5".into())).unwrap();
    wait(&mut app, MusicApp::player_add_open);
    (app, pool)
}

/// Laisse les réponses arriver, jusqu'à `done`.
fn wait(app: &mut HeadlessApp<MusicApp>, done: impl Fn(&MusicApp) -> bool) {
    for _ in 0..300 {
        app.run_tasks().unwrap();
        app.advance(Duration::from_millis(20)).unwrap();
        if done(app.app()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("rien n'est arrivé");
}

fn shown(app: &HeadlessApp<MusicApp>) -> Vec<i64> {
    app.app().player_add_menu().ids()
}

/// Les playlists qui contiennent le morceau.
fn holding(pool: &sqlx::SqlitePool) -> Vec<i64> {
    let found = sqlx::query_scalar("SELECT playlist_id FROM playlist_items WHERE library_track_id = 't5' ORDER BY playlist_id").fetch_all(pool);
    tokio::runtime::Handle::current().block_on(found).unwrap()
}

#[test]
fn a_few_playlists_keep_their_order_without_a_search_field() {
    run(|| {
        let (mut app, pool) = app_with(7);
        assert!(!app.app().player_add_menu().search);
        assert_eq!(shown(&app), [1, 2, 3, 4, 5, 6, 7]);
        // « Nouvelle playlist » d'abord, puis les playlists.
        for _ in 0..5 {
            app.press(Key::Down).unwrap();
        }
        app.press(Key::Enter).unwrap();
        assert!(!app.app().player_add_open());
        wait(&mut app, |m| !m.views.toasts.list.is_empty());
        assert_eq!(holding(&pool), [5]);
    });
}

#[test]
fn many_playlists_start_with_the_last_used_and_are_searched_as_soon_as_it_opens() {
    run(|| {
        let (mut app, pool) = app_with(10);
        assert_eq!(shown(&app), [4, 1, 2, 3, 5, 6, 7, 8, 9, 10]);

        app.type_text("rou").unwrap();
        assert_eq!(shown(&app), [2, 9], "le champ reçoit la frappe dès l'ouverture");
        app.press(Key::Down).unwrap();
        app.press(Key::Down).unwrap();
        app.press(Key::Enter).unwrap();
        assert!(!app.app().player_add_open());
        wait(&mut app, |m| m.data.playlists.iter().any(|p| p.id == 9 && p.track_count == 1));
        assert_eq!(holding(&pool), [9]);

        app.send(Msg::PlayerAddToPlaylist("/5".into())).unwrap();
        wait(&mut app, MusicApp::player_add_open);
        assert_eq!(shown(&app)[..2], [9, 4], "la dernière utilisée passe en tête");
    });
}

#[test]
fn enter_without_a_choice_adds_nothing_and_escape_closes() {
    run(|| {
        let (mut app, pool) = app_with(10);
        app.press(Key::Enter).unwrap();
        assert!(app.app().player_add_open());
        app.type_text("zzz").unwrap();
        app.press(Key::Enter).unwrap();
        assert!(shown(&app).is_empty() && app.app().player_add_open());
        app.press(Key::Escape).unwrap();
        assert!(!app.app().player_add_open() && holding(&pool).is_empty());
    });
}

#[test]
fn a_new_playlist_is_offered_in_the_searchable_menu_too() {
    run(|| {
        let (mut app, _) = app_with(10);
        click_text(&mut app, "Nouvelle playlist");
        assert!(!app.app().player_add_open() && app.app().views.popin.is_some());
    });
}
