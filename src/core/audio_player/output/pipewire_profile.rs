//! Carte retirée à PipeWire pendant un accès exclusif : profil « off », ou un profil qui
//! laisse au système les autres sorties de la carte (#123). Contrairement à la réservation
//! D-Bus, la carte n'est pas recréée : WirePlumber 0.4 ne la renomme pas.

#![cfg(target_os = "linux")]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::profile_watch;
use crate::core::system::external::command;

const PROFILE_OFF: &str = "off";
/// La sonde, le rendu et les pistes suivantes réutilisent la prise pendant ce délai.
const GRACE: Duration = Duration::from_secs(5);
/// À la fermeture, le temps que la lecture lâche la carte.
const CLOSING: Duration = Duration::from_secs(2);
/// Le temps que PipeWire recrée la sortie d'une carte rendue.
const SINK_BACK: Duration = Duration::from_secs(3);
/// Deux relevés espacés d'autant : au démarrage de la session, les sorties se créent encore.
const SETTLE: Duration = Duration::from_secs(1);

struct Hold {
    count: u32,
    /// `None` si PipeWire n'ouvrait pas le périphérique ou ne connaît pas la carte.
    restore: Option<Restore>,
    generation: u64,
    /// Périphérique ALSA joué (`hw:carte,pcm`).
    pcm: u32,
}

struct Restore {
    /// `device.name` PipeWire : stable, contrairement à l'index ALSA.
    device: String,
    profile: String,
    /// Profil posé par nous : s'il a changé entre-temps, quelqu'un d'autre a repris la carte.
    applied: String,
}

struct Card {
    id: u32,
    device: String,
    profile: String,
    /// Profil choisi par l'utilisateur (réglages Son, pavucontrol) : PipeWire l'enregistre.
    /// Les nôtres et ceux que WirePlumber choisit seul ne le sont pas.
    saved: bool,
    profiles: Vec<Profile>,
}

/// L'utilisateur a choisi dans le système la sortie que nous tenons.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Claim {
    pub card: u32,
    pub profile: String,
    device: String,
    /// La prise en cours à ce moment-là.
    generation: u64,
}

#[derive(Debug, PartialEq)]
struct Profile {
    index: u32,
    name: String,
    priority: u64,
    available: bool,
}

static HOLDS: LazyLock<Mutex<HashMap<u32, Hold>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn holds() -> MutexGuard<'static, HashMap<u32, Hold>> {
    HOLDS.lock().unwrap_or_else(|e| e.into_inner())
}

fn next_generation() -> u64 {
    GENERATION.fetch_add(1, Ordering::Relaxed) + 1
}

/// `Err` si PipeWire ne répond pas : l'appelant passe par la réservation D-Bus.
pub fn acquire(card: u32, pcm: u32) -> Result<(), String> {
    let mut holds = holds();
    if let Some(hold) = holds.get_mut(&card) {
        // Autre périphérique de la même carte : le profil gardé peut le tenir.
        if hold.pcm != pcm {
            if let Some(restore) = take(card, pcm, hold.restore.as_ref())? {
                hold.restore = Some(restore);
            }
            hold.pcm = pcm;
        }
        hold.count += 1;
        hold.generation = next_generation();
        profile_watch::start();
        return Ok(());
    }

    let restore = take(card, pcm, None)?;
    holds.insert(card, Hold { count: 1, restore, generation: next_generation(), pcm });
    profile_watch::start();
    Ok(())
}

/// PipeWire lâche `pcm` ; renvoie le profil à rétablir ensuite, `None` si rien n'a changé.
fn take(card: u32, pcm: u32, previous: Option<&Restore>) -> Result<Option<Restore>, String> {
    let Some(found) = read_cards()?.into_iter().find(|c| c.0 == card).map(|c| c.1) else {
        return Ok(None);
    };
    if found.profile == PROFILE_OFF || frees(&found.profile, pcm) {
        return Ok(None);
    }
    let spare = spare_profile(&found, pcm).to_string();
    apply_profile(&found, &spare)?;
    log::info!("🔒 Carte audio {card} libérée par PipeWire (profil « {} » → « {spare} »)", found.profile);
    let profile = previous.map_or(found.profile, |p| p.profile.clone());
    let restore = Restore { device: found.device, profile, applied: spare };
    remember(&restore);
    Ok(Some(restore))
}

