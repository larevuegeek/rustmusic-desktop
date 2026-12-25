//! Réglage Replay Gain de l'appli (`replay_gain_mode`) ; karbon-audio lit les gains des tags
//! et les applique avec le volume, sans jamais toucher au DSD natif.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayGainMode {
    /// Aucun traitement (défaut) : le fichier est joué tel quel.
    Off,
    /// Chaque morceau au même niveau perçu.
    Track,
    /// Même gain pour tout l'album : ses écarts de niveau sont gardés.
    Album,
}

impl ReplayGainMode {
    pub fn parse_or_off(value: Option<&str>) -> Self {
        match value.map(str::to_ascii_lowercase).as_deref() {
            Some("track") => Self::Track,
            Some("album") => Self::Album,
            _ => Self::Off,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Track => "track",
            Self::Album => "album",
        }
    }
}
