//! Pastilles des récupérations de pochettes et de portraits dans la barre d'état.

use crate::app::music_app::MusicApp;
use karbon_ui::intl;
use karbon_ui::intl::t;
use crate::models::library::{FetchKind, FetchView};

impl MusicApp {
    pub fn fetch_views(&self) -> Vec<FetchView> {
        self.data
            .fetches
            .iter()
            .map(|f| {
                let percent = if f.total > 0 { (f.current as f32 * 100. / f.total as f32).clamp(0., 100.) } else { 0. };
                FetchView {
                    kind: f.kind,
                    icon: if f.kind == FetchKind::Covers { "material-symbols:image-search-rounded" } else { "material-symbols:person-search-outline-rounded" },
                    task: t(if f.kind == FetchKind::Covers { "system.task_album_covers" } else { "system.task_artist_images" }),
                    percent,
                    percent_label: format!("{}", percent.round() as i64),
                    counter: if f.total > 0 { format!("{} / {}", intl::number(f.current), intl::number(f.total)) } else { t("system.preparing") },
                    detail: f.name.clone(),
                    stopping: f.stopping,
                }
            })
            .collect()
    }

    /// « En cours : 12 / 85 » pour l'action du menu « Gérer ».
    pub(crate) fn fetch_running(&self, kind: FetchKind) -> Option<String> {
        let f = self.data.fetches.iter().find(|f| f.kind == kind)?;
        Some(if f.total > 0 {
            t("library_head.fetch_running").replace("{n}", &intl::number(f.current)).replace("{t}", &intl::number(f.total))
        } else {
            t("system.preparing")
        })
    }
}
