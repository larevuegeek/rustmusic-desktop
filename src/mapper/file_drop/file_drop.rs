//! L'écran de dépôt (#116) : ce qui est tiré, et où il irait.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use karbon_ui::intl::{number, t, t_count, t_with};
use karbon_ui::ui::runtime::{FileDropEvent, FileDropPhase};

use crate::app::music_app::MusicApp;
use crate::app::resources::assets::small_key;
use crate::helper::covers::mosaic;
use crate::mapper::quality::album_quality::group_of;
use crate::mapper::quality::quality_tier::tier_of;
use crate::models::app::Msg;
use crate::models::file_drop::*;
use crate::models::quality::QualityTier;
use crate::models::tracks::Tier;
use crate::service::file_drop::drop_preview::{DropPreview, DropSound, PlaylistsPreview, TracksPreview};

/// Ce que RustMusic lit, sur l'écran de refus.
pub(crate) const FORMATS: [&str; 18] =
    ["FLAC", "MP3", "WAV", "OGG", "Opus", "M4A", "AAC", "AIFF", "DSD", "APE", "WavPack", "TTA", "Musepack", "WMA", "DTS", "AC-3", "M3U", "XSPF"];

/// Lignes de la file ou des playlists montrées au-dessus de la place libre.
const ROWS: usize = 3;
const PLAYLIST_ROWS: usize = 2;

impl MusicApp {
    /// Ce que la fenêtre répond aux fichiers tirés dessus : rien tant qu'une autre fenêtre est ouverte.
    pub(crate) fn file_drop_handler(&self) -> impl Fn(&FileDropEvent) -> Option<Msg> + 'static {
        let open = !self.covered();
        let middle = self.viewport.get().0 / 2.;
        move |event| {
            let side = if event.x < middle { DropSide::Left } else { DropSide::Right };
            let msg = match event.phase {
                FileDropPhase::Leave => FileDropMsg::Leave,
                _ if !open => return None,
                FileDropPhase::Over => FileDropMsg::Over(Arc::clone(&event.paths), side),
                FileDropPhase::Drop => FileDropMsg::Drop(Arc::clone(&event.paths), side),
                _ => return None,
            };
            Some(Msg::FileDrop(msg))
        }
    }

    /// Un écran ou une fenêtre occupe toute l'application.
    pub(crate) fn covered(&self) -> bool {
        let v = &self.views;
        self.booting
            || self.data.profile.is_none()
            || self.maintenance.is_some()
            || v.popin.is_some()
            || v.profiles.is_some()
            || v.typed.is_some()
            || v.device_details.is_some()
            || v.cover_search.is_some()
            || v.album_split.is_some()
            || v.found_playlists.is_some()
            || v.columns.is_some()
            || v.library_folders.is_some()
            || v.zoom.is_some()
    }

    /// Les pochettes de l'écran, demandées avant le dessin (clés de `CoverTile`).
    pub(crate) fn file_drop_covers(&self) -> Vec<String> {
        let Some(DropView::Zones(z)) = self.file_drop_view() else { return Vec::new() };
        let tiles = z.rows.iter().chain([&z.slot]).map(|r| r.covers.clone()).chain(z.covers.iter().map(|c| vec![c.clone()]));
        tiles
            .flat_map(|covers| match mosaic(&covers) {
                Some(four) => four.iter().map(|c| small_key(c)).collect(),
                None => covers.into_iter().take(1).collect::<Vec<_>>(),
            })
            .collect()
    }

    pub(crate) fn file_drop_view(&self) -> Option<DropView> {
        let drop = self.views.file_drop.as_ref()?;
        let name = dropped_name(&drop.paths);
        let mut zones = match &drop.preview {
            Some(DropPreview::Nothing) => return Some(DropView::Refused(refusal("nothing", true))),
            Some(DropPreview::Playlists(p)) if p.found == 0 => return Some(DropView::Refused(refusal(if p.lists == 1 { "no_match" } else { "no_match_n" }, false))),
            Some(DropPreview::Playlists(p)) => self.playlist_zones(name, p),
            Some(DropPreview::Tracks(p)) => self.track_zones(name, Some(p)),
            None if looks_like_playlists(&drop.paths) => self.playlist_zones(name, &PlaylistsPreview { lists: drop.paths.len(), ..Default::default() }),
            None => self.track_zones(name, None),
        };
        zones.left = drop.side == DropSide::Left;
        Some(DropView::Zones(zones))
    }

    fn track_zones(&self, name: String, preview: Option<&TracksPreview>) -> DropZones {
        let queue = &self.data.queue.tracks;
        let title = preview.and_then(|p| p.title.clone()).unwrap_or(name);
        let count = preview.map(tracks_label);
        let covers: Vec<String> = preview.and_then(|p| p.cover.clone()).into_iter().collect();
        DropZones {
            subtitle: match (preview.and_then(|p| p.artist.clone()), &count) {
                (Some(artist), Some(count)) => format!("{artist}, {count}"),
                (_, Some(count)) => count.clone(),
                _ => t("file_drop.reading"),
            },
            quality: preview.and_then(|p| p.sound.as_ref()).and_then(quality),
            playlists: false,
            left: true,
            play: t("file_drop.play"),
            play_sub: t(if queue.is_empty() { "file_drop.play_sub_empty" } else { "file_drop.play_sub" }),
            add: t("file_drop.add"),
            add_sub: queue.last().map_or_else(|| t("file_drop.add_sub_empty"), |q| t_with("file_drop.add_sub", &[("title", &q.title)])),
            rows: queue
                .iter()
                .skip(queue.len().saturating_sub(ROWS))
                .map(|q| DropRow { covers: q.cover.iter().cloned().collect(), title: q.title.clone(), detail: q.artist.clone().unwrap_or_default() })
                .collect(),
            slot: DropRow { covers: covers.clone(), title: title.clone(), detail: count.unwrap_or_default() },
            title,
            covers,
        }
    }

    fn playlist_zones(&self, name: String, p: &PlaylistsPreview) -> DropZones {
        let title = if p.lists > 1 { t_with("file_drop.lists_title", &[("n", &number(p.lists as i64))]) } else { p.name.clone().unwrap_or(name) };
        let (total, found) = (number(p.total as i64), number(p.found as i64));
        let own: Vec<_> = self.data.playlists.iter().filter(|l| l.server_id.is_none() && !l.is_mix).collect();
        DropZones {
            subtitle: match p.total {
                0 => t("file_drop.reading"),
                _ if p.lists > 1 => t_with("file_drop.lists_found", &[("found", &found), ("n", &total)]),
                n if n == p.found => t_count(n as i64, "file_drop.list_all_one", "file_drop.list_all_n").replace("{format}", &p.format),
                _ => t_with("file_drop.list_some", &[("format", &p.format), ("found", &found), ("n", &total)]),
            },
            quality: None,
            playlists: true,
            left: true,
            play: t("file_drop.import_play"),
            play_sub: t(if p.lists > 1 { "file_drop.import_play_sub_n" } else { "file_drop.import_play_sub" }),
            add: t("file_drop.import"),
            add_sub: t(if self.playing() { "file_drop.import_sub" } else { "file_drop.import_sub_idle" }),
            rows: own
                .iter()
                .skip(own.len().saturating_sub(PLAYLIST_ROWS))
                .map(|l| DropRow {
                    covers: self.data.covers.get(&format!("playlist:{}", l.id)).cloned().unwrap_or_default(),
                    title: l.name.clone(),
                    detail: t_count(l.track_count, "home.track_one", "home.tracks_n"),
                })
                .collect(),
            slot: DropRow { covers: p.covers.clone(), title: title.clone(), detail: if p.total == 0 { String::new() } else { t_count(p.found as i64, "home.track_one", "home.tracks_n") } },
            title,
            covers: p.covers.iter().take(3).cloned().collect(),
        }
    }
}

