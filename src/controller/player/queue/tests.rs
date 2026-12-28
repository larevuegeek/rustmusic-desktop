use crate::app::music_app::MusicApp;
use crate::app::AppHandle;
use crate::entity::queue::queue_track::QueueTrack;
use crate::query::queue::queue_state_row::QueueStateRow;

fn track(id: &str) -> QueueTrack {
    QueueTrack { queue_id: id.into(), profile_id: 1, position: 0, path: format!("/m/{id}.flac"), title: id.into(), artist: None, duration: None, cover: None }
}

/// Ce que la base rend : l'ancienne file.
fn saved(profile: i64) -> QueueStateRow {
    QueueStateRow { profile_id: profile, current_index: -1, is_shuffled: false, repeat_mode: "off".into(), radio_url: None, tracks: vec![track("ancien")] }
}

fn ids(m: &MusicApp) -> Vec<&str> {
    m.data.queue.tracks.iter().map(|t| t.queue_id.as_str()).collect()
}

/// Musique lancée pendant que la base rend l'ancienne file (lancement, fin d'analyse) : elle reste.
#[test]
fn a_late_reload_does_not_replace_the_queue_on_screen() {
    // Les écritures attendent : rien ne fait avancer ce runtime.
    let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let _guard = runtime.enter();
    let (handle, events) = AppHandle::new();
    let mut m = MusicApp::new(handle, events);
    m.data.profile = Some(serde_json::from_value(serde_json::json!({
        "id": 1, "name": "T", "avatar": null, "color": "#22c55e", "bio": null, "role": "Admin", "is_active": true, "created_at": "2026-01-01T00:00:00Z", "updated_at": null
    })).unwrap());

    let mark = m.queue_mark();
    assert!(m.queue_loaded(saved(1), mark), "rien n'a changé");
    assert_eq!(ids(&m), ["ancien"]);

    let mark = m.queue_mark();
    m.data.queue.tracks.clear();
    m.enqueue(vec![track("nouveau")]);
    assert!(!m.queue_loaded(saved(1), mark), "changée après la demande");
    let mark = m.queue_mark();
    assert!(!m.queue_loaded(saved(1), mark), "changée avant, pas encore écrite");
    assert_eq!(ids(&m), ["nouveau"]);

    assert!(m.queue_loaded(saved(2), mark), "la file d'un autre profil");
    assert_eq!(ids(&m), ["ancien"]);
}
