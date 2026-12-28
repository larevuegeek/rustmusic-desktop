use super::*;

fn device(name: &str) -> AudioDeviceInfo {
    AudioDeviceInfo {
        name: name.into(),
        display_name: name.into(),
        manufacturer: None,
        driver: None,
        is_default: false,
        sample_rates: vec![48_000],
        sample_formats: vec!["32-bit float".into()],
        max_channels: 2,
        min_buffer_frames: None,
        max_buffer_frames: None,
        is_hires: false,
        probe_id: None,
        bus: None,
        dop_rates: Vec::new(),
        is_selected: false,
    }
}

#[test]
fn pipewire_outputs_show_the_output_and_the_card_below() {
    let card = "Core Ultra 200V Series Processors HD Audio Controller";
    let all: Vec<_> = ["Speaker + Headphones", "HDMI / DisplayPort 1 Output", "HDMI / DisplayPort 2 Output"]
        .iter()
        .map(|o| device(&format!("{card} {o}")))
        .collect();
    let speaker = describe_output(&all[0], &all);
    assert_eq!(speaker.label, "Speaker + Headphones");
    assert_eq!(speaker.detail, card);
    let hdmi = describe_output(&all[2], &all);
    assert_eq!(hdmi.label, "HDMI / DisplayPort 2 Output");
    assert_eq!(hdmi.detail, card);
    assert_eq!(hdmi.icon, "material-symbols:tv-outline-rounded");
}

#[test]
fn windows_names_keep_their_split() {
    let all = vec![device("Haut-parleurs (3- Fosi Audio K7)"), device("Haut-parleurs (Realtek(R) Audio)")];
    let k7 = describe_output(&all[0], &all);
    assert_eq!(k7.label, "Fosi Audio K7");
    assert_eq!(k7.detail, "Haut-parleurs");
}

#[test]
fn a_lone_output_keeps_its_whole_name() {
    let all = vec![device("Fosi Audio K7 Analog Stereo"), device("Built-in Audio Analog Stereo")];
    assert_eq!(describe_output(&all[0], &all).label, "Fosi Audio K7 Analog Stereo");
}

#[test]
fn the_airplay_generation_in_use_is_shown() {
    let device = |id: &str| DeviceView {
        id: id.into(),
        name: id.into(),
        manufacturer: String::new(),
        model: "AppleTV14,1".into(),
        icon_url: None,
        ip: "192.0.2.1".into(),
        kind: "airplay",
    };
    let mut data = Data::default();
    data.network.devices = vec![device("a"), device("b")];
    data.network.selected = Some(device("b"));
    let details = |data: &Data| network_outputs(data).0.into_iter().map(|o| o.detail).collect::<Vec<_>>();
    data.player.pipeline = Some(serde_json::json!({ "api": "AirPlay" }));
    assert_eq!(details(&data), ["AirPlay · AppleTV14,1", "AirPlay · AppleTV14,1"]);
    data.player.pipeline = Some(serde_json::json!({ "api": "AirPlay 2" }));
    assert_eq!(details(&data), ["AirPlay · AppleTV14,1", "AirPlay 2 · AppleTV14,1"]);
}
