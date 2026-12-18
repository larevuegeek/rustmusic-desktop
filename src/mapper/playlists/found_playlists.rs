//! La fenêtre « Playlists trouvées » : ses lignes et son bouton.

use karbon_ui::intl::{t, t_count, t_with};

use crate::app::music_app::MusicApp;
use crate::app::resources::assets::small_key;
use crate::helper::covers::mosaic;
use crate::models::playlists::{FoundPlaylistRow, FoundPlaylistsView};

impl MusicApp {
    /// Les mosaïques de la fenêtre, demandées avant le dessin (clés de `CoverTile`).
    pub(crate) fn found_playlists_covers(&self) -> Vec<String> {
        let Some(window) = self.views.found_playlists.as_ref() else { return Vec::new() };
        let tile = |covers: &Vec<String>| match mosaic(covers) {
            Some(four) => four.iter().map(|c| small_key(c)).collect(),
            None => covers.iter().take(1).cloned().collect::<Vec<_>>(),
        };
        window.lists().iter().flat_map(|l| tile(&l.covers)).collect()
    }

    pub(crate) fn found_playlists_view(&self) -> Option<FoundPlaylistsView> {
        let window = self.views.found_playlists.as_ref()?;
        let rows: Vec<FoundPlaylistRow> = window
            .lists()
            .iter()
            .map(|l| FoundPlaylistRow {
                id: l.id,
                name: l.name.clone(),
                file: l.file.clone(),
                covers: l.covers.clone(),
                count: t_count(l.total as i64, "home.track_one", "home.tracks_n"),
                state: match l.found {
                    0 => t("found_playlists.none"),
                    n if n == l.total => t("found_playlists.all_found"),
                    n => t_count(n as i64, "found_playlists.some_one", "found_playlists.some_n"),
                },
                share: 100. * l.found as f32 / l.total.max(1) as f32,
                on: window.checked.contains(&l.id),
                complete: l.found == l.total,
                empty: l.found == 0,
            })
            .collect();
        let folder = window.found.as_ref().and_then(|f| f.folder.as_ref());
        let chosen = window.checked.len();
        Some(FoundPlaylistsView {
            title: if window.found.is_none() { t("found_playlists.menu") } else { t_count(rows.len() as i64, "found_playlists.title_one", "found_playlists.title_n") },
            subtitle: folder.map_or_else(|| t("found_playlists.subtitle_n"), |f| t_with("found_playlists.subtitle", &[("folder", f)])),
            loading: window.found.is_none(),
            confirm: if chosen == 0 { t("found_playlists.import_none") } else { t_count(chosen as i64, "found_playlists.import_one", "found_playlists.import_n") },
            ready: chosen > 0 && !window.importing,
            importing: window.importing,
            rows,
        })
    }
}
