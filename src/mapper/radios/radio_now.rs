use karbon_ui::intl::t;
use crate::app::music_app::MusicApp;
use super::{from_recent, from_view};
use crate::core::radio::directory::RadioResult;
use crate::entity::radio::radio::{RadioRecent, RadioView};
use crate::models::radios::{RadioNow, RadioPhase};

/// Cette favorite est cette station (même identifiant d'annuaire, ou même flux).
pub(crate) fn is_station(f: &RadioView, station: &RadioResult) -> bool {
    (station.uuid.is_some() && f.uuid == station.uuid) || f.stream_url == station.stream_url
}

/// La favorite de cette station, s'il y en a une.
pub(crate) fn favorite_of<'a>(radios: &'a [RadioView], station: &RadioResult) -> Option<&'a RadioView> {
    radios.iter().find(|f| is_station(f, station))
}

/// La station de ce flux, prête à relancer : une favorite, sinon une des dernières écoutées.
pub(crate) fn saved_station(url: &str, favorites: &[RadioView], recent: &[RadioRecent]) -> Option<RadioNow> {
    let heard = recent.iter().find(|r| r.stream_url == url);
    let (station, logo) = match favorites.iter().find(|f| f.stream_url == url) {
        Some(f) => (from_view(f), f.logo_path.clone().or_else(|| heard.and_then(|r| r.logo_path.clone()))),
        None => heard.map(|r| (from_recent(r), r.logo_path.clone()))?,
    };
    Some(RadioNow {
        radio_id: favorite_of(favorites, &station).map(|f| f.id),
        bitrate: station.bitrate,
        station,
        logo,
        phase: RadioPhase::Stopped,
        title: None,
        behind_secs: 0.,
        retries: 0,
        polled: None,
    })
}

/// En deçà de 3 s de retard, inutile de proposer le direct.
const DELAY_SHOWN: f64 = 3.;

impl RadioNow {
    pub fn playing(&self) -> bool {
        self.phase == RadioPhase::Playing
    }

    pub fn stopped(&self) -> bool {
        self.phase == RadioPhase::Stopped
    }

    pub fn connecting(&self) -> bool {
        self.phase == RadioPhase::Connecting
    }

    pub fn delayed(&self) -> bool {
        self.behind_secs >= DELAY_SHOWN
    }

    /// Le retard : « −12 s », « −1:05 ».
    pub fn delay_label(&self) -> String {
        let s = self.behind_secs.round().max(0.) as i64;
        match s / 60 {
            0 => format!("−{s} s"),
            m => format!("−{m}:{:02}", s % 60),
        }
    }

    /// Sous le nom : le titre annoncé, sinon les genres de la station.
    pub fn subtitle(&self) -> String {
        if let Some(title) = &self.title {
            return title.clone();
        }
        let genres: Vec<String> = self
            .station
            .tags
            .iter()
            .take(2)
            .map(|g| {
                let mut c = g.chars();
                c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
            })
            .collect();
        if genres.is_empty() { t("radios.title") } else { genres.join(" · ") }
    }

    /// Ligne d'état : « 128 kbit/s ».
    pub fn bitrate_label(&self) -> Option<String> {
        self.bitrate.filter(|b| *b > 0).map(|b| format!("{b} kbit/s"))
    }
}

impl MusicApp {
    /// La station en cours est une favorite.
    pub fn radio_is_favorite(&self) -> bool {
        self.data.player.radio.as_ref().is_some_and(|r| favorite_of(&self.data.radios, &r.station).is_some())
    }

    /// Précédent / Suivant parcourent les favorites : il en faut deux.
    pub fn radio_can_step(&self) -> bool {
        self.data.radios.len() > 1
    }
}

#[cfg(test)]
mod tests;
