//! Les blocs de l'accueil : ordre et visibilité, lus dans les réglages.

use crate::app::music_app::MusicApp;
use crate::models::app::Data;
use crate::models::home::{HomeCell, HomeGrid, HomeSnapshot, HomeWidget};
use crate::mapper::home::{columns, default_size, gap, parse_heights, parse_sizes, place, rows, Heights, Sizes, Slot, PRESETS};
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

/// Les blocs qui ont un sous-titre.
pub const WITH_SUBTITLE: [&str; 4] = ["for_you", "custom_mixes", "decades", "playlists"];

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

    /// Les blocs masqués, « Récemment joués » compris quand son réglage est coupé.
    pub(crate) fn home_hidden_all(&self) -> Vec<String> {
        let mut hidden = self.home_hidden();
        hidden.retain(|k| k != RECENT_KEY);
        if !self.flag_default_on("show_recent_in_home") {
            hidden.push(RECENT_KEY.to_string());
        }
        hidden
    }

    /// Les blocs dont le sous-titre est masqué.
    pub(crate) fn home_bare(&self) -> Vec<String> {
        self.setting("home_no_subtitle").and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default()
    }

    /// Sous-titre du bloc : `None` s'il n'en a pas.
    pub(crate) fn home_subtitle(&self, key: &str) -> Option<bool> {
        WITH_SUBTITLE.contains(&key).then(|| !self.home_bare().iter().any(|k| k == key))
    }

    pub(crate) fn home_sizes(&self) -> Sizes {
        parse_sizes(self.setting("home_sizes"))
    }

    pub(crate) fn home_heights(&self) -> Heights {
        parse_heights(self.setting("home_heights"))
    }

    pub(crate) fn home_widget_on(&self, key: &str) -> bool {
        if key == RECENT_KEY {
            self.flag_default_on("show_recent_in_home")
        } else {
            !self.home_hidden().iter().any(|k| k == key)
        }
    }

    /// La disposition courante, pour l'historique.
    pub(crate) fn home_snapshot(&self) -> HomeSnapshot {
        HomeSnapshot {
            order: self.home_order(),
            sizes: self.home_sizes(),
            hidden: self.home_hidden().into_iter().filter(|k| k != RECENT_KEY).collect(),
            recent: self.flag_default_on("show_recent_in_home"),
            heights: self.home_heights(),
            bare: self.home_bare(),
        }
    }
}

/// Rang d'un bloc dans `WIDGETS` (clé de glisser-déposer).
pub(crate) fn widget_index(key: &str) -> u64 {
    WIDGETS.iter().position(|w| w.0 == key).unwrap_or(0) as u64
}

pub(crate) fn widget_at(index: u64) -> Option<&'static str> {
    WIDGETS.get(index as usize).map(|w| w.0)
}

pub(crate) fn widget_label(key: &str) -> String {
    WIDGETS.iter().find(|w| w.0 == key).map(|w| t(w.1)).unwrap_or_default()
}

/// Marge intérieure d'un bloc en mode Personnaliser (gauche + droite).
const EDIT_PADDING: f32 = 28.;

impl MusicApp {
    /// Largeur de la zone de contenu de l'accueil : fenêtre moins barre latérale et marges.
    pub(crate) fn home_content_width(&self) -> f32 {
        let (width, _) = self.viewport.get();
        let sidebar = if self.route().is_full_page() {
            0.
        } else if self.sidebar_collapsed {
            77.
        } else {
            289.
        };
        let padding = if width >= 768. { 80. } else { 32. };
        (width - sidebar - padding).max(200.)
    }

    /// Tailles et hauteurs affichées : celles du geste en cours, sinon les réglages.
    pub(crate) fn home_layout(&self) -> (Sizes, Heights) {
        let edit = &self.views.home_edit;
        (
            edit.live_sizes.clone().unwrap_or_else(|| self.data.home_sizes()),
            edit.live_heights.clone().unwrap_or_else(|| self.data.home_heights()),
        )
    }

