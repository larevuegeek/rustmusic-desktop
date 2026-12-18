//! Le volet de l'atelier, la sélection vide et sa recherche, mis en forme.

use std::collections::HashSet;
use crate::app::music_app::MusicApp;
use crate::controller::tags::tracks_label;
use crate::mapper::tags::tag_audit::{severity_style, ORDER};
use crate::models::tags::*;
use karbon_ui::intl;
use karbon_ui::intl::t;

/// Un nombre court pour une pastille : « 41 », « 1,9k », « 12k ».
pub fn short_count(n: usize) -> String {
    match n {
        0..=999 => n.to_string(),
        1000..=9_949 => format!("{}k", intl::decimal((n as f64 / 100.).round() / 10., 1)),
        _ => format!("{}k", (n as f64 / 1000.).round() as usize),
    }
}

impl MusicApp {
    pub fn rail_view(&self) -> RailView {
        let a = &self.views.tag_audit;
        let remote = self.library_remote();
        let groups = a.report.as_ref().map(|r| r.groups.as_slice()).unwrap_or_default();
        let shown = self.views.tags.as_ref().map(|p| &p.lot);
        let flyout = self.views.workshop.flyout.as_deref();
        let sections: Vec<RailSection> = if remote {
            Vec::new()
        } else {
            ORDER
                .iter()
                .filter_map(|&(severity, icon, color)| {
                    let mut total = 0;
                    let lines: Vec<RailLine> = groups
                        .iter()
                        .enumerate()
                        .filter(|(_, g)| g.severity == severity)
                        .map(|(index, g)| {
                            total += g.count;
                            RailLine {
                                index,
                                label: t(&format!("audit.kind.{}", g.kind)),
                                count: intl::number(g.count as i64),
                                on: shown.is_some_and(|l| *l == WorkshopLot::Category(g.kind.clone())),
                            }
                        })
                        .collect();
                    (!lines.is_empty()).then(|| RailSection {
                        severity,
                        label: t(&format!("audit.severity.{severity}")),
                        icon,
                        color,
                        short: short_count(total),
                        lines,
                        forced: flyout == Some(severity),
                    })
                })
                .collect()
        };
        // Barre segmentée : la part de chaque gravité dans les constats.
        let sum: usize = groups.iter().map(|g| g.count).sum();
        let segments = ORDER
            .iter()
            .filter_map(|&(severity, _, color)| {
                let n: usize = groups.iter().filter(|g| g.severity == severity).map(|g| g.count).sum();
                (n > 0 && sum > 0).then(|| (color, n as f32 / sum as f32 * 100.))
            })
            .collect();
        let (percent, to_review) = match a.report.as_ref().filter(|r| r.scanned > 0) {
            Some(r) => (r.scanned.saturating_sub(a.concerned) as f32 / r.scanned as f32 * 100., a.concerned),
            None => (0., 0),
        };
        let basket = self.basket();
        let count = basket.map_or(0, |p| p.files.len());
        let mut seen = HashSet::new();
        let covers = basket
            .map(|p| p.files.iter().filter_map(|f| f.shown_cover()).filter(|c| seen.insert(c.clone())).take(3).collect())
            .unwrap_or_default();
        RailView {
            folded: self.rail_folded(),
            remote,
            loading: a.loading,
            percent,
            percent_label: format!("{}%", percent.floor()),
            to_review: intl::number(to_review as i64),
            segments,
            basket: RailBasket {
                on: shown == Some(&WorkshopLot::Basket),
                count,
                label: if count > 0 { tracks_label(count) } else { t("workshop.basket_empty") },
                short: short_count(count),
                covers,
            },
            all_good: a.report.is_some() && sections.is_empty() && !remote,
            sections,
            error: a.error.clone(),
        }
    }

    /// La pastille de l'onglet Atelier : les morceaux de la sélection.
    pub fn workshop_badge(&self) -> Option<String> {
        self.basket().map(|p| p.files.len()).filter(|n| *n > 0).map(short_count)
    }

    /// Les albums qui ont le plus de constats, pour la sélection vide.
    pub fn review_albums(&self) -> Vec<ReviewAlbum> {
        if self.library_remote() {
            return Vec::new();
        }
        let added = &self.views.workshop.search.added;
        let Some(r) = self.views.tag_audit.report.as_ref() else { return Vec::new() };
        r.albums
            .iter()
            .map(|a| ReviewAlbum {
                id: a.id.clone(),
                title: a.title.clone(),
                artist: a.artist.clone(),
                cover: a.cover.clone(),
                issue: t(&format!("audit.kind.{}", a.kind)),
                color: severity_style(&a.severity).1,
                added: added.contains(&format!("album:{}", a.id)),
            })
            .collect()
    }

    /// Les résultats de la recherche de la sélection.
    pub fn basket_hits(&self) -> Vec<BasketHit> {
        let s = &self.views.workshop.search;
        s.hits
            .iter()
            .enumerate()
            .map(|(index, h)| {
                let (kind, icon) = match h.result_type.as_str() {
                    "album" => (t("workshop.hit_album"), "material-symbols:album-outline-rounded"),
                    "artist" => (t("workshop.hit_artist"), "material-symbols:person-outline-rounded"),
                    _ => (t("workshop.hit_track"), "material-symbols:music-note-rounded"),
                };
                let subtitle = match h.subtitle.as_deref().filter(|x| !x.is_empty()) {
                    Some(sub) => format!("{kind} · {sub}"),
                    None => kind,
                };
                BasketHit {
                    index,
                    title: h.title.clone(),
                    subtitle,
                    cover: h.thumbnail_path.clone().filter(|c| !c.is_empty()),
                    icon,
                    round: h.result_type == "artist",
                    added: s.added.contains(&format!("{}:{}", h.result_type, h.id)),
                    picked: s.pick == Some(index),
                }
            })
            .collect()
    }

    /// Pochettes de la sélection vide (grandes) et vignettes de la recherche.
    pub(crate) fn rail_covers(&self) -> Vec<String> {
        let small = crate::app::resources::assets::small_key;
        let albums = self.review_albums().into_iter().filter_map(|a| a.cover);
        let hits = self.views.workshop.search.hits.iter().filter_map(|h| h.thumbnail_path.clone()).filter(|c| !c.is_empty());
        albums.chain(hits.map(|c| small(&c))).collect()
    }
}

impl RailBasket {
    /// La n-ième pochette empilée.
    pub fn cover(&self, n: usize) -> Option<String> {
        self.covers.get(n).cloned()
    }
}

impl RailSection {
    /// Fond de la catégorie ouverte : la couleur de sa gravité, unie et légère.
    pub fn tint(&self) -> karbon_ui::ui::prelude::Color {
        karbon_ui::ui::prelude::Color { alpha: 36, ..crate::helper::color::hex(self.color) }
    }
}

impl MusicApp {
    /// « Replier le volet (Ctrl B) », ou l'ouvrir.
    pub fn rail_toggle_label(&self) -> String {
        let key = if self.rail_folded() { "workshop.rail_open" } else { "workshop.rail_fold" };
        format!("{} ({})", t(key), mod_key("B"))
    }

    /// La touche de la recherche de la sélection vide.
    pub fn workshop_find_chip(&self) -> String {
        mod_key("F")
    }
}

/// « Ctrl F », « ⌘ F » sur macOS.
fn mod_key(k: &str) -> String {
    if cfg!(target_os = "macos") { format!("⌘ {k}") } else { format!("Ctrl {k}") }
}
