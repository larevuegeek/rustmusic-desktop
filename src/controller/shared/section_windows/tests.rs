use std::time::Duration;

use karbon_ui::navigation::History;
use karbon_ui::platform::headless::{HeadlessApp, HeadlessOptions};
use karbon_ui::ui::runtime::UiEvent;
use karbon_ui::ui::scene::{DrawCommand, PointF};

use crate::app::music_app::MusicApp;
use crate::app::AppHandle;
use crate::controller::playlists::playlist_detail::outside_library;
use crate::models::albums::ViewMode;
use crate::models::app::Route;
use crate::models::artists::ArtistPage;
use crate::models::shared::SectionWindows;
use crate::query::artist::artist_detail_row::ArtistDetailRow;
use crate::query::track::track_list_row::TrackListRow;

#[test]
fn the_top_of_the_page_is_built_first_then_one_row_per_section() {
    let w = SectionWindows::default();
    assert_eq!(w.range(0, 0, 5000, 1), 0..96);
    assert_eq!(w.range(0, 0, 40, 2), 0..40);
    assert_eq!(w.range(3, 90, 40, 3), 0..6, "ce qu'il reste du haut de page, en rangées entières");
    assert_eq!(w.range(9, 400, 40, 3), 0..3);
    assert_eq!(w.range(9, 400, 1, 3), 0..1);
}

#[test]
fn sections_left_behind_are_given_back() {
    let mut w = SectionWindows::default();
    for section in 0..10 {
        assert!(w.requested(section, 0..40, true, 100));
    }
    assert!(!w.requested(9, 0..40, true, 100), "rien de neuf");
    assert_eq!(w.recent, [9, 8]);
    assert_eq!(w.windows.len(), 2);
    assert_eq!(w.range(0, 500, 40, 1), 0..1);
    // Une seule section plus longue que la limite reste bâtie.
    assert!(w.requested(4, 0..300, true, 100));
    assert_eq!(w.range(4, 500, 400, 1), 0..300);
}

fn track(i: usize, album: usize) -> TrackListRow {
    let mut track = outside_library(&format!("/music/{i}.flac"), Some(&format!("Titre {i}.")), Some("Artiste"), Some(&format!("Album {album:03}")), Some(200.), None).unwrap();
    track.rating = Some(4.5);
    track.album_id = Some(format!("a{album:03}"));
    track
}

/// La page d'un artiste de `albums` albums de 12 titres, tous dépliés.
pub(crate) fn artist_with_open_albums(m: &mut MusicApp, albums: usize) {
    m.views.artist = Some(ArtistPage {
        id: "x".into(),
        artist: Some(ArtistDetailRow { id: "x".into(), name: "Artiste".into(), total_albums: albums as i64, total_tracks: 12 * albums as i64, total_duration: 0., thumbnail_path: None }),
        portrait: None,
        tracks: (0..12 * albums).map(|i| track(i, i / 12)).collect(),
        files: Vec::new(),
        albums: Vec::new(),
        similar: Vec::new(),
        composer: None,
        loading_tracks: true,
        loading_albums: true,
        error: false,
        sort: "album".into(),
        asc: true,
        open_items: Default::default(),
        windows: Default::default(),
    });
    let keys: Vec<String> = m.artist_groups().into_iter().map(|g| g.key).collect();
    assert_eq!(keys.len(), albums);
    m.views.artist.as_mut().unwrap().open_items = keys.into_iter().collect();
}

pub(crate) fn open(mode: ViewMode, route: Route, fill: impl FnOnce(&mut MusicApp)) -> HeadlessApp<MusicApp> {
    let (handle, events) = AppHandle::new();
    let mut music = MusicApp::new(handle, events);
    music.booting = false;
    music.views.view_mode = mode;
    music.history = History::new(route);
    fill(&mut music);
    let options = HeadlessOptions { width: 1440., height: 900., ..Default::default() };
    HeadlessApp::with_options(music, options).unwrap()
}

/// Les rangs des titres à l'écran.
pub(crate) fn shown(app: &HeadlessApp<MusicApp>) -> Vec<usize> {
    let mut l: Vec<usize> = app.texts().iter().filter_map(|t| t.strip_prefix("Titre ")?.strip_suffix('.')?.parse().ok()).collect();
    l.sort();
    l
}

fn scroll(app: &mut HeadlessApp<MusicApp>, delta_y: f32) {
    app.event(UiEvent::Scroll { position: PointF { x: 860., y: 500. }, delta_x: 0., delta_y }).unwrap();
    for _ in 0..12 {
        app.advance(Duration::from_millis(100)).unwrap();
    }
}

/// Un vrai clic sur le texte `wanted` le plus bas de l'écran.
pub(crate) fn click_text(app: &mut HeadlessApp<MusicApp>, wanted: &str) {
    // Le menu a fini de s'ouvrir.
    for _ in 0..5 {
        app.advance(Duration::from_millis(100)).unwrap();
    }
    let r = app
        .scene()
        .commands
        .iter()
        .filter_map(|c| match c {
            DrawCommand::Text { rect, text, .. } | DrawCommand::FontText { rect, text, .. } | DrawCommand::FormattedText { rect, text, .. }
                if **text == *wanted => Some(*rect),
            _ => None,
        })
        .max_by(|a, b| a.top.total_cmp(&b.top))
        .unwrap_or_else(|| panic!("« {wanted} » n'est pas à l'écran"));
    app.click_at(PointF { x: r.left + 4., y: (r.top + r.bottom) / 2. }).unwrap();
}

/// Sur la pile qu'il faut à une vue compilée sans optimisation.
pub(crate) fn run(test: impl FnOnce() + Send + 'static) {
    let test = || {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let _guard = runtime.enter();
        test();
    };
    std::thread::Builder::new().stack_size(64 << 20).spawn(test).unwrap().join().unwrap();
}

#[test]
fn a_playlist_of_five_thousand_tracks_opens_and_scrolls_to_its_end() {
    run(|| {
        for mode in [ViewMode::List, ViewMode::Grid] {
            let mut app = open(mode, Route::Playlist(1), |m| {
                m.playlist_page(Route::Playlist(1), "Longue".into(), String::new(), "#22c55e", "lucide:zap");
                let page = m.views.playlist.as_mut().unwrap();
                page.tracks = (0..5000).map(|i| track(i, i / 12)).collect();
                page.loading = false;
            });
            assert_eq!(shown(&app)[0], 0);
            scroll(&mut app, 20_000.);
            let middle = shown(&app);
            assert!(middle[0] > 100 && middle.len() >= 10, "{mode:?} : {middle:?}");
            scroll(&mut app, 1_000_000.);
            assert!(shown(&app).contains(&4999), "{mode:?} : {:?}", shown(&app));
        }
    });
}

#[test]
fn an_artist_with_every_album_open_scrolls_to_the_last_one() {
    run(|| {
        for mode in [ViewMode::List, ViewMode::Grid] {
            let mut app = open(mode, Route::Artist("x".into()), |m| artist_with_open_albums(m, 150));
            for _ in 0..30 {
                scroll(&mut app, 2_500.);
                assert!(shown(&app).len() >= 8, "{mode:?} : trou, {:?}", shown(&app));
            }
            scroll(&mut app, 1_000_000.);
            assert!(shown(&app).contains(&1799), "{mode:?} : {:?}", shown(&app));
        }
    });
}
