//! Les niveaux de qualité : classement d'un album, groupes, libellés.

use crate::models::quality::*;
use crate::query::album::album_list_row::AlbumListRow;
use karbon_ui::intl::t;

const LOSSLESS: [&str; 8] = ["FLAC", "ALAC", "WAV", "AIFF", "AIF", "APE", "WV", "TTA"];

/// Débits nominaux : un débit moyen est rangé sous le plus proche.
const BITRATES: [i64; 6] = [320, 256, 192, 128, 96, 64];

impl QualityTier {
    /// Du meilleur au moins bon : l'ordre de la page.
    pub const ALL: [QualityTier; 6] = [QualityTier::Dsd, QualityTier::HiRes, QualityTier::Cd, QualityTier::High, QualityTier::Standard, QualityTier::Unknown];

    /// Depuis le rang SQL du morceau le plus faible (`TRACK_QUALITY_RANK`).
    pub fn from_rank(rank: Option<i64>) -> Self {
        match rank {
            Some(6) => QualityTier::Dsd,
            Some(5) => QualityTier::HiRes,
            Some(4) => QualityTier::Cd,
            Some(3) => QualityTier::High,
            Some(2) => QualityTier::Standard,
            _ => QualityTier::Unknown,
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.key() == key)
    }

    pub fn key(self) -> &'static str {
        match self {
            QualityTier::Dsd => "dsd",
            QualityTier::HiRes => "hires",
            QualityTier::Cd => "cd",
            QualityTier::High => "high",
            QualityTier::Standard => "standard",
            QualityTier::Unknown => "unknown",
        }
    }

    pub fn name(self) -> String {
        t(&format!("quality_view.tier_{}", self.key()))
    }

    /// La règle de classement, en clair.
    pub fn rule(self) -> String {
        t(&format!("quality_view.rule_{}", self.key()))
    }

    /// Le badge de la liste.
    pub fn short(self) -> &'static str {
        match self {
            QualityTier::Dsd => "DSD",
            QualityTier::HiRes => "HR",
            QualityTier::Cd => "CD",
            QualityTier::High => "HQ",
            QualityTier::Standard => "STD",
            QualityTier::Unknown => "?",
        }
    }

    pub fn hue(self) -> f32 {
        match self {
            QualityTier::Dsd => 85.,
            QualityTier::HiRes => 300.,
            QualityTier::Cd => 150.,
            QualityTier::High => 250.,
            QualityTier::Standard => 55.,
            QualityTier::Unknown => 230.,
        }
    }

    /// Intensité de la teinte : le niveau inconnu reste presque gris.
    pub fn chroma(self) -> f32 {
        if self == QualityTier::Unknown { 0.15 } else { 1. }
    }

    /// Ce que désigne un groupe de ce niveau.
    pub fn group_kicker(self) -> String {
        t(match self {
            QualityTier::Dsd => "quality_view.kicker_rate",
            QualityTier::HiRes => "quality_view.kicker_resolution",
            _ => "quality_view.kicker_format",
        })
    }
}

/// Le niveau d'un album : celui de son morceau le plus faible.
pub(crate) fn album_tier(a: &AlbumListRow) -> QualityTier {
    QualityTier::from_rank(a.quality_min)
}

/// Des morceaux de l'album sont d'un niveau supérieur à celui où il est rangé.
pub(crate) fn album_mixed(a: &AlbumListRow) -> bool {
    matches!((a.quality_min, a.quality_max), (Some(lo), Some(hi)) if hi > lo)
}

/// « 44.1 », « 96 » : une fréquence en kHz.
fn khz(rate: i64) -> String {
    if rate % 1000 == 0 { (rate / 1000).to_string() } else { format!("{:.1}", rate as f64 / 1000.) }
}

fn formats(a: &AlbumListRow) -> impl Iterator<Item = &str> {
    a.formats.as_deref().unwrap_or_default().split(',').map(str::trim).filter(|f| !f.is_empty())
}

/// Le groupe d'un album dans son niveau et son rang (les plus hauts d'abord) :
/// fréquence DSD, résolution, format, ou format et débit.
pub(crate) fn album_group(a: &AlbumListRow, tier: QualityTier) -> (String, i64) {
    let lossless = |f: &&str| LOSSLESS.contains(f);
    match tier {
        QualityTier::Dsd => {
            let rate = a.min_sample_rate.unwrap_or(0);
            (crate::helper::audio::dsd_label(rate.max(0) as u32), rate)
        }
        QualityTier::HiRes => {
            let (bits, rate) = (a.min_bits.unwrap_or(0), a.min_sample_rate.unwrap_or(0));
            (format!("{bits}/{}", khz(rate)), bits * 1_000_000 + rate)
        }
        QualityTier::Cd => (formats(a).find(lossless).unwrap_or("FLAC").to_string(), 0),
        QualityTier::High | QualityTier::Standard => {
            let format = formats(a).find(|f| !lossless(f)).unwrap_or("MP3");
            let avg = a.lossy_bitrate.unwrap_or(0.).round() as i64;
            let nominal = BITRATES.iter().copied().min_by_key(|b| (b - avg).abs()).unwrap_or(128);
            (format!("{format} {nominal}"), nominal)
        }
        QualityTier::Unknown => (formats(a).next().map(str::to_string).unwrap_or_else(|| t("quality_view.no_format")), 0),
    }
}

impl QualityPick {
    pub fn matches(&self, a: &AlbumListRow) -> bool {
        album_tier(a) == self.tier && self.group.as_ref().is_none_or(|g| album_group(a, self.tier).0 == *g)
    }

    /// « Hi-Res · 24/96 », ou le niveau seul.
    pub fn label(&self) -> String {
        match &self.group {
            Some(g) => format!("{} · {g}", self.tier.name()),
            None => self.tier.name(),
        }
    }
}
