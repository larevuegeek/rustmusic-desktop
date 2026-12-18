//! Afficher et masquer la fenêtre principale : icône de la barre système, relance
//! (`/showhide`), raccourci global.

use karbon_ui::window::{WindowAction, WindowChange, WindowCommand, WindowId, WindowState};

use crate::app::music_app::MusicApp;

impl MusicApp {
    /// Montrée, restaurée si réduite et passée au premier plan.
    pub(crate) fn show_main_window(&mut self) {
        self.window_commands.push(WindowCommand::Change(WindowId::MAIN, WindowChange::Focus));
        // Ouverte cachée : agrandie ou plein écran au premier affichage seulement.
        if let Some(change) = self.shown_as.take() {
            self.window_commands.push(WindowCommand::Change(WindowId::MAIN, change));
        }
    }

    /// Masquée, la lecture continue ; réduite si aucune icône ne permet de la retrouver.
    pub(crate) fn hide_main_window(&mut self) {
        self.window_commands.push(if karbon_ui::window::tray_available() == Some(false) {
            WindowCommand::Action(WindowId::MAIN, WindowAction::Minimize)
        } else {
            WindowCommand::Change(WindowId::MAIN, WindowChange::Visible(false))
        });
    }

    pub(crate) fn toggle_main_window(&mut self) {
        if in_front(&self.views.mini.window) {
            self.hide_main_window();
        } else {
            self.show_main_window();
        }
    }
}

/// Sous les yeux : cachée, réduite ou derrière une autre, elle est d'abord ramenée.
fn in_front(window: &WindowState) -> bool {
    window.visible && window.focused && !window.minimized
}

#[cfg(test)]
mod tests;
