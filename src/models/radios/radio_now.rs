use std::time::Instant;
use crate::core::radio::directory::RadioResult;

/// Où en est la radio écoutée.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RadioPhase {
    /// Dans le lecteur sans être lancée (retrouvée au démarrage, sortie audio perdue).
    Stopped,
    Connecting,
    Playing,
    Paused,
    /// Connexion refusée, ou flux perdu après les reconnexions.
    Error,
}

/// La station qui remplace le morceau dans le lecteur.
#[derive(Debug, Clone)]
pub struct RadioNow {
    pub station: RadioResult,
    /// La favorite jouée, s'il y en a une.
    pub radio_id: Option<i64>,
    /// Logo en cache.
    pub logo: Option<String>,
    pub phase: RadioPhase,
    /// Titre annoncé par la station pour ce qu'on entend.
    pub title: Option<String>,
    /// Retard sur le direct, dû aux pauses (s).
    pub behind_secs: f64,
    pub bitrate: Option<u32>,
    /// Essais restants si la connexion échoue (démarrage avant le réseau).
    pub retries: u8,
    /// Dernière lecture de l'état du flux (une par seconde).
    pub polled: Option<Instant>,
}
