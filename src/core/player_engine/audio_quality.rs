//! Audio quality profile.
//!
//! `Auto / High / Medium / Low / Minimal` dans Paramètres › Audio ; ce que règle chaque profil
//! (rééchantillonneur, réserve, tampon de sortie) est dans `karbon_audio::player::QualityProfile`.

use serde::{Deserialize, Serialize};

use crate::core::system::detect;

/// Concrete quality preset applied to the audio pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioQualityProfile {
    High,
    Medium,
    Low,
    /// Drastic mode for very limited hardware (VMs without CPU passthrough,
    /// old machines). Sacrifies audio quality to guarantee playback.
    Minimal,
}

/// What the user configured in Settings. `Auto` is resolved at runtime to
/// one of the concrete profiles via [`AudioQualitySetting::resolve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioQualitySetting {
    Auto,
    High,
    Medium,
    Low,
    Minimal,
}

impl AudioQualitySetting {
    /// Parse the value stored in the `settings` table (defaults to `Auto`).
    pub fn parse_or_auto(value: Option<&str>) -> Self {
        match value.map(str::to_ascii_lowercase).as_deref() {
            Some("high") => Self::High,
            Some("medium") => Self::Medium,
            Some("low") => Self::Low,
            Some("minimal") => Self::Minimal,
            _ => Self::Auto,
        }
    }

    /// String form for persistence.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
            Self::Minimal => "minimal",
        }
    }

    /// Resolve to a concrete [`AudioQualityProfile`]. For `Auto`, runs the
    /// host-environment detection.
    pub fn resolve(self) -> AudioQualityProfile {
        match self {
            Self::High => AudioQualityProfile::High,
            Self::Medium => AudioQualityProfile::Medium,
            Self::Low => AudioQualityProfile::Low,
            Self::Minimal => AudioQualityProfile::Minimal,
            Self::Auto => detect_auto_profile(),
        }
    }
}

// ─── Auto detection ──────────────────────────────────────────────────

/// Pick a profile based on the host environment.
///   - virtualised (VM/container), fewer than 4 logical cores → `Minimal` (sécurité max)
///   - virtualised, 4 cores or more → `Medium` : tampon de 1,5 s contre les à-coups de la
///     VM, mais sortie calée sur le serveur son (Minimal y ajoute 500 ms, entendus à
///     chaque changement de volume ou pause)
///   - fewer than 4 logical cores → `Medium`
///   - otherwise                  → `High`
pub fn detect_auto_profile() -> AudioQualityProfile {
    auto_profile(detect::is_virtualized(), detect::logical_cpu_count())
}

fn auto_profile(virtualized: bool, cores: usize) -> AudioQualityProfile {
    match (virtualized, cores >= 4) {
        (true, false) => AudioQualityProfile::Minimal,
        (true, true) | (false, false) => AudioQualityProfile::Medium,
        (false, true) => AudioQualityProfile::High,
    }
}

#[cfg(test)]
mod tests {
    use super::{auto_profile, AudioQualityProfile};

    #[test]
    fn auto_keeps_minimal_for_small_virtual_machines_only() {
        assert_eq!(auto_profile(true, 2), AudioQualityProfile::Minimal);
        assert_eq!(auto_profile(true, 4), AudioQualityProfile::Medium);
        assert_eq!(auto_profile(false, 2), AudioQualityProfile::Medium);
        assert_eq!(auto_profile(false, 8), AudioQualityProfile::High);
    }
}
