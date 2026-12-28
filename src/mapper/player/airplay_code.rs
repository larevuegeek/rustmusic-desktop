use karbon_ui::intl::t;

use crate::commands::network::network_player_command::CodeNeeded;
use crate::core::network_player::airplay::pairing::PairingTicket;
use crate::models::layout::{Popin, PopinBody};
use crate::models::player::{AirplayCode, AirplayCodeStep};

impl Popin {
    pub fn airplay_code(&self) -> Option<&AirplayCode> {
        match &self.body {
            PopinBody::AirplayCode(f) => Some(f),
            _ => None,
        }
    }
}

impl AirplayCode {
    pub fn new(device: CodeNeeded) -> Self {
        Self {
            id: device.id,
            name: device.name,
            airplay1: device.airplay1,
            code: String::new(),
            step: AirplayCodeStep::Asking,
            error: None,
            ticket: PairingTicket::take().into(),
        }
    }

    pub fn asking(&self) -> bool {
        self.step == AirplayCodeStep::Asking
    }

    pub fn ready(&self) -> bool {
        self.step == AirplayCodeStep::Ready
    }

    pub fn checking(&self) -> bool {
        self.step == AirplayCodeStep::Checking
    }

    pub fn failed(&self) -> bool {
        self.step == AirplayCodeStep::Failed
    }

    pub fn can_submit(&self) -> bool {
        self.ready() && !self.code.trim().is_empty()
    }

    /// Ce qui se passe, et ce qu'il faut faire.
    pub fn title(&self) -> String {
        match self.step {
            AirplayCodeStep::Asking => t("network_player.code_asking"),
            AirplayCodeStep::Ready => t("network_player.code_shown"),
            AirplayCodeStep::Checking => t("network_player.code_checking"),
            AirplayCodeStep::Failed => t("network_player.code_none"),
        }
        .replace("{name}", &self.name)
    }

    /// Un champ neuf par code : il prend le clavier en arrivant.
    pub fn field_id(&self) -> String {
        format!("airplay-code-{}", self.ticket.number())
    }
}
