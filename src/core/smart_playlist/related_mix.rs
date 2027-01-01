//! Mix autour d'un morceau, d'un album ou d'un artiste (#138) : ce que les titres de départ ont
//! de propre, et l'ordre du tirage.

use super::mix_variety::diversify;

/// Titres du même artiste dans un mix, celui de départ compris.
pub const OWN_TRACKS: usize = 8;
/// Un genre porté par toute la bibliothèque n'apprend rien, mais reste un point commun.
const COMMON_GENRE: f64 = 0.1;

/// Ce autour de quoi le mix est tiré.
#[derive(Debug, Clone, PartialEq)]
pub enum MixSeed {
    Track(String),
    /// Les fiches d'un album.
    Album(Vec<String>),
    Artist(String),
}

/// Un titre du tirage.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct MixPick {
    pub id: String,
    pub artist_id: Option<String>,
    pub title_normalized: String,
}

/// Poids de chaque genre des titres de départ, somme 1 : `seeds`, ceux d'entre eux qui le
/// portent ; `size`, ses titres dans la bibliothèque. Un genre rare rapproche plus que « Rock ».
pub fn genre_weights(genres: &[(String, i64, i64)], library_tracks: i64) -> Vec<(String, f64)> {
    let raw: Vec<f64> = genres
        .iter()
        .map(|(_, seeds, size)| *seeds as f64 * ((library_tracks.max(1) as f64 / (*size).max(1) as f64).ln().max(0.0) + COMMON_GENRE))
        .collect();
    let total: f64 = raw.iter().sum();
    genres.iter().zip(raw).map(|((k, ..), w)| (k.clone(), w / total)).collect()
}

/// Le mix, dans l'ordre : `own` (le titre de départ d'abord, puis le même artiste) réparti entre
/// les titres proches, `own_max` au plus s'ils suffisent. Un même titre, sur un album et sur une compilation, n'y est qu'une fois.
pub fn arrange(own: Vec<MixPick>, close: Vec<MixPick>, n: usize, own_max: usize) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut once = |list: Vec<MixPick>| -> Vec<MixPick> { list.into_iter().filter(|p| seen.insert((p.artist_id.clone(), p.title_normalized.clone()))).collect() };
    let (mut own, close) = (once(own), once(close));
    let close = diversify(close, n.saturating_sub(own_max.min(own.len())), |p| p.artist_id.clone());
    // Peu de titres proches : le même artiste prend la place restante.
    own.truncate(n - close.len());
    let (total, own_count) = (own.len() + close.len(), own.len());
    let (mut own, mut close) = (own.into_iter(), close.into_iter());
    let mut placed = 0;
    (0..total)
        .filter_map(|i| {
            if placed < own_count && i * own_count >= placed * total {
                placed += 1;
                own.next()
            } else {
                close.next().or_else(|| own.next())
            }
        })
        .map(|p| p.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picks(artist: &str, n: usize) -> Vec<MixPick> {
        (0..n).map(|i| MixPick { id: format!("{artist}{i}"), artist_id: Some(artist.into()), title_normalized: format!("titre {i}") }).collect()
    }

    #[test]
    fn a_rare_genre_weighs_more_than_a_common_one() {
        let weights = genre_weights(&[("rock".into(), 1, 5_000), ("stoner".into(), 1, 50)], 10_000);
        assert!(weights[1].1 > 4.0 * weights[0].1, "{weights:?}");
        assert!((weights.iter().map(|w| w.1).sum::<f64>() - 1.0).abs() < 1e-9);
        assert_eq!(genre_weights(&[("jazz".into(), 3, 40)], 40), [("jazz".to_string(), 1.0)], "un seul genre partout");
    }

    #[test]
    fn the_mix_opens_on_its_seed_and_spreads_the_artist() {
        let close = (0..30).flat_map(|a| picks(&format!("x{a}-"), 4)).collect();
        let mix = arrange(picks("a", 40), close, 50, OWN_TRACKS);
        let own: Vec<usize> = mix.iter().enumerate().filter(|(_, id)| id.starts_with('a')).map(|(i, _)| i).collect();
        assert_eq!((mix.len(), mix[0].as_str(), own.len()), (50, "a0", OWN_TRACKS));
        assert!(own.windows(2).all(|w| w[1] - w[0] >= 5), "{own:?}");
    }

    #[test]
    fn the_artist_fills_what_is_missing() {
        assert_eq!(arrange(picks("a", 40), picks("b", 2), 20, OWN_TRACKS).len(), 20);
        assert_eq!(arrange(picks("a", 3), Vec::new(), 20, OWN_TRACKS), ["a0", "a1", "a2"]);
        assert!(arrange(Vec::new(), Vec::new(), 20, OWN_TRACKS).is_empty());
    }

    #[test]
    fn a_title_on_two_albums_comes_once() {
        let twice = [picks("b", 2), vec![MixPick { id: "compilation".into(), ..picks("b", 1).remove(0) }]].concat();
        assert_eq!(arrange(picks("a", 1), twice, 20, OWN_TRACKS), ["a0", "b0", "b1"]);
    }
}
