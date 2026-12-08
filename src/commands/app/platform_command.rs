//! Ce que permet l'installation : Flatpak ou non, sortie exclusive possible ou non.

use crate::core::system::sandbox::{self, PlatformFeatures};
use crate::helper::error::app_error::AppError;

pub fn get_platform_features() -> PlatformFeatures {
    sandbox::features()
}

/// Lancement au démarrage en Flatpak, par le portail du système.
pub async fn set_autostart_portal(enabled: bool) -> Result<(), AppError> {
    crate::app::platform::runtime::spawn_blocking(move || sandbox::request_autostart(enabled))
        .await
        .map_err(AppError::from)?.map_err(AppError::from)
}
