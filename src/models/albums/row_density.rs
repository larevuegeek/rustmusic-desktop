/// Hauteur des lignes de titres (pages album et artiste), réglage `track_density`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowDensity {
    Compact,
    #[default]
    Standard,
    Airy,
}

impl RowDensity {
    pub const ALL: [RowDensity; 3] = [RowDensity::Compact, RowDensity::Standard, RowDensity::Airy];

    /// Valeur enregistrée ; inconnue ou vide : standard.
    pub fn parse(value: &str) -> Self {
        match value {
            "compact" => Self::Compact,
            "airy" => Self::Airy,
            _ => Self::Standard,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::Standard => "standard",
            Self::Airy => "airy",
        }
    }
}
