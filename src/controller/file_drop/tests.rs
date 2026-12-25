use std::cell::Cell;
use std::path::PathBuf;
use std::time::Duration;

use karbon_ui::platform::headless::HeadlessApp;
use karbon_ui::ui::runtime::FileDropPhase::{Drop, Leave, Over};
use karbon_ui::ui::scene::PointF;

use crate::app::music_app::MusicApp;
use crate::app::platform::app_state::AppState;
use crate::app::AppHandle;
use crate::controller::file_drop::drop_tracks::split_keep;
use crate::controller::shared::section_windows::tests::open;
use crate::models::albums::ViewMode;
use crate::models::app::Route;
use crate::models::file_drop::{DropKeep, DropSide, DropView};
use crate::models::layout::ToastKind;
use crate::models::playlists::FoundPlaylists;
use crate::service::file_drop::tests::{library_file, wav, Folder};

const LEFT: PointF = PointF { x: 300., y: 500. };
const RIGHT: PointF = PointF { x: 1200., y: 500. };

#[test]
fn a_followed_folder_is_not_followed_twice() {
    let keep = |folders: &[&str], files: &[&str]| DropKeep { library: 1, folders: folders.iter().map(|s| s.to_string()).collect(), files: files.iter().map(|s| s.to_string()).collect() };
    let followed = ["/music".to_string()];
    // Dossier nouveau : suivi ; le fichier d'à côté s'ajoute seul.
    assert_eq!(split_keep(keep(&["/new/A"], &["/new/A/1.flac", "/b.flac"]), &followed), (vec!["/new/A".into()], vec!["/b.flac".into()]));
    // Sous-dossier d'un dossier suivi : seuls ses fichiers manquants.
    assert_eq!(split_keep(keep(&["/music/A"], &["/music/A/1.flac"]), &followed), (vec![], vec!["/music/A/1.flac".into()]));
    // Le dossier suivi lui-même : réanalysé.
    assert_eq!(split_keep(keep(&["/music"], &["/music/1.flac"]), &followed), (vec!["/music".into()], vec![]));
}

/// L'application avec une base sans morceau, rangée dans `folder`.
fn app(runtime: &tokio::runtime::Runtime, folder: &Folder) -> HeadlessApp<MusicApp> {
    let pool = runtime.block_on(library_file(folder));
    let state = runtime.block_on(async {
        let mut state = AppState::new("sqlite::memory:").await.unwrap();
        state.pool = pool;
        state
    });
    open(ViewMode::Grid, Route::Home, |m: &mut MusicApp| {
        let app: &AppHandle = &m.backend.app;
        app.manage(state);
        m.data.profile = Some(serde_json::from_value(serde_json::json!({
            "id": 1, "name": "T", "avatar": null, "color": "#22c55e", "bio": null, "role": "Admin", "is_active": true, "created_at": "2026-01-01T00:00:00Z", "updated_at": null
        })).unwrap());
    })
}

