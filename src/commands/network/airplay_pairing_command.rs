//! Association AirPlay 2 : code affiché par l'appareil, clés gardées en base (secrètes), oubli.

use sqlx::SqlitePool;

use super::network_player_command as players;
use crate::app::platform::app_state::AppState;
use crate::app::State;
use crate::core::network_player::airplay::{keys, pairing};
use crate::core::player_engine::airplay::failure_code;
use crate::helper::error::app_error::{AppError, ErrorCode};
use crate::repository::settings::settings_repository::{SettingsRepository, AIRPLAY2_KEYS_PREFIX};
use karbon_audio::output::airplay::AirplayFailure;

fn setting_key(id: &str) -> String {
    format!("{AIRPLAY2_KEYS_PREFIX}{}", keys::owner(id))
}

/// Au lancement : les clés gardées.
pub(super) async fn load(pool: &SqlitePool) {
    match SettingsRepository::with_prefix(pool, AIRPLAY2_KEYS_PREFIX).await {
        Ok(rows) => keys::load(rows.into_iter().map(|(key, value)| (key[AIRPLAY2_KEYS_PREFIX.len()..].to_string(), value))),
        Err(e) => log::warn!("📡 Clés AirPlay 2 non relues : {e}"),
    }
}

/// Fait afficher un code par l'appareil `id`.
pub async fn airplay_pairing_start(id: String, ticket: u64) -> Result<(), AppError> {
    let device = players::airplay2_device(&id).ok_or(ErrorCode::PlayerNotFound)?;
    let started = tokio::task::spawn_blocking(move || pairing::start(ticket, &device)).await.map_err(|e| AppError::text(e.to_string()))?;
    started.map_err(|failure| pairing_error(failure).into())
}

/// Le code saisi : juste, les clés sont gardées et l'appareil peut jouer.
pub async fn airplay_pairing_finish(state: State<'_, AppState>, id: String, ticket: u64, code: String) -> Result<(), AppError> {
    let finished = tokio::task::spawn_blocking(move || pairing::finish(ticket, &code)).await.map_err(|e| AppError::text(e.to_string()))?;
    let credentials = finished.ok_or(ErrorCode::AirplayPairingRefused)?.map_err(pairing_error)?;
    keep(&state.pool, &id, credentials).await
}

async fn keep(pool: &SqlitePool, id: &str, credentials: karbon_audio::output::airplay::AirplayCredentials) -> Result<(), AppError> {
    let text = credentials.export();
    keys::put(id, credentials);
    SettingsRepository::set(pool, &setting_key(id), &text).await.map_err(AppError::from)
}

/// Attend la fin du délai ; vrai si l'association attendait encore son code.
pub async fn airplay_pairing_expired(ticket: u64) -> bool {
    tokio::time::sleep(pairing::LIFE).await;
    pairing::expire(ticket)
}

/// L'appareil en cours a oublié RustMusic : ses clés sont effacées, un code sera redemandé.
pub fn airplay_pairing_lost() -> Option<String> {
    let id = players::airplay2_in_use()?;
    keys::refuse(&id);
    Some(id)
}

pub async fn airplay_pairing_erase(state: State<'_, AppState>, id: String) {
    if let Err(e) = SettingsRepository::delete_with_prefix(&state.pool, &setting_key(&id)).await {
        log::warn!("📡 Clés AirPlay 2 non effacées : {e}");
    }
}

/// Nombre d'appareils associés.
pub fn airplay_paired_count() -> usize {
    keys::count()
}

/// Vrai si l'appareil en cours est l'un des appareils associés.
pub fn airplay_paired_in_use() -> bool {
    players::airplay2_in_use().is_some_and(|id| keys::get(&id).is_some())
}

/// Oublie tous les appareils associés ; celui qui joue rend la main à la carte son.
pub async fn airplay_forget_all(state: State<'_, AppState>) -> Result<(), AppError> {
    let playing = airplay_paired_in_use();
    SettingsRepository::delete_with_prefix(&state.pool, AIRPLAY2_KEYS_PREFIX).await.map_err(AppError::from)?;
    keys::clear();
    if playing {
        players::back_to_local().await;
    }
    Ok(())
}

/// Cause d'une association ratée, en code traduit par l'interface.
fn pairing_error(failure: AirplayFailure) -> ErrorCode {
    match failure {
        AirplayFailure::Refused | AirplayFailure::PasswordRequired | AirplayFailure::PairingRequired => ErrorCode::AirplayPairingRefused,
        failure => failure_code(failure),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::network_player::airplay::fake_receiver;

    #[test]
    fn the_keys_come_back_at_launch_and_a_device_is_forgotten_alone() {
        let _alone = fake_receiver::alone();
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
            let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
            sqlx::migrate!("./SQL/").run(&pool).await.unwrap();
            for id in ["airplay:D1@Bureau", "airplay:D2@Salon"] {
                keep(&pool, id, fake_receiver::credentials()).await.unwrap();
            }
            SettingsRepository::set(&pool, "airplay2_keys:D3", "abîmé").await.unwrap();
            load(&pool).await;
            assert_eq!(keys::count(), 2, "un texte abîmé est ignoré");
            // Renommé, l'appareil garde ses clés.
            assert_eq!(keys::get("airplay:D1@Chambre"), Some(fake_receiver::credentials()));

            SettingsRepository::delete_with_prefix(&pool, &setting_key("airplay:D1@Bureau")).await.unwrap();
            load(&pool).await;
            assert!(keys::get("airplay:D1@Bureau").is_none() && keys::get("airplay:D2@Salon").is_some());
            keys::clear();
        });
    }

    #[test]
    fn a_failed_pairing_has_its_own_message() {
        assert_eq!(pairing_error(AirplayFailure::WrongCode), ErrorCode::AirplayWrongCode);
        assert_eq!(pairing_error(AirplayFailure::Refused), ErrorCode::AirplayPairingRefused);
        assert_eq!(pairing_error(AirplayFailure::Unreachable), ErrorCode::AirplayUnreachable);
    }
}
