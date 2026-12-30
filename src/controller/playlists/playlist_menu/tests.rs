use std::time::Duration;

use karbon_ui::intl::t;
use karbon_ui::platform::headless::HeadlessApp;

use crate::app::music_app::MusicApp;
use crate::app::platform::app_state::AppState;
use crate::controller::shared::section_windows::tests::{click_text, open};
use crate::models::albums::ViewMode;
use crate::models::app::Route;
use crate::models::playlists::PlaylistMenu;
use crate::models::tracks::TrackMenuAt;

const ID: i64 = 987_654_321_001;

/// Le menu ouvert sur une playlist, d'un serveur ou de cet ordinateur.
fn app(runtime: &tokio::runtime::Runtime, server: bool) -> (HeadlessApp<MusicApp>, sqlx::SqlitePool) {
    crate::app::resources::translations::set_language("fr");
    let state = runtime.block_on(async {
        let state = AppState::new("sqlite::memory:").await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')").execute(&state.pool).await.unwrap();
        sqlx::query("INSERT INTO playlists (id, profil_id, name) VALUES (?, 1, 'Essai')").bind(ID).execute(&state.pool).await.unwrap();
        state
    });
    let pool = state.pool.clone();
    let app = open(ViewMode::Grid, Route::Home, |m| {
        m.backend.app.manage(state);
        m.views.playlist_menu = Some(PlaylistMenu {
            at: TrackMenuAt::Point(400., 300.),
            id: ID,
            name: "Essai".into(),
            smart: false,
            pinned: false,
            server,
            remote: false,
            auto_export: None,
        });
    });
    (app, pool)
}

fn left(runtime: &tokio::runtime::Runtime, pool: &sqlx::SqlitePool) -> i64 {
    runtime.block_on(sqlx::query_scalar("SELECT COUNT(*) FROM playlists WHERE id = ?").bind(ID).fetch_one(pool)).unwrap()
}

/// Attend que la playlist ait disparu de la base.
fn deleted(app: &mut HeadlessApp<MusicApp>, runtime: &tokio::runtime::Runtime, pool: &sqlx::SqlitePool) {
    for _ in 0..300 {
        app.run_tasks().unwrap();
        if left(runtime, pool) == 0 {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("la playlist est toujours là");
}

fn run(test: fn(tokio::runtime::Runtime)) {
    let body = move || {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        test(runtime)
    };
    std::thread::Builder::new().stack_size(64 << 20).spawn(body).unwrap().join().unwrap();
}

#[test]
fn a_server_playlist_is_deleted_after_the_confirmation() {
    // Même cause que #135 : le premier clic fermait le menu avant la confirmation.
    run(|runtime| {
        let _guard = runtime.enter();
        let (mut app, pool) = app(&runtime, true);
        click_text(&mut app, &t("playlist.delete"));
        assert!(app.app().views.playlist_menu.is_none());
        assert!(app.app().views.popin.as_ref().is_some_and(|p| p.confirmation().is_some()), "la confirmation s'ouvre");
        assert_eq!(left(&runtime, &pool), 1);
        click_text(&mut app, &t("common.delete"));
        deleted(&mut app, &runtime, &pool);
    });
}

#[test]
fn a_playlist_of_this_computer_is_deleted_at_once() {
    run(|runtime| {
        let _guard = runtime.enter();
        let (mut app, pool) = app(&runtime, false);
        click_text(&mut app, &t("playlist.delete"));
        assert!(app.app().views.popin.is_none());
        deleted(&mut app, &runtime, &pool);
    });
}
