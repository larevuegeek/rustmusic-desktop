//! Commandes du lecteur réseau : recherche, choix et restauration au lancement.
//! Deux familles d'appareils : UPnP/DLNA (l'appareil lit nos fichiers) et AirPlay (on lui envoie le son).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use crate::app::State;

use karbon_audio::output::airplay::{Airplay2Device, AirplayEndpoint};

use crate::core::network_player::airplay::device::{self as airplay_device, AirplayDevice};
use crate::core::network_player::airplay::endpoint;
use crate::core::network_player::discovery::{self, Renderer};
use crate::core::network_player::session;
use crate::core::player_engine::airplay::{to_karbon, AirplayChoice};
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::app::platform::app_state::AppState;
use crate::helper::error::app_error::{AppError, ErrorCode};

const ID_KEY: &str = "network_player_id";
const LOCATION_KEY: &str = "network_player_location";
/// Réglages « Lecteurs UPnP/DLNA » et « AirPlay » : désactivés par défaut, rien ne part sur le réseau.
const UPNP_KEY: &str = "network_players";
const AIRPLAY_KEY: &str = "airplay";
/// « AirPlay 2 (à l'essai) » : sans effet tant qu'« AirPlay » est éteint.
const AIRPLAY2_KEY: &str = "airplay2";
const SEARCH: Duration = Duration::from_secs(3);

static UPNP_ENABLED: AtomicBool = AtomicBool::new(false);
static AIRPLAY_ENABLED: AtomicBool = AtomicBool::new(false);
static AIRPLAY2_ENABLED: AtomicBool = AtomicBool::new(false);

fn upnp_enabled() -> bool {
    UPNP_ENABLED.load(Ordering::Relaxed)
}

fn airplay_enabled() -> bool {
    AIRPLAY_ENABLED.load(Ordering::Relaxed)
}

fn airplay2_enabled() -> bool {
    airplay_enabled() && AIRPLAY2_ENABLED.load(Ordering::Relaxed)
}

#[derive(Debug, Clone)]
enum Device {
    Upnp(Renderer),
    Airplay(AirplayDevice),
    /// Trouvé avec le réglage AirPlay 2 allumé : l'une des deux générations, ou les deux.
    Airplay2(Box<AirplayEndpoint>),
}

/// Appareil tel que le voit l'interface.
#[derive(Debug, Clone, Serialize)]
pub struct DeviceView {
    pub id: String,
    pub name: String,
    pub manufacturer: String,
    pub model: String,
    pub icon_url: Option<String>,
    pub ip: String,
    /// « upnp » ou « airplay ».
    pub kind: &'static str,
}

impl Device {
    /// Sa famille est-elle activée dans les réglages ?
    fn allowed(&self) -> bool {
        match self {
            Device::Upnp(_) => upnp_enabled(),
            Device::Airplay(_) => airplay_enabled(),
            Device::Airplay2(_) => airplay2_enabled(),
        }
    }

    fn id(&self) -> &str {
        match self {
            Device::Upnp(r) => &r.id,
            Device::Airplay(d) => &d.id,
            Device::Airplay2(d) => &d.id,
        }
    }

    fn view(&self) -> DeviceView {
        match self {
            Device::Upnp(r) => DeviceView {
                id: r.id.clone(),
                name: r.name.clone(),
                manufacturer: r.manufacturer.clone(),
                model: r.model.clone(),
                icon_url: r.icon_url.clone(),
                ip: r.ip.to_string(),
                kind: "upnp",
            },
            Device::Airplay(d) => DeviceView {
                id: d.id.clone(),
                name: d.name.clone(),
                manufacturer: String::new(),
                model: d.model.clone(),
                icon_url: None,
                ip: d.ip.to_string(),
                kind: "airplay",
            },
            Device::Airplay2(d) => DeviceView {
                id: d.id.clone(),
                name: d.name.clone(),
                manufacturer: String::new(),
                model: d.model.clone(),
                icon_url: None,
                ip: d.ip.to_string(),
                kind: "airplay",
            },
        }
    }

