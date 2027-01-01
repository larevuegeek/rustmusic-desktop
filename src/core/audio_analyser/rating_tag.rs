//! La note d'un fichier, en étoiles.
//!
//! Symphonia lit `RATING` sur 100, alors que dBpoweramp, Mp3tag et d'autres l'écrivent de 1 à 5 :
//! « 5 » donnait une demi-étoile. Mêmes règles que karbon-audio, pour que la 0.6 et le serveur
//! donnent la même note.

use symphonia::core::meta::{RawTag, StandardTag, Tag};

use super::audio_analyser::AudioAnalyser;

#[cfg(test)]
mod tests;

/// La note des tags d'un fichier, de 0,5 à 5 par demi. `None` : pas de note, ou zéro.
pub(super) fn stars<'a>(tags: impl Iterator<Item = &'a Tag>) -> Option<f64> {
    let (_, fraction) = tags.filter_map(fraction).min_by_key(|(rank, _)| *rank)?;
    Some((fraction * 10.0).round().clamp(0.0, 10.0) / 2.0)
}

/// Un tag de note : son rang (le plus petit l'emporte) et sa valeur, de 0 à 1.
fn fraction(tag: &Tag) -> Option<(u8, f64)> {
    let named = |name: &str| AudioAnalyser::is_free_tag(&tag.raw, name);
    let (rank, value) = if named("FMPS_RATING") {
        (1, number(&tag.raw)?.min(1.0))
    } else if named("RATING") {
        (2, scaled(number(&tag.raw)?)?)
    } else if let Some(StandardTag::Rating(ppm)) = &tag.std {
        // POPM passe devant ; le `rate` des MP4 et les champs RIFF, derrière.
        (if tag.raw.key.eq_ignore_ascii_case("POPM") { 0 } else { 3 }, f64::from(*ppm) / 1_000_000.0)
    } else {
        return None;
    };
    (value > 0.0).then_some((rank, value))
}

/// Jusqu'à 5, des étoiles ; au-delà, une note sur 100.
fn scaled(rating: f64) -> Option<f64> {
    (rating <= 100.0).then(|| if rating <= 5.0 { rating / 5.0 } else { rating / 100.0 })
}

fn number(raw: &RawTag) -> Option<f64> {
    raw.value.to_string().trim().replace(',', ".").parse::<f64>().ok().filter(|value| value.is_finite())
}
