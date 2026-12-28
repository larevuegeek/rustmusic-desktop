//! Clés d'association AirPlay 2 en mémoire, relues de la base au lancement. Secrètes comme un
//! mot de passe : ni journal, ni interface, ni export.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use karbon_audio::output::airplay::AirplayCredentials;

#[derive(Default)]
struct Keys {
    kept: HashMap<String, AirplayCredentials>,
    /// Appareils qui ont réclamé une association depuis le lancement.
    refused: HashSet<String>,
}

static KEYS: Mutex<Option<Keys>> = Mutex::new(None);

fn with<T>(act: impl FnOnce(&mut Keys) -> T) -> T {
    let mut keys: MutexGuard<'_, Option<Keys>> = KEYS.lock().unwrap_or_else(PoisonError::into_inner);
    act(keys.get_or_insert_default())
}

/// Adresse MAC de « airplay:<adresse MAC>@<nom> » : l'appareil peut changer de nom.
pub fn owner(id: &str) -> &str {
    let mac = id.strip_prefix("airplay:").and_then(|rest| rest.split_once('@')).map(|(mac, _)| mac);
    mac.filter(|mac| !mac.is_empty()).unwrap_or(id)
}

/// Clés relues de la base : (appareil, texte gardé). Un texte abîmé est ignoré.
pub fn load(entries: impl IntoIterator<Item = (String, String)>) {
    let kept = entries.into_iter().filter_map(|(owner, text)| Some((owner, AirplayCredentials::import(&text)?))).collect();
    with(|keys| *keys = Keys { kept, refused: HashSet::new() });
}

pub fn get(id: &str) -> Option<AirplayCredentials> {
    with(|keys| keys.kept.get(owner(id)).cloned())
}

pub fn put(id: &str, credentials: AirplayCredentials) {
    with(|keys| {
        keys.refused.remove(owner(id));
        keys.kept.insert(owner(id).to_string(), credentials);
    });
}

/// L'appareil ne connaît pas RustMusic : clés oubliées, un code sera demandé.
pub fn refuse(id: &str) {
    with(|keys| {
        keys.kept.remove(owner(id));
        keys.refused.insert(owner(id).to_string());
    });
}

pub fn was_refused(id: &str) -> bool {
    with(|keys| keys.refused.contains(owner(id)))
}

pub fn clear() {
    with(|keys| keys.kept.clear());
}

/// Nombre d'appareils associés.
pub fn count() -> usize {
    with(|keys| keys.kept.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_follow_the_device_and_not_its_name() {
        assert_eq!(owner("airplay:AABBCCDDEEFF@Salon"), "AABBCCDDEEFF");
        assert_eq!(owner("airplay:@Salon"), "airplay:@Salon");
        assert_eq!(owner("uuid:1234"), "uuid:1234");
    }
}
