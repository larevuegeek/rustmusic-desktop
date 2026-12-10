use karbon_ui::intl::t;

/// Le nom d'un menu : jamais vide, karbon-ui refuse un menu sans nom (#84).
pub fn or_untitled(name: &str) -> String {
    if name.trim().is_empty() { t("common.unknown_title") } else { name.to_string() }
}
