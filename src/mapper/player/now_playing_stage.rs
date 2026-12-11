//! Panneau de droite (file et paroles, #71) et panneau « En cours » à sa gauche (#81).

use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;

use crate::mapper::settings::settings_page::{default_setting, segments, set_msg};
use crate::models::app::{Choice, Menu, Msg};
use crate::models::home::ViewModel;

impl MusicApp {
    /// Le panneau de droite est ouvert, sur la file ou sur les paroles.
    pub fn side_panel_open(&self) -> bool {
        self.open(Menu::File) || self.open(Menu::Lyrics)
    }

    /// Le panneau « En cours » est affiché : réglage actif et un morceau chargé (pas une radio).
    pub fn stage_shown(&self, vm: &ViewModel) -> bool {
        self.now_playing_stage() && !vm.details.path.is_empty() && self.data.player.radio.is_none()
    }

    /// Bascule « Masquer / Afficher le lecteur à gauche » des outils du panneau.
    pub fn stage_toggle(&self) -> Msg {
        set_msg("now_playing_pane", if self.now_playing_stage() { "blur" } else { "stage" })
    }

    /// Choix du menu « Affichage du lecteur » du panneau : le fond ou l'animation.
    pub fn stage_choices(&self, key: &'static str) -> Vec<Choice> {
        let current = self.data.setting(key).unwrap_or_else(|| default_setting(key));
        let options = if key == "now_playing_backdrop" {
            [("interface", t("settings.now_playing_backdrop_interface")), ("cover", t("settings.now_playing_backdrop_cover"))]
        } else {
            [("shutters", t("settings.now_playing_motion_shutters")), ("fade", t("settings.now_playing_motion_fade"))]
        };
        segments(key, current, &options)
    }
}
