/// Élément facultatif de la page imprimée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintPart {
    Title,
    Artist,
    Album,
    Cover,
    Translation,
}
