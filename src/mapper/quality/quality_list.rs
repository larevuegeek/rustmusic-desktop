//! L'onglet Qualité : ce qu'affichent ses gabarits, bâti depuis l'état de la page.

use crate::app::music_app::MusicApp;
use crate::mapper::genres::genre_list::mosaic;
use crate::mapper::quality::quality_tier::{album_group, album_mixed, album_tier};
use crate::mapper::years::year_list::{mosaic_covers, top_artists};
use crate::models::albums::AlbumsMsg;
use crate::models::albums::ViewMode;
use crate::models::app::Choice;
use crate::models::app::Msg;
use crate::models::quality::*;
use crate::query::album::album_list_row::AlbumListRow;
use karbon_ui::intl;
use karbon_ui::intl::{t, t_with};
use karbon_ui::ui::prelude::*;

/// Les albums rangés par niveau, du meilleur au moins bon, sans les niveaux vides.
pub(crate) fn albums_by_tier(albums: &[AlbumListRow]) -> Vec<(QualityTier, Vec<&AlbumListRow>)> {
    QualityTier::ALL
        .iter()
        .map(|tier| (*tier, albums.iter().filter(|a| album_tier(a) == *tier).collect::<Vec<_>>()))
        .filter(|(_, list)| !list.is_empty())
        .collect()
}

/// Les groupes d'un niveau : les plus hauts d'abord, puis les plus fournis.
pub(crate) fn albums_by_group<'a>(albums: &[&'a AlbumListRow], tier: QualityTier) -> Vec<(String, Vec<&'a AlbumListRow>)> {
    let mut by: Vec<(String, i64, Vec<&AlbumListRow>)> = Vec::new();
    for a in albums {
        let (label, rank) = album_group(a, tier);
        match by.iter_mut().find(|(l, ..)| *l == label) {
            Some((.., list)) => list.push(a),
            None => by.push((label, rank, vec![a])),
        }
    }
    by.sort_by(|x, y| y.1.cmp(&x.1).then(y.2.len().cmp(&x.2.len())).then(x.0.cmp(&y.0)));
    by.into_iter().map(|(l, _, list)| (l, list)).collect()
}

impl QualityTile {
    pub fn open(&self) -> Msg {
        Msg::Quality(QualityMsg::Open(self.pick.clone()))
    }

    pub fn play(&self) -> Msg {
        Msg::Quality(QualityMsg::Mix(self.pick.clone()))
    }
}

/// Une carte : le niveau (`group` absent) ou l'un de ses groupes.
fn quality_tile(tier: QualityTier, group: Option<String>, albums: &[&AlbumListRow]) -> QualityTile {
    let color = Color::oklch(0.7, 0.17 * tier.chroma(), tier.hue(), 1.);
    let (tiles, fade) = mosaic(tier.hue(), tier.chroma(), color);
    let tracks: i64 = albums.iter().map(|a| a.total_tracks).sum();
    let pl = |n: i64, one: &str, many: &str| t(if n == 1 { one } else { many });
    let mixed = albums.iter().filter(|a| album_mixed(a)).count();
    let sub = match (&group, mixed) {
        (None, 1) => t("quality_view.mixed_one"),
        (None, n) if n > 1 => t_with("quality_view.mixed_n", &[("n", &intl::number(n as i64))]),
        _ => top_artists(albums, 3).join(", "),
    };
    let label = group.clone().unwrap_or_else(|| tier.name());
    QualityTile {
        kicker: if group.is_some() { tier.group_kicker() } else { t("quality_view.kicker_tier") },
        mix: t_with("quality_view.mix", &[("name", &label)]),
        label,
        pick: QualityPick { tier, group },
        covers: mosaic_covers(albums),
        tiles,
        color,
        fade,
        albums_n: intl::number(albums.len() as i64),
        albums_label: pl(albums.len() as i64, "library_head.albums_one", "library_head.albums_n"),
        tracks_n: intl::number(tracks),
        tracks_label: pl(tracks, "library_head.tracks_one", "library_head.tracks_n"),
        sub,
    }
}

impl MusicApp {
    pub fn quality_view(&self) -> Option<QualityView> {
        let page = self.views.quality.as_ref()?;
        let grid = self.views.view_mode == ViewMode::Grid;
        let by = albums_by_tier(&self.data.albums);
        let index = by.iter().map(|(tier, _)| (*tier, tier.name(), tier.hue())).collect();
        let pl = |n: i64, one: &str, many: &str| (intl::number(n), t(if n == 1 { one } else { many }));
        let tiers = by
            .into_iter()
            .filter(|(tier, _)| page.only.is_none_or(|o| o == *tier))
            .map(|(tier, albums)| {
                let groups = albums_by_group(&albums, tier);
                let tracks: i64 = albums.iter().map(|a| a.total_tracks).sum();
                let tiles = if grid {
                    std::iter::once(quality_tile(tier, None, &albums))
                        .chain(groups.iter().map(|(g, list)| quality_tile(tier, Some(g.clone()), list)))
                        .collect()
                } else {
                    Vec::new()
                };
                TierView {
                    tier,
                    short: tier.short(),
                    hue: tier.hue(),
                    name: tier.name(),
                    rule: tier.rule(),
                    albums_n: pl(albums.len() as i64, "library_head.albums_one", "library_head.albums_n"),
                    tracks_n: pl(tracks, "library_head.tracks_one", "library_head.tracks_n"),
                    chips: groups.iter().map(|(g, list)| (g.clone(), intl::number(list.len() as i64))).collect(),
                    mix: t_with("quality_view.mix", &[("name", &tier.name())]),
                    tiles,
                }
            })
            .collect();
        let views = [(ViewMode::Grid, "albums_view.grid", "material-symbols:grid-view-outline-rounded"), (ViewMode::List, "albums_view.list", "material-symbols:view-list-outline-rounded")]
            .into_iter()
            .map(|(mode, l, i)| Choice { label: t(l), icon: i.into(), active: self.views.view_mode == mode, msg: Msg::Albums(AlbumsMsg::View(mode)), icon_only: true })
            .collect();
        Some(QualityView { tiers, index, views })
    }

    pub(crate) fn quality_covers(&self) -> Vec<String> {
        self.quality_view()
            .map(|v| {
                v.tiers
                    .into_iter()
                    .flat_map(|d| d.tiles.into_iter().flat_map(|t| t.covers.into_iter().flatten()))
                    .map(|p| crate::app::resources::assets::small_key(&p))
                    .collect()
            })
            .unwrap_or_default()
    }
}
