use super::*;
use crate::entity::queue::queue_track::QueueTrack;

/// Des titres « a », « b »… avec le titre `current` en cours.
fn queue(names: &str, current: i32) -> QueueStateRow {
    QueueStateRow {
        profile_id: 1,
        current_index: current,
        is_shuffled: false,
        repeat_mode: "off".into(),
        radio_url: None,
        tracks: names
            .chars()
            .map(|c| QueueTrack {
                queue_id: c.to_string(),
                profile_id: 1,
                position: 0,
                path: c.to_string(),
                title: c.to_string(),
                artist: None,
                duration: None,
                cover: None,
            })
            .collect(),
    }
}

/// L'ordre après avoir lâché `source` avant (`<`) ou après (`>`) `target`.
fn after_drop(names: &str, current: i32, source: &str, side: char, target: &str) -> String {
    let mut q = queue(names, current);
    if let Some((from, to)) = dropped(&q, drag_key(source), drag_key(target), side == '>') {
        move_track(&mut q, from, to);
    }
    assert_eq!(q.current_index, current);
    q.tracks.iter().map(|t| t.title.as_str()).collect()
}

#[test]
fn a_track_moves_to_the_start_the_middle_and_the_end() {
    assert_eq!(after_drop("abcdef", 1, "e", '<', "c"), "abecdf");
    assert_eq!(after_drop("abcdef", 1, "c", '>', "e"), "abdecf");
    assert_eq!(after_drop("abcdef", 1, "f", '<', "e"), "abcdfe");
    assert_eq!(after_drop("abcdef", 1, "c", '>', "f"), "abdefc");
    // Sans titre en cours, toute la file se réordonne.
    assert_eq!(after_drop("abc", -1, "c", '<', "a"), "cab");
}

#[test]
fn a_drop_next_to_itself_changes_nothing() {
    let q = queue("abcdef", 1);
    assert_eq!(dropped(&q, drag_key("d"), drag_key("c"), true), None);
    assert_eq!(dropped(&q, drag_key("d"), drag_key("e"), false), None);
}

#[test]
fn the_current_track_and_the_previous_ones_never_move() {
    assert_eq!(after_drop("abcdef", 2, "c", '>', "e"), "abcdef");
    assert_eq!(after_drop("abcdef", 2, "a", '>', "e"), "abcdef");
    // La lecture a avancé jusqu'à la cible pendant le geste : juste après elle.
    assert_eq!(after_drop("abcdef", 2, "e", '<', "c"), "abcedf");
    assert_eq!(after_drop("abcdef", 2, "e", '<', "a"), "abcedf");
    assert_eq!(after_drop("abcdef", 2, "z", '<', "d"), "abcdef");
}

#[test]
fn the_menu_moves_by_one_or_to_the_front() {
    let q = queue("abcdef", 1);
    assert_eq!(shifted(&q, "e", QueueShift::Next), Some((4, 2)));
    assert_eq!(shifted(&q, "e", QueueShift::Up), Some((4, 3)));
    assert_eq!(shifted(&q, "e", QueueShift::Down), Some((4, 5)));
    assert_eq!(shifted(&q, "c", QueueShift::Up), None);
    assert_eq!(shifted(&q, "f", QueueShift::Down), None);
    assert_eq!(shifted(&q, "b", QueueShift::Down), None, "titre en cours");
}