    /// Joué en AirPlay 2 d'abord.
    fn airplay2(&self) -> Option<&Airplay2Device> {
        match self {
            Device::Airplay2(d) => d.airplay2.as_ref(),
            _ => None,
        }
    }

    fn needs_code(&self) -> bool {
        matches!(self, Device::Airplay2(d) if endpoint::needs_code(d))
    }

    /// Le même appareil en AirPlay 1 seulement, s'il l'annonce.
    fn airplay1_only(self) -> Option<Self> {
        match self {
            Device::Airplay2(mut d) if d.airplay1.is_some() => {
                d.airplay2 = None;
                Some(Device::Airplay2(d))
            }
            _ => None,
        }
    }

    /// La sortie du moteur, pour un appareil AirPlay.
    fn airplay_choice(&self) -> Option<AirplayChoice> {
        match self {
            Device::Upnp(_) => None,
            Device::Airplay(d) => Some(AirplayChoice::First(to_karbon(d))),
            Device::Airplay2(d) => Some(AirplayChoice::Both(d.clone(), endpoint::options(&d.id))),
        }
    }
}

/// Appareil AirPlay choisi : le moteur de lecture y joue.
static AIRPLAY_SELECTED: Mutex<Option<Device>> = Mutex::new(None);

fn airplay_selected() -> Option<Device> {
    AIRPLAY_SELECTED.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Derniers appareils trouvés : le choix se fait parmi eux.
static FOUND: Mutex<Vec<Device>> = Mutex::new(Vec::new());

fn found() -> std::sync::MutexGuard<'static, Vec<Device>> {
    FOUND.lock().unwrap_or_else(|e| e.into_inner())
}

fn current() -> Option<Device> {
    session::selected().map(Device::Upnp).or_else(airplay_selected)
}

fn find(id: &str) -> Option<Device> {
    found().iter().find(|d| d.id() == id).cloned()
}

/// Recherche AirPlay : celle de l'appli, ou les deux générations si AirPlay 2 est allumé.
async fn discover_airplay() -> Vec<Device> {
    if airplay2_enabled() {
        endpoint::discover(SEARCH).await.into_iter().map(|d| Device::Airplay2(Box::new(d))).collect()
    } else {
        airplay_device::discover(SEARCH).await.into_iter().map(Device::Airplay).collect()
    }
}

/// Cherche les lecteurs réseau des familles activées, en même temps (~3 s).
pub async fn network_players_discover() -> Vec<DeviceView> {
    if !upnp_enabled() && !airplay_enabled() {
        return Vec::new();
    }
    let upnp = async { if upnp_enabled() { discovery::discover(SEARCH).await } else { Vec::new() } };
    let air = async { if airplay_enabled() { discover_airplay().await } else { Vec::new() } };
    let (upnp, air) = tokio::join!(upnp, air);
    log::info!("📡 {} lecteur(s) UPnP et {} appareil(s) AirPlay trouvé(s)", upnp.len(), air.len());
    let mut list: Vec<Device> = upnp.into_iter().map(Device::Upnp).chain(air).collect();
    // L'appareil choisi reste proposé même s'il n'a pas répondu cette fois.
    if let Some(sel) = current() {
        if !list.iter().any(|d| d.id() == sel.id()) {
            list.push(sel);
        }
    }
    list.sort_by_key(|d| d.view().name.to_lowercase());
    let views = list.iter().map(Device::view).collect();
    *found() = list;
    views
}

/// Le lecteur réseau choisi, ou `None` pour la sortie locale.
pub fn network_player_selected() -> Option<DeviceView> {
    current().map(|d| d.view())
}

/// Appareil AirPlay 2 à associer avec un code avant de l'utiliser.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeNeeded {
    pub id: String,
    pub name: String,
    /// Il s'utilise aussi en AirPlay 1, sans code.
    pub airplay1: bool,
}

pub fn network_player_code_needed(id: &str) -> Option<CodeNeeded> {
    match find(id)? {
        Device::Airplay2(d) if endpoint::needs_code(&d) => Some(CodeNeeded { id: d.id.clone(), name: d.name.clone(), airplay1: d.airplay1.is_some() }),
        _ => None,
    }
}

