//! AirPlay par karbon-audio : `AirplayTarget` tient la session (ALAC 16 bits 44,1 kHz) et le
//! moteur y joue comme sur la carte son. L'appareil est trouvé par la recherche de l'appli.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use karbon_audio::output::airplay::{Airplay2Report, AirplayDevice, AirplayDisplay, AirplayEncryption, AirplayEndpoint, AirplayFailure, AirplayOptions, AirplayTarget, NowPlaying};
use karbon_audio::player::OutputOpener;

use crate::core::network_player::airplay::device::{AirplayDevice as FoundDevice, Encryption};
use crate::core::radio::live;
use crate::helper::error::app_error::ErrorCode;

/// Appareil AirPlay choisi comme sortie.
#[derive(Debug, Clone, PartialEq)]
pub enum AirplayChoice {
    /// Réglage « AirPlay 2 » éteint : AirPlay 1.
    First(AirplayDevice),
    /// Réglage allumé : AirPlay 2 d'abord, avec les clés de l'appareil (jamais écrites par `Debug`).
    Both(Box<AirplayEndpoint>, AirplayOptions),
}

impl AirplayChoice {
    pub fn name(&self) -> &str {
        match self {
            Self::First(device) => &device.name,
            Self::Both(endpoint, _) => &endpoint.name,
        }
    }
}

impl From<AirplayDevice> for AirplayChoice {
    fn from(device: AirplayDevice) -> Self {
        Self::First(device)
    }
}

/// Sortie ouverte pour un appareil : son ouverture et sa session (absente en essai).
#[derive(Clone)]
pub struct NetworkOutput {
    pub opener: OutputOpener,
    pub target: Option<AirplayTarget>,
}

/// Ouvre la sortie d'un appareil ; `None` dans `Backend` : une vraie session AirPlay.
pub type NetworkOpener = Arc<dyn Fn(&AirplayChoice) -> NetworkOutput + Send + Sync>;

/// La session AirPlay de l'appareil.
pub(super) fn open(choice: &AirplayChoice) -> NetworkOutput {
    let target = match choice {
        AirplayChoice::First(device) => AirplayTarget::new(device.clone()),
        AirplayChoice::Both(endpoint, options) => AirplayTarget::with_options(endpoint, options),
    };
    NetworkOutput { opener: target.opener(), target: Some(target) }
}

/// L'appareil trouvé par la recherche de l'appli, tel que karbon-audio l'attend.
pub fn to_karbon(device: &FoundDevice) -> AirplayDevice {
    AirplayDevice {
        id: device.id.clone(),
        name: device.name.clone(),
        model: device.model.clone(),
        ip: device.ip,
        port: device.port,
        encryption: match device.encryption {
            Encryption::None => AirplayEncryption::None,
            Encryption::Rsa => AirplayEncryption::Rsa,
        },
        display: AirplayDisplay { text: device.shows.text, artwork: device.shows.artwork, progress: device.shows.progress },
    }
}

/// Pourquoi l'appareil ne joue pas, en code traduit par l'interface.
pub(crate) fn failure_code(failure: AirplayFailure) -> ErrorCode {
    match failure {
        AirplayFailure::Unreachable => ErrorCode::AirplayUnreachable,
        AirplayFailure::Busy => ErrorCode::AirplayBusy,
        AirplayFailure::PasswordRequired => ErrorCode::AirplayPassword,
        AirplayFailure::Lost => ErrorCode::AirplayLost,
        AirplayFailure::PairingRequired => ErrorCode::AirplayPairingRequired,
        AirplayFailure::WrongCode => ErrorCode::AirplayWrongCode,
        AirplayFailure::ClockRefused => ErrorCode::AirplayClock,
        _ => ErrorCode::AirplayRefused,
    }
}

/// « AirPlay 2 » si la session ouverte l'est, « AirPlay » sinon (repli compris).
pub(super) fn api_name(target: &AirplayTarget) -> &'static str {
    if target.is_airplay2() { "AirPlay 2" } else { "AirPlay" }
}

/// Dernier déroulé écrit au journal : le même n'y revient pas à chaque morceau.
static LOGGED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Déroulé d'une connexion AirPlay 2 ratée, au journal ; il ne contient ni clé ni code.
pub(super) fn log_report(target: &AirplayTarget) {
    let Some(report) = target.airplay2_report().filter(|report| report.error.is_some()) else { return };
    let mut logged = LOGGED.lock().unwrap_or_else(PoisonError::into_inner);
    if *logged != report.log {
        log::warn!("📡 AirPlay 2 ({}) : {}", target.device().name, report_text(&report));
        *logged = report.log;
    }
}

fn report_text(report: &Airplay2Report) -> String {
    let lines: String = report.log.iter().map(|line| format!("\n    {line}")).collect();
    format!("arrêt à l'étape {:?}, horloge demandée {} fois, {} paquets envoyés, {} renvoyés{lines}", report.step, report.clock_requests, report.packets_sent, report.packets_resent)
}

/// Texte de `network-player-error` : un code connu reste tel quel (traduit par l'interface),
/// sinon le nom de l'appareil précède le message.
pub(super) fn error_text(device: &str, message: &str) -> String {
    if ErrorCode::from_legacy(message).is_some() || message.starts_with("AirPlay") {
        message.to_string()
    } else {
        format!("AirPlay — {device}: {message}")
    }
}

