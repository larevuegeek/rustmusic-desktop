//! Les touches de la fenêtre quand aucun champ de saisie n'a le clavier : raccourcis de
//! RustMusic, et saisie d'une nouvelle combinaison dans Réglages › Raccourcis.

use crate::app::music_app::MusicApp;
use crate::models::app::{Msg, Route, SettingsPage};
use crate::models::playlists::FoundPlaylistsMsg;
use crate::mapper::settings::{binding_text, ACTIONS};
use karbon_ui::hotkeys::Hotkey;
use karbon_ui::intl::t;
use karbon_ui::ui::runtime::{KeyCode, KeyPress};

/// Actions qui se répètent tant que la touche est tenue.
const REPEATED: [&str; 4] = ["seekForward", "seekBackward", "volumeUp", "volumeDown"];

impl MusicApp {
    pub(crate) fn key_pressed(&mut self, press: KeyPress) -> bool {
        if !press.pressed {
            return false;
        }
        // Saisie commencée dans les réglages puis page quittée : abandonnée.
        let on_page = matches!(self.route(), Route::Settings(SettingsPage::Shortcuts));
        if !on_page && (self.views.settings.hotkeys.editing.is_some() || self.views.settings.shortcut_editing.is_some()) {
            self.views.settings.shortcut_editing = None;
            if self.views.settings.hotkeys.editing.take().is_some() {
                self.global_hotkeys_sync();
            }
        }
        if let Some(action) = self.views.settings.hotkeys.editing.clone() {
            return self.global_hotkey_typed(&action, &press);
        }
        if let Some(action) = self.views.settings.shortcut_editing.clone() {
            return self.shortcut_typed(&action, &press);
        }
        if press.key == KeyCode::Escape && self.views.found_playlists.is_some() {
            return self.handle(Msg::FoundPlaylists(FoundPlaylistsMsg::Close));
        }
        // Une fenêtre par-dessus garde ses touches.
        if self.views.popin.is_some() || self.views.found_playlists.is_some() {
            return false;
        }
        // Boutons de côté de la souris (ou touches Précédent, Suivant) : l'historique, comme un navigateur.
        match press.key {
            KeyCode::BrowserBack => return self.handle(Msg::Back),
            KeyCode::BrowserForward => return self.handle(Msg::Forward),
            _ => {}
        }
        let Some(hotkey) = Hotkey::from_press(&press) else { return false };
        if let Some(done) = self.workshop_key(&hotkey) {
            return done;
        }
        let Some(action) = ACTIONS.iter().map(|a| a.0).find(|a| self.shortcut_hotkeys(a).contains(&hotkey)) else {
            return false;
        };
        if press.repeat && !REPEATED.contains(&action) {
            return false;
        }
        self.shortcut_run(action)
    }

    /// Les combinaisons d'une action : les siennes, sinon celles d'origine.
    pub(crate) fn shortcut_hotkeys(&self, action: &str) -> Vec<Hotkey> {
        self.shortcut_bindings(action).iter().filter_map(|b| Hotkey::parse(b)).collect()
    }

    /// Nouvelle combinaison de l'action en saisie ; Échap annule.
    fn shortcut_typed(&mut self, action: &str, press: &KeyPress) -> bool {
        if press.key == KeyCode::Escape && !(press.control || press.alt || press.shift || press.meta) {
            self.views.settings.shortcut_editing = None;
            self.views.settings.shortcut_notice = None;
            return true;
        }
        let Some(hotkey) = Hotkey::from_press(press) else { return false };
        let taken = ACTIONS.iter().find(|a| a.0 != action && self.shortcut_hotkeys(a.0).contains(&hotkey));
        if let Some((_, label, _)) = taken {
            self.views.settings.shortcut_notice = Some(t("settings.shortcut_in_use").replace("{action}", &t(label)));
            return true;
        }
        let mut overrides = self.shortcut_overrides();
        overrides.insert(action.to_string(), serde_json::json!([binding_text(hotkey)]));
        self.views.settings.shortcut_editing = None;
        self.views.settings.shortcut_notice = None;
        self.set_setting("shortcuts", serde_json::Value::Object(overrides).to_string());
        true
    }
}