/// Le profil qui garde le plus de choses au système sans ouvrir `pcm`, sinon « off ».
fn spare_profile(card: &Card, pcm: u32) -> &str {
    card.profiles
        .iter()
        .filter(|p| p.available && frees(&p.name, pcm))
        .max_by_key(|p| (has_output(&p.name), p.priority))
        .map_or(PROFILE_OFF, |p| p.name.as_str())
}

/// Le profil n'ouvre pas `pcm` en lecture. Sur une carte HDA, l'analogique est le
/// périphérique 0 et le HDMI 3 et plus ; une carte USB met tout sur le 0 et reste à « off ».
fn frees(profile: &str, pcm: u32) -> bool {
    let family = if pcm == 0 { "hdmi-" } else { "analog-" };
    profile != PROFILE_OFF
        && profile.split('+').all(|part| match part.split_once(':') {
            Some(("input", _)) => true,
            Some(("output", mapping)) => mapping.starts_with(family),
            _ => false,
        })
}

fn has_output(profile: &str) -> bool {
    profile.split('+').any(|part| part.starts_with("output:"))
}

/// Le profil d'origine revient après le délai de grâce, si rien n'a repris la carte.
pub fn release(card: u32) {
    let generation = {
        let mut holds = holds();
        let Some(hold) = holds.get_mut(&card) else { return };
        hold.count = hold.count.saturating_sub(1);
        if hold.count > 0 {
            return;
        }
        hold.generation = next_generation();
        hold.generation
    };

    std::thread::spawn(move || {
        std::thread::sleep(GRACE);
        let mut holds = holds();
        if holds.get(&card).is_none_or(|h| h.count > 0 || h.generation != generation) {
            return;
        }
        let Some(restore) = holds.remove(&card).and_then(|h| h.restore) else { return };
        restore_profile(&restore);
        drop(holds);
        reopen_silent_cards();
    });
}

/// Sans aucune carte prise, délai de grâce compris : lance `idle` sous le verrou et rend `true`.
pub(super) fn when_idle(idle: impl FnOnce()) -> bool {
    let holds = holds();
    if holds.is_empty() {
        idle();
    }
    holds.is_empty()
}

/// Une carte que nous jouons, dont l'utilisateur vient de choisir la sortie dans le système.
pub(super) fn claimed() -> Option<Claim> {
    let playing: Vec<(u32, u32, u64)> =
        holds().iter().filter(|(_, h)| h.count > 0).map(|(card, h)| (*card, h.pcm, h.generation)).collect();
    if playing.is_empty() {
        return None;
    }
    let cards = read_cards().ok()?;
    playing.into_iter().find_map(|(index, pcm, generation)| {
        let card = cards.iter().find(|(i, card)| *i == index && claims(card, pcm)).map(|(_, card)| card)?;
        Some(Claim { card: index, profile: card.profile.clone(), device: card.device.clone(), generation })
    })
}

/// Ce choix ouvre `pcm`, que nous tenons.
fn claims(card: &Card, pcm: u32) -> bool {
    card.saved && card.profile != PROFILE_OFF && !frees(&card.profile, pcm)
}

/// La prise est toujours celle de `claim`. Le profil n'avait pas changé quand nous l'avons
/// prise : la carte sera quand même à rouvrir.
pub(super) fn confirm_claim(claim: &Claim) -> bool {
    let mut holds = holds();
    let Some(hold) = holds.get_mut(&claim.card).filter(|h| h.count > 0 && h.generation == claim.generation) else {
        return false;
    };
    hold.restore.get_or_insert_with(|| Restore {
        device: claim.device.clone(),
        profile: claim.profile.clone(),
        applied: PROFILE_OFF.into(),
    });
    true
}

