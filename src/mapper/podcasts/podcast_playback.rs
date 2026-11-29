use karbon_ui::intl::{self, t, t_with};
use crate::app::music_app::MusicApp;

/// Le moteur accepte de 0,5 à 3 ; réglage fin par 0,05.
pub(crate) const SPEED_MIN: f32 = 0.5;
pub(crate) const SPEED_MAX: f32 = 3.;
pub(crate) const SPEED_STEP: f32 = 0.05;
/// Vitesses proposées.
pub(crate) const SPEEDS: [f32; 6] = [0.75, 1., 1.25, 1.5, 1.75, 2.];

/// « 1,25× » : deux décimales au plus, sans zéros inutiles.
pub(crate) fn speed_label(v: f32) -> String {
    let s = intl::decimal(f64::from(v), 2);
    let s = if s.contains([',', '.']) { s.trim_end_matches('0').trim_end_matches([',', '.']).to_string() } else { s };
    format!("{s}×")
}

/// « 12 min », « 1 h 05 ».
fn span(secs: f64) -> String {
    let m = (secs / 60.).round().max(1.) as i64;
    if m < 60 { format!("{m} min") } else { format!("{} h {:02}", m / 60, m % 60) }
}

fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

impl MusicApp {
    /// Un épisode joue sur la sortie de l'ordinateur : sa vitesse se règle.
    pub fn speed_available(&self, network: bool) -> bool {
        self.views.episode.path.is_some() && !network
    }

    pub fn episode_speed_now(&self) -> f32 {
        self.views.episode.speed.unwrap_or(1.)
    }

    pub fn speed_normal(&self) -> bool {
        same(self.episode_speed_now(), 1.)
    }

    pub fn speed_is(&self, v: f32) -> bool {
        same(self.episode_speed_now(), v)
    }

    pub fn speed_can_slow(&self) -> bool {
        self.episode_speed_now() > SPEED_MIN + 0.001
    }

    pub fn speed_can_quicken(&self) -> bool {
        self.episode_speed_now() < SPEED_MAX - 0.001
    }

    /// Ce qu'il reste à écouter à cette vitesse, et le temps gagné : « Encore 32 min · 8 min gagnées ».
    pub fn speed_left(&self) -> Option<(String, Option<String>)> {
        let rest = (self.data.player.duration - self.data.player.position).max(0.);
        if rest <= 0. {
            return None;
        }
        let at_speed = rest / f64::from(self.episode_speed_now());
        let saved = rest - at_speed;
        Some((
            t_with("podcasts.speed_left", &[("time", &span(at_speed))]),
            (saved >= 60.).then(|| t_with("podcasts.speed_saved", &[("time", &span(saved))])),
        ))
    }

    pub fn has_chapters(&self) -> bool {
        !self.views.episode.chapters.is_empty()
    }

    /// Le chapitre joué, `None` avant le premier.
    pub fn chapter_now(&self) -> Option<usize> {
        let position = self.data.player.position;
        self.views.episode.chapters.iter().rposition(|c| c.start <= position + 0.25)
    }

    pub fn chapter_title(&self, i: usize) -> String {
        match self.views.episode.chapters.get(i) {
            Some(c) if !c.title.trim().is_empty() => c.title.clone(),
            _ => t_with("podcasts.chapter_untitled", &[("n", &(i + 1).to_string())]),
        }
    }

    /// « Chapitre 3 sur 12 ».
    pub fn chapter_of(&self) -> String {
        let n = self.chapter_now().map_or(1, |i| i + 1);
        t_with("podcasts.chapter_of", &[("n", &n.to_string()), ("total", &self.views.episode.chapters.len().to_string())])
    }

    /// Avancement dans le chapitre joué (0 → 100).
    pub fn chapter_progress(&self) -> f32 {
        let Some(i) = self.chapter_now() else { return 0. };
        let list = &self.views.episode.chapters;
        let start = list[i].start;
        let end = list.get(i + 1).map_or(self.data.player.duration, |c| c.start);
        if end <= start {
            return 0.;
        }
        (((self.data.player.position - start) / (end - start)).clamp(0., 1.) * 100.) as f32
    }

    /// « Précédent » : le début du chapitre, ou le précédent si on vient d'y entrer.
    pub fn chapter_previous(&self) -> Option<usize> {
        let i = self.chapter_now()?;
        let into = self.data.player.position - self.views.episode.chapters[i].start;
        if into > 3. { Some(i) } else { i.checked_sub(1) }
    }

    pub fn chapter_next(&self) -> Option<usize> {
        let next = self.chapter_now().map_or(0, |i| i + 1);
        (next < self.views.episode.chapters.len()).then_some(next)
    }

    /// Début d'un chapitre : « 12:05 ».
    pub fn chapter_start(&self, i: usize) -> String {
        self.views.episode.chapters.get(i).map(|c| intl::clock(c.start)).unwrap_or_default()
    }

    pub fn speed_title(&self) -> String {
        format!("{} : {}", t("podcasts.speed"), speed_label(self.episode_speed_now()))
    }
}