    /// Les blocs affichés, rangés dans la grille ; en mode Personnaliser, les places libres.
    pub fn home_grid(&self, vm: &crate::models::home::ViewModel) -> HomeGrid {
        let editing = self.views.home_customizing;
        let width = self.home_content_width();
        let cols = columns(width);
        let gap = gap(cols);
        let pitch = (width - gap * (cols - 1) as f32) / cols as f32 + gap;
        let hidden = self.data.home_hidden_all();
        // Hors personnalisation, un bloc sans contenu ne laisse pas de trou.
        let keys: Vec<&'static str> = self
            .data
            .home_order()
            .into_iter()
            .filter(|k| !hidden.iter().any(|h| h == k))
            .filter(|k| editing || self.home_has_content(k, vm))
            .collect();
        let (sizes, heights) = self.home_layout();
        let rows = rows(&keys, &sizes, cols);
        let cells = place(&keys, &sizes, cols, !editing)
            .into_iter()
            .map(|slot| match slot {
                Slot::Block(c) => {
                    let alone = rows.iter().any(|r| r.len() == 1 && r[0].key == c.key && r[0].span == cols);
                    HomeCell::Block(HomeWidget {
                        key: c.key,
                        label: widget_label(c.key),
                        size: sizes.get(c.key).copied().unwrap_or_else(|| default_size(c.key)),
                        span: c.span,
                        cols,
                        width: pitch * c.span as f32 - gap - if editing { EDIT_PADDING } else { 0. },
                        height: heights.get(c.key).copied(),
                        alone,
                        index: widget_index(c.key),
                        subtitle: self.data.home_subtitle(c.key),
                    })
                }
                Slot::Free { span, after } => HomeCell::Free { span, after, index: FREE_KEYS + widget_index(after) },
            })
            .collect();
        HomeGrid { cols, cells }
    }

    /// Un bloc seul en pleine largeur (chargement, bibliothèque vide).
    pub fn home_wide(&self, key: &'static str) -> HomeWidget {
        HomeWidget {
            key,
            label: widget_label(key),
            size: crate::mapper::home::Size::Xl,
            span: 1,
            cols: 1,
            width: self.home_content_width(),
            height: None,
            alone: true,
            index: widget_index(key),
            subtitle: self.data.home_subtitle(key),
        }
    }

    /// Le bloc a quelque chose à montrer.
    fn home_has_content(&self, key: &str, vm: &crate::models::home::ViewModel) -> bool {
        match key {
            "resume" => !vm.hero.is_empty(),
            "for_you" => !vm.mixes.is_empty(),
            "custom_mixes" | "decades" => self.home_mix_row(key).is_some(),
            "playlists" => !vm.home_playlists.is_empty(),
            "genres" => !vm.genres.is_empty(),
            "recently_added" => !vm.recently_added.is_empty(),
            _ => !vm.strip.is_empty(),
        }
    }

    /// Les blocs masqués, dans l'ordre choisi, pour la barre de personnalisation.
    pub fn home_hidden_blocks(&self) -> Vec<(&'static str, String)> {
        let hidden = self.data.home_hidden_all();
        self.data.home_order().into_iter().filter(|k| hidden.iter().any(|h| h == k)).map(|k| (k, widget_label(k))).collect()
    }

    /// Les dispositions toutes faites : clé, libellé, aperçu (blocs par ligne à 4 colonnes), active.
    pub fn home_presets(&self) -> Vec<(&'static str, String, Vec<Vec<u8>>, bool)> {
        let order = self.data.home_order();
        let sizes = self.data.home_sizes();
        let hidden = self.data.home_hidden_all();
        PRESETS
            .iter()
            .map(|p| {
                let keys: Vec<&'static str> = p.order.iter().copied().filter(|k| !p.hidden.contains(k)).collect();
                let preview = rows(&keys, &p.sizes(), 4).into_iter().map(|r| r.iter().map(|c| c.span).collect()).collect();
                (p.key, t(p.label), preview, p.matches(&order, &sizes, &hidden))
            })
            .collect()
    }
}

/// Clés de dépôt des places libres : au-delà de celles des blocs.
pub(crate) const FREE_KEYS: u64 = 100;
/// Groupe de glisser-déposer des blocs de l'accueil.
pub const DRAG_HOME: u64 = 0x40_01;

impl MusicApp {
    /// Infobulle d'une pastille de taille : « 2 colonnes », « Toute la ligne ».
    pub fn home_size_title(&self, size: crate::mapper::home::Size, cols: u8) -> String {
        match size.span(cols) {
            _ if size == crate::mapper::home::Size::Xl => t("home.size_full"),
            1 => t("home.size_s"),
            n => karbon_ui::intl::t_with("home.size_n", &[("n", &n.to_string())]),
        }
    }
}
