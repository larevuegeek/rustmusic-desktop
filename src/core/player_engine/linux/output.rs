//! Linux : la carte est retirée à PipeWire (profil ou ReserveDevice1) avant une
//! ouverture exclusive ou DSD, et lui revient à la fermeture de la sortie.

#![cfg(target_os = "linux")]

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use karbon_audio::decoder::{AudioBlock, AudioSpec, SampleFormat};
use karbon_audio::output::{AudioOutput, HardwareFormat, OutputFallback, OutputOptions, OutputState};
use karbon_audio::player::{system_opener, OutputOpener};

use super::device_reservation::{card_index_from_hw_id, DeviceReservation};
use super::pipewire_profile;
use crate::core::player_engine::{alsa_cards, outputs};
use crate::core::system::sandbox;

/// La sortie `name` (nom enregistré par la 0.5, souvent celui de PipeWire) : son identifiant
/// karbon-audio et la carte `hw:` à ouvrir en direct.
pub fn resolve(name: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(name) = name else { return (None, default_direct()) };
    if name.starts_with("hw:") {
        return (Some(name.to_string()), Some(name.to_string()));
    }
    let outputs = outputs::list();
    match outputs::find_saved(&outputs, name) {
        Some(found) => (Some(found.id.clone()), found.direct_id.clone().or_else(|| resolve_hw_id(name))),
        // Carte déjà retirée à PipeWire, ou nom ALSA : la recherche de la 0.5.
        None => (Some(name.to_string()), resolve_hw_id(name)),
    }
}

/// La carte derrière la sortie du système. Pendant qu'on la tient, le système en désigne une
/// autre : la dernière trouvée reste la bonne.
fn default_direct() -> Option<String> {
    static LAST: Mutex<Option<String>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if !last.as_deref().and_then(card_index_from_hw_id).is_some_and(is_card_held) {
        *last = outputs::list().into_iter().find(|o| o.is_default).and_then(|o| o.direct_id);
    }
    last.clone()
}

/// Nom de sortie → (nom de la carte ALSA, périphérique). Retenu : la sortie disparaît de
/// PipeWire pendant la lecture exclusive. Le nom survit à un rebranchement, pas l'index.
static SOUND_SERVER_NAMES: LazyLock<Mutex<HashMap<String, (String, u32)>>> = LazyLock::new(Default::default);

/// L'identifiant `hw:` de la sortie `selected`, par le nom de sa carte ou par PipeWire.
fn resolve_hw_id(selected: &str) -> Option<String> {
    let cards = alsa_cards::list();
    if let Some(card) = alsa_cards::find(&cards, selected) {
        return Some(card.hw_id());
    }
    // Le nom de PipeWire ne ressemble pas toujours à celui de la carte : on lui demande laquelle.
    let mut names = SOUND_SERVER_NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    let (card_name, pcm) = match names.get(selected) {
        Some(known) => known.clone(),
        None => {
            let (index, pcm) = pipewire_profile::alsa_pcm_for(selected)?;
            let card_name = cards.iter().find(|c| c.index == index)?.name.clone();
            log::info!("🎚️  Sortie « {selected} » : carte ALSA « {card_name} » (hw:{index},{pcm})");
            names.insert(selected.to_string(), (card_name.clone(), pcm));
            (card_name, pcm)
        }
    };
    let card = cards.iter().find(|c| c.name == card_name)?;
    Some(format!("hw:{},{pcm}", card.index))
}

/// Cartes réservées par une lecture en cours (exclusif ou DSD).
static RESERVED: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// La sortie `name` est tenue par notre lecture : sa carte est réservée, ou hors de PipeWire.
pub fn is_held(name: &str) -> bool {
    let Some(card) = resolve_hw_id(name).as_deref().and_then(card_index_from_hw_id) else { return false };
    is_card_held(card)
}

fn is_card_held(card: u32) -> bool {
    RESERVED.lock().unwrap_or_else(PoisonError::into_inner).contains(&card) || pipewire_profile::is_held(card)
}

/// Attente de la sortie quand la carte vient d'être rendue à PipeWire.
const RECLAIM: Duration = Duration::from_secs(3);

