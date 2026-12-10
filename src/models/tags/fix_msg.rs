#[derive(Debug, Clone, PartialEq)]
pub enum FixMsg {
    Open(String),
    /// Onglet « Chercher en ligne ».
    Online(bool),
    Value(usize, String),
    Siblings,
    ToggleFile(usize),
    Source(bool),
    Query(String),
    Search,
    Pick(String),
    Unpick,
    Workshop,
    Write,
    /// Aperçu hors écran : choisir le premier album trouvé.
    Auto,
}
