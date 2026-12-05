//! L'accueil personnalisé : blocs masqués et ordre, gardés dans les réglages.

use crate::app::music_app::MusicApp;
use crate::mapper::home::RECENT_KEY;
use crate::models::home::HomeMsg;

impl MusicApp {
    pub(crate) fn home_update(&mut self, msg: HomeMsg) -> bool {
        match msg {
            HomeMsg::Customize(on) => self.views.home_customizing = on,
            // « Récemment joués » suit le réglage déjà proposé dans Apparence.
            HomeMsg::Show(RECENT_KEY, on) => self.set_setting("show_recent_in_home", if on { "true" } else { "false" }),
            HomeMsg::Show(key, on) => {
                let mut hidden = self.data.home_hidden();
                hidden.retain(|k| k != key);
                if !on {
                    hidden.push(key.to_string());
                }
                self.set_setting("home_hidden", serde_json::to_string(&hidden).unwrap_or_default());
            }
            HomeMsg::Move(key, up) => {
                let mut order = self.data.home_order();
                let Some(i) = order.iter().position(|k| *k == key) else { return false };
                let j = if up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < order.len()) };
                let Some(j) = j else { return false };
                order.swap(i, j);
                self.set_setting("home_order", serde_json::to_string(&order).unwrap_or_default());
            }
        }
        true
    }
}
