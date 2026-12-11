use crate::models::settings::*;

pub struct SettingsView {
    pub nav: Vec<NavItem>,
    pub title: String,
    pub desc: String,
    pub modified_items: Option<(usize, String)>,
    /// « Tout replier » (`true`) ou « Tout déplier » ; aucun sous deux sections repliables.
    pub fold_all: Option<bool>,
    pub groups: Vec<OptionGroup>,
    pub search: String,
    pub none_found: Option<String>,
}
