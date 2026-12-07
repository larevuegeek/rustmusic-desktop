use crate::models::quality::*;

#[derive(Debug, Clone, PartialEq)]
pub enum QualityMsg {
    /// N'afficher qu'un niveau (pastille), ou tous.
    Jump(Option<QualityTier>),
    /// Les albums d'un niveau, ou d'un de ses groupes, dans l'onglet Albums.
    Open(QualityPick),
    Mix(QualityPick),
}
