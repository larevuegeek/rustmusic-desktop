use karbon_audio::output::airplay::Airplay2Device;

use super::*;
use crate::core::network_player::airplay::{fake_receiver, keys};

/// Réglage annoncé : un code s'affichera.
const CODE: u64 = 1 << 3;

fn endpoint(id: &str, flags: u64, airplay1: bool) -> AirplayEndpoint {
    let mut device = Airplay2Device::at("Bureau", std::net::Ipv4Addr::LOCALHOST, 7000);
    device.flags = flags;
    fake_receiver::endpoint(id, device, airplay1)
}

#[test]
fn a_device_with_a_code_is_paired_before_it_is_used() {
    let _alone = fake_receiver::alone();
    let (both, only) = ("airplay:E1@Bureau", "airplay:E2@Bureau");
    pretend_found(vec![endpoint(both, CODE, true), endpoint(only, CODE, false), endpoint("airplay:E3@Bureau", 0, true)]);

    assert_eq!(network_player_code_needed(both).map(|needed| needed.airplay1), Some(true));
    assert_eq!(network_player_code_needed(only).map(|needed| needed.airplay1), Some(false));
    assert_eq!(network_player_code_needed("airplay:E3@Bureau"), None);
    assert!(network_player_can_change(both), "à associer : il se choisit même s'il est déjà la sortie");

    // Associé, il part en AirPlay 2 avec ses clés ; « Utiliser AirPlay 1 » les laisse de côté.
    keys::put(both, fake_receiver::credentials());
    assert_eq!(network_player_code_needed(both), None);
    let device = find(both).unwrap();
    let Some(AirplayChoice::Both(sent, options)) = device.airplay_choice() else { panic!("AirPlay 2 attendu") };
    assert!(sent.airplay2.is_some() && options.airplay2 && options.credentials.is_some());
    assert_eq!(options.sender_name, "RustMusic");
    let first = device.airplay1_only().unwrap();
    assert!(first.airplay2().is_none() && first.id() == both);
    assert!(find(only).unwrap().airplay1_only().is_none());

    // Réglage éteint : ces appareils ne sont plus permis.
    AIRPLAY2_ENABLED.store(false, Ordering::Relaxed);
    assert!(!find(both).unwrap().allowed());
    keys::clear();
    pretend_found(Vec::new());
}

#[test]
fn airplay_1_goes_to_the_engine_as_before() {
    let device = AirplayDevice {
        id: "airplay:0011223344@Salon".into(),
        name: "Salon".into(),
        model: "TX-RZ900".into(),
        ip: std::net::Ipv4Addr::new(192, 168, 1, 30),
        port: 7000,
        encryption: airplay_device::Encryption::Rsa,
        shows: airplay_device::Shows::default(),
    };
    assert_eq!(Device::Airplay(device.clone()).airplay_choice(), Some(AirplayChoice::First(to_karbon(&device))));
    assert!(!Device::Airplay(device.clone()).needs_code() && Device::Airplay(device).airplay1_only().is_none());
}
