/// Un tag de la bibliothèque et ce qu'il deviendrait avec les séparateurs cochés.
pub(crate) struct GenreExample {
    pub segments: Vec<crate::models::maintenance::TagSegment>,
    pub parts: Vec<String>,
    pub split: bool,
    pub tracks: String,
}