/// L'appareil en cours se choisit de nouveau : à associer, ou trouvé depuis en AirPlay 2.
pub fn network_player_can_change(id: &str) -> bool {
    let playing_in_airplay2 = current().is_some_and(|d| d.airplay2().is_some());
    find(id).is_some_and(|d| d.needs_code() || (d.airplay2().is_some() && !playing_in_airplay2))
}

/// L'appareil AirPlay 2 trouvé sous cet identifiant, à associer.
pub(super) fn airplay2_device(id: &str) -> Option<Airplay2Device> {
    find(id)?.airplay2().cloned()
}

/// Identifiant de l'appareil en cours, s'il joue en AirPlay 2 d'abord.
pub(super) fn airplay2_in_use() -> Option<String> {
    current().filter(|d| d.airplay2().is_some()).map(|d| d.id().to_string())
}

/// L'appareil en cours vient de la recherche AirPlay 2.
pub fn found_with_airplay2() -> bool {
    matches!(current(), Some(Device::Airplay2(_)))
}

/// Choisit un lecteur (`None` : retour à la sortie locale) et le mémorise. `airplay1` : en
/// AirPlay 1 même s'il connaît AirPlay 2.
pub async fn network_player_select(state: State<'_, AppState>, id: Option<String>, airplay1: bool) -> Result<Option<DeviceView>, AppError> {
    let device = match &id {
        Some(id) => Some(find(id).ok_or(ErrorCode::PlayerNotFound)?),
        None => None,
    };
    if device.as_ref().is_some_and(|d| !d.allowed()) {
        return Err(ErrorCode::NetworkPlayersDisabled.into());
    }
    let device = match device {
        Some(d) if airplay1 => Some(d.airplay1_only().ok_or(ErrorCode::PlayerNotFound)?),
        // Dit avant de quitter la sortie en cours.
        Some(d) if d.needs_code() => return Err(ErrorCode::AirplayPairingRequired.into()),
        Some(Device::Airplay2(d)) if endpoint::wants_password(&d) => return Err(ErrorCode::AirplayPassword.into()),
        device => device,
    };

    // Une seule sortie joue : ce qui joue s'arrête avant le changement.
    crate::commands::playback::playback::stop_all().await;
    apply(device.clone()).await;

    let (id, location) = match &device {
        Some(Device::Upnp(r)) => (r.id.clone(), r.location.clone()),
        Some(d) => (d.id().to_string(), String::new()),
        None => (String::new(), String::new()),
    };
    SettingsRepository::set(&state.pool, ID_KEY, &id).await.map_err(AppError::from)?;
    SettingsRepository::set(&state.pool, LOCATION_KEY, &location).await.map_err(AppError::from)?;
    match &device {
        Some(d) => log::info!("📡 Sortie : {} ({}, {})", d.view().name, d.view().kind, d.view().ip),
        None => log::info!("📡 Sortie : retour au lecteur local"),
    }
    Ok(device.map(|d| d.view()))
}

/// Rend `device` actif, l'autre famille inactive.
async fn apply(device: Option<Device>) {
    let (upnp, air) = match device {
        Some(Device::Upnp(r)) => (Some(r), None),
        air => (None, air),
    };
    session::select(upnp).await;
    let karbon = air.as_ref().and_then(Device::airplay_choice);
    *AIRPLAY_SELECTED.lock().unwrap_or_else(|e| e.into_inner()) = air;
    // Le moteur change de sortie ; fermer une session AirPlay attend la fin de son fil.
    let _ = tokio::task::spawn_blocking(move || crate::core::player_engine::set_airplay(karbon)).await;
}

/// Active ou désactive les lecteurs UPnP/DLNA. Activer ne rebascule pas le son d'office :
/// l'utilisateur choisit l'appareil. Désactiver revient en local, le lecteur mémorisé
/// est gardé et retrouvé au prochain lancement.
pub async fn set_network_players_enabled(enabled: bool) -> Result<(), AppError> {
    UPNP_ENABLED.store(enabled, Ordering::Relaxed);
    drop_disallowed().await;
    Ok(())
}

