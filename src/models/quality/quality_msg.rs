use crate::models::quality::*;

#[derive(Debug, Clone, PartialEq)]
pub enum QualityMsg {
    /// N'afficher qu'un niveau (pastille), ou tous.
    Jump(Option<QualityTier>),
    /// La fiche d'un niveau, ou d'un de ses groupes.
    Open(QualityPick),
    Mix(QualityPick),
}
