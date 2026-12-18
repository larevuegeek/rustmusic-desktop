//! Les gravités du bilan « À corriger ».

/// Ce qui empêche de retrouver un morceau d'abord ; icône et couleur de chaque gravité,
/// lisibles sur les deux thèmes.
pub(crate) const ORDER: [(&str, &str, &str); 5] = [
    ("essential", "lucide:circle-alert", "#e5484d"),
    ("coherence", "lucide:git-compare-arrows", "#e08a00"),
    ("duplicate", "lucide:copy", "#8b5cf6"),
    ("incomplete", "lucide:circle-dashed", "#0ea5e9"),
    ("blocked", "lucide:lock", "#8a8f98"),
];

/// Icône et couleur d'une gravité.
pub(crate) fn severity_style(severity: &str) -> (&'static str, &'static str) {
    let o = ORDER.iter().find(|o| o.0 == severity).unwrap_or(&ORDER[4]);
    (o.1, o.2)
}
