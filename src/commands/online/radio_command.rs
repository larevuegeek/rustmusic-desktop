//! Commandes des radios : annuaire, adresse collée, favoris.

use std::path::PathBuf;

use serde::Serialize;
use crate::app::{AppHandle, State};

use crate::commands::playback::playback::{self, Target};
use crate::core::radio::live;

use crate::core::radio::directory::{self, RadioResult, StreamVariant};
use crate::core::radio::stream;
use crate::entity::radio::radio::{RadioRecent, RadioTitle, RadioView};
use crate::repository::radio::radio_repository::RadioRepository;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::service::radio::radio_service::{self, ENABLED_KEY};
use crate::app::platform::app_state::AppState;
use crate::helper::error::app_error::{AppError, ErrorCode};

/// Active ou coupe les radios ; les favoris sont gardés.
pub fn set_radios_enabled(enabled: bool) {
    radio_service::set_enabled(enabled);
}

pub async fn radio_search(term: String, country: Option<String>, tag: Option<String>) -> Result<Vec<RadioResult>, AppError> {
    radio_service::ensure_enabled()?;
    directory::search(&term, country.as_deref(), tag.as_deref()).await.map_err(AppError::from)
}

/// Les plus écoutées d'un pays ; `tag` : un genre (jazz, news…).
pub async fn radio_top(country: String, tag: Option<String>) -> Result<Vec<RadioResult>, AppError> {
    radio_service::ensure_enabled()?;
    directory::top(&country, tag.as_deref()).await.map_err(AppError::from)
}

/// Décrit une adresse collée (flux direct, .m3u, .pls).
pub async fn radio_resolve(url: String) -> Result<RadioResult, AppError> {
    radio_service::ensure_enabled()?;
    stream::resolve(&url).await.map_err(AppError::from)
}

/// Logo d'une station de l'annuaire, mis en cache ; `None` sans logo lisible.
pub async fn radio_logo(url: String) -> Result<Option<String>, AppError> {
    radio_service::ensure_enabled()?;
    Ok(radio_service::logo(&url).await)
}

pub async fn get_radios(state: State<'_, AppState>, profile_id: i64) -> Result<Vec<RadioView>, AppError> {
    RadioRepository::find_by_profile(&state.pool, profile_id).await.map_err(AppError::from)
}

pub async fn radio_add(state: State<'_, AppState>, profile_id: i64, station: RadioResult) -> Result<RadioView, AppError> {
    radio_service::ensure_enabled()?;
    radio_service::add(&state.pool, profile_id, &station).await.map_err(AppError::from)
}

pub async fn radio_remove(state: State<'_, AppState>, radio_id: i64) -> Result<(), AppError> {
    RadioRepository::delete(&state.pool, radio_id).await.map_err(AppError::from)
}

pub async fn radio_rename(state: State<'_, AppState>, radio_id: i64, name: String) -> Result<(), AppError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ErrorCode::EmptyName.into());
    }
    RadioRepository::rename(&state.pool, radio_id, name).await.map_err(AppError::from)
}

pub async fn reorder_radios(state: State<'_, AppState>, profile_id: i64, ids: Vec<i64>) -> Result<(), AppError> {
    RadioRepository::reorder(&state.pool, profile_id, &ids).await.map_err(AppError::from)
}

/// Lance la radio ; ce qui jouait s'arrête (une seule source à la fois).
/// L'écoute est retenue dans « Dernières écoutées » (`radios-recent-updated` une fois le logo en cache).
pub async fn radio_play(app: AppHandle, state: State<'_, AppState>, profile_id: i64, station: RadioResult, radio_id: Option<i64>) -> Result<(), AppError> {
    radio_service::ensure_enabled()?;
    if playback::target() == Target::Upnp {
        // Lecteur réseau : il lit le flux lui-même (pas de différé ni de titres ici).
        live::stop();
        crate::core::network_player::session::play_stream(app.clone(), &station.stream_url, &station.name, station.codec.as_deref(), station.favicon.as_deref())
            .await?;
        *listening().lock().unwrap_or_else(|e| e.into_inner()) = None;
    } else {
        playback::stop_local();
        live::start(&station.stream_url, station.bitrate, &station.name, station.favicon.as_deref()).await?;
        *listening().lock().unwrap_or_else(|e| e.into_inner()) =
            Some(Listening { profile_id, station: station.name.clone(), stream_url: station.stream_url.clone(), last_title: None });
        playback::play(app.clone(), PathBuf::from(live::LIVE_PATH), None).await;
    }
    if let Some(id) = radio_id {
        RadioRepository::set_played(&state.pool, id).await.map_err(AppError::from)?;
    }
    let pool = state.pool.clone();
    crate::app::platform::runtime::spawn(async move {
        // Tout de suite, sans attendre le logo : l'appli peut être fermée entre-temps.
        let _ = RadioRepository::record_recent(&pool, profile_id, &station, None).await;
        if let Some(uuid) = station.uuid.as_deref() {
            directory::count_click(uuid).await;
        }
        let logo = match station.favicon.as_deref() {
            Some(url) => radio_service::logo(url).await,
            None => None,
        };
        if RadioRepository::record_recent(&pool, profile_id, &station, logo.as_deref()).await.is_ok() {
            let _ = app.emit("radios-recent-updated", profile_id);
        }
    });
    Ok(())
}

