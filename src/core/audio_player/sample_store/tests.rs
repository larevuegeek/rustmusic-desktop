use super::*;

fn ramp(from: usize, n: usize) -> Vec<f32> {
    (from..from + n).map(|i| (i % 65_521) as f32).collect()
}

fn read(store: &SampleStore, pos: usize, n: usize) -> Vec<f32> {
    let mut out = vec![-1.0; n];
    store.copy_to(pos, &mut out);
    out
}

#[test]
fn growing_never_moves_what_is_already_there() {
    let mut store = SampleStore::default();
    store.extend_from_slice(&ramp(0, 1_000));
    let page = store.pages[0].as_ref().unwrap().as_ptr();
    for i in 0..300 {
        store.extend_from_slice(&ramp(1_000 + i * 7_777, 7_777));
    }
    assert_eq!(store.pages[0].as_ref().unwrap().as_ptr(), page, "le début a été recopié");
    assert_eq!(store.len(), 1_000 + 300 * 7_777);
    assert_eq!(store.to_vec(), ramp(0, store.len()));
    assert_eq!(read(&store, PAGE - 3, 10), ramp(PAGE - 3, 10), "à cheval sur deux pages");
}

#[test]
fn a_released_start_keeps_the_indices_and_the_memory_bounded() {
    let mut store = SampleStore::default();
    let mut most = 0;
    for i in 0..40 {
        store.extend_from_slice(&ramp(i * PAGE, PAGE));
        store.release_before(((i + 1) * PAGE).saturating_sub(3 * PAGE + 10));
        most = most.max(store.held());
    }
    assert!(most <= 5 * PAGE, "{} pages gardées", most / PAGE);
    assert_eq!(store.len(), 40 * PAGE);
    assert_eq!(store.start(), 36 * PAGE);
    assert_eq!(read(&store, 36 * PAGE, 4 * PAGE), ramp(36 * PAGE, 4 * PAGE));
    assert!(read(&store, 0, 100).iter().all(|s| *s == 0.0), "ce qui n'est plus là se lit en silence");
}

#[test]
fn a_far_start_is_filled_afterwards() {
    let mut store = SampleStore::default();
    drop(store.restart(5 * PAGE + 12));
    store.extend_from_slice(&ramp(5 * PAGE + 12, 100));
    assert_eq!((store.start(), store.len(), store.held()), (5 * PAGE + 12, 5 * PAGE + 112, PAGE));
    let start = ramp(0, 5 * PAGE + 12);
    for (i, part) in start.chunks(10_000).enumerate() {
        store.write(i * 10_000, part);
    }
    assert_eq!(store.len(), 5 * PAGE + 112);
    assert_eq!(store.to_vec(), ramp(0, 5 * PAGE + 112));
}

#[test]
fn a_reused_page_carries_nothing_from_the_past() {
    let mut store = SampleStore::default();
    store.extend_from_slice(&vec![9.0; 2 * PAGE]);
    assert!(store.release_before(PAGE));
    drop(store.restart(10 * PAGE + 50));
    store.extend_from_slice(&[1.0]);
    assert_eq!(read(&store, 10 * PAGE + 48, 4), [0.0, 0.0, 1.0, 0.0]);
}

#[test]
fn closing_takes_the_store_from_its_decoder() {
    let mut store = SampleStore::owned_by(7);
    store.extend_from_slice(&[1.0; 10]);
    drop(store.close());
    assert_eq!((store.owner(), store.len(), store.held()), (0, 0, 0));
}
