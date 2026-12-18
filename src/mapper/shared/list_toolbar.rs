//! Pièces communes de la barre d'outils des listes et des fiches.

use crate::app::music_app::MusicApp;
use crate::models::albums::{RowDensity, SortChoice};
use crate::models::app::{Choice, Field, Msg};
use crate::models::shared::{Toolbar, ToolbarAction, ToolbarSearch, ToolbarSort};
use karbon_ui::intl::t;

/// Icône d'une clé de tri des fiches.
pub(crate) fn sort_icon(key: &str) -> &'static str {
    match key {
        "title" => "material-symbols:sort-by-alpha-rounded",
        "artist" => "material-symbols:person-outline-rounded",
        "album" => "material-symbols:album-outline-rounded",
        "year" | "date" => "material-symbols:calendar-month-outline-rounded",
        "duration" => "material-symbols:timer-outline-rounded",
        "added" | "recent" => "material-symbols:schedule-outline-rounded",
        "plays" | "popular" => "material-symbols:trending-up-rounded",
        "rating" => "material-symbols:star-outline-rounded",
        "genre" => "material-symbols:sell-outline-rounded",
        _ => "material-symbols:format-list-numbered-rounded",
    }
}

/// Grille ou liste, en deux boutons carrés.
pub(crate) fn view_choices(grid: bool, on_grid: Msg, on_list: Msg) -> Vec<Choice> {
    vec![
        Choice { label: t("albums_view.grid"), icon: "material-symbols:grid-view-outline-rounded".into(), active: grid, msg: on_grid, icon_only: true },
        Choice { label: t("albums_view.list"), icon: "material-symbols:view-list-outline-rounded".into(), active: !grid, msg: on_list, icon_only: true },
    ]
}

/// Le menu de tri d'après des choix à flèche (cliquer le tri actif inverse le sens).
pub(crate) fn sort_menu(anchor: &'static str, open: bool, sorts: &[SortChoice], wrap: fn(String) -> Msg) -> Option<ToolbarSort> {
    let active = sorts.iter().find(|s| s.active).or(sorts.first())?;
    Some(ToolbarSort {
        anchor,
        open,
        label: active.label.clone(),
        icon: sort_icon(active.key).into(),
        options: sorts.iter().map(|s| Choice { label: s.label.clone(), icon: sort_icon(s.key).into(), active: s.active, msg: wrap(s.key.to_string()), icon_only: false }).collect(),
        arrow: active.arrow,
        reverse: active.arrow.map(|_| wrap(active.key.to_string())),
    })
}

impl MusicApp {
    /// Taille des cartes des grilles (réglage `grid_density`).
    pub fn card_density(&self) -> RowDensity {
        RowDensity::parse(self.data.setting("grid_density").unwrap_or(""))
    }

    /// 0, 1, 2 : petites, moyennes, grandes cartes (classes `cards-*` de library.css).
    pub fn card_size(&self) -> u8 {
        match self.card_density() {
            RowDensity::Compact => 0,
            RowDensity::Standard => 1,
            RowDensity::Airy => 2,
        }
    }

    /// Densité à trois niveaux : taille des cartes en grille, hauteur des lignes sinon.
    pub(crate) fn density_choices(&self, cards: bool) -> Vec<Choice> {
        let (current, wrap): (RowDensity, fn(RowDensity) -> Msg) = if cards { (self.card_density(), Msg::CardDensity) } else { (self.row_density(), Msg::Density) };
        RowDensity::ALL
            .into_iter()
            .map(|d| {
                let (label, icon) = match (d, cards) {
                    (RowDensity::Compact, false) => ("display_menu.compact", "material-symbols:density-small-rounded"),
                    (RowDensity::Standard, false) => ("display_menu.standard", "material-symbols:density-medium-rounded"),
                    (RowDensity::Airy, false) => ("display_menu.airy", "material-symbols:density-large-rounded"),
                    (RowDensity::Compact, true) => ("list_toolbar.cards_small", "material-symbols:photo-size-select-small-rounded"),
                    (RowDensity::Standard, true) => ("list_toolbar.cards_medium", "material-symbols:photo-size-select-large-rounded"),
                    (RowDensity::Airy, true) => ("list_toolbar.cards_large", "material-symbols:image-outline-rounded"),
                };
                Choice { label: t(label), icon: icon.into(), active: d == current, msg: wrap(d), icon_only: true }
            })
            .collect()
    }

