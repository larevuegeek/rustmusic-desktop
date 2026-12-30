use crate::core::settings_manager::settings_manager::SettingsManager;

pub async fn set_volume(volume: u8) {
    crate::commands::playback::playback::set_volume(volume).await;
}

pub async fn get_volume() -> u8 {
    crate::commands::playback::playback::volume().await
}

pub async fn set_device(device_name: Option<String>) {
    // Le moteur rouvre la sortie : le morceau en cours y reprend à sa position.
    crate::core::player_engine::update(|s| {
        s.device = device_name.clone();
        // Choisie ici : la sortie cédée au système peut être reprise en exclusif.
        s.output_yielded = false;
    });
    log::info!("Device sélectionné : {:?}", device_name);

    // Persister la sélection pour la restaurer au prochain démarrage
    // (indispensable au DoP : sinon le device revient à "défaut" et
    // `resolve_hw_id` échoue → plus de DSD natif silencieusement).
    if let Ok(mut config) = SettingsManager::load_config() {
        config.device_default = device_name;
        let _ = SettingsManager::save_config(&config);
    }
}
