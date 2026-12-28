use crate::app::music_app::MusicApp;
use crate::app::AppHandle;
use crate::core::system::eco_mode;

/// Le mode économe coupe les effets choisis, puis les rend tels quels.
#[test]
fn eco_mode_overrides_the_effects_and_gives_them_back() {
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let _guard = runtime.enter();
    let (handle, events) = AppHandle::new();
    let mut app = MusicApp::new(handle, events);
    app.data.settings.insert("now_playing_backdrop".into(), "cover".into());
    app.data.settings.insert("now_playing_motion".into(), "shutters".into());
    let effects = |app: &MusicApp| (app.eco_mode(), app.stage_on_cover(), app.stage_fade());
    assert_eq!(effects(&app), (false, true, false));

    app.set_setting(eco_mode::KEY, "true");
    assert_eq!(effects(&app), (true, false, true));
    let rows: Vec<_> = app.settings_appearance().into_iter().flat_map(|g| g.rows).collect();
    let row = |key: &str| rows.iter().find(|r| r.key == key);
    assert!(row("now_playing_backdrop").is_some_and(|r| r.disabled) && row("now_playing_motion").is_some_and(|r| r.disabled));
    assert!(row("eco_restart").is_some(), "les animations attendent le prochain démarrage");
    assert_eq!(app.data.setting("now_playing_backdrop"), Some("cover"));

    app.set_setting(eco_mode::KEY, "false");
    assert_eq!(effects(&app), (false, true, false));
    assert!(!app.settings_appearance().into_iter().flat_map(|g| g.rows).any(|r| r.key == "eco_restart" || r.key == "now_playing_backdrop" && r.disabled));
}
