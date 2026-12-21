use super::home_widgets::widget_order;

#[test]
fn without_a_saved_order_the_default_one_applies() {
    assert_eq!(widget_order(None), ["resume", "for_you", "custom_mixes", "decades", "playlists", "genres", "recently_added", "recently_played"]);
}

#[test]
fn a_saved_order_keeps_its_blocks_and_places_the_missing_ones() {
    // Doublon et clé inconnue écartés ; chaque bloc absent suit celui qui le précède par défaut.
    let order = widget_order(Some(r#"["genres","resume","inconnu","genres","playlists"]"#));
    assert_eq!(order, ["genres", "recently_added", "recently_played", "resume", "for_you", "custom_mixes", "decades", "playlists"]);
    // Un nouveau bloc (ici « decades ») prend sa place dans un ordre déjà personnalisé.
    let order = widget_order(Some(r#"["playlists","resume","for_you","custom_mixes","genres","recently_added","recently_played"]"#));
    assert_eq!(order, ["playlists", "resume", "for_you", "custom_mixes", "decades", "genres", "recently_added", "recently_played"]);
    assert_eq!(widget_order(Some("pas du json")).len(), 8);
}

#[test]
fn the_greeting_follows_the_time_of_day() {
    use super::home_page::greeting_key;
    assert_eq!(greeting_key(8), "home.greeting_morning");
    assert_eq!(greeting_key(12), "home.greeting_afternoon");
    assert_eq!(greeting_key(17), "home.greeting_afternoon");
    assert_eq!(greeting_key(18), "home.greeting_evening");
    assert_eq!(greeting_key(2), "home.greeting_evening");
}

#[test]
fn a_subtitle_is_hidden_per_section_and_only_where_there_is_one() {
    let mut data = crate::models::app::Data::default();
    data.settings.insert("home_no_subtitle".into(), r#"["decades","genres"]"#.into());
    assert_eq!(data.home_subtitle("for_you"), Some(true));
    assert_eq!(data.home_subtitle("decades"), Some(false));
    assert_eq!(data.home_subtitle("genres"), None);
}

#[test]
fn a_hidden_section_stays_hidden_when_opened() {
    use crate::models::app::{Data, Route, Section};
    let mut data = Data::default();
    data.settings.insert("library_tabs".into(), r#"["tracks","albums"]"#.into());
    let (tiles, _) = super::home_genres::tiles(&data, &Route::Library(Section::Years));
    assert_eq!(tiles.iter().map(|t| t.key).collect::<Vec<_>>(), ["tracks", "albums"]);
    assert!(tiles.iter().all(|t| !t.active));
}

#[test]
fn tiles_follow_the_saved_order() {
    use crate::models::app::{Data, Route};
    let mut data = Data::default();
    data.settings.insert("library_tabs".into(), r#"["playlists","years","tracks","nope","tracks"]"#.into());
    let (tiles, _) = super::home_genres::tiles(&data, &Route::Home);
    assert_eq!(tiles.iter().map(|t| t.key).collect::<Vec<_>>(), ["playlists", "years", "tracks"]);
    let hidden = super::home_genres::hidden_tiles(&data, &Route::Home);
    assert!(hidden.iter().any(|t| t.key == "quality") && !hidden.iter().any(|t| t.key == "years"));
}

#[test]
fn without_any_section_the_default_tabs_come_back() {
    use crate::models::app::Data;
    let mut data = Data::default();
    data.settings.insert("library_tabs".into(), r#"["playlists"]"#.into());
    assert_eq!(data.tab_keys(), ["tracks", "artists", "albums", "genres", "folders"]);
}

mod layout {
    use super::super::home_layout::*;

    const ORDER: [&str; 8] = ["resume", "for_you", "custom_mixes", "decades", "playlists", "genres", "recently_added", "recently_played"];

    /// Les tailles de la disposition « Équilibrée », qui mêle les largeurs.
    fn balanced() -> Sizes {
        preset("balanced").unwrap().sizes()
    }

    fn sizes(pairs: &[(&'static str, Size)]) -> Sizes {
        let mut sizes = balanced();
        sizes.extend(pairs.iter().copied());
        sizes
    }

    fn spans(slots: &[Slot]) -> Vec<(&'static str, u8)> {
        slots
            .iter()
            .map(|s| match s {
                Slot::Block(c) => (c.key, c.span),
                Slot::Free { span, .. } => ("free", *span),
            })
            .collect()
    }

    #[test]
    fn columns_follow_the_content_width() {
        assert_eq!([600., 900., 1500., 2200.].map(columns), [1, 2, 3, 4]);
        assert_eq!(Size::Xl.span(3), 3);
        assert_eq!(Size::L.span(2), 2);
        assert_eq!(Size::from_span(3, 3), Size::Xl);
        assert_eq!(Size::from_span(2, 4), Size::M);
    }

    #[test]
    fn blocks_are_placed_row_by_row_in_order() {
        let s = balanced();
        let four = spans(&place(&ORDER, &s, 4, true));
        assert_eq!(&four[4..6], [("playlists", 3), ("genres", 1)]);
        // À 3 colonnes, « genres » est seul sur sa ligne : comblé, ou suivi d'un espace libre.
        let three = spans(&place(&ORDER, &s, 3, true));
        assert!(three.contains(&("genres", 3)));
        let edit = spans(&place(&ORDER, &s, 3, false));
        let at = edit.iter().position(|c| c.0 == "genres").unwrap();
        assert_eq!(&edit[at..at + 2], [("genres", 1), ("free", 2)]);
    }

    #[test]
    fn dropped_in_a_free_space_a_block_takes_exactly_that_space() {
        let s = sizes(&[("resume", Size::L)]);
        let (order, s) = drop(&ORDER, &s, &[], "for_you", DropAt::Free { after: "resume" }, 4);
        assert_eq!(&order[..2], ["resume", "for_you"]);
        assert_eq!(s["for_you"], Size::S);
    }

    #[test]
    fn dropped_beside_a_full_row_the_widest_block_gives_a_column() {
        // Ligne « custom_mixes M + decades M » pleine à 4 colonnes.
        let (order, s) = drop(&ORDER, &balanced(), &[], "genres", DropAt::Beside { target: "decades", before: false }, 4);
        assert_eq!(&order[2..5], ["custom_mixes", "decades", "genres"]);
        assert_eq!((s["custom_mixes"], s["decades"], s["genres"]), (Size::S, Size::M, Size::S));
        // Ligne « S S S S » : rien ne cède, le bloc garde sa taille.
        let small = sizes(&[("for_you", Size::S), ("custom_mixes", Size::S), ("decades", Size::S), ("playlists", Size::S)]);
        let (_, after) = drop(&ORDER, &small, &[], "genres", DropAt::Beside { target: "custom_mixes", before: true }, 4);
        assert_eq!(after["genres"], Size::S);
        assert!(["for_you", "custom_mixes", "decades", "playlists"].iter().all(|k| after[k] == Size::S));
    }

    #[test]
    fn dropped_between_two_rows_a_block_takes_the_whole_row() {
        let (order, s) = drop(&ORDER, &balanced(), &[], "genres", DropAt::Between { target: "resume", before: false }, 4);
        assert_eq!(&order[..2], ["resume", "genres"]);
        assert_eq!(s["genres"], Size::Xl);
    }

    #[test]
    fn only_the_last_target_counts_since_sizes_come_from_the_start() {
        let start = balanced();
        let (_, first) = drop(&ORDER, &start, &[], "genres", DropAt::Between { target: "resume", before: false }, 4);
        let _ = first;
        let (order, s) = drop(&ORDER, &start, &[], "genres", DropAt::Beside { target: "decades", before: false }, 4);
        let (again, s2) = drop(&ORDER, &start, &[], "genres", DropAt::Beside { target: "decades", before: false }, 4);
        assert_eq!((order, s), (again, s2));
    }

    #[test]
    fn a_pulled_height_snaps_to_its_neighbour() {
        assert_eq!(resized_height(400., 70., &[480.]), 480.);
        assert_eq!(resized_height(400., -500., &[]), 140.);
        assert_eq!(resized_height(400., 33., &[]), 440.);
    }

    #[test]
    fn corrupted_settings_give_the_default_layout() {
        assert_eq!(parse_sizes(Some("x")), parse_sizes(None));
        assert_eq!(parse_sizes(Some(r#"{"genres":"XXL","inconnu":"S","for_you":"S"}"#))["for_you"], Size::S);
        assert_eq!(parse_sizes(Some(r#"{"genres":"XXL"}"#))["genres"], Size::Xl);
        assert!(parse_heights(Some("x")).is_empty());
        assert_eq!(parse_heights(Some(r#"{"resume":5,"genres":9000,"inconnu":300}"#)).into_iter().collect::<Vec<_>>(), [("genres", 2000), ("resume", 140)]);
    }

    #[test]
    fn the_default_layout_is_the_full_rows_preset() {
        assert_eq!(PRESETS[0].key, "rows");
        assert!(preset("rows").unwrap().matches(&ORDER, &parse_sizes(None), &[]));
        assert!(!preset("balanced").unwrap().matches(&ORDER, &parse_sizes(None), &[]));
        assert!(!preset("clean").unwrap().matches(&ORDER, &parse_sizes(None), &[]));
    }

    #[test]
    fn full_rows_put_one_block_per_row_and_hide_nothing() {
        let rows_preset = preset("rows").unwrap();
        assert!(rows_preset.hidden.is_empty());
        assert_eq!(rows_preset.order, preset("balanced").unwrap().order);
        assert!(rows(&ORDER, &rows_preset.sizes(), 4).iter().all(|r| r.len() == 1 && r[0].span == 4));
    }

    #[test]
    fn a_saved_layout_keeps_its_sizes() {
        let saved = sizes_json(&balanced());
        assert_eq!(parse_sizes(Some(&saved)), balanced());
    }
}

#[test]
fn while_the_audio_file_reloads_the_queue_track_is_shown() {
    use crate::entity::queue::queue_track::QueueTrack;
    use crate::models::app::Data;
    let mut data = Data::default();
    let track = QueueTrack {
        queue_id: "q".into(),
        profile_id: 1,
        position: 0,
        path: "S:/a/Teen Spirit.mp3".into(),
        title: "Smells Like Teen Spirit".into(),
        artist: Some("Nirvana".into()),
        duration: Some(299.7),
        cover: None,
    };
    data.queue.tracks = vec![track];
    data.queue.current_index = 0;
    data.player.path = Some("S:/a/Teen Spirit.mp3".into());
    let record = super::home_resume::details(&data).expect("le morceau en cours");
    assert_eq!(record.title, "Smells Like Teen Spirit");
    assert_eq!(record.duration, 299.7);
}

/// Le panneau « Ensuite » : un groupe par provenance, plafond commun (#119).
mod up_next {
    use super::super::home_resume::{up_next, UP_NEXT_TOTAL};
    use crate::entity::queue::queue_track::QueueTrack;
    use crate::models::app::Data;
    use crate::models::home::{CardGroup, Record};
    use crate::query::recent::recent_file_list_row::RecentFileListRow;
    use crate::query::track::track_list_row::TrackListRow;

    fn queued(path: &str) -> QueueTrack {
        QueueTrack { queue_id: path.into(), profile_id: 1, position: 0, path: path.into(), title: path.into(), artist: None, duration: None, cover: None }
    }

    fn played(path: &str) -> RecentFileListRow {
        RecentFileListRow {
            id: 0, library_cache_id: None, path: path.into(), last_played_at: chrono::Utc::now(), last_position: 0., play_count: 1,
            cache_id: None, cache_path: None, title: Some(path.into()), artist: None, album: None, album_artist: None, year: None,
            genre: None, track_number: None, disc_number: None, duration: None, bitrate: None, bits_per_sample: None,
            sample_rate: None, channels: None, audio_format: None, mime_type: None, file_size: None, extra_tags: None,
            thumbnail_path: None, last_scanned_at: None, liked: false,
        }
    }

    /// Un album de `tracks` titres, `current` en cours ; des récents et du hasard en réserve.
    fn data(tracks: usize, current: usize) -> (Data, Record) {
        let mut data = Data::default();
        data.queue.tracks = (0..tracks).map(|i| queued(&format!("album/{i}"))).collect();
        data.queue.current_index = current as i32;
        // Les récents commencent par le morceau en cours et l'album déjà joué.
        data.recent = (0..=current).rev().map(|i| played(&format!("album/{i}"))).chain((0..3).map(|i| played(&format!("old/{i}")))).collect();
        data.random = ["old/0", "dice/0", "dice/1", "dice/2", "dice/3"].iter().map(|p| TrackListRow { path: (*p).into(), title: (*p).into(), ..Default::default() }).collect();
        let details = Record { path: format!("album/{current}"), ..Default::default() };
        (data, details)
    }

    fn shape(groups: &[CardGroup]) -> Vec<(&'static str, usize, usize)> {
        groups.iter().map(|g| (g.key, g.start, g.cards.len())).collect()
    }

    #[test]
    fn the_last_track_of_the_queue_shows_no_up_next_group() {
        let (data, details) = data(10, 9);
        let groups = up_next(&data, &details);
        assert!(groups.iter().all(|g| g.key != "queue"), "{:?}", shape(&groups));
        assert_eq!(groups.first().map(|g| g.key), Some("recent"));
        // Le morceau en cours n'est pas repris parmi les récents.
        assert!(groups[0].cards.iter().all(|c| c.key != "r:album/9"));
    }

    #[test]
    fn a_partial_queue_comes_first_then_the_recents() {
        let (data, details) = data(10, 8);
        let groups = up_next(&data, &details);
        assert_eq!(shape(&groups), vec![("queue", 0, 1), ("recent", 1, UP_NEXT_TOTAL - 1)]);
        assert_eq!(groups[0].cards[0].key, "f:album/9");
    }

    #[test]
    fn the_cap_applies_across_groups() {
        let (mut data, details) = data(10, 9);
        data.recent.truncate(2);
        let groups = up_next(&data, &details);
        assert_eq!(groups.iter().map(|g| g.cards.len()).sum::<usize>(), UP_NEXT_TOTAL);
        // Le morceau en cours écarté des récents, le hasard complète sans doublon.
        assert_eq!(shape(&groups), vec![("recent", 0, 1), ("random", 1, UP_NEXT_TOTAL - 1)]);
        let keys: Vec<&str> = groups[1].cards.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, ["h:old/0", "h:dice/0", "h:dice/1"]);
    }

    #[test]
    fn a_long_queue_fills_the_panel_alone() {
        let (data, details) = data(10, 2);
        assert_eq!(shape(&up_next(&data, &details)), vec![("queue", 0, UP_NEXT_TOTAL)]);
    }
}
