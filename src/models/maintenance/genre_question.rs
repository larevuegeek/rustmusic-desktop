/// « Séparer les genres ? » : les tags combinés trouvés (avec leur nombre de pistes) et les
/// séparateurs cochés.
pub(crate) struct GenreQuestion {
    pub combined: Vec<(String, i64)>,
    pub delimiters: String,
}
