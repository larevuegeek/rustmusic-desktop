//! Appareils des deux générations d'AirPlay, trouvés par karbon-audio quand le réglage
//! « AirPlay 2 » est allumé ; sinon la recherche reste celle de `device`.

use std::time::Duration;

use karbon_audio::output::airplay::{discover_airplay_endpoints, Airplay2Access, AirplayEndpoint, AirplayOptions};

use super::keys;
use crate::core::network_player::interfaces::local_ipv4s;

/// Nom donné à l'appareil, visible dans ses réglages.
pub const SENDER_NAME: &str = "RustMusic";

/// Appareils qui répondent pendant `wait`, sur les mêmes cartes réseau que la recherche AirPlay 1.
pub async fn discover(wait: Duration) -> Vec<AirplayEndpoint> {
    let search = move || discover_airplay_endpoints(wait, &local_ipv4s(), &AirplayOptions { airplay2: true, ..AirplayOptions::default() });
    match tokio::task::spawn_blocking(search).await {
        Ok(Ok(found)) => found.into_iter().map(without_password).collect(),
        Ok(Err(e)) => {
            log::warn!("📡 Recherche AirPlay 2 : {e}");
            Vec::new()
        }
        Err(e) => {
            log::warn!("📡 Recherche AirPlay 2 interrompue : {e}");
            Vec::new()
        }
    }
}

/// Mot de passe exigé en AirPlay 2 seulement : l'appareil reste joué en AirPlay 1.
fn without_password(mut endpoint: AirplayEndpoint) -> AirplayEndpoint {
    if endpoint.airplay1.is_some() && wants_password(&endpoint) {
        endpoint.airplay2 = None;
    }
    endpoint
}

pub fn wants_password(endpoint: &AirplayEndpoint) -> bool {
    endpoint.airplay2.as_ref().is_some_and(|device| device.access() == Airplay2Access::Password)
}

/// L'appareil demandera un code : il l'annonce ou l'a déjà réclamé, et n'est pas associé.
pub fn needs_code(endpoint: &AirplayEndpoint) -> bool {
    let asks = endpoint.airplay2.as_ref().is_some_and(|device| device.access() == Airplay2Access::Code || keys::was_refused(&endpoint.id));
    asks && keys::get(&endpoint.id).is_none()
}

/// Réglages de la sortie : AirPlay 2 d'abord, avec les clés gardées pour cet appareil.
pub fn options(id: &str) -> AirplayOptions {
    AirplayOptions { airplay2: true, credentials: keys::get(id), sender_name: SENDER_NAME.into() }
}

#[cfg(test)]
mod tests {
    use karbon_audio::output::airplay::Airplay2Device;

    use super::*;
    use crate::core::network_player::airplay::fake_receiver;

    /// Réglages annoncés : code affiché, mot de passe.
    const CODE: u64 = 1 << 3;
    const PASSWORD: u64 = 1 << 7;

    fn endpoint(id: &str, flags: u64, airplay1: bool) -> AirplayEndpoint {
        let mut device = Airplay2Device::at("Bureau", std::net::Ipv4Addr::LOCALHOST, 7000);
        device.flags = flags;
        fake_receiver::endpoint(id, device, airplay1)
    }

    #[test]
    fn a_code_is_asked_until_the_device_is_paired_and_again_once_it_forgot() {
        let _alone = fake_receiver::alone();
        let device = endpoint("airplay:A1@Bureau", CODE, false);
        assert!(needs_code(&device));
        keys::put(&device.id, fake_receiver::credentials());
        assert!(!needs_code(&device));
        assert!(options(&device.id).credentials.is_some());
        keys::refuse(&device.id);
        assert!(needs_code(&device) && options(&device.id).credentials.is_none());
        // Un appareil qui n'annonçait pas de code, mais en a réclamé un.
        let open = endpoint("airplay:A2@Bureau", 0, true);
        assert!(!needs_code(&open));
        keys::refuse(&open.id);
        assert!(needs_code(&open));
    }

    #[test]
    fn a_password_leaves_airplay_1() {
        assert!(without_password(endpoint("airplay:A3@Bureau", PASSWORD, true)).airplay2.is_none());
        let only = without_password(endpoint("airplay:A3@Bureau", PASSWORD, false));
        assert!(wants_password(&only) && !needs_code(&only));
    }
}
