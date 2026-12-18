//! Les onglets de la bibliothèque : ordre, affichage et menu du clic droit.

use crate::app::music_app::MusicApp;
use crate::controller::sidebar::sidebar_update::moved;
use crate::mapper::settings::default_order;
use crate::models::app::{Msg, Route, SettingsPage};
use crate::models::layout::{TabMenu, TabsMsg, ToastKind};
use karbon_ui::intl::{t, t_with};
use karbon_ui::ui::drag_drop::DropPosition;

#[cfg(test)]
mod tests;

const UNDO_MS: u64 = 6000;

impl MusicApp {
    pub(crate) fn tabs_update(&mut self, msg: TabsMsg) -> bool {
        if let TabsMsg::Menu(key, at) = msg {
            self.menu = None;
            self.views.settings.show_tabs = false;
            self.views.tab_menu = Some(TabMenu { key, at });
            return true;
        }
        let closed = self.views.tab_menu.take().is_some();
        let keys = self.library_tab_keys();
        match msg {
            TabsMsg::Menu(..) | TabsMsg::CloseMenu => return closed,
            TabsMsg::Shift(key, left) => {
                let Some(i) = keys.iter().position(|k| *k == key) else { return closed };
                let Some(to) = (if left { i.checked_sub(1) } else { Some(i + 1) }).filter(|j| *j < keys.len()) else { return closed };
                self.set_library_tabs(&moved(&keys, i, to, !left));
            }
            TabsMsg::Drop(e) => self.set_library_tabs(&moved(&keys, e.source as usize, e.target as usize, e.position == DropPosition::After)),
            TabsMsg::Toggle(key) => self.toggle_library_tab(key),
            TabsMsg::Hide(key) => {
                self.toggle_library_tab(key);
                if self.library_tab_keys() == keys {
                    return closed;
                }
                let name = crate::mapper::settings::tab_label(key);
                let undo = (t("history.undo"), Msg::Tabs(TabsMsg::Put(keys)));
                self.toast_action(ToastKind::Info, t_with("settings.tabs_hidden", &[("name", &name)]), None, undo, UNDO_MS);
            }
            TabsMsg::Put(keys) => self.set_library_tabs(&keys),
            TabsMsg::Sort => self.set_library_tabs(&default_order(&keys)),
            TabsMsg::Organize => {
                // La page s'ouvre après ce message (`settings_open`), sauf si elle l'est déjà.
                let moved = self.handle(Msg::Go(Route::Settings(SettingsPage::Appearance)));
                let settings = &mut self.views.settings;
                settings.search.clear();
                settings.replies.remove("settings.library_nav");
                settings.tabs_asked = moved;
                settings.show_tabs = !moved;
            }
        }
        true
    }
}