    /// Barre d'une liste de cartes : recherche (valeur, indication, effacer, champ), tri,
    /// grille ou liste ; densité des cartes en grille ; « Sélectionner » au bout.
    pub fn list_bar(&self, search: Option<(String, String, String, Field)>, sort: Option<ToolbarSort>, views: Vec<Choice>, grid: bool) -> Toolbar {
        Toolbar {
            search: search.map(|(value, placeholder, clear, field)| ToolbarSearch { value, placeholder, clear, field }),
            sort,
            views,
            density: if grid { self.density_choices(true) } else { Vec::new() },
            select: Some(self.selecting()),
            ..Default::default()
        }
    }

    /// Le menu de tri d'une liste, sans sens.
    pub fn menu_sort(&self, anchor: &'static str, label: String, icon: &str, options: Vec<Choice>) -> Option<ToolbarSort> {
        Some(ToolbarSort { anchor, open: self.popup(anchor), label, icon: icon.into(), options, arrow: None, reverse: None })
    }
}

/// Un bouton propre à la page.
pub fn toolbar_action(icon: &str, label: String, pressed: bool, msg: Msg) -> ToolbarAction {
    ToolbarAction { icon: icon.into(), title: label.clone(), label, pressed, msg }
}

impl Toolbar {
    /// Ajoute un bouton propre à la page, avant le tri.
    pub fn with_action(mut self, icon: &str, label: String, pressed: bool, msg: Msg) -> Self {
        self.actions.push(toolbar_action(icon, label, pressed, msg));
        self
    }

    /// Retire « Sélectionner » (liste sans sélection).
    pub fn without_select(mut self) -> Self {
        self.select = None;
        self
    }
}

impl MusicApp {
    /// Barre d'une fiche : grille ou liste, colonnes en liste de titres, densité, sélection.
    /// `cards` : la fiche montre des cartes (albums, artistes) plutôt que des titres.
    pub fn detail_bar(&self, sort: Option<ToolbarSort>, cards: bool) -> Toolbar {
        use crate::models::albums::{AlbumsMsg, ViewMode};
        let grid = self.views.view_mode == ViewMode::Grid;
        Toolbar {
            sort,
            views: view_choices(grid, Msg::Albums(AlbumsMsg::View(ViewMode::Grid)), Msg::Albums(AlbumsMsg::View(ViewMode::List))),
            columns: (!grid && !cards).then_some(Msg::Columns(crate::models::tracks::ColumnsMsg::Open)),
            density: if cards && !grid { Vec::new() } else { self.density_choices(cards) },
            select: Some(self.selecting()),
            ..Default::default()
        }
    }

    /// Le tri d'une fiche, d'après ses choix à flèche.
    pub fn detail_sort(&self, anchor: &'static str, sorts: &[SortChoice], wrap: fn(String) -> Msg) -> Option<ToolbarSort> {
        sort_menu(anchor, self.popup(anchor), sorts, wrap)
    }

    /// Le tri d'une fiche, d'après des choix sans sens.
    pub fn choice_sort(&self, anchor: &'static str, options: &[Choice]) -> Option<ToolbarSort> {
        let active = options.iter().find(|o| o.active)?;
        self.menu_sort(anchor, active.label.clone(), &active.icon, options.to_vec())
    }
}

impl Toolbar {
    /// Le choix Morceaux / Albums / Artistes, avec le nombre de chacun.
    pub fn with_shows(mut self, tabs: &[Choice], counts: &[String]) -> Self {
        self.shows = tabs
            .iter()
            .enumerate()
            .map(|(i, c)| crate::models::shared::ShowOption { label: c.label.clone(), icon: c.icon.clone(), count: counts.get(i).cloned().unwrap_or_default(), active: c.active, msg: c.msg.clone() })
            .collect();
        self
    }
}

impl Toolbar {
    /// L'interrupteur des pochettes d'une liste de titres, en grille seulement.
    pub fn with_covers(self, grid: bool, on: bool, msg: Msg) -> Self {
        if !grid {
            return self;
        }
        let icon = if on { "material-symbols:photo-library-rounded" } else { "material-symbols:photo-library-outline-rounded" };
        self.with_action(icon, t("list_toolbar.covers"), on, msg)
    }
}
