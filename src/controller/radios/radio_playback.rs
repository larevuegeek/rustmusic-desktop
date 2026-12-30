//! La radio dans le lecteur : lancement, état du flux, retour au direct, favorites voisines.

use std::time::{Duration, Instant};
use karbon_ui::intl::t;
use crate::app::music_app::MusicApp;
use crate::commands::online::radio_command;
use crate::commands::playback::{player_command, queue_command};
use crate::core::radio::directory::RadioResult;
use crate::core::radio::live::LIVE_PATH;
use crate::mapper::radios::{favorite_of, is_station, saved_station};
use crate::entity::radio::radio::RadioRecent;
use crate::models::app::Status;
use crate::models::layout::ToastKind;
use crate::models::radios::{RadioNow, RadioPhase};

/// L'état du flux est relu chaque seconde.
const POLL_EVERY: Duration = Duration::from_secs(1);

/// Lancée avec l'appli : le réseau peut mettre une vingtaine de secondes à arriver.
const LAUNCH_RETRIES: u8 = 8;
const RETRY_AFTER: Duration = Duration::from_secs(3);

impl MusicApp {
    /// Lance une station ; la musique s'arrête, sa file reste intacte.
    pub(crate) fn radio_start(&mut self, station: RadioResult, radio_id: Option<i64>, logo: Option<String>) {
        self.radio_connect(station, radio_id, logo, 0);
    }

    fn radio_connect(&mut self, station: RadioResult, radio_id: Option<i64>, logo: Option<String>, retries: u8) {
        let favorite = favorite_of(&self.data.radios, &station);
        let radio_id = radio_id.or(favorite.map(|f| f.id));
        let logo = logo
            .or_else(|| favorite.and_then(|f| f.logo_path.clone()))
            .or_else(|| station.favicon.as_ref().and_then(|f| self.views.radios.logos.get(f).cloned().flatten()));
        let url = station.stream_url.clone();
        self.data.player.radio = Some(RadioNow {
            station: station.clone(),
            radio_id,
            logo,
            phase: RadioPhase::Connecting,
            title: None,
            behind_secs: 0.,
            bitrate: station.bitrate,
            retries,
            polled: None,
        });
        let player = &mut self.data.player;
        player.path = Some(LIVE_PATH.to_string());
        player.closed = false;
        player.audio = None;
        player.position = 0.;
        player.duration = 0.;
        player.preparing = false;
        player.seek_when_ready = None;
        player.stale_output = false;
        player.announced_next = None;
        self.set_status(Status::Playing);
        let profile = self.data.profile_id().unwrap_or(0);
        let app = self.backend.app.clone();
        self.backend.call(
            async move { radio_command::radio_play(app.clone(), app.state(), profile, station, radio_id).await },
            move |me, result| {
                // Une demande plus récente l'emporte sur celle-ci.
                let Some(r) = me.data.player.radio.as_mut().filter(|r| r.station.stream_url == url) else {
                    return false;
                };
                match result {
                    Ok(()) => {
                        if r.phase == RadioPhase::Connecting {
                            r.phase = RadioPhase::Playing;
                        }
                        me.radio_remember(Some(url));
                    }
                    Err(e) if retries > 0 => {
                        log::info!("Radio au démarrage, nouvel essai : {e}");
                        me.radio_retry_later(url, retries);
                    }
                    Err(e) => {
                        log::warn!("Radio : {e}");
                        r.phase = RadioPhase::Error;
                        me.set_status(Status::Ready);
                        me.toast_error(t("radios.error_play"), e);
                    }
                }
                true
            },
        );
    }

    fn radio_retry_later(&mut self, url: String, retries: u8) {
        self.backend.call(async { tokio::time::sleep(RETRY_AFTER).await }, move |me, ()| {
            let waiting = |r: &&RadioNow| r.phase == RadioPhase::Connecting && r.retries == retries && r.station.stream_url == url;
            let Some(r) = me.data.player.radio.as_ref().filter(waiting).cloned() else { return false };
            me.radio_connect(r.station, r.radio_id, r.logo, retries - 1);
            true
        });
    }

