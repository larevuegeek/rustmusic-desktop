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
