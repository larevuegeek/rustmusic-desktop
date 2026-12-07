use crate::models::quality::QualityTier;

#[derive(Default)]
pub struct QualityPage {
    pub library_id: i64,
    pub only: Option<QualityTier>,
}
