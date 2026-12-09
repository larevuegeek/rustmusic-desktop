//! Image agrandie (pochette du lecteur, d'un album, portrait) : ouverture, menu du clic
//! droit, copie de l'image.

use crate::app::music_app::MusicApp;
use crate::models::layout::{ToastKind, ZoomedImage};
use crate::models::tracks::TrackMenuAt;
use karbon_ui::intl::t;

/// Côté de l'image agrandie décodée : nette jusqu'à 72 % d'un écran 1440p à 150 %.
const ZOOM_EDGE: u32 = 1600;

impl MusicApp {
    /// Ouvre ou referme la pochette du lecteur agrandie (et son menu).
    pub(crate) fn cover_zoom(&mut self, open: bool) -> bool {
        self.views.zoom = open.then_some(ZoomedImage::Player);
        self.views.cover_menu = None;
        true
    }

    /// Agrandit une image fixe ; `round` : portrait d'artiste.
    pub(crate) fn image_zoom(&mut self, src: String, round: bool) -> bool {
        self.views.zoom = Some(ZoomedImage::Image { src, round });
        self.views.cover_menu = None;
        true
    }

    /// L'image agrandie : sa clé de chargement (grande taille) et sa forme ronde.
    pub fn zoomed_image(&self) -> Option<(String, bool)> {
        let (src, round) = match self.views.zoom.as_ref()? {
            ZoomedImage::Player => (crate::mapper::home::home_resume::details(&self.data)?.cover_path?, false),
            ZoomedImage::Image { src, round } => (src.clone(), *round),
        };
        let (path, _) = crate::app::resources::assets::split_key(&src);
        Some((format!("{path}#{ZOOM_EDGE}"), round))
    }

    /// Menu du clic droit sur la pochette agrandie, ou fermé.
    pub(crate) fn cover_menu(&mut self, at: Option<TrackMenuAt>) -> bool {
        self.views.cover_menu = at;
        true
    }

    /// Copie la pochette affichée par le lecteur dans le presse-papiers.
    pub(crate) fn cover_copy(&mut self) -> bool {
        self.views.cover_menu = None;
        let Some((cover, _)) = self.zoomed_image() else { return true };
        let (path, _) = crate::app::resources::assets::split_key(&cover);
        let path = std::path::PathBuf::from(path);
        self.backend.call(
            async move {
                crate::app::platform::runtime::spawn_blocking(move || crate::core::system::clipboard::copy_image(&path))
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r)
            },
            |me, result| {
                match result {
                    Ok(()) => me.toast(ToastKind::Success, t("notify.cover_copied"), None),
                    Err(e) => {
                        log::error!("[pochette] copie : {e}");
                        me.toast(ToastKind::Error, t("notify.cover_copy_failed"), None);
                    }
                }
                true
            },
        );
        true
    }
}