/// Même chose pour AirPlay.
pub async fn set_airplay_enabled(enabled: bool) -> Result<(), AppError> {
    AIRPLAY_ENABLED.store(enabled, Ordering::Relaxed);
    drop_disallowed().await;
    Ok(())
}

/// AirPlay 2 (à l'essai) allumé ou éteint : la prochaine recherche AirPlay change.
pub async fn set_airplay2_enabled(enabled: bool) {
    AIRPLAY2_ENABLED.store(enabled, Ordering::Relaxed);
    found().retain(|d| matches!(d, Device::Upnp(_)));
    drop_disallowed().await;
}

/// Quitte l'appareil en cours pour la carte son, sans l'oublier.
pub(super) async fn back_to_local() {
    crate::commands::playback::playback::stop_all().await;
    apply(None).await;
}

/// L'appareil en cours appartient à une famille désactivée : retour au lecteur local.
async fn drop_disallowed() {
    found().retain(Device::allowed);
    if current().is_some_and(|d| !d.allowed()) {
        back_to_local().await;
        log::info!("📡 Famille de lecteurs désactivée : retour au lecteur local");
    }
}

/// Au lancement : lit le réglage, puis retrouve le lecteur mémorisé. Absent, on reste en local sans l'oublier.
pub async fn init(state: &AppState) {
    let on = |key| async move { SettingsRepository::get(&state.pool, key).await.ok().flatten().as_deref() == Some("true") };
    UPNP_ENABLED.store(on(UPNP_KEY).await, Ordering::Relaxed);
    AIRPLAY_ENABLED.store(on(AIRPLAY_KEY).await, Ordering::Relaxed);
    AIRPLAY2_ENABLED.store(on(AIRPLAY2_KEY).await, Ordering::Relaxed);
    super::airplay_pairing_command::load(&state.pool).await;
    if upnp_enabled() || airplay_enabled() {
        restore(state).await;
    }
}

async fn restore(state: &AppState) {
    let id = SettingsRepository::get(&state.pool, ID_KEY).await.ok().flatten().unwrap_or_default();
    let location = SettingsRepository::get(&state.pool, LOCATION_KEY).await.ok().flatten().unwrap_or_default();
    if id.is_empty() {
        return;
    }
    let device = if id.starts_with("airplay:") {
        if !airplay_enabled() {
            return;
        }
        discover_airplay().await.into_iter().find(|d| d.id() == id)
    } else if location.is_empty() || !upnp_enabled() {
        None
    } else {
        discovery::fetch(&location).await.filter(|r| r.id == id).map(Device::Upnp)
    };
    match device {
        Some(d) => {
            found().push(d.clone());
            // Aucun code n'est demandé au lancement : AirPlay 1 s'il l'annonce, sinon à rechoisir.
            let ready = if d.needs_code() { d.clone().airplay1_only() } else { Some(d.clone()) };
            if ready.is_none() {
                log::info!("📡 « {} » demande un code : à choisir de nouveau dans le menu de sortie", d.view().name);
                return;
            }
            log::info!("📡 Lecteur réseau retrouvé : {}", d.view().name);
            apply(ready).await;
        }
        None => log::info!("📡 Lecteur réseau mémorisé injoignable : sortie locale"),
    }
}

/// Essais : appareils AirPlay 2 « trouvés », réglages allumés.
#[cfg(test)]
pub(crate) fn pretend_found(endpoints: Vec<AirplayEndpoint>) {
    AIRPLAY_ENABLED.store(!endpoints.is_empty(), Ordering::Relaxed);
    AIRPLAY2_ENABLED.store(!endpoints.is_empty(), Ordering::Relaxed);
    *found() = endpoints.into_iter().map(|d| Device::Airplay2(Box::new(d))).collect();
}

#[cfg(test)]
#[path = "network_player_command_tests.rs"]
mod tests;
