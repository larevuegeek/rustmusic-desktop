use super::*;
use crate::models::player::LoopRange;

fn range(path: &Path, start: f64, end: Option<f64>) -> Option<LoopRange> {
    Some(LoopRange { path: path.to_path_buf(), start, end })
}

/// Attend `count` retours en arrière de la position, sans jamais dépasser `end`.
fn turns(engine: &Engine, count: usize, end: f64) {
    let until = Instant::now() + WAIT;
    let (mut last, mut seen) = (0.0, 0);
    while seen < count {
        assert!(Instant::now() < until, "la boucle ne tourne pas : {:?}", engine.progress());
        let position = engine.progress().0;
        assert!(position <= end + 0.05, "position {position} au-delà de {end}");
        seen += usize::from(position < last);
        last = position;
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn wait_playing(seen: &mut Seen) {
    seen.wait("playback-preparing", |v| v == &Value::Bool(false)).expect("morceau parti");
}

/// Trames d'un nombre entier de tours en plus de `base`.
fn assert_laps(frames: u64, base: usize, lap: usize) {
    let extra = frames as i64 - base as i64;
    assert!(extra > 0 && extra % lap as i64 == 0, "{frames} trames : {base} et des tours de {lap}");
}

#[test]
fn a_loop_asked_before_the_track_opens_turns_in_silence() {
    let directory = TempDir::new("loop");
    let first = wav(&directory.0, "a.wav", 2 * SECOND);
    let second = wav(&directory.0, "b.wav", SECOND / 2);
    let (engine, mut seen, recorded) = engine(EngineSettings::default(), false);
    engine.set_loop(range(&first, 0.5, Some(1.5)));
    engine.set_next(Some(second.clone()));
    engine.play(first.clone(), None).unwrap();
    wait_playing(&mut seen);
    turns(&engine, 4, 1.5);
    seen.settle(Duration::from_millis(20));
    for name in ["track-advanced", "playback-ended", "playback-failed"] {
        assert_eq!(seen.count(name), 0, "{name} pendant la boucle : {:?}", seen.log);
    }
    assert_eq!(seen.count("playback-pipeline"), 1, "un seul départ");
    engine.set_loop(None);
    assert!(seen.wait_path("track-advanced", &second).is_some(), "boucle retirée : la suite s'enchaîne");
    assert!(seen.wait_path("playback-ended", &second).is_some());
    let opened = recorded.lock().unwrap();
    assert_eq!(opened.len(), 1);
    assert_laps(opened[0].frames, 2 * SECOND + SECOND / 2, SECOND);
}

#[test]
fn a_loop_to_the_end_comes_before_the_next_track() {
    let directory = TempDir::new("loop-open");
    let first = wav(&directory.0, "a.wav", SECOND);
    let second = wav(&directory.0, "b.wav", SECOND / 2);
    for gapless in [true, false] {
        let (engine, mut seen, _recorded) = engine(EngineSettings { gapless, ..EngineSettings::default() }, false);
        engine.set_next(Some(second.clone()));
        engine.play(first.clone(), None).unwrap();
        // Posée alors que la suite est déjà décodée.
        wait_playing(&mut seen);
        engine.set_loop(range(&first, 0.25, None));
        turns(&engine, 4, 1.0);
        seen.settle(Duration::from_millis(20));
        assert_eq!((seen.count("track-advanced"), seen.count("playback-ended")), (0, 0), "{:?}", seen.log);
        engine.set_loop(None);
        let expected = if gapless { ("track-advanced", &second) } else { ("playback-ended", &first) };
        assert!(seen.wait_path(expected.0, expected.1).is_some());
    }
}

#[test]
fn a_loop_only_holds_its_own_track() {
    let directory = TempDir::new("loop-other");
    let first = wav(&directory.0, "a.wav", 2 * SECOND);
    let second = wav(&directory.0, "b.wav", 2 * SECOND);
    let (engine, mut seen, recorded) = engine(EngineSettings::default(), false);
    engine.play(first.clone(), None).unwrap();
    wait_playing(&mut seen);
    // Boucle du suivant, annoncé après elle : le premier passe en entier.
    engine.set_loop(range(&second, 0.5, Some(1.0)));
    engine.set_next(Some(second.clone()));
    assert!(seen.wait_path("track-advanced", &second).is_some());
    turns(&engine, 3, 2.0);
    // Boucle d'un autre titre : celle-ci s'arrête.
    engine.set_loop(range(&first, 0.5, Some(1.0)));
    assert!(seen.wait_path("playback-ended", &second).is_some());
    assert_laps(recorded.lock().unwrap()[0].frames, 4 * SECOND, SECOND / 2);
}

#[test]
fn a_loop_on_a_cue_track_counts_from_its_start() {
    let directory = TempDir::new("loop-cue");
    let album = wav(&directory.0, "album.wav", 5 * SECOND);
    let track = PathBuf::from(virtual_path::build(&album.to_string_lossy(), 2));
    passage::register(&track, passage::Passage { start: 75, end: Some(225), ..Default::default() });
    let (engine, mut seen, recorded) = engine(EngineSettings::default(), false);
    // Boucle du fichier entier : pas celle de la piste.
    engine.set_loop(range(&album, 0.5, Some(1.5)));
    engine.play(track.clone(), None).unwrap();
    wait_playing(&mut seen);
    engine.set_loop(range(&track, 0.5, Some(1.5)));
    turns(&engine, 3, 1.5);
    engine.set_loop(None);
    assert!(seen.wait_path("playback-ended", &track).is_some());
    assert_laps(recorded.lock().unwrap()[0].frames, 2 * SECOND, SECOND);
}

#[test]
fn a_loop_survives_a_new_output() {
    let directory = TempDir::new("loop-rebuild");
    let path = wav(&directory.0, "a.wav", 10 * SECOND);
    let (air, sent) = mock(false);
    let (engine, mut seen, _local, _sessions) = with_airplay(air);
    engine.set_loop(range(&path, 1.0, Some(3.0)));
    engine.play(path.clone(), None).unwrap();
    wait_playing(&mut seen);
    turns(&engine, 1, 3.0);
    engine.update(|s| s.airplay = Some(salon())).expect("lecteur recréé").join().unwrap();
    wait_playing(&mut seen);
    turns(&engine, 2, 3.0);
    assert_eq!(sent.lock().unwrap().len(), 1, "sur l'appareil");
    engine.stop();
    // Le même titre rouvert, à la position retrouvée au lancement.
    engine.play(path.clone(), Some(2.0)).unwrap();
    wait_playing(&mut seen);
    turns(&engine, 2, 3.0);
    engine.set_loop(None);
    assert!(seen.wait_path("playback-ended", &path).is_some());
}

#[test]
fn a_loop_set_on_a_paused_track_waits_for_the_resume() {
    let directory = TempDir::new("loop-paused");
    let path = wav(&directory.0, "a.wav", 10 * SECOND);
    for rebuilt in [false, true] {
        let (engine, mut seen, _recorded) = engine(EngineSettings::default(), false);
        engine.play(path.clone(), None).unwrap();
        wait_playing(&mut seen);
        while engine.progress().0 < 3.0 {
            std::thread::sleep(Duration::from_millis(1));
        }
        engine.pause();
        std::thread::sleep(Duration::from_millis(50));
        if rebuilt {
            engine.update(|s| s.exclusive = true).expect("lecteur recréé").join().unwrap();
        }
        // « B = maintenant », en pause : la reprise part de A.
        let now = engine.progress().0;
        engine.set_loop(range(&path, 1.0, Some(now)));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!((engine.is_paused(), engine.progress().0), (true, 1.0), "lecteur recréé : {rebuilt}");
        engine.resume();
        turns(&engine, 2, now);
        engine.set_loop(None);
        assert!(seen.wait_path("playback-ended", &path).is_some());
    }
}
