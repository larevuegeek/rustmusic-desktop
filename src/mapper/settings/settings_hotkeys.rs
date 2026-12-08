//! Réglages › Raccourcis › Raccourcis globaux : l'interrupteur, une ligne par action avec
//! sa combinaison et ce qu'en dit le système.

use crate::app::music_app::MusicApp;
use crate::mapper::settings::{binding_text, key_caps, GLOBAL_ACTIONS};
use crate::models::app::Msg;
use crate::models::settings::{Control, KeyCap, OptionGroup, OptionRow, SettingsMsg};
use karbon_ui::hotkeys::{GlobalHotkeys, HotkeySupport};
use karbon_ui::intl::t;

impl MusicApp {
    pub(crate) fn global_group(&self) -> OptionGroup {
        let support = GlobalHotkeys::support();
        let mut rows = Vec::new();
        if support == HotkeySupport::None {
            rows.push(self.keep(OptionRow::new("global_unsupported", t("settings.global_enable"), t("settings.global_unsupported"), Control::None), "global"));
        } else {
            let desc = match support {
                HotkeySupport::Portal { .. } => t("settings.global_enable_portal"),
                _ => t("settings.global_enable_desc"),
            };
            rows.push(self.toggle_row("global_hotkeys", t("settings.global_enable"), desc, "global jeu game"));
        }
        if self.data.flag("global_hotkeys") && support != HotkeySupport::None {
            if self.views.settings.hotkeys.failed {
                rows.push(self.keep(OptionRow::new("global_failed", t("settings.global_failed"), t("settings.global_failed_desc"), Control::None), "global"));
            }
            for (action, label) in GLOBAL_ACTIONS {
                let desc = self.global_desc(action);
                rows.push(self.keep(OptionRow::new(action, t(label), desc, Control::Custom("global-shortcut")), "global"));
            }
            if matches!(support, HotkeySupport::Portal { configurable: true }) && self.hotkeys.is_some() {
                rows.push(self.keep(OptionRow::new("global_configure", t("settings.global_configure"), t("settings.global_configure_desc"), Control::Custom("global-configure")), "global"));
            }
        }
        self.option_group("global", Some(t("settings.shortcuts_global")), Some(t("settings.shortcuts_global_hint")), Some("settings.shortcuts_global"), rows)
    }

    /// Sous le titre d'une action : la saisie en cours, sinon ce qu'en dit le système.
    fn global_desc(&self, action: &str) -> String {
        let state = &self.views.settings.hotkeys;
        if state.editing.as_deref() == Some(action) {
            return state.notice.clone().unwrap_or_else(|| t("settings.global_press"));
        }
        if self.global_hotkey(action).is_none() {
            return String::new();
        }
        match state.status.get(action).map(String::as_str) {
            Some("taken") => t("settings.global_taken"),
            Some("unavailable") => t("settings.global_unavailable"),
            Some(s) => match s.strip_prefix("active:") {
                Some(keys) => t("settings.global_system_keys").replace("{keys}", keys),
                None => String::new(),
            },
            None => String::new(),
        }
    }

    /// La combinaison globale d'une action, en touches (vide sans combinaison).
    pub fn global_combo(&self, action: &str) -> Vec<KeyCap> {
        self.global_hotkey(action).map(|h| key_caps(&binding_text(h))).unwrap_or_default()
    }

    pub fn global_editing(&self, action: &str) -> bool {
        self.views.settings.hotkeys.editing.as_deref() == Some(action)
    }

    /// Le système refuse la combinaison : elle est montrée en rouge.
    pub fn global_refused(&self, action: &str) -> bool {
        matches!(self.views.settings.hotkeys.status.get(action).map(String::as_str), Some("taken" | "unavailable"))
    }

    pub fn global_edit_msg(&self, action: &str) -> Msg {
        Msg::Settings(SettingsMsg::GlobalEdit(Self::global_action(action)))
    }

    pub fn global_clear_msg(&self, action: &str) -> Msg {
        Msg::Settings(SettingsMsg::GlobalClear(Self::global_action(action)))
    }

    fn global_action(action: &str) -> &'static str {
        GLOBAL_ACTIONS.iter().find(|a| a.0 == action).map(|a| a.0).unwrap_or("playPause")
    }
}
