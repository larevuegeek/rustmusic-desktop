//! Fenêtre du code AirPlay 2 : l'appareil l'affiche, il est saisi une fois, les clés sont gardées.

use karbon_ui::intl::t;
use karbon_ui::ui::runtime::Key;

use crate::app::music_app::MusicApp;
use crate::commands::network::airplay_pairing_command as pairing;
use crate::commands::network::network_player_command::CodeNeeded;
use crate::core::network_player::airplay::pairing::PairingTicket;
use crate::helper::error::app_error::{AppError, ErrorCode};
use crate::models::app::Msg;
use crate::models::layout::{Popin, PopinBody, ToastKind};
use crate::models::player::{AirplayCode, AirplayCodeMsg, AirplayCodeStep};

/// Assez pour les codes à 4 chiffres et les plus longs, tirets compris.
const CODE_MAX: usize = 12;

impl MusicApp {
    /// La fenêtre, et la demande d'un code à l'appareil. La sortie en cours continue.
    pub(crate) fn airplay_code_open(&mut self, device: CodeNeeded) {
        let form = AirplayCode::new(device);
        let popin = Popin::new(t("network_player.code_title"), PopinBody::AirplayCode(Box::new(form)));
        self.open_popin(Popin { icon: Some("material-symbols-light:airplay-rounded"), ..popin });
        self.airplay_code_ask();
    }

    /// La fenêtre ouverte, si `ticket` est encore le sien.
    fn airplay_code_form(&mut self, ticket: u64) -> Option<&mut AirplayCode> {
        self.airplay_code().filter(|f| f.ticket.number() == ticket)
    }

    fn airplay_code(&mut self) -> Option<&mut AirplayCode> {
        match self.views.popin.as_mut().map(|p| &mut p.body) {
            Some(PopinBody::AirplayCode(f)) => Some(f),
            _ => None,
        }
    }

    fn airplay_code_ask(&mut self) {
        let Some(f) = self.airplay_code() else { return };
        let (id, ticket) = (f.id.clone(), f.ticket.number());
        self.backend.call(pairing::airplay_pairing_start(id, ticket), move |me, started| {
            let Some(f) = me.airplay_code_form(ticket) else { return false };
            match started {
                Ok(()) => f.step = AirplayCodeStep::Ready,
                Err(e) => {
                    f.step = AirplayCodeStep::Failed;
                    f.error = Some(e.full());
                    return true;
                }
            }
            me.backend.call(pairing::airplay_pairing_expired(ticket), move |me, expired| {
                let Some(f) = me.airplay_code_form(ticket).filter(|_| expired) else { return false };
                f.step = AirplayCodeStep::Failed;
                f.error = Some(t("network_player.code_expired"));
                true
            });
            true
        });
    }

    /// Un autre code ; `error` reste affiché pendant ce temps.
    fn airplay_code_again(&mut self, error: Option<String>) -> bool {
        let Some(f) = self.airplay_code() else { return false };
        f.ticket = PairingTicket::take().into();
        f.step = AirplayCodeStep::Asking;
        f.code.clear();
        f.error = error;
        self.airplay_code_ask();
        true
    }

    fn airplay_code_submit(&mut self) -> bool {
        let app = self.backend.app.clone();
        let Some(f) = self.airplay_code().filter(|f| f.can_submit()) else { return false };
        f.step = AirplayCodeStep::Checking;
        f.error = None;
        let (id, ticket, code) = (f.id.clone(), f.ticket.number(), f.code.trim().to_string());
        self.backend.call(
            async move { pairing::airplay_pairing_finish(app.state(), id, ticket, code).await },
            move |me, finished| {
                let Some(f) = me.airplay_code_form(ticket) else { return false };
                match finished {
                    Ok(()) => {
                        let (id, name) = (f.id.clone(), f.name.clone());
                        me.views.popin = None;
                        me.toast(ToastKind::Success, t("network_player.code_done"), Some(name));
                        me.network_apply(Some(id), None, false);
                    }
                    // Un code ne sert qu'une fois : l'appareil en affiche un autre.
                    Err(e) if e == AppError::from(ErrorCode::AirplayWrongCode) => {
                        me.airplay_code_again(Some(e.full()));
                    }
                    Err(e) => {
                        f.step = AirplayCodeStep::Failed;
                        f.error = Some(e.full());
                    }
                }
                true
            },
        );
        true
    }

    pub(crate) fn airplay_code_update(&mut self, msg: AirplayCodeMsg) -> bool {
        let Some(f) = self.airplay_code() else { return false };
        match msg {
            AirplayCodeMsg::Code(v) if f.ready() => {
                f.code = v.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(CODE_MAX).collect();
                f.error = None;
            }
            AirplayCodeMsg::Code(_) => return false,
            AirplayCodeMsg::KeyDown(Key::Enter) | AirplayCodeMsg::Submit => return self.airplay_code_submit(),
            AirplayCodeMsg::KeyDown(Key::Escape) => return self.handle(Msg::ClosePopin),
            AirplayCodeMsg::KeyDown(_) => return false,
            AirplayCodeMsg::Retry if f.failed() => return self.airplay_code_again(None),
            AirplayCodeMsg::Retry => return false,
            AirplayCodeMsg::UseAirplay1 => {
                if !f.airplay1 {
                    return false;
                }
                let id = f.id.clone();
                self.views.popin = None;
                self.network_apply(Some(id), None, true);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;
