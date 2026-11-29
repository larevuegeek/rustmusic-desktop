//! Règles d'une écoute : quand elle compte, quand elle part vers les services d'écoute, où
//! la reprendre.

/// Durée d'écoute au-delà de laquelle un morceau compte pour une écoute. « auto » : la moitié,
/// plafonnée à une minute (un survol de bibliothèque ne fait pas de fausses écoutes, un
/// morceau de vingt minutes compte quand même) ; sinon un pourcentage du morceau.
pub fn listen_threshold(duration: f64, setting: &str) -> f64 {
    if duration <= 0. {
        return 60.;
    }
    match setting.parse::<f64>() {
        Ok(pct) if pct > 0. && pct < 100. => duration * pct / 100.,
        _ => (duration / 2.).min(60.),
    }
}

/// Seuil de ListenBrainz et Last.fm : la moitié ou quatre minutes, pour un morceau de plus
/// de 30 s ; `None` en dessous.
pub fn scrobble_threshold(duration: f64) -> Option<f64> {
    (duration > 30.).then(|| (duration / 2.).min(240.))
}

/// Position enregistrée qui mérite une reprise : ni le tout début, ni les toutes dernières
/// secondes.
pub fn resume_point(position: f64, duration: Option<f64>) -> Option<f64> {
    let near_end = duration.is_some_and(|d| d > 0. && position >= d - 5.);
    (position > 5. && !near_end).then_some(position)
}

#[cfg(test)]
mod tests;
