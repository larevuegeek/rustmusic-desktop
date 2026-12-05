//! Les blocs de l'accueil : ordre et visibilité, lus dans les réglages.

use crate::app::music_app::MusicApp;
use crate::models::app::Data;
use crate::models::home::HomeWidget;
use karbon_ui::intl::t;

/// Le bloc « Récemment joués », dont l'affichage est un réglage d'Apparence.
pub const RECENT_KEY: &str = "recently_played";

/// Les blocs dans l'ordre par défaut, avec leur titre.
pub const WIDGETS: [(&str, &str); 8] = [
    ("resume", "podcasts.resume_listening"),
    ("for_you", "home.for_you"),
    ("custom_mixes", "mix_view.yours"),
    ("decades", "home.decades"),
    ("playlists", "playlists_view.home_title"),
    ("genres", "home.explore_genres"),
    ("recently_added", "home.recently_added"),
    (RECENT_KEY, "home.recently_played"),
];

/// L'ordre enregistré (`["genres", …]`), complété des blocs qu'il ne cite pas (nouveaux
/// blocs) à leur place par défaut ; les clés inconnues sont ignorées.
pub(crate) fn widget_order(saved: Option<&str>) -> Vec<&'static str> {
    let saved: Vec<String> = saved.and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
    let mut order: Vec<&'static str> = Vec::new();
    for key in saved.iter().filter_map(|k| WIDGETS.iter().find(|w| w.0 == k).map(|w| w.0)) {
        if !order.contains(&key) {
            order.push(key);
        }
    }
    for (i, (key, _)) in WIDGETS.iter().enumerate() {
        if !order.contains(key) {
            // Après le bloc qui le précède par défaut, sinon en tête.
            let at = WIDGETS[..i].iter().rev().find_map(|(k, _)| order.iter().position(|o| o == k)).map_or(0, |p| p + 1);
            order.insert(at, key);
        }
    }
    order
}

impl Data {
    pub(crate) fn home_order(&self) -> Vec<&'static str> {
        widget_order(self.setting("home_order"))
    }

    pub(crate) fn home_hidden(&self) -> Vec<String> {
        self.setting("home_hidden").and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default()
    }

    pub(crate) fn home_widget_on(&self, key: &str) -> bool {
        if key == RECENT_KEY {
            self.flag_default_on("show_recent_in_home")
        } else {
            !self.home_hidden().iter().any(|k| k == key)
        }
    }
}

impl MusicApp {
    /// Les blocs de l'accueil dans l'ordre choisi, masqués compris.
    pub fn home_widgets(&self) -> Vec<HomeWidget> {
        let order = self.data.home_order();
        let n = order.len();
        order
            .into_iter()
            .enumerate()
            .map(|(i, key)| HomeWidget {
                key,
                label: WIDGETS.iter().find(|w| w.0 == key).map(|w| t(w.1)).unwrap_or_default(),
                visible: self.data.home_widget_on(key),
                first: i == 0,
                last: i + 1 == n,
            })
            .collect()
    }
}
