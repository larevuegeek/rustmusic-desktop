//! Les niveaux de qualité : classement d'un album, groupes, libellés.

use crate::helper::audio::is_lossless;
use crate::mapper::quality::album_quality::group_of;
use crate::models::quality::*;
use crate::query::album::album_list_row::AlbumListRow;
use crate::query::track::track_list_row::TrackListRow;
use karbon_ui::intl::t;

/// Débits nominaux : un débit moyen est rangé sous le plus proche.
const BITRATES: [i64; 6] = [320, 256, 192, 128, 96, 64];
const DTS_BITRATES: [i64; 3] = [1536, 1235, 768];
const AC3_BITRATES: [i64; 9] = [640, 448, 384, 320, 256, 192, 128, 96, 64];

impl QualityTier {
    /// Du meilleur au moins bon : l'ordre de la page.
    pub const ALL: [QualityTier; 6] = [QualityTier::Dsd, QualityTier::HiRes, QualityTier::Cd, QualityTier::High, QualityTier::Standard, QualityTier::Unknown];

    /// Depuis le rang SQL d'un titre (`TRACK_QUALITY_RANK`).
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

    pub fn rank(self) -> i64 {
        match self {
            QualityTier::Dsd => 6,
            QualityTier::HiRes => 5,
            QualityTier::Cd => 4,
            QualityTier::High => 3,
            QualityTier::Standard => 2,
            QualityTier::Unknown => 0,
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
            QualityTier::Dsd => 300.,
            QualityTier::HiRes => 85.,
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

/// L'album a des titres à plusieurs niveaux.
pub(crate) fn album_mixed(a: &AlbumListRow) -> bool {
    a.qualities.tiers().len() > 1
}

/// Le niveau d'un titre : la règle de `TRACK_QUALITY_RANK`.
pub(crate) fn track_tier(x: &TrackListRow) -> QualityTier {
    let n = |v: Option<i32>| i64::from(v.unwrap_or(0));
    tier_of(&track_format(x), n(x.bits_per_sample), n(x.sample_rate), n(x.bitrate))
}

/// `format` en capitales.
pub(crate) fn tier_of(format: &str, bits: i64, rate: i64, kbps: i64) -> QualityTier {
    match format {
        _ if bits == 1 => QualityTier::Dsd,
        "DSF" | "DFF" => QualityTier::Dsd,
        f if is_lossless(f, bits) => if bits > 16 || rate > 48_000 { QualityTier::HiRes } else { QualityTier::Cd },
        _ => match kbps {
            224.. => QualityTier::High,
            1.. => QualityTier::Standard,
            _ => QualityTier::Unknown,
        },
    }
}

pub(crate) fn track_format(x: &TrackListRow) -> String {
    x.audio_format.as_deref().unwrap_or_default().to_uppercase()
}

/// « 44.1 », « 96 » : une fréquence en kHz.
pub(crate) fn khz(rate: i64) -> String {
    if rate % 1000 == 0 { (rate / 1000).to_string() } else { format!("{:.1}", rate as f64 / 1000.) }
}

pub(crate) fn nominal_bitrate(format: &str, kbps: i64) -> i64 {
    let known: &[i64] = match format {
        "DTS" => &DTS_BITRATES,
        "AC3" | "EAC3" => &AC3_BITRATES,
        _ => &BITRATES,
    };
    known.iter().copied().min_by_key(|b| (b - kbps).abs()).unwrap_or(128)
}

impl QualityPick {
    /// L'album a des titres à ce niveau (et dans ce groupe).
    pub fn matches(&self, a: &AlbumListRow) -> bool {
        match &self.group {
            None => a.qualities.has_tier(self.tier),
            Some(g) => a.qualities.0.iter().any(|q| q.tier == self.tier && q.label() == *g),
        }
    }

    /// Ses titres à ce niveau (et dans ce groupe).
    pub fn tracks(&self, a: &AlbumListRow) -> i64 {
        a.qualities.0.iter().filter(|q| q.tier == self.tier && self.group.as_ref().is_none_or(|g| q.label() == *g)).map(|q| q.tracks).sum()
    }

    /// Le titre est à ce niveau ; avec perte, son groupe est celui de l'album (débit moyen).
    pub fn keeps(&self, x: &TrackListRow, album: Option<&AlbumListRow>) -> bool {
        if track_tier(x) != self.tier {
            return false;
        }
        let Some(group) = &self.group else { return true };
        let format = track_format(x);
        match self.tier {
            QualityTier::High | QualityTier::Standard => album.is_some_and(|a| a.qualities.0.iter().any(|q| q.tier == self.tier && q.format == format && q.group == *group)),
            tier => {
                let (label, _) = group_of(tier, &format, x.bits_per_sample.unwrap_or(0).into(), x.sample_rate.unwrap_or(0).into(), 0);
                if label.is_empty() { t("quality_view.no_format") == *group } else { label == *group }
            }
        }
    }

    /// « Hi-Res · 24/96 », ou le niveau seul.
    pub fn label(&self) -> String {
        match &self.group {
            Some(g) => format!("{} · {g}", self.tier.name()),
            None => self.tier.name(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::library::library_album_repository::LibraryAlbumRepository;

    /// Le classement à l'écran et celui du SQL ne doivent jamais se contredire.
    #[tokio::test]
    async fn the_screen_and_the_database_rank_alike() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:").await.unwrap();
        let sql = format!(
            "SELECT {} FROM (SELECT ? AS audio_format, ? AS bits_per_sample, ? AS sample_rate, ? AS bitrate) lc, (SELECT NULL AS sample_rate, NULL AS bitrate) lt",
            LibraryAlbumRepository::TRACK_QUALITY_RANK
        );
        for (format, bits, rate, kbps, tier) in [
            ("APE", 16, 44_100, 700, QualityTier::Cd),
            ("WavPack", 24, 96_000, 2800, QualityTier::HiRes),
            ("WavPack", 1, 2_822_400, 5000, QualityTier::Dsd),
            ("TTA", 24, 48_000, 1500, QualityTier::HiRes),
            ("Musepack", 0, 44_100, 180, QualityTier::Standard),
            ("WMA", 0, 44_100, 192, QualityTier::Standard),
            ("WMA", 0, 96_000, 440, QualityTier::High),
            ("WMA", 16, 44_100, 800, QualityTier::Cd),
            ("DTS", 0, 48_000, 1509, QualityTier::High),
            ("DTS", 24, 96_000, 5000, QualityTier::HiRes),
            ("AC3", 0, 48_000, 448, QualityTier::High),
            ("EAC3", 0, 48_000, 192, QualityTier::Standard),
            ("FLAC", 16, 44_100, 900, QualityTier::Cd),
            ("MP3", 0, 44_100, 320, QualityTier::High),
        ] {
            let rank: Option<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql.clone())).bind(format).bind(bits).bind(rate).bind(kbps).fetch_one(&pool).await.unwrap();
            assert!(QualityTier::from_rank(rank) == tier, "{format} {bits}/{rate} : rang SQL {rank:?}");
            assert!(tier_of(&format.to_uppercase(), bits, rate, kbps) == tier, "{format} {bits}/{rate} : écran");
        }
    }

    #[test]
    fn bitrates_round_on_the_scale_of_their_format() {
        for (format, kbps, nominal) in [("DTS", 755, 768), ("DTS", 1509, 1536), ("AC3", 448, 448), ("EAC3", 190, 192), ("WMA", 130, 128), ("MP3", 245, 256)] {
            assert_eq!(nominal_bitrate(format, kbps), nominal, "{format} {kbps}");
        }
    }

    #[test]
    fn a_lossy_track_is_never_hi_res() {
        use crate::mapper::tracks::track_quality::tier;
        use crate::models::tracks::Tier;
        assert!(tier(Some("WMA"), None, Some(96_000)) == Tier::Lossy);
        assert!(tier(Some("DTS"), Some(24), Some(96_000)) == Tier::Hires);
        assert!(tier(Some("WMA"), Some(16), Some(44_100)) == Tier::Lossless);
        assert!(tier(Some("FLAC"), Some(16), Some(96_000)) == Tier::Hires);
        assert!(tier(None, None, Some(96_000)) == Tier::Hires);
    }
}
