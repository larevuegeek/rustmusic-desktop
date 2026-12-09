//! Curseur de position du lecteur : des valeurs que karbon-ui accepte toujours.

/// Max, valeur et avancement (%) du curseur : valeur dans [0, max], jamais NaN.
/// Durée inconnue : avancement nul.
pub fn seek_range(position: f64, duration: f64) -> (f64, f64, f32) {
    let known = duration.is_finite() && duration > 0.;
    let max = if known { duration.max(0.1) } else { 0.1 };
    let value = if position.is_finite() { position.clamp(0., max) } else { 0. };
    let progress = if known { (value / max * 100.) as f32 } else { 0. };
    (max, value, progress)
}

#[cfg(test)]
mod tests;
