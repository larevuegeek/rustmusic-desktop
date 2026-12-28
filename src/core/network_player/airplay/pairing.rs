//! Association AirPlay 2 en cours : la connexion attend le code affiché par l'appareil. Une
//! seule à la fois, abandonnée quand son ticket est rendu (fenêtre fermée) ou trop vieille.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use karbon_audio::output::airplay::{Airplay2Device, AirplayCredentials, AirplayFailure, AirplayPairing};

use super::endpoint::SENDER_NAME;

/// Temps laissé pour saisir le code.
pub const LIFE: Duration = Duration::from_secs(120);

struct Pending {
    /// Dernier ticket donné ; les autres ne valent plus rien.
    ticket: u64,
    pairing: Option<AirplayPairing>,
}

static PENDING: Mutex<Pending> = Mutex::new(Pending { ticket: 0, pairing: None });

fn pending() -> MutexGuard<'static, Pending> {
    PENDING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Droit d'associer un appareil ; rendu, l'association en cours est abandonnée.
#[derive(Debug)]
pub struct PairingTicket(u64);

impl PairingTicket {
    /// Un nouveau ticket : l'association d'avant est abandonnée.
    pub fn take() -> Self {
        let mut pending = pending();
        pending.ticket += 1;
        pending.pairing = None;
        Self(pending.ticket)
    }

    pub fn number(&self) -> u64 {
        self.0
    }
}

impl Drop for PairingTicket {
    fn drop(&mut self) {
        let mut pending = pending();
        if pending.ticket == self.0 {
            pending.ticket += 1;
            pending.pairing = None;
        }
    }
}

/// Fait afficher un code par l'appareil (bloquant). Abandonnée entre-temps, la connexion se ferme.
pub fn start(ticket: u64, device: &Airplay2Device) -> Result<(), AirplayFailure> {
    let pairing = AirplayPairing::start(device).map_err(|e| failure("demande du code", &e))?;
    let mut pending = pending();
    if pending.ticket == ticket {
        pending.pairing = Some(pairing);
    }
    Ok(())
}

/// Termine l'association avec le code saisi (bloquant) ; `None` : plus d'association en cours.
pub fn finish(ticket: u64, code: &str) -> Option<Result<AirplayCredentials, AirplayFailure>> {
    let pairing = {
        let mut pending = pending();
        if pending.ticket != ticket {
            return None;
        }
        pending.pairing.take()?
    };
    Some(pairing.finish(code, SENDER_NAME).map_err(|e| failure("association", &e)))
}

/// Trop attendu : vrai si l'association attendait encore son code.
pub fn expire(ticket: u64) -> bool {
    let mut pending = pending();
    pending.ticket == ticket && pending.pairing.take().is_some()
}

/// Les messages du moteur ne contiennent ni clé ni code.
fn failure(step: &str, error: &std::io::Error) -> AirplayFailure {
    log::warn!("📡 AirPlay 2, {step} : {error}");
    AirplayFailure::of_opening(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::network_player::airplay::fake_receiver::{self, FakeReceiver};

    #[test]
    fn a_wrong_code_needs_a_new_one_and_only_one_pairing_lives() {
        let _alone = fake_receiver::alone();
        let receiver = FakeReceiver::start();
        let device = receiver.device(1 << 3);
        let ticket = PairingTicket::take();
        start(ticket.number(), &device).unwrap();
        assert_eq!(finish(ticket.number(), "0000").unwrap().unwrap_err(), AirplayFailure::WrongCode);
        assert!(finish(ticket.number(), "1234").is_none(), "il faut repartir de start");
        start(ticket.number(), &device).unwrap();
        assert_eq!(receiver.count("/pair-pin-start"), 2, "un nouveau code est affiché");

        // Un autre appareil prend la place ; l'ancien ticket, rendu après, ne le gêne pas.
        let second = PairingTicket::take();
        assert!(finish(ticket.number(), "1234").is_none());
        start(second.number(), &device).unwrap();
        drop(ticket);
        assert!(expire(second.number()), "elle attendait son code");
        assert!(!expire(second.number()));

        // Fenêtre fermée pendant la demande : rien n'est gardé.
        let number = second.number();
        drop(second);
        start(number, &device).unwrap();
        assert!(pending().pairing.is_none());
    }
}