/// Radios écoutées récemment, la dernière d'abord.
pub async fn get_radio_recent(state: State<'_, AppState>, profile_id: i64) -> Result<Vec<RadioRecent>, AppError> {
    RadioRepository::recent(&state.pool, profile_id).await.map_err(AppError::from)
}

/// Coupe la radio.
pub async fn radio_stop() {
    playback::stop().await;
}

/// Après une pause : abandonne le différé et repart du direct.
pub async fn radio_go_live(app: AppHandle) -> Result<(), AppError> {
    if live::current().is_none() {
        return Err(ErrorCode::NoRadio.into());
    }
    live::rewind_to_live();
    playback::stop_local();
    playback::play(app, PathBuf::from(live::LIVE_PATH), None).await;
    Ok(())
}

/// La station écoutée et le dernier titre noté : un titre n'est enregistré qu'une fois.
struct Listening {
    profile_id: i64,
    station: String,
    stream_url: String,
    last_title: Option<String>,
}

fn listening() -> &'static std::sync::Mutex<Option<Listening>> {
    static NOW: std::sync::OnceLock<std::sync::Mutex<Option<Listening>>> = std::sync::OnceLock::new();
    NOW.get_or_init(Default::default)
}

/// Titre à noter : ni vide, ni le nom de la station (certaines l'annoncent entre deux morceaux).
fn worth_recording(title: &str, station: &str) -> bool {
    let t = title.trim();
    !t.is_empty() && !t.eq_ignore_ascii_case(station.trim()) && t.chars().any(char::is_alphanumeric)
}

#[derive(Serialize)]
pub struct RadioStatus {
    /// Titre annoncé par la station pour ce qu'on entend.
    pub title: Option<String>,
    pub bitrate: u32,
    /// Retard sur le direct, dû aux pauses (s).
    pub behind_secs: f64,
    pub paused: bool,
}

/// État de la radio en cours ; `None` sans radio.
pub async fn radio_status(app: AppHandle, state: State<'_, AppState>) -> Result<Option<RadioStatus>, AppError> {
    let Some(s) = live::status() else { return Ok(None) };
    // Nouveau titre entendu : noté dans l'historique.
    let record = s.title.as_deref().and_then(|title| {
        let mut now = listening().lock().unwrap_or_else(|e| e.into_inner());
        let l = now.as_mut()?;
        if l.last_title.as_deref() == Some(title) {
            return None;
        }
        l.last_title = Some(title.to_string());
        worth_recording(title, &l.station).then(|| (l.profile_id, l.station.clone(), l.stream_url.clone(), title.to_string()))
    });
    if let Some((profile_id, station, url, title)) = record {
        if RadioRepository::record_title(&state.pool, profile_id, &station, &url, &title).await.is_ok() {
            let _ = app.emit("radio-titles-updated", profile_id);
        }
    }
    Ok(Some(RadioStatus { title: s.title, bitrate: s.bitrate, behind_secs: s.behind_secs, paused: s.paused }))
}

/// Les versions du flux d'une station, pour choisir la qualité.
pub async fn radio_variants(name: String, country: Option<String>) -> Result<Vec<StreamVariant>, AppError> {
    directory::variants(&name, country.as_deref()).await.map_err(AppError::from)
}

/// Une favorite change de flux (autre format, autre débit de la même station).
pub async fn radio_set_stream(state: State<'_, AppState>, radio_id: i64, variant: StreamVariant) -> Result<(), AppError> {
    RadioRepository::set_stream(&state.pool, radio_id, &variant).await.map_err(AppError::from)
}

/// Titres passés à l'antenne, le plus récent d'abord.
pub async fn get_radio_titles(state: State<'_, AppState>, profile_id: i64) -> Result<Vec<RadioTitle>, AppError> {
    RadioRepository::titles(&state.pool, profile_id, 100).await.map_err(AppError::from)
}

pub async fn clear_radio_titles(state: State<'_, AppState>, profile_id: i64) -> Result<(), AppError> {
    RadioRepository::clear_titles(&state.pool, profile_id).await.map_err(AppError::from)
}

/// Efface l'historique : dernières radios écoutées et titres passés (les favorites restent).
pub async fn clear_radio_history(state: State<'_, AppState>, profile_id: i64) -> Result<(), AppError> {
    RadioRepository::clear_history(&state.pool, profile_id).await.map_err(AppError::from)
}

/// Au lancement : lit le réglage.
pub async fn init(state: &AppState) {
    let on = SettingsRepository::get(&state.pool, ENABLED_KEY).await.ok().flatten().as_deref() == Some("true");
    radio_service::set_enabled(on);
}

#[cfg(test)]
mod title_tests {
    use super::worth_recording;

    #[test]
    fn station_names_and_blanks_are_not_titles() {
        assert!(worth_recording("Daft Punk - Around the World", "FIP"));
        assert!(!worth_recording("  ", "FIP"));
        assert!(!worth_recording("fip", "FIP"));
        assert!(!worth_recording(" - ", "FIP"));
    }
}
