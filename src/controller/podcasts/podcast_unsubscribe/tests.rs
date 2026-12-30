use std::time::Duration;

use karbon_ui::intl::t;
use karbon_ui::platform::headless::HeadlessApp;
use karbon_ui::ui::prelude::ElementId;
use sqlx::SqlitePool;

use crate::app::music_app::MusicApp;
use crate::app::platform::app_state::AppState;
use crate::controller::shared::section_windows::tests::{click_text, open};
use crate::models::albums::ViewMode;
use crate::models::app::{Msg, Route};
use crate::models::podcasts::PodcastMenuMsg;
use crate::models::tracks::TrackMenuAt;
use crate::repository::podcast::podcast_repository::PodcastRepository;

/// Loin des vrais identifiants : se désabonner efface la pochette `<id>.jpg` du dossier de données.
const ID: i64 = 987_654_321_001;

/// L'application avec un podcast suivi, et sa base.
fn app(runtime: &tokio::runtime::Runtime, route: Route) -> (HeadlessApp<MusicApp>, SqlitePool) {
    let (state, podcasts) = runtime.block_on(async {
        let state = AppState::new("sqlite::memory:").await.unwrap();
        sqlx::query("INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')").execute(&state.pool).await.unwrap();
        sqlx::query("INSERT INTO podcasts (id, profil_id, feed_url, title) VALUES (?, 1, 'https://ex.com/rss', 'Émission')")
            .bind(ID)
            .execute(&state.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO podcast_episodes (podcast_id, guid, title, audio_url) VALUES (?, 'a', 'Épisode', 'https://ex.com/a.mp3')")
            .bind(ID)
            .execute(&state.pool)
            .await
            .unwrap();
        let podcasts = PodcastRepository::find_by_profile(&state.pool, 1).await.unwrap();
        (state, podcasts)
    });
    let pool = state.pool.clone();
    crate::app::resources::translations::set_language("fr");
    let app = open(ViewMode::Grid, route, |m: &mut MusicApp| {
        m.backend.app.manage(state);
        m.data.profile = Some(serde_json::from_value(serde_json::json!({
            "id": 1, "name": "T", "avatar": null, "color": "#22c55e", "bio": null, "role": "Admin", "is_active": true, "created_at": "2026-01-01T00:00:00Z", "updated_at": null
        })).unwrap());
        m.data.podcasts = podcasts;
    });
    (app, pool)
}

fn wait(app: &mut HeadlessApp<MusicApp>, what: &str, done: impl Fn(&MusicApp) -> bool) {
    for _ in 0..300 {
        app.run_tasks().unwrap();
        app.advance(Duration::from_millis(20)).unwrap();
        if done(app.app()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("rien n'est arrivé : {what}");
}

fn run(test: fn(tokio::runtime::Runtime)) {
    let body = move || {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        test(runtime)
    };
    std::thread::Builder::new().stack_size(64 << 20).spawn(body).unwrap().join().unwrap();
}

fn left(runtime: &tokio::runtime::Runtime, pool: &SqlitePool) -> i64 {
    runtime.block_on(sqlx::query_scalar("SELECT COUNT(*) FROM podcasts").fetch_one(pool)).unwrap()
}

/// La fenêtre de confirmation, puis la désinscription : un seul clic dans le menu.
fn confirm(app: &mut HeadlessApp<MusicApp>, runtime: &tokio::runtime::Runtime, pool: &SqlitePool) {
    assert!(app.app().views.popin.as_ref().is_some_and(|p| p.confirmation().is_some()), "la confirmation s'ouvre");
    assert_eq!(left(runtime, pool), 1, "rien n'est supprimé avant la confirmation");
    click_text(app, &t("podcasts.unsubscribe"));
    assert!(app.app().views.popin.is_none());
}

#[test]
fn the_card_menu_asks_then_unsubscribes() {
    // #135 : le menu se fermait au premier clic, la confirmation ne se voyait jamais.
    run(|runtime| {
        let _guard = runtime.enter();
        let (mut app, pool) = app(&runtime, Route::Podcasts);
        app.update_app(|m| {
            m.data.settings.insert("podcasts".into(), "true".into());
        })
        .unwrap();
        app.click(ElementId::named(&format!("podcast.more.{ID}"))).unwrap();
        click_text(&mut app, &t("podcasts.unsubscribe"));
        assert!(app.app().views.podcast_menu.is_none());
        app.update_app(|m| m.podcasts_latest()).unwrap();
        wait(&mut app, "la rangée « À écouter »", |m| m.views.podcasts.latest.len() == 1);
        confirm(&mut app, &runtime, &pool);
        wait(&mut app, "la désinscription", |m| m.data.podcasts.is_empty() && m.views.podcasts.latest.is_empty());
        assert_eq!(left(&runtime, &pool), 0);
    });
}

#[test]
fn cancelling_keeps_the_podcast() {
    run(|runtime| {
        let _guard = runtime.enter();
        let (mut app, pool) = app(&runtime, Route::Home);
        app.send(Msg::PodcastMenu(PodcastMenuMsg::OpenFollowed(TrackMenuAt::Point(400., 300.), ID))).unwrap();
        click_text(&mut app, &t("podcasts.unsubscribe"));
        click_text(&mut app, &t("common.cancel"));
        assert!(app.app().views.popin.is_none());
        assert_eq!((left(&runtime, &pool), app.app().data.podcasts.len()), (1, 1));
    });
}

#[test]
fn the_show_page_asks_then_unsubscribes() {
    run(|runtime| {
        let _guard = runtime.enter();
        let (mut app, pool) = app(&runtime, Route::Podcast(ID));
        app.update_app(|m| m.podcast_open(ID)).unwrap();
        wait(&mut app, "la page", |m| m.views.show.as_ref().is_some_and(|p| p.podcast.is_some()));
        app.click("podcast.subscription").unwrap();
        click_text(&mut app, &t("podcasts.unsubscribe"));
        confirm(&mut app, &runtime, &pool);
        wait(&mut app, "la désinscription", |m| m.data.podcasts.is_empty() && *m.route() == Route::Podcasts);
        assert_eq!(left(&runtime, &pool), 0);
    });
}