fn refusal(reason: &str, formats: bool) -> DropRefusal {
    DropRefusal { title: t(&format!("file_drop.{reason}_title")), text: t(&format!("file_drop.{}_text", reason.trim_end_matches("_n"))), formats }
}

/// Le dossier ou le fichier tiré ; de plusieurs, le dossier qui les contient.
pub(crate) fn dropped_name(paths: &[PathBuf]) -> String {
    let Some(first) = paths.first() else { return String::new() };
    let path: &Path = if paths.len() == 1 { first } else { first.parent().unwrap_or(first) };
    let known = crate::helper::files::audio_formats::is_audio_path(path) || crate::helper::files::reader::is_playlist(path) || crate::helper::files::reader::is_cue(path);
    let name = if known { path.file_stem() } else { path.file_name() };
    name.map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

fn looks_like_playlists(paths: &[PathBuf]) -> bool {
    paths.iter().all(|p| crate::helper::files::reader::is_playlist(p))
}

fn tracks_label(p: &TracksPreview) -> String {
    if p.more { t_with("file_drop.count_more", &[("n", &number(p.count as i64))]) } else { t_count(p.count as i64, "file_drop.count_one", "file_drop.count_n") }
}

/// « Hi-Res 24/96 », « DSD64 », « FLAC », « MP3 320 ».
pub(crate) fn quality(sound: &DropSound) -> Option<(Tier, String)> {
    let tier = tier_of(&sound.format, sound.bits, sound.rate, sound.kbps);
    let (group, _) = group_of(tier, &sound.format, sound.bits, sound.rate, sound.kbps);
    Some(match tier {
        QualityTier::Dsd => (Tier::Dsd, group),
        QualityTier::HiRes => (Tier::Hires, format!("{} {group}", tier.name())),
        QualityTier::Cd => (Tier::Lossless, group),
        QualityTier::High | QualityTier::Standard => (Tier::Lossy, group),
        QualityTier::Unknown => return None,
    })
}
