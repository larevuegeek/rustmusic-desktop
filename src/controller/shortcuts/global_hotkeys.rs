//! Raccourcis globaux : actifs même quand une autre application a le clavier (un jeu, un
//! navigateur). Le service du système les enregistre ; ses appuis et l'état de chaque
//! raccourci reviennent par l'événement `global-hotkey`.

use crate::app::music_app::MusicApp;
use crate::mapper::settings::{binding_text, GLOBAL_ACTIONS};
use karbon_ui::hotkeys::{Binding, GlobalHotkeys, Hotkey, HotkeyEvent, HotkeyStatus};
use karbon_ui::intl::t;
use karbon_ui::ui::runtime::{KeyCode, KeyPress};

/// Nom de l'application pour le bureau (son entrée `.desktop` sous Linux) : le portail y
/// range les raccourcis.
const APP_ID: &str = "rustmusic";

impl MusicApp {
    /// Démarre, met à jour ou arrête le service selon le réglage.
    pub(crate) fn global_hotkeys_sync(&mut self) {
        if self.export {
            return;
        }
        let bindings = if self.data.flag("global_hotkeys") { self.global_bindings() } else { Vec::new() };
        if bindings.is_empty() {
            // Le service rendu, le système libère ses combinaisons.
            self.hotkeys = None;
            self.views.settings.hotkeys.status.clear();
            return;
        }
        if self.hotkeys.is_none() {
            let app = self.backend.app.clone();
            let started = GlobalHotkeys::start(APP_ID, move |event| {
                let payload = match event {
                    HotkeyEvent::Pressed(id) => serde_json::json!({ "pressed": id }),
                    HotkeyEvent::Status(list) => {
                        let list: Vec<(String, String)> = list.into_iter().map(|(id, s)| (id, status_text(&s))).collect();
                        serde_json::json!({ "status": list })
                    }
                    _ => return,
                };
                let _ = app.emit("global-hotkey", payload);
            });
            match started {
                Ok(service) => {
                    self.hotkeys = Some(service);
                    self.views.settings.hotkeys.failed = false;
                }
                Err(e) => {
                    log::warn!("Raccourcis globaux indisponibles : {e}");
                    self.views.settings.hotkeys.failed = true;
                    return;
                }
            }
        }
        if let Some(service) = &self.hotkeys {
            service.set(bindings);
        }
    }

    /// Les combinaisons choisies, par action.
    pub(crate) fn global_overrides(&self) -> serde_json::Map<String, serde_json::Value> {
        self.data
            .setting("global_shortcuts")
            .and_then(|j| serde_json::from_str::<serde_json::Value>(j).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()
    }

    /// La combinaison globale d'une action, si elle en a une.
    pub(crate) fn global_hotkey(&self, action: &str) -> Option<Hotkey> {
        self.global_overrides().get(action).and_then(|v| v.as_str()).and_then(Hotkey::parse)
    }

    fn global_bindings(&self) -> Vec<Binding> {
        GLOBAL_ACTIONS
            .iter()
            .filter_map(|(action, label)| Some(Binding::new(*action, t(label), self.global_hotkey(action)?)))
            .collect()
    }

    /// Un appui ou l'état des raccourcis, venus du service.
    pub(crate) fn global_hotkey_event(&mut self, payload: &serde_json::Value) -> bool {
        if let Some(id) = payload["pressed"].as_str() {
            // Pendant une saisie, la combinaison tapée ne déclenche rien.
            if self.views.settings.hotkeys.editing.is_some() {
                return false;
            }
            return self.shortcut_run(id);
        }
        if let Some(list) = payload["status"].as_array() {
            self.views.settings.hotkeys.status = list
                .iter()
                .filter_map(|pair| Some((pair[0].as_str()?.to_string(), pair[1].as_str()?.to_string())))
                .collect();
            return true;
        }
        false
    }

    /// Combinaison tapée pendant la saisie d'un raccourci global ; Échap annule.
    pub(crate) fn global_hotkey_typed(&mut self, action: &str, press: &KeyPress) -> bool {
        let state = &mut self.views.settings.hotkeys;
        if press.key == KeyCode::Escape && !(press.control || press.alt || press.shift || press.meta) {
            state.editing = None;
            state.notice = None;
            self.global_hotkeys_sync();
            return true;
        }
        let Some(hotkey) = Hotkey::from_press(press) else { return false };
        if !hotkey.is_safe() {
            state.notice = Some(t("settings.global_need_modifier"));
            return true;
        }
        let mut overrides = self.global_overrides();
        // Une combinaison sert une seule action.
        let text = binding_text(hotkey);
        overrides.retain(|k, v| k == action || v.as_str().and_then(Hotkey::parse) != Some(hotkey));
        overrides.insert(action.to_string(), serde_json::Value::String(text));
        let state = &mut self.views.settings.hotkeys;
        state.editing = None;
        state.notice = None;
        self.set_setting("global_shortcuts", serde_json::Value::Object(overrides).to_string());
        true
    }

    /// Début ou fin de la saisie d'une combinaison globale : le temps de la saisie, les
    /// raccourcis du système sont rendus, sinon la combinaison tapée n'arriverait pas à la
    /// fenêtre.
    pub(crate) fn global_hotkey_edit(&mut self, action: &str) {
        let state = &mut self.views.settings.hotkeys;
        state.notice = None;
        if state.editing.as_deref() == Some(action) {
            state.editing = None;
            self.global_hotkeys_sync();
            return;
        }
        state.editing = Some(action.to_string());
        self.views.settings.shortcut_editing = None;
        if let Some(service) = &self.hotkeys {
            service.set(Vec::new());
        }
    }

    pub(crate) fn global_hotkey_clear(&mut self, action: &str) {
        let mut overrides = self.global_overrides();
        overrides.remove(action);
        let value = if overrides.is_empty() { String::new() } else { serde_json::Value::Object(overrides).to_string() };
        self.set_setting("global_shortcuts", value);
    }

    /// Réglages du bureau pour ces raccourcis (Linux sous Wayland).
    pub(crate) fn global_hotkey_configure(&self) {
        if let Some(service) = &self.hotkeys {
            service.configure();
        }
    }
}

fn status_text(status: &HotkeyStatus) -> String {
    match status {
        HotkeyStatus::Active { trigger: Some(keys) } => format!("active:{keys}"),
        HotkeyStatus::Active { trigger: None } => "active".into(),
        HotkeyStatus::Taken => "taken".into(),
        _ => "unavailable".into(),
    }
}
