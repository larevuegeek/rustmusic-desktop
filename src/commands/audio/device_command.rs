//! Les sorties audio, lues par karbon-audio : nom, sortie par défaut, liaison (USB, HDMI,
//! Bluetooth…), fréquences et formats acceptés, DSD en DoP. Utilisé par Réglages › Audio
//! et par le menu de sortie du lecteur.

use karbon_audio::output::{device_capabilities, DeviceBus, DeviceCapabilities};
use serde::Serialize;

use crate::core::player_engine::outputs::{self, SystemOutput};
use crate::helper::error::app_error::AppError;

/// Description publique d'une sortie, sérialisée en camelCase.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDeviceInfo {
    /// Nom de la sortie : celui qu'on enregistre (`device_default`).
    pub name: String,
    /// Nom affiché : suivi du fabricant ou du matériel si une autre sortie porte le même.
    pub display_name: String,
    pub manufacturer: Option<String>,
    /// Matériel derrière la sortie (interface Windows, carte ALSA).
    pub driver: Option<String>,
    pub is_default: bool,
    /// Fréquences acceptées telles quelles (sinon celle du mélangeur), croissantes.
    pub sample_rates: Vec<u32>,
    /// « 16-bit int », « 24-bit int », « 32-bit float »…
    pub sample_formats: Vec<String>,
    pub max_channels: u16,
    /// Identifiant à sonder pour la fiche détaillée (Windows).
    pub probe_id: Option<String>,
    pub min_buffer_frames: Option<u32>,
    pub max_buffer_frames: Option<u32>,
    /// 24 bits et 88,2 kHz au moins.
    pub is_hires: bool,
    pub bus: Option<DeviceBus>,
    /// Débits DSD transmis en DoP (2 822 400 pour le DSD64…).
    pub dop_rates: Vec<u32>,
    /// La sortie du lecteur (choisie et enregistrée).
    pub is_selected: bool,
}

/// Capacités d'une sortie sondée sans rien jouer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OutputCapabilities {
    /// Fréquences acceptées en exclusif (bit-perfect).
    pub exclusive_rates: Vec<u32>,
    pub exclusive_bits: Vec<u16>,
    pub exclusive_float: bool,
    pub dop_rates: Vec<u32>,
    /// Format du mélangeur du système (partagé).
    pub mix_rate: Option<u32>,
    pub mix_bits: Option<u16>,
    pub mix_channels: Option<u16>,
    /// Tampon accepté par le pilote (macOS), en trames.
    pub buffer_frames: Option<(u32, u32)>,
}

impl From<DeviceCapabilities> for OutputCapabilities {
    fn from(c: DeviceCapabilities) -> Self {
        Self {
            exclusive_rates: c.exclusive_rates,
            exclusive_bits: c.exclusive_bits.into_iter().map(u16::from).collect(),
            exclusive_float: c.exclusive_float,
            dop_rates: c.dop_rates,
            mix_rate: c.mix_rate,
            mix_bits: c.mix_bits.map(u16::from),
            mix_channels: c.mix_channels,
            buffer_frames: c.buffer_frames,
        }
    }
}

/// Sonde la sortie `id` (identifiant karbon-audio ou nom) : formats acceptés en exclusif et en DoP.
pub fn probe_capabilities(id: String) -> Result<OutputCapabilities, AppError> {
    device_capabilities(Some(&id)).map(OutputCapabilities::from).map_err(AppError::from)
}

/// La fiche de la sortie `o`, d'après ses capacités (vides si la sonde a échoué).
pub(crate) fn describe(o: &SystemOutput, caps: &OutputCapabilities) -> AudioDeviceInfo {
    let (sample_rates, sample_formats) = if caps.exclusive_rates.is_empty() {
        // Rien en direct (sortie occupée, serveur son sans carte connue) : le mélangeur.
        let formats = caps.mix_bits.map(|b| if b >= 32 { "32-bit float".to_string() } else { format!("{b}-bit int") });
        (caps.mix_rate.into_iter().collect::<Vec<_>>(), formats.into_iter().collect::<Vec<_>>())
    } else {
        let mut formats: Vec<String> = caps.exclusive_bits.iter().map(|b| format!("{b}-bit int")).collect();
        if caps.exclusive_float {
            formats.push("32-bit float".into());
        }
        (caps.exclusive_rates.clone(), formats)
    };
    let deep = sample_formats.iter().any(|f| f.contains("24-bit") || f.contains("32-bit"));
    let is_hires = deep && sample_rates.iter().any(|&r| r >= 88_200);
    AudioDeviceInfo {
        name: o.name.clone(),
        display_name: o.name.clone(),
        manufacturer: o.manufacturer.clone(),
        driver: o.adapter.clone(),
        is_default: o.is_default,
        sample_rates,
        sample_formats,
        max_channels: o.max_channels.or(caps.mix_channels).unwrap_or(2),
        probe_id: cfg!(target_os = "windows").then(|| o.id.clone()),
        min_buffer_frames: caps.buffer_frames.map(|(low, _)| low),
        max_buffer_frames: caps.buffer_frames.map(|(_, high)| high),
        is_hires,
        bus: o.bus,
        dop_rates: caps.dop_rates.clone(),
        is_selected: false,
    }
}

