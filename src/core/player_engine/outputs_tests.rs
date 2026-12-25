use super::*;

fn output(id: &str, name: &str) -> SystemOutput {
    SystemOutput { id: id.into(), name: name.into(), is_default: false, manufacturer: None, adapter: None, bus: None, max_channels: Some(2), direct_id: None }
}

fn windows() -> Vec<SystemOutput> {
    vec![
        output("{0.0.0.00000000}.{aaa}", "Haut-parleurs (Realtek(R) Audio)"),
        SystemOutput { is_default: true, ..output("{0.0.0.00000000}.{bbb}", "Haut-parleurs (3- Fosi Audio K7)") },
        output("{0.0.0.00000000}.{ccc}", "LG ULTRAFINE (NVIDIA High Definition Audio)"),
    ]
}

fn linux() -> Vec<SystemOutput> {
    vec![
        SystemOutput { direct_id: Some("hw:2,0".into()), ..output("sink:alsa_output.usb-Fosi_Audio_K7-00.analog-stereo", "Fosi Audio K7 Analog Stereo") },
        output("sink:alsa_output.pci-0000_00_1f.3.analog-stereo", "Built-in Audio Analog Stereo"),
        output("hw:2,0", "Fosi Audio K7, USB Audio"),
        output("hw:0,0", "HDA Intel PCH, ALC269VC Analog"),
    ]
}

fn found<'a>(outputs: &'a [SystemOutput], saved: &str) -> Option<&'a str> {
    find_saved(outputs, saved).map(|o| o.id.as_str())
}

#[test]
fn a_windows_name_saved_by_cpal_is_found() {
    let outputs = windows();
    assert_eq!(found(&outputs, "Haut-parleurs (3- Fosi Audio K7)"), Some("{0.0.0.00000000}.{bbb}"));
    // Casse différente, identifiant karbon-audio.
    assert_eq!(found(&outputs, "haut-parleurs (realtek(r) audio)"), Some("{0.0.0.00000000}.{aaa}"));
    assert_eq!(found(&outputs, "{0.0.0.00000000}.{ccc}"), Some("{0.0.0.00000000}.{ccc}"));
}

#[test]
fn a_name_with_its_maker_is_found() {
    // « Nom (Fabricant) » enregistré par la 0.5 quand CPAL donnait un fabricant.
    let outputs = vec![output("coreaudio:72", "MacBook Pro Speakers"), output("coreaudio:91", "K7")];
    assert_eq!(found(&outputs, "MacBook Pro Speakers (Apple Inc.)"), Some("coreaudio:72"));
    assert_eq!(found(&outputs, "K7 (Fosi Audio)"), Some("coreaudio:91"));
}

#[test]
fn an_unplugged_output_is_not_replaced_by_another() {
    let outputs = windows();
    assert_eq!(found(&outputs, "Casque (AirPods Pro)"), None);
    // Morceau de nom ambigu : aucune sortie plutôt qu'une au hasard.
    assert_eq!(found(&outputs, "Haut-parleurs"), None);
}

#[test]
fn linux_prefers_the_sound_server_output_to_its_card() {
    let outputs = linux();
    assert_eq!(found(&outputs, "Fosi Audio K7 Analog Stereo"), Some("sink:alsa_output.usb-Fosi_Audio_K7-00.analog-stereo"));
    // « Fosi Audio K7 » est dans le sink et dans la carte : le sink l'emporte.
    assert_eq!(found(&outputs, "Fosi Audio K7"), Some("sink:alsa_output.usb-Fosi_Audio_K7-00.analog-stereo"));
    assert_eq!(found(&outputs, "hw:0,0"), Some("hw:0,0"));
}

#[test]
fn the_dummy_output_is_recognised() {
    assert!(is_dummy(&output("sink:auto_null", "Sortie factice")));
    assert!(linux().iter().all(|o| !is_dummy(o)));
    assert!(is_dummy_name("Dummy Output"));
}

#[test]
fn an_old_alsa_name_finds_its_card_output() {
    let outputs: Vec<SystemOutput> = linux().into_iter().filter(|o| !o.is_card()).collect();
    assert_eq!(found(&outputs, "Fosi Audio K7, USB Audio"), Some("sink:alsa_output.usb-Fosi_Audio_K7-00.analog-stereo"));
    assert_eq!(legacy_alsa_card("Fosi Audio K7 Stéréo analogique"), None);
}

#[test]
fn the_label_is_the_output_found_or_the_default() {
    let outputs = windows();
    assert_eq!(label(&outputs, Some("haut-parleurs (realtek(r) audio)")), "Haut-parleurs (Realtek(R) Audio)");
    assert_eq!(label(&outputs, Some("Casque (AirPods Pro)")), "Haut-parleurs (3- Fosi Audio K7)");
    assert_eq!(label(&outputs, None), "Haut-parleurs (3- Fosi Audio K7)");
}