/// Affichage en cours : un autre morceau ou une autre station met fin au suivi de la radio.
static SHOWN: AtomicU64 = AtomicU64::new(0);

/// Titre, artiste, album et pochette réduite du morceau entendu, lus à part puis envoyés.
pub(super) fn show(target: AirplayTarget, path: &Path, position_seconds: f64) {
    let shown = SHOWN.fetch_add(1, Ordering::SeqCst) + 1;
    if live::is_live_path(path) {
        follow_radio(target, shown);
        return;
    }
    let path: PathBuf = path.to_path_buf();
    let _ = std::thread::Builder::new().name("rustmusic-airplay-meta".into()).spawn(move || {
        let (meta, cover) = crate::core::network_player::session::read_meta(&path);
        let artwork_jpeg = cover.and_then(|(bytes, _)| crate::core::audio_metadata::injector::image_prep::thumbnail(&bytes, 600).ok());
        let info = NowPlaying { title: meta.title, artist: meta.artist, album: meta.album, artwork_jpeg, duration_seconds: meta.duration };
        target.set_now_playing(info, position_seconds);
    });
}

/// Radio : la station et son logo, puis chaque titre annoncé, au moment où on l'entend.
fn follow_radio(target: AirplayTarget, shown: u64) {
    let Some(radio) = live::current() else { return };
    crate::app::platform::runtime::spawn(async move {
        target.set_now_playing(radio_info(radio.station(), None, None), 0.0);
        let logo = match radio.favicon() {
            Some(url) => crate::service::radio::radio_service::logo(url).await,
            None => None,
        };
        let artwork = tokio::task::spawn_blocking(move || {
            let bytes = std::fs::read(logo?).ok()?;
            crate::core::audio_metadata::injector::image_prep::thumbnail(&bytes, 600).ok()
        })
        .await
        .ok()
        .flatten();
        let mut sent: Option<Option<String>> = None;
        while SHOWN.load(Ordering::SeqCst) == shown && live::current().is_some_and(|now| Arc::ptr_eq(&now, &radio)) {
            let title = live::status().and_then(|status| status.title);
            if sent.as_ref() != Some(&title) {
                target.set_now_playing(radio_info(radio.station(), title.as_deref(), artwork.clone()), 0.0);
                sent = Some(title);
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
}

/// « Artiste - Titre » de la station, ou la station seule quand elle n'annonce rien.
fn radio_info(station: &str, title: Option<&str>, artwork_jpeg: Option<Vec<u8>>) -> NowPlaying {
    let title = title.map(str::trim).filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case(station.trim()));
    let Some(title) = title else {
        return NowPlaying { title: station.to_string(), artwork_jpeg, ..NowPlaying::default() };
    };
    let (artist, title) = match title.split_once(" - ") {
        Some((artist, title)) if !artist.trim().is_empty() && !title.trim().is_empty() => (artist.trim(), title.trim()),
        _ => (station, title),
    };
    NowPlaying { title: title.into(), artist: Some(artist.into()), album: Some(station.into()), artwork_jpeg, ..NowPlaying::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::network_player::airplay::fake_receiver;

    #[test]
    fn a_radio_shows_its_station_then_the_announced_title() {
        let shown = |title: Option<&str>| {
            let info = radio_info("FIP", title, None);
            (info.title, info.artist, info.album)
        };
        assert_eq!(shown(None), ("FIP".into(), None, None));
        assert_eq!(shown(Some(" fip ")), ("FIP".into(), None, None));
        assert_eq!(shown(Some("Air - La femme d'argent")), ("La femme d'argent".into(), Some("Air".into()), Some("FIP".into())));
        assert_eq!(shown(Some("Journal de 8 h")), ("Journal de 8 h".into(), Some("FIP".into()), Some("FIP".into())));
    }

    #[test]
    fn an_unreachable_device_is_told_by_a_translated_code() {
        assert_eq!(failure_code(AirplayFailure::Unreachable).legacy(), "airplay_unreachable");
        assert_eq!(ErrorCode::from_legacy("airplay_busy"), Some(ErrorCode::AirplayBusy));
        assert_eq!(error_text("Salon", "airplay_busy"), "airplay_busy");
        assert_eq!(failure_code(AirplayFailure::PairingRequired).legacy(), "airplay_pairing_required");
        assert_eq!(failure_code(AirplayFailure::ClockRefused).legacy(), "airplay_clock");
    }

    /// Le choix est écrit au journal (`OutputKey`) : ses clés ne doivent pas s'y lire.
    #[test]
    fn the_choice_never_shows_its_keys() {
        let keys = fake_receiver::credentials();
        let device = karbon_audio::output::airplay::Airplay2Device::at("Bureau", std::net::Ipv4Addr::LOCALHOST, 7000);
        let options = AirplayOptions { airplay2: true, credentials: Some(keys.clone()), sender_name: "RustMusic".into() };
        let choice = AirplayChoice::Both(Box::new(fake_receiver::endpoint("airplay:B1@Bureau", device, false)), options);
        let shown = format!("{choice:?}");
        assert!(shown.contains("Bureau"));
        for part in keys.export().split(':').skip(1) {
            assert!(!shown.contains(part), "{shown}");
        }
    }
}