    /// La radio en cours relancée telle quelle (après une erreur ou un arrêt).
    pub(crate) fn radio_restart(&mut self) {
        if let Some(r) = self.data.player.radio.clone() {
            self.radio_start(r.station, r.radio_id, r.logo);
        }
    }

    /// Au démarrage : la radio écoutée à la fermeture revient dans le lecteur, sans être lancée.
    pub(crate) fn radio_restore(&mut self, recent: &[RadioRecent]) {
        let Some(url) = self.data.queue.radio_url.take() else { return };
        let wanted = self.data.flag("radios") && self.data.flag_default_on("resume_playback") && self.data.player.path.is_none();
        let Some(saved) = wanted.then(|| saved_station(&url, &self.data.radios, recent)).flatten() else {
            return self.radio_remember(None);
        };
        self.data.player.path = Some(LIVE_PATH.to_string());
        self.data.player.closed = false;
        self.data.player.radio = Some(saved);
        self.media_controls_sync();
    }

    /// Lancée avec l'appli (`/play`, « Lancer la lecture au démarrage »).
    pub(crate) fn radio_launch(&mut self) {
        if let Some(r) = self.data.player.radio.clone().filter(|r| r.phase == RadioPhase::Stopped) {
            self.radio_connect(r.station, r.radio_id, r.logo, LAUNCH_RETRIES);
        }
    }

    /// La radio à retrouver au prochain lancement ; `None` : le morceau de la file.
    fn radio_remember(&self, url: Option<String>) {
        let Some(profile) = self.data.profile_id() else { return };
        let app = self.backend.app.clone();
        self.backend.fire(async move {
            let _ = queue_command::update_queue_radio(app.state(), profile, url).await;
        });
    }

    /// La musique reprend la main : le moteur a déjà coupé la radio.
    pub(crate) fn radio_detach(&mut self) {
        if self.data.player.radio.take().is_some() {
            self.radio_remember(None);
        }
    }

    /// Sortie audio perdue : la radio reste dans le lecteur, Lecture la relance.
    pub(crate) fn radio_hold(&mut self) {
        let Some(r) = self.data.player.radio.as_mut() else { return };
        r.phase = RadioPhase::Stopped;
        r.title = None;
        r.behind_secs = 0.;
        self.set_status(Status::Ready);
        self.backend.fire(radio_command::radio_stop());
    }

    /// Bouton Stop en mode radio : le lecteur retrouve le morceau de la file.
    pub(crate) fn radio_stop(&mut self) {
        self.radio_detach();
        self.data.player.path = None;
        self.data.player.audio = None;
        self.data.player.position = 0.;
        self.set_status(Status::Ready);
        self.backend.fire(radio_command::radio_stop());
        self.restore_current_track();
    }

    /// Lecture / pause ; après une erreur, une nouvelle tentative.
    pub(crate) fn radio_toggle(&mut self) {
        let Some(r) = self.data.player.radio.as_mut() else { return };
        let next = match r.phase {
            RadioPhase::Error | RadioPhase::Stopped => return self.radio_restart(),
            RadioPhase::Connecting => return,
            RadioPhase::Playing => RadioPhase::Paused,
            RadioPhase::Paused => RadioPhase::Playing,
        };
        r.phase = next;
        self.set_status(if next == RadioPhase::Playing { Status::Playing } else { Status::Paused });
        self.backend.fire(async { player_command::pause_play().await });
    }

    /// Précédent / Suivant : la favorite d'avant ou d'après.
    pub(crate) fn radio_step(&mut self, forward: bool) {
        let n = self.data.radios.len();
        if n < 2 {
            return;
        }
        let current = self.data.player.radio.as_ref().and_then(|r| {
            self.data.radios.iter().position(|f| is_station(f, &r.station))
        });
        let i = match (current, forward) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        let id = self.data.radios[i].id;
        self.play_radio(id);
    }

