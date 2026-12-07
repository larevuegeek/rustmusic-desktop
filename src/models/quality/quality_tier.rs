/// Le niveau de qualité d'un album, fixé par son morceau le plus faible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum QualityTier {
    Unknown,
    Standard,
    High,
    Cd,
    HiRes,
    Dsd,
}