/// Laisse les tâches finir, jusqu'à `done`.
fn wait(app: &mut HeadlessApp<MusicApp>, done: impl Fn(&MusicApp) -> bool) {
    for _ in 0..600 {
        // Les réponses du runtime arrivent par la boîte de l'application.
        app.run_tasks().unwrap();
        app.advance(Duration::from_millis(20)).unwrap();
        if done(app.app()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let m = app.app();
    panic!("rien n'est arrivé : {} titres en file, écran {:?}, messages {:?}", m.data.queue.tracks.len(), m.views.file_drop.as_ref().map(|d| d.preview.is_some()), m.views.toasts.list);
}

/// Sur la pile qu'il faut à une vue compilée sans optimisation.
fn run(test: fn(tokio::runtime::Runtime)) {
    let body = move || {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        test(runtime)
    };
    std::thread::Builder::new().stack_size(64 << 20).spawn(body).unwrap().join().unwrap();
}

#[test]
fn files_dragged_over_the_window_open_the_screen_then_join_the_queue() {
    run(|runtime| {
        let _guard = runtime.enter();
        let folder = Folder::new();
        for n in ["Album/10.wav", "Album/2.wav"] {
            folder.write(n, &wav());
        }
        let paths = [folder.0.join("Album")];
        let mut app = app(&runtime, &folder);
        assert!(app.drag_files(Over, &paths, LEFT).unwrap());
        assert_eq!(app.app().views.file_drop.as_ref().unwrap().side, DropSide::Left);
        assert!(app.texts().iter().any(|t| *t == "Album"), "le nom du dossier, tout de suite");
        app.drag_files(Over, &paths, RIGHT).unwrap();
        assert_eq!(app.app().views.file_drop.as_ref().unwrap().side, DropSide::Right);
        wait(&mut app, |m| m.views.file_drop.as_ref().unwrap().preview.is_some());
        app.drag_files(Leave, &paths, RIGHT).unwrap();
        assert!(app.app().views.file_drop.is_none());

        app.drag_files(Over, &paths, RIGHT).unwrap();
        assert!(app.drag_files(Drop, &paths, RIGHT).unwrap());
        assert!(app.app().views.file_drop.is_none());
        wait(&mut app, |m| !m.data.queue.tracks.is_empty() && !m.views.toasts.list.is_empty());
        let names: Vec<String> = app.app().data.queue.tracks.iter().map(|t| PathBuf::from(&t.path).file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["2.wav", "10.wav"]);
    });
}

#[test]
fn an_open_window_keeps_the_files_out() {
    run(|runtime| {
        let _guard = runtime.enter();
        let paths = [PathBuf::from("/m/Album")];
        let folder = Folder::new();
        let mut app = app(&runtime, &folder);
        app.update_app(|m| m.views.found_playlists = Some(FoundPlaylists { library: 5, found: None, checked: Default::default(), importing: false })).unwrap();
        assert!(!app.drag_files(Over, &paths, LEFT).unwrap());
        assert!(app.app().views.file_drop.is_none());
    });
}

#[test]
fn a_dropped_playlist_without_a_known_track_creates_nothing() {
    run(|runtime| {
        let _guard = runtime.enter();
        let folder = Folder::new();
        let paths = [folder.write("Vieux disque.m3u", b"/x/absent.mp3\n")];
        let mut app = app(&runtime, &folder);
        app.drag_files(Over, &paths, LEFT).unwrap();
        app.drag_files(Drop, &paths, LEFT).unwrap();
        wait(&mut app, |m| !m.views.toasts.list.is_empty());
        let toast = &app.app().views.toasts.list[0];
        assert!(toast.message.as_ref().unwrap().contains("Vieux disque.m3u"), "{toast:?}");
        let pool = app.app().backend.app.state::<AppState>().pool.clone();
        assert_eq!(runtime.block_on(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM playlists").fetch_one(&pool)).unwrap(), 0);
    });
}

#[test]
fn a_playlist_unknown_to_the_library_plays_its_files() {
    run(|runtime| {
        let _guard = runtime.enter();
        let folder = Folder::new();
        folder.write("Album/01.wav", &wav());
        let paths = [folder.write("Vieux disque.m3u", b"Album/01.wav\nabsent.flac\n")];
        let mut app = app(&runtime, &folder);
        app.drag_files(Over, &paths, LEFT).unwrap();
        wait(&mut app, |m| m.views.file_drop.as_ref().unwrap().preview.is_some());
        assert!(matches!(app.app().file_drop_view(), Some(DropView::Zones(z)) if !z.playlists), "proposé comme des morceaux");
        app.drag_files(Drop, &paths, LEFT).unwrap();
        wait(&mut app, |m| !m.data.queue.tracks.is_empty());
        let pool = app.app().backend.app.state::<AppState>().pool.clone();
        assert_eq!(runtime.block_on(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM playlists").fetch_one(&pool)).unwrap(), 0);
    });
}

#[test]
fn playlists_dropped_with_tracks_are_left_out_and_said_so() {
    run(|runtime| {
        let _guard = runtime.enter();
        let folder = Folder::new();
        folder.write("Album/01.wav", &wav());
        let paths = [folder.0.join("Album"), folder.write("Route 66.m3u", b"Album/01.wav\n")];
        let mut app = app(&runtime, &folder);
        app.drag_files(Over, &paths, LEFT).unwrap();
        app.drag_files(Drop, &paths, LEFT).unwrap();
        // Un message part après 2,5 s : on retient ceux qu'on a vus, l'un peut suivre l'autre.
        let (said, seen) = (Cell::new(false), Cell::new(0));
        wait(&mut app, |m| {
            let list = &m.views.toasts.list;
            said.set(said.get() || list.iter().any(|t| matches!(t.kind, ToastKind::Info)));
            seen.set(list.iter().map(|t| t.id + 1).max().unwrap_or(0).max(seen.get()));
            !m.data.queue.tracks.is_empty() && said.get() && seen.get() >= 2
        });
        let pool = app.app().backend.app.state::<AppState>().pool.clone();
        assert_eq!(runtime.block_on(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM playlists").fetch_one(&pool)).unwrap(), 0);
    });
}