    /// Abandonne le différé et repart du direct.
    pub(crate) fn radio_go_live(&mut self) {
        let Some(r) = self.data.player.radio.as_mut() else { return };
        r.phase = RadioPhase::Playing;
        r.behind_secs = 0.;
        self.set_status(Status::Playing);
        let app = self.backend.app.clone();
        self.backend.call(async move { radio_command::radio_go_live(app).await }, |me, result| {
            let Err(e) = result else { return false };
            me.toast_error(t("radios.error_play"), e);
            true
        });
    }

    /// Le flux s'est arrêté de lui-même (perdu après les reconnexions) : la file musicale
    /// n'enchaîne pas.
    pub(crate) fn radio_lost(&mut self) {
        let Some(r) = self.data.player.radio.as_mut() else { return };
        r.phase = RadioPhase::Error;
        self.set_status(Status::Ready);
        self.toast(ToastKind::Error, t("radios.lost"), None);
    }

    /// Horloge du lecteur : titre annoncé, retard sur le direct, débit. Un nouveau titre
    /// entendu est noté dans l'historique par le moteur.
    pub(crate) fn radio_poll(&mut self) {
        let Some(r) = self.data.player.radio.as_mut() else { return };
        if !matches!(r.phase, RadioPhase::Playing | RadioPhase::Paused) || r.polled.is_some_and(|at| at.elapsed() < POLL_EVERY) {
            return;
        }
        r.polled = Some(Instant::now());
        let app = self.backend.app.clone();
        self.backend.call(async move { radio_command::radio_status(app.clone(), app.state()).await.ok().flatten() }, |me, status| {
            let Some(s) = status else { return false };
            let Some(r) = me.data.player.radio.as_mut().filter(|r| matches!(r.phase, RadioPhase::Playing | RadioPhase::Paused)) else {
                return false;
            };
            let before = (r.title.clone(), r.behind_secs.round(), r.bitrate, r.phase);
            r.phase = if s.paused { RadioPhase::Paused } else { RadioPhase::Playing };
            if s.title.is_some() {
                r.title = s.title;
            }
            r.behind_secs = s.behind_secs;
            if s.bitrate > 0 {
                r.bitrate = Some(s.bitrate);
            }
            before != (r.title.clone(), r.behind_secs.round(), r.bitrate, r.phase)
        });
    }

    /// Aperçu hors écran : la première favorite dans le lecteur, sans rien lancer.
    pub(crate) fn radio_preview(&mut self, kind: &str) {
        let Some(f) = self.data.radios.first() else { return };
        let station = crate::mapper::radios::from_view(f);
        let (phase, behind_secs) = match kind {
            "connecting" => (RadioPhase::Connecting, 0.),
            "delayed" => (RadioPhase::Paused, 42.),
            "stopped" => (RadioPhase::Stopped, 0.),
            _ => (RadioPhase::Playing, 0.),
        };
        self.data.player.radio = Some(RadioNow {
            bitrate: station.bitrate,
            station,
            radio_id: Some(f.id),
            logo: f.logo_path.clone(),
            phase,
            title: matches!(phase, RadioPhase::Playing | RadioPhase::Paused).then(|| "Daft Punk - Around the World".to_string()),
            behind_secs,
            retries: 0,
            polled: None,
        });
        self.data.player.path = Some(LIVE_PATH.to_string());
        self.data.player.audio = None;
        self.data.player.status = match phase {
            RadioPhase::Paused => Status::Paused,
            RadioPhase::Stopped => Status::Ready,
            _ => Status::Playing,
        };
    }

    /// `radio-titles-updated` : l'historique des titres passés à l'antenne relu.
    pub(crate) fn radio_titles_reload(&mut self) {
        let Some(profile) = self.data.profile_id() else { return };
        let app = self.backend.app.clone();
        self.backend.call(async move { radio_command::get_radio_titles(app.state(), profile).await.unwrap_or_default() }, |me, titles| {
            me.views.radios.tracks_count = titles;
            true
        });
    }
}
