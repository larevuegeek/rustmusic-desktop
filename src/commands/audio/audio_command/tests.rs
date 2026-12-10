use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use super::NextRequests;

/// Comme `set_next_track` : numéro pris, préparation attendue (`gate`), puis application.
async fn announce(requests: Arc<NextRequests>, path: Option<&str>, gate: tokio::sync::oneshot::Receiver<()>, applied: Arc<Mutex<Vec<Option<PathBuf>>>>) -> bool {
    let path = path.map(PathBuf::from);
    let request = requests.begin(path.clone());
    let _ = gate.await;
    requests.finish(request, || applied.lock().unwrap().push(path))
}

#[tokio::test]
async fn a_slow_preparation_never_overrides_a_newer_next() {
    let requests = Arc::new(NextRequests::new());
    let applied = Arc::new(Mutex::new(Vec::new()));

    // A demandé d'abord mais préparé lentement, B ensuite et prêt aussitôt.
    let (open_a, gate_a) = tokio::sync::oneshot::channel();
    let (open_b, gate_b) = tokio::sync::oneshot::channel();
    let a = tokio::spawn(announce(requests.clone(), Some("remote://1/al/a"), gate_a, applied.clone()));
    while requests.wanted().is_none() {
        tokio::task::yield_now().await;
    }
    let b = tokio::spawn(announce(requests.clone(), Some("remote://1/al/b"), gate_b, applied.clone()));
    while requests.wanted() != Some(PathBuf::from("remote://1/al/b")) {
        tokio::task::yield_now().await;
    }
    open_b.send(()).unwrap();
    assert!(b.await.unwrap());
    open_a.send(()).unwrap();
    assert!(!a.await.unwrap());
    assert_eq!(*applied.lock().unwrap(), vec![Some(PathBuf::from("remote://1/al/b"))]);
    assert_eq!(requests.wanted(), Some(PathBuf::from("remote://1/al/b")));

    // « Rien après » est numéroté aussi : une préparation plus ancienne ne le remplace pas.
    let (open_c, gate_c) = tokio::sync::oneshot::channel();
    let (open_none, gate_none) = tokio::sync::oneshot::channel();
    let c = tokio::spawn(announce(requests.clone(), Some("remote://1/al/c"), gate_c, applied.clone()));
    while requests.wanted() != Some(PathBuf::from("remote://1/al/c")) {
        tokio::task::yield_now().await;
    }
    let none = tokio::spawn(announce(requests.clone(), None, gate_none, applied.clone()));
    while requests.wanted().is_some() {
        tokio::task::yield_now().await;
    }
    open_none.send(()).unwrap();
    assert!(none.await.unwrap());
    open_c.send(()).unwrap();
    assert!(!c.await.unwrap());
    assert_eq!(applied.lock().unwrap().last(), Some(&None));
    assert_eq!(applied.lock().unwrap().len(), 2);
}

#[test]
fn requests_in_order_all_apply() {
    let requests = NextRequests::new();
    let first = requests.begin(Some(PathBuf::from("a")));
    assert!(requests.finish(first, || {}));
    let second = requests.begin(Some(PathBuf::from("b")));
    assert!(requests.finish(second, || {}));
    assert_eq!(requests.wanted(), Some(PathBuf::from("b")));
}
