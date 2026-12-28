//! Mode économe : sans flous, animations ni décors, pour un PC ancien ou sans carte
//! graphique. Il passe devant les réglages d'apparence sans les changer.

use std::sync::atomic::{AtomicBool, Ordering};

/// Clé du réglage dans la table `settings`.
pub const KEY: &str = "eco_mode";
/// Ancien réglage « Effets visuels » : « Allégés » vaut le mode économe tant qu'on n'y a pas touché.
pub const LEGACY_KEY: &str = "visual_effects";

static BOOT: AtomicBool = AtomicBool::new(false);

/// Le mode est-il voulu, d'après les deux réglages enregistrés ?
pub fn wanted(saved: Option<&str>, legacy: Option<&str>) -> bool {
    saved.map_or(legacy == Some("light"), |v| v == "true")
}

/// Retient le mode de l'ouverture : la fenêtre ne coupe ses animations qu'à ce moment.
pub fn set_boot(on: bool) {
    BOOT.store(on, Ordering::Relaxed);
}

pub fn boot() -> bool {
    BOOT.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_setting_counts_until_the_new_one_is_chosen() {
        assert!(!wanted(None, None));
        assert!(wanted(None, Some("light")));
        assert!(!wanted(None, Some("auto")));
        assert!(!wanted(Some("false"), Some("light")));
        assert!(wanted(Some("true"), Some("full")));
    }
}