/// Le nom affiché de `o` : précisé par le fabricant ou le matériel quand une autre sortie
/// de `list` porte le même nom.
pub(crate) fn display_name(list: &[SystemOutput], o: &SystemOutput) -> String {
    let twin = list.iter().any(|other| other.id != o.id && other.name == o.name);
    let suffix = o.manufacturer.as_deref().or(o.adapter.as_deref()).filter(|s| !s.is_empty());
    match suffix {
        Some(s) if twin && !o.name.to_lowercase().contains(&s.to_lowercase()) => format!("{} ({s})", o.name),
        _ => o.name.clone(),
    }
}

/// Les sorties montrées : sous Linux, celles du serveur son seulement quand il y en a
/// (leurs cartes `hw:` en double sont écartées).
pub(crate) fn shown(list: Vec<SystemOutput>) -> Vec<SystemOutput> {
    let server = list.iter().any(|o| o.id.starts_with("sink:"));
    list.into_iter().filter(|o| !(server && o.is_card())).collect()
}

/// Les sorties, chacune sondée (en parallèle), la sortie du lecteur cochée ; la sortie
/// par défaut en tête, puis par nom.
pub async fn get_output_devices() -> Result<Vec<AudioDeviceInfo>, AppError> {
    let saved = crate::core::player_engine::engine().and_then(|e| e.settings().device);
    tokio::task::spawn_blocking(move || list_devices(saved.as_deref())).await.map_err(AppError::text)
}

fn list_devices(saved: Option<&str>) -> Vec<AudioDeviceInfo> {
    let all = outputs::list();
    let found = saved.and_then(|name| outputs::find_saved(&all, name));
    // Carte `hw:` enregistrée : la sortie du serveur son qui la montre.
    let chosen = found.map(|o| all.iter().find(|s| o.is_card() && s.direct_id.as_deref() == Some(o.id.as_str())).unwrap_or(o).id.clone());
    let list = shown(all);
    let caps: Vec<OutputCapabilities> = std::thread::scope(|scope| {
        let probes: Vec<_> = list.iter().map(|o| scope.spawn(|| device_capabilities(Some(&o.id)).map(OutputCapabilities::from).unwrap_or_default())).collect();
        probes.into_iter().map(|p| p.join().unwrap_or_default()).collect()
    });
    let mut seen = std::collections::HashSet::<String>::new();
    let mut out: Vec<AudioDeviceInfo> = Vec::new();
    for (o, caps) in list.iter().zip(&caps) {
        let mut info = describe(o, caps);
        info.display_name = display_name(&list, o);
        info.is_selected = chosen.as_deref() == Some(o.id.as_str());
        if seen.insert(info.display_name.clone()) {
            out.push(info);
        }
    }

    // Exclusif Linux : la carte est retirée à PipeWire le temps de la lecture. Sans elle,
    // la liste ne montrait plus que « Dummy Output », qu'on finissait par choisir.
    #[cfg(target_os = "linux")]
    if let Some(name) = saved.filter(|n| !out.iter().any(|d| d.is_selected) && crate::core::player_engine::linux::output::is_held(n)) {
        let held = SystemOutput { id: name.to_string(), name: name.to_string(), is_default: false, manufacturer: None, adapter: None, bus: None, max_channels: None, direct_id: None };
        out.push(AudioDeviceInfo { is_selected: true, max_channels: 0, ..describe(&held, &OutputCapabilities::default()) });
    }

    out.sort_by(|a, b| b.is_default.cmp(&a.is_default).then_with(|| a.display_name.cmp(&b.display_name)));
    out
}

#[cfg(test)]
#[path = "device_command_tests.rs"]
mod tests;