/// Carte hors service de notre fait : sa sortie a disparu de PipeWire.
pub fn is_held(card: u32) -> bool {
    holds().get(&card).is_some_and(|h| h.restore.is_some())
}

/// Rend la carte sans attendre la fin du délai de grâce ; `false` si elle est encore prise.
pub fn restore_now(card: u32) -> bool {
    let hold = {
        let mut holds = holds();
        match holds.get(&card) {
            Some(h) if h.count > 0 => return false,
            Some(_) => holds.remove(&card),
            None => return true,
        }
    };
    if let Some(restore) = hold.and_then(|h| h.restore) {
        restore_profile(&restore);
        std::thread::spawn(reopen_silent_cards);
    }
    true
}

/// Carte cédée au système, lecture arrêtée : elle lui revient dès qu'elle est lâchée, puis on
/// attend sa sortie, où la lecture reprend.
pub fn hand_over(card: u32) {
    let until = Instant::now() + CLOSING;
    while !restore_now(card) {
        if Instant::now() >= until {
            log::warn!("🔓 Carte {card} toujours prise : elle n'est pas rendue");
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let until = Instant::now() + SINK_BACK;
    while Instant::now() < until {
        if read_objects().is_ok_and(|objects| has_sink(&objects, card)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    log::warn!("🔓 La sortie de la carte {card} n'est pas revenue dans PipeWire");
}

fn has_sink(objects: &[Value], index: u32) -> bool {
    objects
        .iter()
        .filter_map(parse_card)
        .any(|(i, card)| i == index && has_output(&card.profile) && !lacks_sink(objects, i, &card))
}

/// À la fermeture de l'application, lecture arrêtée. PipeWire ne crée aucune sortie sur un
/// périphérique que nous tenons encore : on attend qu'il soit lâché (#123).
pub fn restore_all() {
    let until = Instant::now() + CLOSING;
    while holds().values().any(|h| h.count > 0 && h.restore.is_some()) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    let pending: Vec<Hold> = holds().drain().map(|(_, h)| h).collect();
    for restore in pending.into_iter().filter_map(|h| h.restore) {
        restore_profile(&restore);
    }
}

/// Au lancement : cartes laissées hors service par un plantage, ou restées sans sortie.
pub fn restore_pending() {
    restore_marked();
    std::thread::spawn(reopen_silent_cards);
}

/// Au lancement et après chaque restitution : profil avec sortie mais aucune sortie créée,
/// « Dummy Output » restait jusqu'au redémarrage de la session (#123).
fn reopen_silent_cards() {
    let silent = |objects: &[Value]| -> Vec<(u32, Card)> {
        objects.iter().filter_map(parse_card).filter(|(index, card)| lacks_sink(objects, *index, card)).collect()
    };
    let Ok(first) = read_objects().map(|o| silent(&o)) else { return };
    if first.is_empty() {
        return;
    }
    std::thread::sleep(SETTLE);
    let holds = holds();
    let Ok(second) = read_objects().map(|o| silent(&o)) else { return };
    for (index, card) in second {
        if !holds.contains_key(&index) && first.iter().any(|(i, _)| *i == index) {
            reopen(&card);
        }
    }
}

fn restore_marked() {
    let Some(path) = marker_path() else { return };
    let Ok(content) = std::fs::read_to_string(&path) else { return };
    for line in content.lines() {
        let mut fields = line.split('\t');
        if let (Some(device), Some(profile)) = (fields.next(), fields.next()) {
            // Témoin d'une version précédente : profil « off ».
            let applied = fields.next().unwrap_or(PROFILE_OFF).to_string();
            restore_profile(&Restore { device: device.to_string(), profile: profile.to_string(), applied });
        }
    }
    let _ = std::fs::remove_file(&path);
}

#[derive(Debug, PartialEq)]
enum Handback {
    /// Notre profil est toujours là : celui d'origine revient.
    Restore,
    /// Profil choisi ailleurs pendant la lecture, celui d'origine compris : PipeWire n'a pas pu
    /// ouvrir la carte que nous tenions, on la lui fait rouvrir (#123).
    Reopen,
    /// Éteinte par quelqu'un d'autre.
    Leave,
}

fn handback(current: &str, restore: &Restore) -> Handback {
    if current == restore.applied {
        Handback::Restore
    } else if current == PROFILE_OFF {
        Handback::Leave
    } else {
        Handback::Reopen
    }
}

fn restore_profile(restore: &Restore) {
    match read_cards() {
        Ok(cards) => {
            // Absente : carte débranchée.
            if let Some(card) = cards.into_iter().map(|c| c.1).find(|c| c.device == restore.device) {
                match handback(&card.profile, restore) {
                    Handback::Restore => match apply_profile(&card, &restore.profile) {
                        Ok(()) => log::info!(
                            "🔓 Carte audio rendue à PipeWire ({}, profil « {} »)",
                            restore.device,
                            restore.profile
                        ),
                        Err(e) => log::warn!("🔓 Profil de {} non rétabli : {e}", restore.device),
                    },
                    Handback::Reopen => reopen(&card),
                    Handback::Leave => {}
                }
            }
        }
        Err(e) => log::warn!("🔓 Profil de {} non rétabli : {e}", restore.device),
    }
    forget(&restore.device);
}

fn reopen(card: &Card) {
    let result = apply_profile(card, PROFILE_OFF).and_then(|()| apply_profile(card, &card.profile));
    match result {
        Ok(()) => log::info!("🔓 Carte {} rouverte par PipeWire (profil « {} »)", card.device, card.profile),
        Err(e) => log::warn!("🔓 Profil de {} non réappliqué : {e}", card.device),
    }
}

/// Le profil annonce une sortie, et PipeWire n'en a créé aucune pour cette carte.
fn lacks_sink(objects: &[Value], index: u32, card: &Card) -> bool {
    has_output(&card.profile)
        && !objects.iter().any(|o| {
            let props = &o["info"]["props"];
            let alsa = number(&props["api.alsa.pcm.card"]).or_else(|| number(&props["alsa.card"]));
            o["type"] == "PipeWire:Interface:Node"
                && props["media.class"] == "Audio/Sink"
                && (number(&props["device.id"]) == Some(card.id) || alsa == Some(index))
        })
}

fn read_cards() -> Result<Vec<(u32, Card)>, String> {
    Ok(read_objects()?.iter().filter_map(parse_card).collect())
}

fn read_objects() -> Result<Vec<Value>, String> {
    let output = command("pw-dump").output().map_err(|e| format!("pw-dump: {e}"))?;
    if !output.status.success() {
        return Err(format!("pw-dump: {}", output.status));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("unreadable pw-dump: {e}"))
}

fn parse_card(object: &Value) -> Option<(u32, Card)> {
    if object["type"] != "PipeWire:Interface:Device" {
        return None;
    }
    let info = &object["info"];
    let index = number(&info["props"]["api.alsa.card"])?;
    let profiles = info["params"]["EnumProfile"]
        .as_array()?
        .iter()
        .filter_map(|p| {
            Some(Profile {
                index: p["index"].as_u64()? as u32,
                name: p["name"].as_str()?.to_string(),
                priority: p["priority"].as_u64().unwrap_or(0),
                available: p["available"].as_str() != Some("no"),
            })
        })
        .collect();
    let current = info["params"]["Profile"].get(0)?;
    Some((
        index,
        Card {
            id: object["id"].as_u64()? as u32,
            device: info["props"]["device.name"].as_str()?.to_string(),
            profile: current["name"].as_str()?.to_string(),
            saved: current["save"].as_bool().unwrap_or(false),
            profiles,
        },
    ))
}

/// Certaines versions de PipeWire écrivent les index ALSA en texte.
fn number(value: &Value) -> Option<u32> {
    value.as_u64().map(|n| n as u32).or_else(|| value.as_str()?.parse().ok())
}

/// Carte et périphérique ALSA de la sortie PipeWire qui porte ce nom. Le nom vient
/// souvent de la base USB (« Fiio E10 ») et pas de la carte (« DigiHug USB Audio »).
pub fn alsa_pcm_for(name: &str) -> Option<(u32, u32)> {
    let output = command("pw-dump").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let objects: Vec<Value> = serde_json::from_slice(&output.stdout).ok()?;
    objects.iter().find_map(|o| parse_alsa_sink(o, name))
}

fn parse_alsa_sink(object: &Value, name: &str) -> Option<(u32, u32)> {
    if object["type"] != "PipeWire:Interface:Node" {
        return None;
    }
    let props = &object["info"]["props"];
    if props["media.class"] != "Audio/Sink" {
        return None;
    }
    // Le nom affiché peut porter le fabricant : « Nom (Fabricant) ».
    let desc = props["node.description"].as_str()?;
    if name != desc && !name.starts_with(&format!("{desc} (")) {
        return None;
    }
    let card = number(&props["api.alsa.pcm.card"]).or_else(|| number(&props["alsa.card"]))?;
    let device = number(&props["api.alsa.pcm.device"]).or_else(|| number(&props["alsa.device"])).unwrap_or(0);
    Some((card, device))
}

/// `save: false` : WirePlumber ne garde pas ce profil d'une session à l'autre.
fn apply_profile(card: &Card, profile: &str) -> Result<(), String> {
    let index = card
        .profiles
        .iter()
        .find(|p| p.name == profile)
        .map(|p| p.index)
        .ok_or_else(|| format!("profile \"{profile}\" unknown to {}", card.device))?;
    let output = command("pw-cli")
        .args([
            "set-param",
            &card.id.to_string(),
            "Profile",
            &format!("{{ \"index\": {index}, \"save\": false }}"),
        ])
        .output()
        .map_err(|e| format!("pw-cli: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!("pw-cli: {}", String::from_utf8_lossy(&output.stderr).trim()))
    }
}

fn marker_path() -> Option<PathBuf> {
    Some(crate::app::platform::paths::data_root()?.join("com.larevuegeek.rustmusic").join("profils_pipewire_a_retablir"))
}

fn marker_lines() -> Vec<String> {
    marker_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|c| c.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

fn write_marker(lines: &[String]) {
    let Some(path) = marker_path() else { return };
    if lines.is_empty() {
        let _ = std::fs::remove_file(&path);
    } else if let Err(e) = std::fs::write(&path, lines.join("\n") + "\n") {
        log::warn!("Témoin de profil PipeWire non écrit ({}) : {e}", path.display());
    }
}

fn remember(restore: &Restore) {
    let mut lines = marker_lines();
    lines.retain(|l| l.split('\t').next() != Some(restore.device.as_str()));
    lines.push(format!("{}\t{}\t{}", restore.device, restore.profile, restore.applied));
    write_marker(&lines);
}

fn forget(device: &str) {
    let mut lines = marker_lines();
    lines.retain(|l| l.split('\t').next() != Some(device));
    write_marker(&lines);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_card_from_pw_dump() {
        let object: Value = serde_json::from_str(
            r#"{ "id": 79, "type": "PipeWire:Interface:Device", "info": {
                "props": { "api.alsa.card": 3, "device.name": "alsa_card.usb-Fosi_Audio_Fosi_Audio_K7-00" },
                "params": {
                    "EnumProfile": [ { "index": 0, "name": "off" }, { "index": 1, "name": "output:analog-stereo" } ],
                    "Profile": [ { "index": 1, "name": "output:analog-stereo", "save": false } ] } } }"#,
        )
        .unwrap();
        let (index, card) = parse_card(&object).expect("carte");
        assert_eq!((index, card.id, card.profile.as_str()), (3, 79, "output:analog-stereo"));
        assert_eq!(card.device, "alsa_card.usb-Fosi_Audio_Fosi_Audio_K7-00");
        let names: Vec<(u32, &str)> = card.profiles.iter().map(|p| (p.index, p.name.as_str())).collect();
        assert_eq!(names, vec![(0, "off"), (1, "output:analog-stereo")]);
    }

    #[test]
    fn finds_alsa_pcm_behind_a_usb_database_name() {
        let node: Value = serde_json::from_str(
            r#"{ "id": 61, "type": "PipeWire:Interface:Node", "info": { "props": {
                "media.class": "Audio/Sink", "node.description": "Fiio E10 Stéréo analogique",
                "api.alsa.pcm.card": "2", "api.alsa.pcm.device": "0" } } }"#,
        )
        .unwrap();
        assert_eq!(parse_alsa_sink(&node, "Fiio E10 Stéréo analogique"), Some((2, 0)));
        assert_eq!(parse_alsa_sink(&node, "Fiio E10 Stéréo analogique (FiiO)"), Some((2, 0)));
        assert_eq!(parse_alsa_sink(&node, "Fiio E10"), None);

        // HDMI d'un contrôleur Intel : même carte, périphérique 3.
        let hdmi: Value = serde_json::from_str(
            r#"{ "id": 70, "type": "PipeWire:Interface:Node", "info": { "props": {
                "media.class": "Audio/Sink", "node.description": "HDMI 1", "alsa.card": 0, "alsa.device": 3 } } }"#,
        )
        .unwrap();
        assert_eq!(parse_alsa_sink(&hdmi, "HDMI 1"), Some((0, 3)));
    }

    #[test]
    fn ignores_other_objects() {
        let node: Value = serde_json::from_str(r#"{ "id": 50, "type": "PipeWire:Interface:Node", "info": {} }"#).unwrap();
        assert!(parse_card(&node).is_none());
        // Certaines versions de PipeWire écrivent l'index ALSA en texte.
        let text: Value = serde_json::from_str(
            r#"{ "id": 7, "type": "PipeWire:Interface:Device", "info": {
                "props": { "api.alsa.card": "0", "device.name": "alsa_card.pci" },
                "params": { "EnumProfile": [], "Profile": [ { "index": 0, "name": "off" } ] } } }"#,
        )
        .unwrap();
        assert_eq!(parse_card(&text).map(|c| c.0), Some(0));
    }

    fn card(profiles: &[(&str, u64, bool)]) -> Card {
        Card {
            id: 1,
            device: "alsa_card.pci".into(),
            profile: profiles[0].0.into(),
            saved: false,
            profiles: profiles
                .iter()
                .enumerate()
                .map(|(i, &(name, priority, available))| Profile { index: i as u32, name: name.into(), priority, available })
                .collect(),
        }
    }

    /// Portable Intel (#123) : HDMI joué en exclusif, haut-parleurs et casque restent au système.
    #[test]
    fn hda_card_keeps_other_outputs() {
        let laptop = card(&[
            ("output:hdmi-stereo", 5900, true),
            ("off", 0, true),
            ("output:analog-stereo", 6500, true),
            ("output:analog-stereo+input:analog-stereo", 6565, true),
            ("output:hdmi-stereo+input:analog-stereo", 5965, true),
            ("output:analog-surround-51", 1300, false),
            ("input:analog-stereo", 65, true),
            ("pro-audio", 1, true),
        ]);
        assert_eq!(spare_profile(&laptop, 3), "output:analog-stereo+input:analog-stereo");
        // Haut-parleurs joués : l'écran HDMI reste au système.
        assert_eq!(spare_profile(&laptop, 0), "output:hdmi-stereo+input:analog-stereo");
    }

    /// DAC USB : analogique et S/PDIF passent par le même périphérique 0.
    #[test]
    fn usb_card_goes_off() {
        let dac = card(&[
            ("output:analog-stereo", 6500, true),
            ("off", 0, true),
            ("output:iec958-stereo", 5500, true),
            ("pro-audio", 1, true),
        ]);
        assert_eq!(spare_profile(&dac, 0), PROFILE_OFF);
    }

    #[test]
    fn current_profile_left_alone_when_it_frees_the_device() {
        assert!(frees("output:analog-stereo+input:analog-stereo", 3));
        assert!(!frees("output:hdmi-stereo", 3));
        assert!(!frees("output:hdmi-stereo+input:analog-stereo", 3));
        assert!(!frees("output:iec958-stereo", 0));
        assert!(!frees("pro-audio", 3));
        assert!(!frees("off", 3));
    }

    /// Profil d'origine rechoisi dans GNOME pendant la lecture : la carte restait muette (#123).
    #[test]
    fn card_changed_during_playback_is_reopened() {
        let restore = Restore {
            device: "alsa_card.pci".into(),
            profile: "output:hdmi-stereo".into(),
            applied: "output:analog-stereo".into(),
        };
        assert_eq!(handback("output:analog-stereo", &restore), Handback::Restore);
        assert_eq!(handback("output:hdmi-stereo", &restore), Handback::Reopen);
        assert_eq!(handback("output:hdmi-stereo+input:analog-stereo", &restore), Handback::Reopen);
        assert_eq!(handback(PROFILE_OFF, &restore), Handback::Leave);

        let usb = Restore { applied: PROFILE_OFF.into(), ..restore };
        assert_eq!(handback(PROFILE_OFF, &usb), Handback::Restore);
    }

    /// Sortie tenue choisie dans GNOME pendant la lecture : elle est cédée (#123).
    #[test]
    fn only_a_user_choice_of_our_output_claims_the_card() {
        let chosen = |profile: &str, saved: bool| Card { saved, ..card(&[(profile, 0, true)]) };
        assert!(claims(&chosen("output:hdmi-stereo+input:analog-stereo", true), 3));
        assert!(claims(&chosen("pro-audio", true), 3));
        assert!(claims(&chosen("output:analog-stereo", true), 0));
        // Choisi par WirePlumber (écran rebranché, sortie de veille) : la lecture continue.
        assert!(!claims(&chosen("output:hdmi-stereo+input:analog-stereo", false), 3));
        // Haut-parleurs choisis pendant une lecture sur le HDMI : rien à céder.
        assert!(!claims(&chosen("output:analog-stereo+input:analog-stereo", true), 3));
        assert!(!claims(&chosen(PROFILE_OFF, true), 3));
    }

    #[test]
    fn reads_whether_the_user_chose_the_profile() {
        let saved = |current: &str| {
            let object: Value = serde_json::from_str(&format!(
                r#"{{ "id": 7, "type": "PipeWire:Interface:Device", "info": {{
                    "props": {{ "api.alsa.card": 0, "device.name": "alsa_card.pci" }},
                    "params": {{ "EnumProfile": [], "Profile": [ {current} ] }} }} }}"#
            ))
            .unwrap();
            parse_card(&object).unwrap().1.saved
        };
        assert!(saved(r#"{ "index": 1, "name": "output:hdmi-stereo", "save": true }"#));
        assert!(!saved(r#"{ "index": 1, "name": "output:hdmi-stereo", "save": false }"#));
        assert!(!saved(r#"{ "index": 1, "name": "output:hdmi-stereo" }"#));
    }

    #[test]
    fn finds_cards_left_without_a_sink() {
        let laptop = card(&[("output:hdmi-stereo", 5900, true), ("off", 0, true)]);
        let node = |props: &str| -> Vec<Value> {
            vec![serde_json::from_str(&format!(r#"{{ "id": 40, "type": "PipeWire:Interface:Node", "info": {{ "props": {props} }} }}"#)).unwrap()]
        };
        let dummy = node(r#"{ "media.class": "Audio/Sink", "node.name": "auto_null" }"#);
        assert!(lacks_sink(&dummy, 0, &laptop));
        assert!(!lacks_sink(&node(r#"{ "media.class": "Audio/Sink", "device.id": 1 }"#), 0, &laptop));
        assert!(!lacks_sink(&node(r#"{ "media.class": "Audio/Sink", "alsa.card": "0" }"#), 0, &laptop));
        // Le micro de la même carte ne compte pas.
        assert!(lacks_sink(&node(r#"{ "media.class": "Audio/Source", "device.id": 1 }"#), 0, &laptop));

        let off = card(&[("off", 0, true)]);
        let mic = card(&[("input:analog-stereo", 65, true)]);
        assert!(!lacks_sink(&dummy, 0, &off));
        assert!(!lacks_sink(&dummy, 0, &mic));
    }
}
