use crate::mapper::settings::*;
use crate::app::music_app::MusicApp;
use karbon_ui::ui::editor::{hex_of, ColorMsg, FieldChange};

impl MusicApp {
    /// Garde l'ordre choisi, un onglet rajouté va à la fin ; la dernière section reste.
    pub(crate) fn toggle_library_tab(&mut self, key: &str) {
        let kept_items = self.library_tab_keys();
        let next_item: Vec<&str> = if kept_items.contains(&key) {
            kept_items.iter().copied().filter(|c| *c != key).collect()
        } else {
            let Some((known, _)) = LIBRARY_TABS.iter().find(|(k, _)| *k == key) else { return };
            kept_items.iter().copied().chain([*known]).collect()
        };
        if !next_item.iter().any(|k| crate::models::app::Section::from_key(k).is_some()) {
            return;
        }
        self.set_setting("library_tabs", serde_json::to_string(&next_item).unwrap_or_default());
    }

    /// Geste dans le sélecteur de l'accent : la couleur s'applique au relâchement.
    pub(crate) fn accent_color(&mut self, message: ColorMsg) -> bool {
        let reply = self.views.settings.accent_colors.update(message);
        match reply.event {
            Some(e) if e.change == FieldChange::Commit => {
                self.set_setting("accent_color", hex_of(e.rgb).to_lowercase());
                true
            }
            _ => reply.rebuild,
        }
    }

    /// Les onglets affichés dans l'ordre donné (glisser-déposer du mode édition).
    pub(crate) fn set_library_tabs(&mut self, keys: &[&str]) {
        self.set_setting("library_tabs", serde_json::to_string(keys).unwrap_or_default());
    }
}
