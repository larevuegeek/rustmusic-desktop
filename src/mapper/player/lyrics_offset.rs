//! Décalage des paroles, gardé par sortie audio : il compense le retard d'une enceinte
//! Bluetooth ou d'une télé, pas un défaut du morceau.

use std::collections::BTreeMap;

use karbon_ui::intl::t;

use crate::app::music_app::MusicApp;

/// Réglage : `{ "<sortie>": ms }`, les sorties à l'heure n'y sont pas.
pub const OFFSETS_KEY: &str = "lyrics_offsets";
/// Bornes et pas du réglage (ms).
pub const OFFSET_MAX: i32 = 2_000;
pub const OFFSET_STEP: i32 = 50;
/// Écart toléré entre l'instant demandé et celui où la lecture reprend (ms).
const SEEK_SLACK: f64 = 100.;

fn offsets(saved: &str) -> BTreeMap<String, i32> {
    serde_json::from_str(saved).unwrap_or_default()
}

/// Au pas le plus proche, dans les bornes.
pub fn rounded(ms: f64) -> i32 {
    let step = f64::from(OFFSET_STEP);
    ((ms / step).round() * step).clamp(f64::from(-OFFSET_MAX), f64::from(OFFSET_MAX)) as i32
}

/// Le décalage d'une sortie ; 0 sans réglage.
pub fn offset_of(saved: &str, output: &str) -> i32 {
    offsets(saved).get(output).map_or(0, |ms| rounded(f64::from(*ms)))
}

/// Le réglage avec le décalage de cette sortie ; à l'heure, elle en sort.
pub fn with_offset(saved: &str, output: &str, ms: i32) -> String {
    let mut all = offsets(saved);
    match ms {
        0 => all.remove(output),
        ms => all.insert(output.to_string(), ms),
    };
    serde_json::to_string(&all).unwrap_or_default()
}

/// Où aller pour entendre la ligne `at` (ms) en entier : plus tôt si ses paroles sont avancées.
pub fn seek_target(at: f64, offset: i32) -> f64 {
    (at + f64::from(offset.min(0))).max(0.)
}

/// Instant des paroles à montrer (ms) ; `clicked` : la ligne cliquée reste allumée le temps
/// que le son la rejoigne.
pub fn shown_ms(position: f64, offset: i32, clicked: Option<f64>) -> f64 {
    let ms = position - f64::from(offset);
    match clicked {
        Some(at) if position + SEEK_SLACK >= seek_target(at, offset) => ms.max(at),
        _ => ms,
    }
}

impl MusicApp {
    /// La sortie qui joue : le lecteur réseau choisi, sinon la sortie audio.
    fn lyrics_output(&self) -> String {
        if let Some(player) = &self.data.network.selected {
            return format!("net:{}", player.id);
        }
        let devices = &self.data.devices;
        let device = devices.iter().find(|d| d.is_selected).or_else(|| devices.iter().find(|d| d.is_default));
        device.map(|d| d.name.clone()).unwrap_or_default()
    }

    /// Son nom, sous le réglage.
    pub fn lyrics_output_label(&self) -> String {
        if let Some(player) = &self.data.network.selected {
            return player.name.clone();
        }
        let (outputs, at) = crate::mapper::player::outputs::outputs(&self.data);
        outputs.get(at).map_or_else(|| t("player.output_default"), |o| o.label.clone())
    }

    /// Le décalage de la sortie qui joue (ms) ; positif : les paroles viennent plus tard.
    pub fn lyrics_offset(&self) -> i32 {
        self.data.setting(OFFSETS_KEY).map_or(0, |saved| offset_of(saved, &self.lyrics_output()))
    }

    /// « 250 ms plus tard », « À l'heure ».
    pub fn lyrics_offset_label(&self) -> String {
        let ms = self.lyrics_offset();
        match ms {
            0 => t("lyrics.offset_none"),
            _ => t(if ms > 0 { "lyrics.offset_later" } else { "lyrics.offset_sooner" }).replace("{n}", &ms.abs().to_string()),
        }
    }

    /// Le réglage n'a de sens que pour des paroles qui suivent la musique.
    pub fn lyrics_timed(&self) -> bool {
        !self.lyrics_lines().is_empty()
    }

    /// Le réglage enregistré, avec le décalage de la sortie qui joue.
    pub(crate) fn lyrics_offsets_with(&self, ms: f64) -> String {
        with_offset(self.data.setting(OFFSETS_KEY).unwrap_or_default(), &self.lyrics_output(), rounded(ms))
    }
}

#[cfg(test)]
mod tests;
