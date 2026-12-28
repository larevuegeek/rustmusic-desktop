use super::*;
use std::sync::atomic::AtomicU8;
use std::sync::RwLock;

const RATE: u32 = 1_000;
const CH: usize = 2;

/// Un titre de `frames` images : chaque échantillon dit sa place.
fn track(frames: usize) -> Vec<f32> {
    (0..frames * CH).map(|i| i as f32).collect()
}

fn looped(range: Option<(f64, Option<f64>)>) -> TrackLoop {
    let l = TrackLoop::new(RATE);
    l.set_ended(true);
    l.set(range);
    l
}

/// Lit `frames` images par tampons de `chunk` images ; rend la suite des images jouées.
fn play(l: &TrackLoop, fb: &[f32], cursor: &AtomicUsize, frames: usize, chunk: usize) -> Vec<usize> {
    let mut heard = Vec::new();
    while heard.len() < frames {
        let mut out = vec![-1.0; chunk * CH];
        let n = l.read(fb, cursor, &mut out, CH);
        assert_eq!(n % CH, 0, "une image serait coupée en deux");
        for image in out[..n].chunks(CH) {
            assert_eq!(image[1], image[0] + 1.0, "canaux décalés");
            heard.push(image[0] as usize / CH);
        }
        if n < out.len() {
            break;
        }
    }
    heard.truncate(frames);
    heard
}

/// La suite attendue : du départ à B, puis A..B sans fin.
fn expected(from: usize, a: usize, b: usize, frames: usize) -> Vec<usize> {
    (from..b).chain((a..b).cycle()).take(frames).collect()
}

#[test]
fn b_goes_back_to_a_to_the_exact_frame() {
    let fb = track(10_000);
    // Tampons plus courts, à cheval, plus longs que la boucle, et tombant pile sur B.
    for chunk in [1, 7, 512, 1_500, 4_000, 3_700] {
        let l = looped(Some((1.234, Some(3.7))));
        let cursor = AtomicUsize::new(0);
        assert_eq!(play(&l, &fb, &cursor, 12_000, chunk), expected(0, 1_234, 3_700, 12_000), "tampon de {chunk}");
    }
}

#[test]
fn an_open_end_loops_from_the_end_of_the_track() {
    let fb = track(5_000);
    let l = looped(Some((2.0, None)));
    assert_eq!(play(&l, &fb, &AtomicUsize::new(0), 20_000, 700), expected(0, 2_000, 5_000, 20_000));
    // B réglé au-delà de la vraie fin : la fin du titre en tient lieu.
    let l = looped(Some((2.0, Some(5.4))));
    assert_eq!(play(&l, &fb, &AtomicUsize::new(0), 20_000, 700), expected(0, 2_000, 5_000, 20_000));
}

#[test]
fn an_open_end_waits_for_the_decoder() {
    let fb = track(3_000);
    let l = looped(Some((1.0, None)));
    l.set_ended(false);
    let cursor = AtomicUsize::new(2_900 * CH);
    assert_eq!(play(&l, &fb, &cursor, 500, 500).len(), 100, "le tampon n'est pas la fin du titre");
    assert!(!l.holds(3_000));
    l.set_ended(true);
    assert!(l.holds(3_000));
    assert_eq!(play(&l, &fb, &cursor, 10, 10), (1_000..1_010).collect::<Vec<_>>());
}

#[test]
fn a_jump_after_b_plays_to_the_end_then_comes_back() {
    let fb = track(6_000);
    let l = looped(Some((1.0, Some(3.0))));
    let cursor = AtomicUsize::new(0);
    play(&l, &fb, &cursor, 10, 10);
    cursor.store(4_000 * CH, Ordering::Relaxed);
    let heard = play(&l, &fb, &cursor, 6_000, 333);
    let want: Vec<usize> = (4_000..6_000).chain((1_000..3_000).cycle()).take(6_000).collect();
    assert_eq!(heard, want);
}

#[test]
fn a_loop_can_be_set_moved_and_removed_while_playing() {
    let fb = track(10_000);
    let l = looped(None);
    let cursor = AtomicUsize::new(0);
    assert_eq!(play(&l, &fb, &cursor, 2_050, 50).last(), Some(&2_049));
    // « B ici » : la lecture l'a dépassé de 50 ms, elle revient tout de suite.
    l.set(Some((0.5, Some(2.0))));
    assert_eq!(play(&l, &fb, &cursor, 100, 100), (500..600).collect::<Vec<_>>());
    // B avancé loin derrière la lecture : le titre va à sa fin.
    cursor.store(5_000 * CH, Ordering::Relaxed);
    l.set(Some((0.5, Some(1.6))));
    assert_eq!(play(&l, &fb, &cursor, 100, 100), (5_000..5_100).collect::<Vec<_>>());
    // B repoussé : la boucle suit.
    cursor.store(1_500 * CH, Ordering::Relaxed);
    l.set(Some((1.0, Some(4.0))));
    assert_eq!(play(&l, &fb, &cursor, 4_000, 256), expected(1_500, 1_000, 4_000, 4_000));
    // Retirée : plus aucun retour.
    cursor.store(3_990 * CH, Ordering::Relaxed);
    l.set(None);
    assert_eq!(play(&l, &fb, &cursor, 100, 64), (3_990..4_090).collect::<Vec<_>>());
}

