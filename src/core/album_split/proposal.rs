use std::collections::{BTreeSet, HashSet};

use crate::helper::string::string::{normalize_name, split_artists};

/// Ce que les tags d'une piste disent de son album.
#[derive(Debug, Clone, Default)]
pub struct SplitTags<'a> {
    pub artist: Option<&'a str>,
    pub album_artist: Option<&'a str>,
    pub year: Option<&'a str>,
    pub disc: i32,
    pub number: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitVerdict {
    /// Artistes et années tous différents : deux albums réunis par leur titre.
    Sure { doubled: bool },
    /// Plusieurs artistes, mais une piste sans année.
    NoYear,
    /// Plusieurs artistes, une année en commun : sans doute une compilation.
    SameYear,
    /// Plusieurs artistes, rien de plus pour trancher.
    Unclear,
    /// Un seul artiste.
    OneArtist,
}

/// Les pistes groupées par artiste (rangs dans la liste reçue), l'album le plus ancien d'abord.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitProposal {
    pub groups: Vec<Vec<usize>>,
    pub verdict: SplitVerdict,
}

impl SplitProposal {
    pub fn is_sure(&self) -> bool {
        matches!(self.verdict, SplitVerdict::Sure { .. })
    }
}

/// Le premier artiste d'un tag : « Muse; Muse » et « Muse » sont le même.
fn first_artist(tag: Option<&str>) -> Option<String> {
    tag.and_then(|t| split_artists(t).into_iter().next()).map(|a| normalize_name(&a)).filter(|a| !a.is_empty())
}

/// Les quatre premiers chiffres : « 1981-10-26 » vaut 1981.
pub fn year_of(tag: Option<&str>) -> Option<i32> {
    tag.and_then(|y| y.trim().get(..4)).and_then(|y| y.parse().ok()).filter(|y| *y > 0)
}

pub fn propose(tracks: &[SplitTags]) -> SplitProposal {
    let owners: Vec<Option<String>> = tracks.iter().map(|t| first_artist(t.album_artist)).collect();
    let tagged = owners.iter().all(Option::is_some);
    let untagged = owners.iter().all(Option::is_none);

    let mut keys: Vec<String> = Vec::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, owner) in owners.into_iter().enumerate() {
        let key = owner.or_else(|| first_artist(tracks[i].artist)).unwrap_or_default();
        match keys.iter().position(|k| *k == key) {
            Some(g) => groups[g].push(i),
            None => {
                keys.push(key);
                groups.push(vec![i]);
            }
        }
    }
    let years = |g: &[usize]| -> Vec<Option<i32>> { g.iter().map(|i| year_of(tracks[*i].year)).collect() };
    groups.sort_by_key(|g| years(g).into_iter().flatten().min().unwrap_or(i32::MAX));

    let verdict = if groups.len() < 2 {
        SplitVerdict::OneArtist
    } else if groups.iter().any(|g| years(g).contains(&None)) {
        SplitVerdict::NoYear
    } else {
        let sets: Vec<BTreeSet<i32>> = groups.iter().map(|g| years(g).into_iter().flatten().collect()).collect();
        let apart = sets.iter().enumerate().all(|(i, a)| sets[i + 1..].iter().all(|b| a.is_disjoint(b)));
        // Le même numéro de piste dans deux groupes.
        let mut seen: HashSet<(i32, i32)> = HashSet::new();
        let doubled = groups.iter().any(|g| {
            let numbers: HashSet<(i32, i32)> = g.iter().filter_map(|i| tracks[*i].number.map(|n| (tracks[*i].disc.max(1), n))).collect();
            let again = !seen.is_disjoint(&numbers);
            seen.extend(numbers);
            again
        });
        if !apart {
            SplitVerdict::SameYear
        } else if tagged || (untagged && doubled && groups.iter().all(|g| g.len() > 1)) {
            SplitVerdict::Sure { doubled }
        } else {
            SplitVerdict::Unclear
        }
    };
    SplitProposal { groups, verdict }
}
