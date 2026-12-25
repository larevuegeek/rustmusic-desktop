//! Ce que contient un album : ses titres par niveau, format et résolution.

use crate::mapper::quality::quality_tier::{khz, nominal_bitrate};
use crate::models::quality::*;
use karbon_ui::intl::t;

/// Le groupe d'un titre (fréquence DSD, résolution, format ou format et débit) et sa place.
pub(crate) fn group_of(tier: QualityTier, format: &str, bits: i64, rate: i64, kbps: i64) -> (String, i64) {
    match tier {
        QualityTier::Dsd => (crate::helper::audio::dsd_label(rate.max(0) as u32), rate),
        QualityTier::HiRes => (format!("{bits}/{}", khz(rate)), bits * 1_000_000 + rate),
        QualityTier::High | QualityTier::Standard => {
            let nominal = nominal_bitrate(format, kbps);
            (format!("{format} {nominal}").trim_start().to_string(), nominal)
        }
        QualityTier::Cd | QualityTier::Unknown => (format.to_string(), 0),
    }
}

/// « rang|format|bits|fréquence|débit moyen|titres », séparés par « ; » (voir la liste des albums).
impl From<String> for AlbumQualities {
    fn from(raw: String) -> Self {
        // Un format avec perte n'a qu'un débit par album : la moyenne de ses titres.
        let mut parts: Vec<(QualityTier, String, i64, i64, i64, i64)> = Vec::new();
        for line in raw.split(';') {
            let f: Vec<&str> = line.split('|').collect();
            let [rank, format, bits, rate, kbps, tracks] = f[..] else { continue };
            let n = |x: &str| x.parse::<i64>().unwrap_or(0);
            let (tier, bits, rate, kbps, tracks) = (QualityTier::from_rank(Some(n(rank))), n(bits), n(rate), n(kbps), n(tracks));
            let lossy = matches!(tier, QualityTier::High | QualityTier::Standard);
            match parts.iter_mut().find(|p| lossy && p.0 == tier && p.1 == format) {
                Some(p) => {
                    p.4 += kbps * tracks;
                    p.5 += tracks;
                }
                None => parts.push((tier, format.to_string(), bits, rate, kbps * tracks, tracks)),
            }
        }
        // Un titre illisible ne range pas l'album parmi les inconnus.
        if parts.iter().any(|p| p.0 != QualityTier::Unknown) {
            parts.retain(|p| p.0 != QualityTier::Unknown);
        }
        let mut list: Vec<AlbumQuality> = Vec::new();
        for (tier, format, bits, rate, kbps, tracks) in parts {
            let (group, order) = group_of(tier, &format, bits, rate, kbps / tracks.max(1));
            match list.iter_mut().find(|q| q.tier == tier && q.format == format && q.group == group) {
                Some(q) => q.tracks += tracks,
                None => list.push(AlbumQuality { tier, format, group, order, tracks }),
            }
        }
        list.sort_by(|x, y| y.tier.cmp(&x.tier).then(y.order.cmp(&x.order)).then(x.group.cmp(&y.group)));
        Self(list)
    }
}

impl AlbumQuality {
    pub fn label(&self) -> String {
        if self.group.is_empty() { t("quality_view.no_format") } else { self.group.clone() }
    }
}

impl AlbumQualities {
    /// Ajoute les titres d'une autre fiche du même album.
    pub fn merge(&mut self, other: Self) {
        for q in other.0 {
            match self.0.iter_mut().find(|x| x.tier == q.tier && x.format == q.format && x.group == q.group) {
                Some(x) => x.tracks += q.tracks,
                None => self.0.push(q),
            }
        }
        self.0.sort_by(|x, y| y.tier.cmp(&x.tier).then(y.order.cmp(&x.order)).then(x.group.cmp(&y.group)));
    }

    /// Les niveaux présents ; un album sans rien de connu est « Inconnue ».
    pub fn tiers(&self) -> Vec<QualityTier> {
        let mut tiers: Vec<QualityTier> = self.0.iter().map(|q| q.tier).collect();
        tiers.dedup();
        if tiers.is_empty() { vec![QualityTier::Unknown] } else { tiers }
    }

    pub fn has_tier(&self, tier: QualityTier) -> bool {
        self.0.iter().any(|q| q.tier == tier) || (self.0.is_empty() && tier == QualityTier::Unknown)
    }

    /// Formats connus, chacun une fois.
    pub fn formats(&self) -> Vec<String> {
        let mut formats: Vec<String> = Vec::new();
        for q in self.0.iter().filter(|q| !q.format.is_empty()) {
            if !formats.contains(&q.format) {
                formats.push(q.format.clone());
            }
        }
        formats
    }

    /// Titres à l'un de ces niveaux et dans l'un de ces formats (liste vide : tous).
    pub fn tracks(&self, tiers: &[QualityTier], formats: &[String]) -> i64 {
        self.0
            .iter()
            .filter(|q| (tiers.is_empty() || tiers.contains(&q.tier)) && (formats.is_empty() || formats.contains(&q.format)))
            .map(|q| q.tracks)
            .sum()
    }
}
