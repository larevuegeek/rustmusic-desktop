use std::time::Duration;

use karbon_ui::intl::t;
use karbon_ui::platform::headless::HeadlessApp;

use crate::app::music_app::MusicApp;
use crate::app::platform::app_state::AppState;
use crate::controller::shared::section_windows::tests::{click_text, open, run};
use crate::models::albums::ViewMode;
use crate::models::app::{Msg, Route};
use crate::models::layout::PopinBody;
use crate::models::playlists::{Node, SmartForm, SmartMsg};

const ID: i64 = 987_654_321_001;
/// Le tag le plus rare de la bibliothèque, choisi dans la règle.
const RULES: &str = r#"{"match":"all","rules":[{"field":"tag:custom:TAG_0899","op":"is","value":"x"}],"limit":{"count":10,"sort":"tag:custom:TAG_0898","desc":true}}"#;

/// Une bibliothèque où 900 tags différents se rencontrent, et une playlist intelligente.
fn app(runtime: &tokio::runtime::Runtime) -> HeadlessApp<MusicApp> {
    crate::app::resources::translations::set_language("fr");
    // TAG_0000 est partout, TAG_0899 dans un seul morceau.
    let tags = |track: usize| (0..900 - track * 100).map(|n| format!(r#"["TAG_{n:04}","x"]"#)).collect::<Vec<_>>().join(",");
    let (state, playlists, libraries) = runtime.block_on(async {
        let state = AppState::new("sqlite::memory:").await.unwrap();
        for sql in [
            "INSERT OR IGNORE INTO profil (id, name) VALUES (1, 'T')",
            "INSERT OR IGNORE INTO library (id, profil_id, name) VALUES (1, 1, 'L')",
            "INSERT INTO artists (id, name, name_normalized, sort_name) VALUES ('ar', 'A', 'a', 'A')",
        ] {
            sqlx::query(sql).execute(&state.pool).await.unwrap();
        }
        for track in 0..3 {
            sqlx::query("INSERT INTO library_files (id, library_id, path, filename) VALUES ('f' || ?1, 1, '/m/' || ?1 || '.flac', 'x')").bind(track as i64).execute(&state.pool).await.unwrap();
            sqlx::query("INSERT INTO library_tracks (id, library_id, file_id, artist_id, title, title_normalized, tags) VALUES ('t' || ?1, 1, 'f' || ?1, 'ar', 'x', 'x', ?2)")
                .bind(track as i64)
                .bind(format!(r#"{{"custom_tags":[{}]}}"#, tags(track)))
                .execute(&state.pool)
                .await
                .unwrap();
        }
        sqlx::query("INSERT INTO playlists (id, profil_id, name, is_smart, rules) VALUES (?, 1, 'Essai', 1, ?)").bind(ID).bind(RULES).execute(&state.pool).await.unwrap();
        let playlists = crate::repository::playlist::playlist_repository::PlaylistRepository::find_all_by_profile_id(&state.pool, 1, None).await.unwrap();
        let libraries = crate::repository::library::library_repository::LibraryRepository::find_all(&state.pool).await.unwrap();
        (state, playlists, libraries)
    });
    open(ViewMode::Grid, Route::Home, |m| {
        m.backend.app.manage(state);
        m.data.playlists = playlists;
        m.data.libraries = libraries;
    })
}

fn shown(app: &HeadlessApp<MusicApp>) -> Option<&SmartForm> {
    match app.app().views.popin.as_ref().map(|p| &p.body) {
        Some(PopinBody::Smart(f)) if f.vocab.is_some() => Some(f),
        _ => None,
    }
}

fn form(app: &mut HeadlessApp<MusicApp>, id: Option<i64>) -> SmartForm {
    app.send(Msg::Smart(SmartMsg::Open(id, false))).unwrap();
    for _ in 0..300 {
        app.run_tasks().unwrap();
        app.advance(Duration::from_millis(20)).unwrap();
        if let Some(f) = shown(app) {
            return f.clone();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("les champs n'arrivent pas");
}

/// Plus de 512 champs : karbon-ui refusait la fenêtre, qui restait sur son sablier (#137).
#[test]
fn a_library_with_hundreds_of_tags_still_opens_the_editor() {
    run(|| {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let mut app = app(&runtime);
        form(&mut app, None);
        click_text(&mut app, &t("smart.create_cta"));
        assert_eq!(shown(&app).unwrap().error, Some(t("smart.name_required")), "la fenêtre répond");
    });
}

/// Modifier une playlist : ses tags restent proposés, aussi rares soient-ils.
#[test]
fn the_tags_of_a_playlist_are_always_offered() {
    run(|| {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let mut app = app(&runtime);
        let f = form(&mut app, Some(ID));
        let row = f.tree().nodes.into_iter().next().unwrap().rule.unwrap();
        assert_eq!(row.fields[row.field as usize], "TAG_0899");
        let (labels, sort) = f.sort_options();
        assert_eq!(labels[sort as usize], "TAG_0898");
        assert!(labels.iter().any(|l| l == "TAG_0000"), "les tags les plus fréquents d'abord");
        click_text(&mut app, &t("common.save"));
        assert!(matches!(&f.group.rules[0], Node::Rule { field, .. } if field == "tag:custom:TAG_0899"));
    });
}

/// L'année se compare (« entre 1945 et 1969 ») sans perdre ses opérateurs de texte (#136).
#[test]
fn a_year_range_takes_one_condition() {
    run(|| {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let mut app = app(&runtime);
        let f = form(&mut app, None);
        let vocab = f.vocab.as_ref().unwrap();
        let year = vocab.fields.iter().position(|f| f.key == "year").unwrap();
        let ops: Vec<&str> = vocab.ops_for("year").iter().map(|o| o.key.as_str()).collect();
        for op in ["gt", "gte", "lt", "lte", "between", "is", "is_not", "contains", "not_contains", "starts_with", "ends_with", "is_empty", "is_not_empty", "in_top_played"] {
            assert!(ops.contains(&op), "{op} manque : {ops:?}");
        }
        let between = ops.iter().position(|o| *o == "between").unwrap();
        for msg in [SmartMsg::Field(vec![0], year as u64), SmartMsg::Op(vec![0], between as u64), SmartMsg::Low(vec![0], "1945".into()), SmartMsg::High(vec![0], "1969".into())] {
            app.send(Msg::Smart(msg)).unwrap();
        }
        let f = shown(&app).unwrap();
        assert_eq!(f.group.to_json()["rules"][0], serde_json::json!({ "field": "year", "op": "between", "value": [1945.0, 1969.0] }));
        let row = f.tree().nodes.into_iter().next().unwrap().rule.unwrap();
        assert_eq!((row.arity, row.low.as_str(), row.high.as_str()), (2, "1945", "1969"));
    });
}
