//! Les libellés d'un son : plaque, nom, format et débit.

use crate::mapper::quality::quality_tier::{khz, tier_of};
use crate::models::quality::*;
use crate::query::track::track_list_row::TrackListRow;
use karbon_ui::intl;
use karbon_ui::intl::{t, t_with};

/// « 44,1 » ou « 44.1 » selon la langue.
fn local_khz(rate: i64) -> String {
    if rate % 1000 == 0 { khz(rate) } else { intl::decimal(rate as f64 / 1000., 1) }
}

impl Sound {
    /// `None` : format inconnu, rien à comparer.
    pub fn of(format: &str, bits: i64, rate: i64, kbps: i64) -> Option<Self> {
        let format = format.trim().to_uppercase();
        let tier = tier_of(&format, bits, rate, kbps);
        if format.is_empty() || tier == QualityTier::Unknown {
            return None;
        }
        let lossy = matches!(tier, QualityTier::High | QualityTier::Standard);
        let (bits, rate) = match tier {
            _ if lossy => (0, 0),
            QualityTier::Dsd => (1, rate),
            _ => (bits, rate),
        };
        Some(Self { tier, format, bits, rate, kbps })
    }

    pub fn of_track(x: &TrackListRow) -> Option<Self> {
        let n = |v: Option<i32>| i64::from(v.unwrap_or(0));
        Self::of(x.audio_format.as_deref().unwrap_or_default(), n(x.bits_per_sample), n(x.sample_rate), n(x.bitrate))
    }

    /// Ce qui distingue deux qualités, gardé en base ; avec perte, le format seul.
    pub fn key(&self) -> String {
        if self.lossy() { self.format.clone() } else { format!("{}|{}|{}|{}", self.tier.rank(), self.format, self.bits, self.rate) }
    }

    pub fn lossy(&self) -> bool {
        matches!(self.tier, QualityTier::High | QualityTier::Standard)
    }

    /// Place, la meilleure en plus grand.
    pub fn order(&self) -> (i64, i64, i64, i64) {
        (self.tier.rank(), self.bits, self.rate, self.kbps)
    }

    /// « HR », « CD », « MP3 ».
    pub fn plate(&self) -> String {
        if self.lossy() { self.format.clone() } else { self.tier.short().into() }
    }

    /// « Hi-Res », « Qualité CD », « MP3 ».
    pub fn name(&self) -> String {
        if self.lossy() { self.format.clone() } else { self.tier.name() }
    }

    /// Le mini badge d'un album : « Hi-Res », « CD », « MP3 ».
    pub fn badge(&self) -> String {
        if self.tier == QualityTier::HiRes { self.tier.name() } else { self.plate() }
    }

    /// « 24/96 », « DSD64 », « 320 kb/s ».
    pub fn short(&self) -> String {
        match self.tier {
            QualityTier::Dsd => crate::helper::audio::dsd_label(self.rate.max(0) as u32),
            _ if self.lossy() => format!("{} kb/s", self.kbps),
            _ => format!("{}/{}", self.bits, local_khz(self.rate)),
        }
    }

    /// « FLAC 24 bits / 96 kHz », « DSF DSD64 », « 320 kb/s ».
    pub fn detail(&self) -> String {
        match self.tier {
            QualityTier::Dsd => format!("{} {}", self.format, self.short()),
            _ if self.lossy() => self.short(),
            _ => format!("{} {}", self.format, t_with("versions.depth", &[("b", &self.bits.to_string()), ("k", &local_khz(self.rate))])),
        }
    }
}

impl VersionPolicy {
    pub const ALL: [VersionPolicy; 3] = [VersionPolicy::Best, VersionPolicy::Cd, VersionPolicy::Light];

    pub fn parse(text: &str) -> Self {
        Self::ALL.into_iter().find(|p| p.key() == text).unwrap_or_default()
    }

    pub fn key(self) -> &'static str {
        match self {
            VersionPolicy::Best => "best",
            VersionPolicy::Cd => "cd",
            VersionPolicy::Light => "light",
        }
    }

    pub fn label(self) -> String {
        t(&format!("versions.policy_{}", self.key()))
    }

    pub fn rule(self) -> String {
        t(&format!("versions.policy_{}_desc", self.key()))
    }
}

/// Les mini badges d'un album ; deux du même nom (« Hi-Res ») disent leur résolution.
pub(crate) fn badges(offers: &[AlbumOffer]) -> Vec<(QualityTier, String)> {
    let names: Vec<String> = offers.iter().map(|o| o.sound.badge()).collect();
    offers
        .iter()
        .zip(&names)
        .map(|(o, name)| {
            let twice = names.iter().filter(|n| *n == name).count() > 1;
            let text = match () {
                _ if !twice => name.clone(),
                _ if offers.iter().filter(|x| x.sound.short() == o.sound.short()).count() > 1 => o.sound.format.clone(),
                _ => o.sound.short(),
            };
            (o.sound.tier, text)
        })
        .collect()
}