/// Lecture partagée juste après une lecture exclusive ou DSD : la carte revient tout de suite
/// à PipeWire, puis on attend sa sortie. Rend l'identifiant à ouvrir (`None` : inchangé).
fn reclaim(name: Option<&str>, hw: &str) -> Option<String> {
    let card = card_index_from_hw_id(hw)?;
    if !pipewire_profile::is_held(card) {
        return None;
    }
    let until = Instant::now() + RECLAIM;
    while Instant::now() < until {
        if pipewire_profile::restore_now(card) {
            let list = outputs::list();
            match name {
                Some(name) => {
                    if let Some(found) = outputs::find_saved(&list, name).filter(|o| !o.is_card()) {
                        return Some(found.id.clone());
                    }
                }
                None if list.iter().any(|o| o.is_default && o.direct_id.as_deref() == Some(hw)) => return None,
                None => {}
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    log::warn!("🔓 La sortie de {hw} n'est pas revenue dans PipeWire");
    None
}

/// Ouverture par le système ; en exclusif ou en DSD, la carte `direct` est réservée et ouverte.
/// `name` : la sortie choisie, `None` pour celle du système.
pub fn opener(name: Option<String>, direct: Option<String>) -> OutputOpener {
    let inner = system_opener();
    Arc::new(move |spec: AudioSpec, options: &OutputOptions| -> io::Result<Box<dyn AudioOutput>> {
        let wants_direct = options.exclusive || spec.format == SampleFormat::Dsd;
        let Some(hw) = &direct else { return inner(spec, options) };
        if !wants_direct {
            let mut options = options.clone();
            // Nom resté tel quel : la sortie manquait à la création du lecteur, carte prise.
            let found = |name: &str| outputs::find_saved(&outputs::list(), name).map(|o| o.id.clone());
            let unresolved = name.as_deref().filter(|name| options.device_id.as_deref() == Some(*name));
            options.device_id = reclaim(name.as_deref(), hw).or_else(|| unresolved.and_then(found)).or(options.device_id);
            return inner(spec, &options);
        }
        // Flatpak sans accès aux périphériques : karbon-audio joue en partagé et le dit.
        if !sandbox::exclusive_possible() {
            return inner(spec, options);
        }
        let reservation = card_index_from_hw_id(hw).and_then(|card| {
            DeviceReservation::acquire(hw).map_err(|e| log::warn!("🔒 Réservation de la carte {card} refusée : {e}")).ok()
        });
        let mut direct_options = options.clone();
        direct_options.device_id = Some(hw.clone());
        let output = inner(spec, &direct_options)?;
        let held = output.format().exclusive || output.format().dop;
        Ok(match reservation.zip(card_index_from_hw_id(hw)) {
            Some((reservation, card)) if held => {
                RESERVED.lock().unwrap_or_else(PoisonError::into_inner).push(card);
                Box::new(Reserved { inner: output, card, _reservation: reservation })
            }
            _ => output,
        })
    })
}

/// Sortie qui garde la carte réservée tant qu'elle vit.
struct Reserved {
    inner: Box<dyn AudioOutput>,
    card: u32,
    _reservation: DeviceReservation,
}

impl Drop for Reserved {
    fn drop(&mut self) {
        let mut reserved = RESERVED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(index) = reserved.iter().position(|c| *c == self.card) {
            reserved.swap_remove(index);
        }
    }
}

impl AudioOutput for Reserved {
    fn format(&self) -> &HardwareFormat {
        self.inner.format()
    }
    fn state(&self) -> OutputState {
        self.inner.state()
    }
    fn set_dither(&mut self, enabled: bool) {
        self.inner.set_dither(enabled);
    }
    fn write(&mut self, block: &AudioBlock<'_>, offset: usize) -> io::Result<usize> {
        self.inner.write(block, offset)
    }
    fn drain(&mut self) -> io::Result<()> {
        self.inner.drain()
    }
    fn pause(&mut self) -> io::Result<()> {
        self.inner.pause()
    }
    fn resume(&mut self) -> io::Result<()> {
        self.inner.resume()
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
    fn played_frames(&self) -> io::Result<u64> {
        self.inner.played_frames()
    }
    fn latency_frames(&self) -> io::Result<u64> {
        self.inner.latency_frames()
    }
    fn close(&mut self) -> io::Result<()> {
        self.inner.close()
    }
    fn deep_buffer(&self) -> bool {
        self.inner.deep_buffer()
    }
    fn fallback(&self) -> Option<OutputFallback> {
        self.inner.fallback()
    }
}
