/// Taille du texte des paroles imprimées.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrintSize {
    Small,
    #[default]
    Medium,
    Large,
    Karaoke,
}
