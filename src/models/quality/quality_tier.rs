/// Le niveau de qualité d'un titre ; un album figure à chaque niveau où il en a.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum QualityTier {
    Unknown,
    Standard,
    High,
    Cd,
    HiRes,
    Dsd,
}
