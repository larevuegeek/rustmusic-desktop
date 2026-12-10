//! Panneau de droite (file et paroles, #71) et panneau « En cours » à sa gauche (#81).

use crate::app::music_app::MusicApp;
use crate::mapper::settings::settings_page::set_msg;
use crate::models::app::{Menu, Msg};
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
}
