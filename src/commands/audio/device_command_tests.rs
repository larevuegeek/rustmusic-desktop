use super::*;

fn output(id: &str, name: &str) -> SystemOutput {
    SystemOutput { id: id.into(), name: name.into(), is_default: false, manufacturer: None, adapter: None, bus: None, max_channels: Some(2), direct_id: None }
}

#[test]
fn a_probed_dac_shows_its_exclusive_formats() {
    let dac = SystemOutput { bus: Some(DeviceBus::Usb), adapter: Some("Fosi Audio K7".into()), ..output("{x}", "Haut-parleurs (3- Fosi Audio K7)") };
    let caps = OutputCapabilities {
        exclusive_rates: vec![44_100, 96_000, 192_000],
        exclusive_bits: vec![16, 24, 32],
        dop_rates: vec![2_822_400, 5_644_800],
        mix_rate: Some(48_000),
        mix_bits: Some(32),
        ..OutputCapabilities::default()
    };
    let info = describe(&dac, &caps);
    assert_eq!(info.display_name, "Haut-parleurs (3- Fosi Audio K7)", "adaptateur déjà dans le nom");
    assert_eq!(info.sample_rates, vec![44_100, 96_000, 192_000]);
    assert_eq!(info.sample_formats, vec!["16-bit int", "24-bit int", "32-bit int"]);
    assert!(info.is_hires);
    assert_eq!(info.bus, Some(DeviceBus::Usb));
    assert_eq!(info.dop_rates.len(), 2);
}

#[test]
fn a_busy_output_falls_back_to_its_mixer() {
    let speakers = SystemOutput { manufacturer: Some("Apple Inc.".into()), ..output("coreaudio:72", "MacBook Pro Speakers") };
    let caps = OutputCapabilities { mix_rate: Some(48_000), mix_bits: Some(32), mix_channels: Some(2), ..OutputCapabilities::default() };
    let info = describe(&speakers, &caps);
    assert_eq!(info.display_name, "MacBook Pro Speakers");
    assert_eq!(info.sample_rates, vec![48_000]);
    assert_eq!(info.sample_formats, vec!["32-bit float"]);
    assert!(!info.is_hires);
}

#[test]
fn only_outputs_with_the_same_name_show_their_maker() {
    let made = |id: &str, name: &str, maker: &str| SystemOutput { manufacturer: Some(maker.into()), ..output(id, name) };
    let list = vec![made("a", "Haut-parleurs", "Apple Inc."), made("b", "USB DAC", "Fosi"), made("c", "USB DAC", "Topping")];
    let names: Vec<String> = list.iter().map(|o| display_name(&list, o)).collect();
    assert_eq!(names, vec!["Haut-parleurs", "USB DAC (Fosi)", "USB DAC (Topping)"]);
}

#[test]
fn the_driver_buffer_range_is_kept() {
    let caps = OutputCapabilities { buffer_frames: Some((15, 4096)), ..OutputCapabilities::default() };
    let info = describe(&output("x", "DAC"), &caps);
    assert_eq!((info.min_buffer_frames, info.max_buffer_frames), (Some(15), Some(4096)));
}

#[test]
fn linux_hides_the_cards_behind_the_sound_server() {
    let list = vec![output("sink:usb", "Fosi Audio K7 Analog Stereo"), output("hw:2,0", "Fosi Audio K7, USB Audio")];
    let ids: Vec<String> = shown(list).into_iter().map(|o| o.id).collect();
    assert_eq!(ids, vec!["sink:usb"]);
    // Sans serveur son : les cartes et « default ».
    let alsa = vec![output("default", "Default"), output("hw:2,0", "Fosi Audio K7, USB Audio")];
    assert_eq!(shown(alsa).len(), 2);
}
