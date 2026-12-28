use std::time::Duration;

use karbon_ui::platform::headless::HeadlessApp;
use karbon_ui::ui::runtime::Key;

use super::*;
use crate::app::platform::app_state::AppState;
use crate::commands::network::network_player_command::{pretend_found, DeviceView};
use crate::controller::shared::section_windows::tests::open;
use crate::core::network_player::airplay::{fake_receiver, keys};
use crate::models::albums::ViewMode;
use crate::repository::settings::settings_repository::SettingsRepository;
use crate::models::app::{Menu, Route};

const CODE: u64 = 1 << 3;
const ID: &str = "airplay:F1@Bureau";

/// Laisse les réponses arriver, jusqu'à `done`.
fn wait(app: &mut HeadlessApp<MusicApp>, done: impl Fn(&MusicApp) -> bool) {
    for _ in 0..600 {
        app.run_tasks().unwrap();
        app.advance(Duration::from_millis(20)).unwrap();
        if done(app.app()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("rien n'est arrivé : {:?}", app.app().views.popin.as_ref().map(|p| &p.body));
}

fn form(m: &MusicApp) -> Option<&AirplayCode> {
    m.views.popin.as_ref().and_then(Popin::airplay_code)
}

/// L'application, un appareil trouvé par la recherche, sur la pile qu'il faut à une vue.
fn run(test: impl FnOnce(HeadlessApp<MusicApp>) + Send + 'static) {
    let body = move || {
        let _alone = fake_receiver::alone();
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let _guard = runtime.enter();
        let state = runtime.block_on(async {
            let state = AppState::new("sqlite::memory:").await.unwrap();
            for key in ["airplay", "airplay2"] {
                SettingsRepository::set(&state.pool, key, "true").await.unwrap();
            }
            state
        });
        let app = open(ViewMode::Grid, Route::Home, |m: &mut MusicApp| {
            m.backend.app.manage(state);
            m.data.network.searched = true;
            m.data.network.devices = vec![DeviceView {
                id: ID.into(),
                name: "Bureau".into(),
                manufacturer: String::new(),
                model: "AppleTV14,1".into(),
                icon_url: None,
                ip: "127.0.0.1".into(),
                kind: "airplay",
            }];
        });
        test(app);
        pretend_found(Vec::new());
        keys::clear();
    };
    std::thread::Builder::new().stack_size(64 << 20).spawn(body).unwrap().join().unwrap();
}

#[test]
fn a_wrong_code_asks_for_another_and_closing_gives_the_pairing_up() {
    let receiver = fake_receiver::FakeReceiver::start();
    let device = fake_receiver::endpoint(ID, receiver.device(CODE), true);
    run(move |mut app| {
        pretend_found(vec![device]);
        app.send(Msg::ChooseNetworkPlayer(0)).unwrap();
        assert!(form(app.app()).unwrap().asking(), "la fenêtre s'ouvre avant toute lecture");
        assert!(app.app().data.network.selected.is_none(), "la sortie ne change pas encore");
        wait(&mut app, |m| form(m).unwrap().ready());

        let field = form(app.app()).unwrap().field_id();
        assert_eq!(app.focused(), Some(field.as_str().into()), "le champ attend le code");
        app.type_text("12 34").unwrap();
        assert_eq!(form(app.app()).unwrap().code, "1234");
        app.press(Key::Enter).unwrap();
        wait(&mut app, |m| form(m).unwrap().ready() && form(m).unwrap().error.is_some());
        let again = form(app.app()).unwrap();
        assert_eq!(again.error, Some(AppError::from(ErrorCode::AirplayWrongCode).full()));
        assert!(again.code.is_empty() && again.field_id() != field);
        assert_eq!(receiver.count("/pair-pin-start"), 2, "un code neuf est demandé");
        assert_eq!(app.focused(), Some(again.field_id().as_str().into()));

        app.press(Key::Escape).unwrap();
        assert!(app.app().views.popin.is_none() && app.app().data.network.selected.is_none());
        assert_eq!(keys::count(), 0);
    });
}

#[test]
fn a_device_that_does_not_answer_offers_another_try() {
    // Un port sans personne.
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut device = karbon_audio::output::airplay::Airplay2Device::at("Bureau", std::net::Ipv4Addr::LOCALHOST, port);
    device.flags = CODE;
    let device = fake_receiver::endpoint(ID, device, false);
    run(move |mut app| {
        pretend_found(vec![device]);
        app.send(Msg::ChooseNetworkPlayer(0)).unwrap();
        wait(&mut app, |m| form(m).unwrap().failed());
        assert_eq!(form(app.app()).unwrap().error, Some(AppError::from(ErrorCode::AirplayUnreachable).full()));
        app.send(Msg::AirplayCode(AirplayCodeMsg::UseAirplay1)).unwrap();
        assert!(form(app.app()).is_some(), "il ne connaît pas AirPlay 1");
        app.send(Msg::AirplayCode(AirplayCodeMsg::Retry)).unwrap();
        assert!(form(app.app()).unwrap().asking());
    });
}

/// Le menu « Réseau » bâtit ses quatre lignes ; AirPlay 2 attend AirPlay.
#[test]
fn airplay_2_waits_for_airplay_in_the_network_menu() {
    run(|mut app| {
        wait(&mut app, |m| m.data.airplay2());
        app.send(Msg::Menu(Menu::Network)).unwrap();
        assert!(app.contains_text(&t("network_player.menu_airplay2")));
        app.send(Msg::ToggleNetwork(1)).unwrap();
        assert!(!app.app().data.airplay2() && app.app().data.flag("airplay2"), "éteint avec AirPlay, le réglage reste");
        app.send(Msg::ToggleNetwork(2)).unwrap();
        assert!(app.app().data.flag("airplay2"), "sans effet, AirPlay est éteint");
    });
}

#[test]
fn the_code_is_never_written() {
    let _alone = fake_receiver::alone();
    let mut form = AirplayCode::new(CodeNeeded { id: ID.into(), name: "Bureau".into(), airplay1: false });
    form.code = "4821".into();
    let written = format!("{:?} {:?}", Msg::AirplayCode(AirplayCodeMsg::Code("4821".into())), PopinBody::AirplayCode(Box::new(form)));
    assert!(!written.contains("4821"), "{written}");
}
