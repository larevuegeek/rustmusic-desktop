//! Pendant une lecture exclusive, l'utilisateur peut choisir dans les réglages du système la
//! sortie que nous tenons : PipeWire ne peut pas l'ouvrir et ne montre que « Dummy Output »
//! (#123). Cette surveillance le voit, et le lecteur cède la carte.

#![cfg(target_os = "linux")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

use super::pipewire_profile::{claimed, confirm_claim, when_idle, Claim};

const EVERY: Duration = Duration::from_secs(2);
/// Second relevé : un changement de profil que nous venons de demander met un instant à paraître.
const CONFIRM: Duration = Duration::from_millis(500);

type Handler = Box<dyn Fn(u32) + Send + Sync>;

static HANDLER: OnceLock<Handler> = OnceLock::new();
/// Changé seulement sous le verrou des prises : une prise ne reste jamais sans surveillance.
static WATCHING: AtomicBool = AtomicBool::new(false);

/// `handler` reçoit la carte ALSA à céder.
pub fn on_claim(handler: impl Fn(u32) + Send + Sync + 'static) {
    let _ = HANDLER.set(Box::new(handler));
}

/// Une carte vient d'être prise ; appelé sous le verrou des prises.
pub(super) fn start() {
    if HANDLER.get().is_none() || WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    if let Err(e) = std::thread::Builder::new().name("rustmusic-profile-watch".into()).spawn(run) {
        log::warn!("Surveillance du profil PipeWire : {e}");
        WATCHING.store(false, Ordering::SeqCst);
    }
}

fn run() {
    let mut told: Option<Claim> = None;
    loop {
        std::thread::sleep(EVERY);
        if when_idle(|| WATCHING.store(false, Ordering::SeqCst)) {
            return;
        }
        let Some(claim) = claimed().filter(|c| told.as_ref() != Some(c)) else { continue };
        std::thread::sleep(CONFIRM);
        if claimed().as_ref() != Some(&claim) || !confirm_claim(&claim) {
            continue;
        }
        log::info!("🔓 Sortie de la carte {} choisie dans le système (profil « {} ») : elle est cédée", claim.card, claim.profile);
        if let Some(handler) = HANDLER.get() {
            handler(claim.card);
        }
        told = Some(claim);
    }
}
