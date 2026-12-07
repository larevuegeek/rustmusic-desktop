use crate::models::app::Choice;
use crate::models::quality::*;

pub struct QualityView {
    pub tiers: Vec<TierView>,
    /// Pastilles : (niveau, nom, teinte).
    pub index: Vec<(QualityTier, String, f32)>,
    pub views: Vec<Choice>,
}