/// Après un saut lointain, le début n'est pas décodé : jamais de zéros joués à sa place.
#[test]
fn a_not_decoded_yet_never_plays_the_hole() {
    let mut fb = track(10_000);
    fb[..5_000 * CH].fill(-9.0);
    let l = looped(Some((1.0, Some(6.0))));
    l.set_hole(0, 5_000);
    let cursor = AtomicUsize::new(5_900 * CH);
    // B passé : la suite plutôt que du vide.
    assert_eq!(play(&l, &fb, &cursor, 300, 100), (5_900..6_200).collect::<Vec<_>>());
    // Le début arrive, avec de l'avance : retour à A.
    fb = track(10_000);
    l.set_hole(1_100, 5_000);
    assert_eq!(play(&l, &fb, &cursor, 100, 100), (6_200..6_300).collect::<Vec<_>>(), "pas assez d'avance");
    l.set_hole(1_300, 5_000);
    assert_eq!(play(&l, &fb, &cursor, 100, 100), (1_000..1_100).collect::<Vec<_>>());
    // Trou comblé : la boucle redevient exacte.
    l.set_hole(5_000, 5_000);
    cursor.store(5_950 * CH, Ordering::Relaxed);
    assert_eq!(play(&l, &fb, &cursor, 100, 100), expected(5_950, 1_000, 6_000, 100));
}

#[test]
fn a_seek_drops_a_pending_return() {
    let fb = track(10_000);
    let l = looped(Some((1.0, Some(6.0))));
    l.set_hole(0, 5_000);
    let cursor = AtomicUsize::new(5_990 * CH);
    play(&l, &fb, &cursor, 100, 100);
    l.sought();
    cursor.store(7_000 * CH, Ordering::Relaxed);
    l.set_hole(0, 0);
    assert_eq!(play(&l, &fb, &cursor, 50, 50), (7_000..7_050).collect::<Vec<_>>());
}

#[test]
fn the_start_is_wanted_only_when_the_loop_needs_it() {
    let l = looped(Some((1.0, Some(6.0))));
    assert!(l.needs_start(5_500, 5_000, 6_300));
    assert!(!l.needs_start(5_500, 5_000, 6_100), "B pas encore décodé");
    assert!(!l.needs_start(6_500, 5_000, 8_000), "lecture partie après B");
    assert!(!l.needs_start(5_500, 800, 8_000), "A déjà là");
    l.set(None);
    assert!(!l.needs_start(5_500, 5_000, 8_000));
}

#[test]
fn points_outside_the_track_do_nothing() {
    let fb = track(3_000);
    for range in [Some((8.0, None)), Some((2.9, None)), Some((1.0, Some(0.5)))] {
        let l = looped(range);
        assert!(!l.holds(3_000), "{range:?}");
        assert_eq!(play(&l, &fb, &AtomicUsize::new(0), 9_000, 512).len(), 3_000, "{range:?}");
    }
}

fn shared(data: Vec<f32>) -> SymphoniaSharedState {
    SymphoniaSharedState {
        full_buffer_data: Arc::new(RwLock::new(data.into())),
        full_buffer_cursor: Arc::default(),
        is_full_buffer_ready: Arc::default(),
        current_source: Arc::new(AtomicU8::new(0)),
        seek_flush: Arc::default(),
        pending_seek_frames: Arc::new(AtomicUsize::new(usize::MAX)),
        output_channels: CH as u16,
        promotion_armed: Arc::default(),
        loops: Arc::new(TrackLoop::new(RATE)),
    }
}

/// B atteint avant la bascule sur le tampon complet (décodeur tout juste devant la lecture).
#[test]
fn b_is_exact_even_on_the_decoder_ring() {
    let s = shared(track(1_600));
    s.loops.set(Some((0.2, Some(1.3))));
    let position = AtomicUsize::new(0);
    let mut fed = 0;
    let mut heard = Vec::new();
    for _ in 0..30 {
        let mut out = vec![0.0; 100 * CH];
        let n = read_source(&s, &position, &mut out, |buf| {
            for x in buf.iter_mut() {
                *x = fed as f32;
                fed += 1;
            }
            buf.len()
        });
        assert_eq!(n, out.len());
        heard.extend(out.chunks(CH).map(|f| f[0] as usize / CH));
    }
    assert_eq!(heard, expected(0, 200, 1_300, 3_000));
    assert_eq!(s.current_source.load(Ordering::Relaxed), 1);
    assert_eq!(position.load(Ordering::Relaxed), heard.last().unwrap() + 1, "la position suit le retour à A");
}

fn range(path: &str, start: f64, end: Option<f64>) -> Option<LoopRange> {
    Some(LoopRange { path: path.into(), start, end })
}

/// La boucle ne vaut que pour son titre, posée avant ou pendant sa lecture.
#[test]
fn a_loop_belongs_to_its_track() {
    let bounds = Arc::new(TrackLoop::new(RATE));
    let mut r = Registry { wanted: None, playing: None };
    r.want(range("a", 1.0, Some(3.0)), false);
    r.playing = Some(("a".into(), bounds.clone()));
    r.apply();
    assert_eq!(bounds.span(9_000), Some((1_000, Some(3_000))));
    r.want(range("b", 2.0, None), false);
    assert_eq!(bounds.span(9_000), None);
    // Titre enchaîné par le rappel audio, pas encore suivi : l'ancien ne reçoit rien.
    r.want(range("a", 1.0, None), true);
    assert_eq!(bounds.span(9_000), None);
    r.want(range("b", 2.0, Some(4.0)), true);
    r.playing = Some(("b".into(), bounds.clone()));
    r.apply();
    assert_eq!(bounds.span(9_000), Some((2_000, Some(4_000))));
    r.want(None, false);
    assert_eq!(bounds.span(9_000), None);
}
