use super::panel;
use crate::controller::shared::list_window::CARDS;
use crate::models::shared::ListWindow;
use crate::entity::queue::queue_track::QueueTrack;
use crate::models::app::Status;
use crate::models::player::QueuePast;
use crate::query::queue::queue_state_row::QueueStateRow;

fn queue(len: usize, current: i32) -> QueueStateRow {
    QueueStateRow {
        profile_id: 1,
        current_index: current,
        is_shuffled: false,
        repeat_mode: "off".into(),
        radio_url: None,
        tracks: (0..len)
            .map(|i| QueueTrack {
                queue_id: format!("q{i}"),
                profile_id: 1,
                position: i as i32,
                path: format!("/music/{i}.flac"),
                title: format!("Titre {i}"),
                artist: (i % 2 == 0).then(|| "Nirvana".to_string()),
                duration: Some(222.),
                cover: None,
            })
            .collect(),
    }
}

#[test]
fn rows_follow_the_current_track_and_are_numbered_from_one() {
    let q = queue(5, 1);
    let view = panel(&q, q.tracks.get(1), Status::Playing, 0., &ListWindow::default(), &QueuePast::new(false));
    assert!(view.playing && !view.paused && view.has_tracks);
    assert_eq!(view.now_playing.as_ref().map(|n| n.title.as_str()), Some("Titre 1"));
    let rows: Vec<_> = view.upcoming.iter().map(|r| (r.index, r.rank.as_str(), r.queue_id.as_str())).collect();
    assert_eq!(rows, [(2, "1", "q2"), (3, "2", "q3"), (4, "3", "q4")]);
    assert_eq!(view.upcoming[0].artist, "Nirvana");
    assert!(view.upcoming_count.is_some());
}

#[test]
fn an_empty_queue_has_nothing_to_play_and_long_queues_are_windowed() {
    let empty = queue(0, -1);
    let view = panel(&empty, None, Status::Ready, 0., &ListWindow::default(), &QueuePast::new(false));
    assert!(!view.has_tracks && view.now_playing.is_none() && view.upcoming_count.is_none());

    let long = queue(1000, -1);
    let mut window = ListWindow::default();
    let view = panel(&long, None, Status::Paused, 0., &window, &QueuePast::new(false));
    assert!(view.paused);
    assert_eq!(view.upcoming.len(), CARDS);

    // Plus bas dans la file : les rangs restent ceux de la file entière.
    window.jump(500);
    let view = panel(&long, None, Status::Paused, 0., &window, &QueuePast::new(false));
    let first = &view.upcoming[0];
    assert_eq!((first.index, first.rank.clone()), (window.start, (window.start + 1).to_string()));
}

#[test]
fn a_shorter_queue_under_a_scrolled_window_still_shows_its_end() {
    let mut window = ListWindow::default();
    window.jump(800);
    let view = panel(&queue(30, -1), None, Status::Paused, 0., &window, &QueuePast::new(false));
    assert_eq!(view.upcoming.len(), 30);
}

#[test]
fn the_following_track_obeys_the_repeat_mode() {
    use super::following_index;
    assert_eq!(following_index(1, 3, "off"), Some(2));
    assert_eq!(following_index(2, 3, "off"), None, "fin de file");
    assert_eq!(following_index(2, 3, "all"), Some(0), "retour au début");
    assert_eq!(following_index(1, 3, "all"), Some(2));
    assert_eq!(following_index(1, 3, "one"), Some(1), "le même");
    assert_eq!(following_index(-1, 3, "off"), None, "rien en cours");
    assert_eq!(following_index(0, 0, "all"), None, "file vide");
}

#[test]
fn shuffling_keeps_every_track_once_with_the_current_one_first() {
    use super::shuffled;
    let tracks = queue(50, 7).tracks;
    let mixed = shuffled(&tracks, Some(7));
    assert_eq!(mixed[0].queue_id, "q7", "le morceau en cours en tête");
    let mut ids: Vec<_> = mixed.iter().map(|t| t.queue_id.clone()).collect();
    assert_ne!(ids, tracks.iter().map(|t| t.queue_id.clone()).collect::<Vec<_>>(), "mélangée");
    assert!(mixed.iter().enumerate().all(|(i, t)| t.position == i as i32), "positions renumérotées");
    ids.sort();
    let mut all: Vec<_> = tracks.iter().map(|t| t.queue_id.clone()).collect();
    all.sort();
    assert_eq!(ids, all, "aucune piste perdue ni doublée");
}

