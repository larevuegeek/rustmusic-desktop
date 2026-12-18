//! Ce qu'affichent le menu des qualités, la fiche d'album et les lignes de titres.

use crate::app::music_app::MusicApp;
use crate::models::app::Data;
use crate::models::quality::*;
use crate::models::tracks::Tier;
use crate::query::track::track_list_row::TrackListRow;
use karbon_ui::intl::{t, t_with};

/// La couleur d'un niveau, celle des badges.
pub fn tier_tone(tier: QualityTier) -> Tier {
    match tier {
        QualityTier::Dsd => Tier::Dsd,
        QualityTier::HiRes => Tier::Hires,
        QualityTier::Cd => Tier::Lossless,
        _ => Tier::Lossy,
    }
}

fn option(sound: &Sound, size: i64, active: bool) -> VersionOption {
    VersionOption {
        tier: tier_tone(sound.tier),
        plate: sound.plate(),
        name: sound.name(),
        detail: sound.detail(),
        size: if size > 0 { karbon_ui::intl::bytes(size as u64) } else { String::new() },
        active,
    }
}

/// « la meilleure » après un deux-points ; un sigle garde ses capitales.
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    match (chars.next(), chars.clone().next()) {
        (Some(a), Some(b)) if b.is_lowercase() => a.to_lowercase().chain(chars).collect(),
        _ => text.to_string(),
    }
}

impl Data {
    /// Aimé dans l'une de ses qualités.
    pub(crate) fn is_liked(&self, path: &str) -> bool {
        self.liked.contains(path) || self.versions.song(path).is_some_and(|s| s.files.iter().any(|f| self.liked.contains(&f.path)))
    }

    /// Le chemin à montrer « en cours » dans cette liste : celui qui joue, sinon le même
    /// titre dans une autre qualité.
    pub(crate) fn playing_in<'a>(&'a self, tracks: &'a [TrackListRow]) -> Option<&'a str> {
        let playing = self.player.path.as_deref()?;
        let other = self.versions.song(playing).filter(|_| tracks.iter().all(|x| x.path != playing));
        let Some(song) = other else { return Some(playing) };
        tracks.iter().map(|x| x.path.as_str()).find(|p| song.files.iter().any(|f| f.path == *p))
    }

    /// La pastille de qualité d'une ligne.
    pub(crate) fn version_mark(&self, x: &TrackListRow) -> Option<VersionMark> {
        let album = self.versions.album(x.album_id.as_deref()?)?;
        let sound = Sound::of_track(x)?;
        let differs = album.current(self.versions.policy).is_some_and(|o| o.sound.key() != sound.key());
        let tier = tier_tone(sound.tier);
        if self.versions.song(&x.path).is_some() {
            return Some(VersionMark { tier, plate: sound.plate(), text: sound.short(), several: true, kept: differs });
        }
        differs.then(|| VersionMark { tier, plate: sound.plate(), text: sound.name(), several: false, kept: true })
    }
}

impl MusicApp {
    pub fn version_menu_view(&self) -> Option<VersionMenuView> {
        let menu = self.views.version_menu.as_ref()?;
        let versions = &self.data.versions;
        let song = |path: &str, current: &str| -> Option<Vec<VersionOption>> {
            Some(versions.song(path)?.files.iter().map(|f| option(&f.sound, f.size, f.path == current)).collect())
        };
        let (title, hint, album, options) = match &menu.scope {
            VersionScope::Album(id) => {
                let group = versions.album(id)?;
                let current = group.current(versions.policy).map(|o| o.sound.key());
                let options = group.offers.iter().map(|o| option(&o.sound, o.size, current.as_ref() == Some(&o.sound.key()))).collect();
                let title = self.views.album.as_ref().and_then(|p| p.album.as_ref()).map(|a| a.title.clone()).unwrap_or_default();
                (title, t("versions.album_in"), true, options)
            }
            VersionScope::Song(path) => (String::new(), t("versions.song_in"), false, song(path, &versions.chosen(path)?.path)?),
            VersionScope::Playing => {
                let path = self.data.player.path.as_deref()?;
                (String::new(), t("versions.playing_in"), false, song(path, path)?)
            }
        };
        let preferred = t_with("versions.preferred", &[("name", &lower_first(&versions.policy.label()))]);
        Some(VersionMenuView { title, hint, album, options, preferred })
    }

    /// La qualité de l'album ouvert, s'il en a plusieurs.
    pub(crate) fn album_version(&self, id: &str) -> Option<VersionOption> {
        let offer = self.data.versions.album(id)?.current(self.data.versions.policy)?;
        Some(option(&offer.sound, offer.size, true))
    }

    /// La pastille de la barre d'état : le titre en cours existe en plusieurs qualités.
    pub fn playing_version(&self) -> Option<VersionOption> {
        let path = self.data.player.path.as_deref().filter(|_| self.data.player.radio.is_none())?;
        let file = self.data.versions.song(path)?.files.iter().find(|f| f.path == path)?;
        Some(option(&file.sound, file.size, true))
    }

    pub fn version_open(&self, scope: &VersionScope) -> bool {
        self.views.version_menu.as_ref().is_some_and(|m| m.scope == *scope)
    }

    /// « 6 titres n'existent qu'en Qualité CD… », quand c'est la même pour tous.
    pub(crate) fn only_note(&self, tracks: &[TrackListRow]) -> Option<String> {
        let marks: Vec<VersionMark> = tracks.iter().filter_map(|x| self.data.version_mark(x)).filter(|m| !m.several).collect();
        let name = &marks.first()?.text;
        let key = if marks.len() == 1 { "versions.only_note_one" } else { "versions.only_note_n" };
        marks.iter().all(|m| m.text == *name).then(|| t_with(key, &[("n", &marks.len().to_string()), ("name", name)]))
    }
}
