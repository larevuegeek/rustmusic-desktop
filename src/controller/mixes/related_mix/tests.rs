use std::time::Duration;

use karbon_ui::intl::t;

use crate::controller::shared::section_windows::tests::{click_text, open, run};
use crate::entity::queue::queue_track::QueueTrack;
use crate::models::albums::ViewMode;
use crate::models::app::{Msg, Route};
use crate::models::library::CollectionSource;
use crate::models::tracks::TrackMenuAt;
use crate::repository::library::library_mix_repository::tests::library;
use crate::repository::profile::profile_repository::ProfileRepository;

/// « Lancer un mix » dans le menu d'un album : le mix prend la place de la file, et un avis le dit.
#[test]
fn the_album_menu_replaces_the_queue_with_a_mix() {
    run(|| {
        crate::app::resources::translations::set_language("fr");
        let (state, profiles) = tokio::runtime::Handle::current().block_on(async {
            let state = library().await;
            let profiles = ProfileRepository::find_all_active(&state.pool).await.unwrap();
            (state, profiles)
        });
        let old = QueueTrack { queue_id: "q".into(), profile_id: 1, position: 0, path: "/avant.flac".into(), title: "Avant".into(), artist: None, duration: None, cover: None };
        let mut app = open(ViewMode::Grid, Route::Home, |m| {
            m.backend.app.manage(state);
            m.data.profile = profiles.first().cloned();
            m.data.library_id = Some(1);
            m.data.queue.tracks = vec![old];
        });
        let album = CollectionSource::Album { id: "d22".into(), artist: None };
        app.send(Msg::CollOpen(TrackMenuAt::Point(300., 200.), "Disque".into(), album)).unwrap();
        click_text(&mut app, &t("mix_view.start"));
        for _ in 0..300 {
            app.run_tasks().unwrap();
            app.advance(Duration::from_millis(20)).unwrap();
            if app.app().data.queue.tracks.len() > 1 {
                break;
            }
        }
        let m = app.app();
        assert_eq!(m.data.queue.tracks.len(), 50);
        assert!(m.data.queue.tracks.iter().all(|x| x.path != "/avant.flac"));
        let toast = m.views.toasts.list.iter().find(|x| x.title == t("mix_view.started")).expect("avis");
        assert_eq!(toast.message.as_deref(), Some("50 titres proches de « Disque »"));
    });
}
