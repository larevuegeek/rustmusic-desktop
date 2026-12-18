//! Ce que fait chaque raccourci (table `ACTIONS`), qu'il vienne de la fenêtre ou du système.

use crate::app::music_app::MusicApp;
use crate::models::app::{Msg, Route, SettingsPage};
use crate::models::player::MiniMsg;

impl MusicApp {
    /// Applique l'action `action` ; `true` si la vue est à refaire.
    pub(crate) fn shortcut_run(&mut self, action: &str) -> bool {
        let msg = match action {
            "playPause" => Msg::TogglePlay,
            "seekForward" => Msg::SeekBy(10.),
            "seekBackward" => Msg::SeekBy(-10.),
            "next" => Msg::Next,
            "previous" => Msg::Previous,
            "volumeUp" => Msg::Volume(f64::from(self.data.volume.saturating_add(5).min(100))),
            "volumeDown" => Msg::Volume(f64::from(self.data.volume.saturating_sub(5))),
            "mute" => Msg::Mute,
            "search" => {
                self.search_focus = self.search_focus.wrapping_add(1).max(1);
                return true;
            }
            "openSettings" => Msg::Go(Route::Settings(SettingsPage::General)),
            "toggleWindow" => {
                self.toggle_main_window();
                return false;
            }
            "toggleMini" => Msg::Mini(MiniMsg::Toggle),
            "zoomIn" => return self.zoom_step(1),
            "zoomOut" => return self.zoom_step(-1),
            "zoomReset" => return self.zoom_step(0),
            _ => return false,
        };
        self.handle(msg)
    }
}
