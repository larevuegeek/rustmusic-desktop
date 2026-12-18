/// Palier de qualité.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tier {
    Dsd,
    Hires,
    Lossless,
    Lossy,
}