#[test]
fn leaving_shuffle_restores_the_order_with_later_changes() {
    use super::{shuffled, unshuffled};
    let original = queue(5, 0).tracks;
    let mut current = shuffled(&original, Some(2));
    current.retain(|t| t.queue_id != "q4");
    let mut added = original[0].clone();
    added.queue_id = "q9".into();
    current.push(added);
    let back: Vec<_> = unshuffled(&original, &current).into_iter().map(|t| t.queue_id).collect();
    assert_eq!(back, ["q0", "q1", "q2", "q3", "q9"]);
}

#[test]
fn the_subtitle_adds_the_total_length_when_durations_are_known() {
    let q = queue(5, 0);
    let view = panel(&q, q.tracks.first(), Status::Playing, 0., &ListWindow::default(), &QueuePast::new(false));
    // 5 × 222 s = 18,5 min, arrondi à la minute.
    assert!(view.count.ends_with(&format!(" · {}", karbon_ui::intl::duration(1110.))), "{}", view.count);
    let mut bare = queue(2, 0);
    bare.tracks.iter_mut().for_each(|t| t.duration = None);
    let view = panel(&bare, None, Status::Ready, 0., &ListWindow::default(), &QueuePast::new(false));
    assert!(!view.count.contains('·'), "{}", view.count);
}

#[test]
fn the_subtitle_counts_down_as_the_queue_plays() {
    // #96 : 5 titres, le 3e en cours depuis 100 s → 3 titres, 3 × 222 − 100 = 566 s.
    let q = queue(5, 2);
    let view = panel(&q, q.tracks.get(2), Status::Playing, 100., &ListWindow::default(), &QueuePast::new(false));
    let expected = karbon_ui::intl::t_count(3, "queue_panel.tracks_one", "queue_panel.tracks_n");
    assert_eq!(view.count, format!("{expected} · {}", karbon_ui::intl::duration(566.)));
    // Rien en cours : toute la file, sans rien déduire.
    let idle = queue(4, -1);
    let view = panel(&idle, None, Status::Ready, 50., &ListWindow::default(), &QueuePast::new(false));
    assert_eq!(view.count, format!("{} · {}", karbon_ui::intl::t_count(4, "queue_panel.tracks_one", "queue_panel.tracks_n"), karbon_ui::intl::duration(888.)));
}

#[test]
fn the_previous_tracks_show_only_unfolded_and_end_at_the_current_one() {
    let q = queue(200, 150);
    let current = q.tracks.get(150);
    let folded = panel(&q, current, Status::Playing, 0., &ListWindow::default(), &QueuePast::new(false));
    assert!(folded.past.rows.is_empty() && !folded.past.open && !folded.past.follow);
    assert_eq!(folded.past.label, Some(karbon_ui::intl::t_count(150, "queue_panel.upcoming_one", "queue_panel.upcoming_n")));

    let mut past = QueuePast::new(true);
    past.window.tail(150);
    let view = panel(&q, current, Status::Playing, 0., &ListWindow::default(), &past);
    let (first, last) = (view.past.rows.first().unwrap(), view.past.rows.last().unwrap());
    assert_eq!((last.index, last.rank.as_str()), (149, "\u{2212}1"));
    assert_eq!((first.index, view.past.total), (view.past.shown_from, 150));
    assert!(view.past.follow);
    assert_eq!(view.upcoming[0].rank, "1");
}

#[test]
fn nothing_comes_before_the_first_track_nor_without_a_current_one() {
    for current in [-1, 0, 9] {
        let view = panel(&queue(5, current), None, Status::Ready, 0., &ListWindow::default(), &QueuePast::new(true));
        assert!(view.past.label.is_none() && !view.past.open, "{current}");
    }
}
