//! Rendre la sortie pendant une pause prolongée.
//!
//! La sortie partagée ferme son flux (§`shared_engine`) ; les moteurs exclusifs
//! WASAPI ferment leur session COM, sinon le DAC reste verrouillé (et chauffe)
//! pendant toute la pause. La reprise rouvre le flux et repart au même point.

use std::time::{Duration, Instant};

/// Suit une pause et décide quand rendre le flux.
pub(crate) struct PauseRelease {
    /// Début de la pause en cours.
    since: Option<Instant>,
    /// Le flux a été rendu : la reprise devra le rouvrir.
    released: bool,
}

impl PauseRelease {
    pub(crate) const fn new() -> Self {
        Self { since: None, released: false }
    }

    /// À appeler à chaque tour : rend `true` quand la pause vient de dépasser
    /// `grace` avec le réglage actif (une seule fois par pause).
    pub(crate) fn update(&mut self, paused: bool, enabled: bool, grace: Duration) -> bool {
        if !paused {
            self.since = None;
            return false;
        }
        let since = *self.since.get_or_insert_with(Instant::now);
        if !self.released && enabled && since.elapsed() >= grace {
            self.released = true;
            return true;
        }
        false
    }

    /// Le flux a été rendu : la reprise devra le rouvrir.
    pub(crate) fn released(&self) -> bool {
        self.released
    }

    /// Le flux vient d'être rouvert à la reprise.
    pub(crate) fn reopened(&mut self) {
        self.released = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_longer_than_the_grace_releases_once() {
        let mut p = PauseRelease::new();
        assert!(p.update(true, true, Duration::ZERO));
        assert!(p.released());
        assert!(!p.update(true, true, Duration::ZERO), "une seule fois par pause");
    }

    #[test]
    fn a_short_pause_keeps_the_stream_open() {
        let mut p = PauseRelease::new();
        assert!(!p.update(true, true, Duration::from_secs(3600)));
        assert!(!p.released());
    }

    #[test]
    fn the_setting_off_keeps_the_stream_open() {
        let mut p = PauseRelease::new();
        assert!(!p.update(true, false, Duration::ZERO));
        assert!(!p.released());
    }

    #[test]
    fn resuming_cancels_the_pending_release() {
        let mut p = PauseRelease::new();
        assert!(!p.update(true, true, Duration::from_secs(3600)));
        assert!(!p.update(false, true, Duration::from_secs(3600)));
        assert!(!p.released());
    }

    #[test]
    fn the_next_pause_counts_from_its_own_start() {
        let mut p = PauseRelease::new();
        assert!(p.update(true, true, Duration::ZERO));
        p.update(false, true, Duration::ZERO);
        p.reopened();
        assert!(!p.released());
        assert!(p.update(true, true, Duration::ZERO), "nouvelle pause, nouveau délai");
    }
}
