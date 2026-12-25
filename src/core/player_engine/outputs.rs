//! Les sorties du système d'après karbon-audio, et celle que désigne un nom enregistré.

use karbon_audio::output::{find_output_device, list_output_details, DeviceBus, OutputDevice, OutputDeviceDetails};

/// Une sortie de `list_output_details`, sous une forme que l'appli peut construire (essais).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemOutput {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub manufacturer: Option<String>,
    /// Matériel derrière la sortie (interface Windows, carte ALSA).
    pub adapter: Option<String>,
    pub bus: Option<DeviceBus>,
    pub max_channels: Option<u16>,
    /// Ce qui s'ouvre en exclusif ou en DoP (Linux : la carte `hw:` d'un sink).
    pub direct_id: Option<String>,
}

impl From<&OutputDeviceDetails> for SystemOutput {
    fn from(d: &OutputDeviceDetails) -> Self {
        Self {
            id: d.id.clone(),
            name: d.name.clone(),
            is_default: d.is_default,
            manufacturer: d.manufacturer.clone(),
            adapter: d.adapter.clone(),
            bus: d.bus,
            max_channels: d.max_channels,
            direct_id: d.direct_id.clone(),
        }
    }
}

impl SystemOutput {
    /// Carte ALSA en accès direct (Linux), listée après les sorties du serveur son.
    pub fn is_card(&self) -> bool {
        self.id.starts_with("hw:")
    }
}

/// Les sorties du système ; vide sans carte son.
pub fn list() -> Vec<SystemOutput> {
    list_output_details().unwrap_or_default().iter().map(SystemOutput::from).filter(|o| !is_dummy(o)).collect()
}

/// Sortie factice que PipeWire montre quand aucune carte n'est disponible (#123).
fn is_dummy(output: &SystemOutput) -> bool {
    output.id == "sink:auto_null"
}

/// Nom enregistré de cette sortie factice (absente une fois la carte revenue).
pub fn is_dummy_name(name: &str) -> bool {
    name == "Dummy Output"
}

/// La sortie que désigne `saved` : identifiant karbon-audio, nom exact, « Nom (Fabricant) »
/// de la 0.5 (CPAL), morceau de nom sans ambiguïté, ou ancien nom ALSA « Carte, Pilote ».
/// Les sorties du serveur son passent avant les cartes `hw:`.
pub fn find_saved<'a>(outputs: &'a [SystemOutput], saved: &str) -> Option<&'a SystemOutput> {
    let (servers, cards): (Vec<&SystemOutput>, Vec<&SystemOutput>) = outputs.iter().partition(|o| !o.is_card());
    for group in [&servers, &cards] {
        let devices: Vec<OutputDevice> = group.iter().map(|o| OutputDevice { id: o.id.clone(), name: o.name.clone(), is_default: o.is_default }).collect();
        if let Some(found) = find_output_device(&devices, saved).ok().flatten() {
            return group.iter().copied().find(|o| o.id == found.id);
        }
    }
    let card = legacy_alsa_card(saved)?;
    servers.into_iter().find(|o| o.name.to_lowercase().contains(&card))
}

/// « Fosi Audio K7, USB Audio » → « fosi audio k7 » (noms ALSA de la 0.4).
fn legacy_alsa_card(name: &str) -> Option<String> {
    let (card, _) = name.split_once(", ")?;
    let card = card.trim();
    (!card.is_empty()).then(|| card.to_lowercase())
}

/// Nom de la sortie `wanted` si elle existe, sinon celui de la sortie par défaut.
pub fn label(outputs: &[SystemOutput], wanted: Option<&str>) -> String {
    wanted
        .and_then(|name| find_saved(outputs, name))
        .or_else(|| outputs.iter().find(|o| o.is_default))
        .map(|o| o.name.clone())
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "outputs_tests.rs"]
mod tests;
