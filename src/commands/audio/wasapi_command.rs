//! Préférences de sortie : mode exclusif et DSD natif, passées au moteur de lecture.

/// « Sortie exclusive » : le moteur rouvre la sortie en exclusif (ou en partagé).
pub fn set_wasapi_exclusive_preference(enabled: bool) {
    crate::core::player_engine::update(|s| {
        s.exclusive = enabled;
        s.output_yielded = false;
    });
}

/// « DSD natif (DoP) » : désactivé, le DSD est converti en PCM.
pub fn set_dop_preference(enabled: bool) {
    crate::core::player_engine::update(|s| s.dsd_native = enabled);
}
