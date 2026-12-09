//! Paroles hors de l'application : fichier .txt dans Téléchargements, page à imprimer.

use crate::app::music_app::MusicApp;
use crate::controller::settings::settings_scrobble::open_url;
use crate::core::audio_lyrics::print_page::{self, PrintPage};
use crate::core::tag_pattern::sanitize::component;
use crate::helper::error::app_error::AppError;
use crate::mapper::player::lyrics_print::{album_line, print_lines};
use crate::models::layout::{Popin, PopinBody, PopinSize, ToastKind};
use crate::models::player::*;
use karbon_ui::intl::t;
use std::path::PathBuf;

/// Réglage gardant la mise en page d'une impression à l'autre.
const PRINT_SETTING: &str = "lyrics_print";

/// Titre, artiste, album et année, pochette du morceau dont les paroles sont affichées.
struct TrackInfo {
    title: String,
    artist: Option<String>,
    album: Option<String>,
    cover: Option<String>,
}

impl MusicApp {
    fn lyrics_track_info(&self) -> TrackInfo {
        let path = self.views.lyrics.path.as_deref();
        let track = self.data.current_track().filter(|t| Some(t.path.as_str()) == path);
        let tags = self.data.player.audio.as_ref().filter(|a| Some(a.path.as_str()) == path).map(|a| &a.tags);
        let stem = path.and_then(|p| std::path::Path::new(p).file_stem()).map(|s| s.to_string_lossy().into_owned());
        let title = track
            .map(|t| t.title.clone())
            .or_else(|| tags.and_then(|t| t.title.clone()))
            .filter(|t| !t.trim().is_empty())
            .or(stem)
            .unwrap_or_default();
        TrackInfo {
            title,
            artist: track.and_then(|t| t.artist.clone()).or_else(|| tags.and_then(|t| t.artist.clone())).filter(|a| !a.trim().is_empty()),
            album: tags.and_then(|t| album_line(t.album.as_deref(), t.year.as_deref())),
            cover: track.and_then(|t| t.cover.clone()).filter(|c| !c.is_empty()),
        }
    }

    fn lyrics_print_state(&mut self) -> Option<&mut LyricsPrintState> {
        match self.views.popin.as_mut().map(|p| &mut p.body) {
            Some(PopinBody::LyricsPrint(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn lyrics_print_update(&mut self, msg: LyricsPrintMsg) -> bool {
        match msg {
            LyricsPrintMsg::Open => self.lyrics_print_open(),
            LyricsPrintMsg::Size(size) => self.lyrics_print_layout(|l| l.size = size),
            LyricsPrintMsg::Centered(on) => self.lyrics_print_layout(|l| l.centered = on),
            LyricsPrintMsg::Columns(n) => self.lyrics_print_layout(|l| l.columns = n.clamp(1, 2)),
            LyricsPrintMsg::Toggle(part) => self.lyrics_print_layout(|l| l.toggle(part)),
            LyricsPrintMsg::Print => self.lyrics_print(),
        }
    }

    fn lyrics_print_open(&mut self) -> bool {
        if self.views.lyrics.status != LyricsStatus::Ready {
            return false;
        }
        let lines = print_lines(&self.views.lyrics);
        if lines.is_empty() {
            return false;
        }
        let info = self.lyrics_track_info();
        let state = LyricsPrintState {
            title: info.title,
            artist: info.artist,
            album: info.album,
            cover: info.cover,
            has_translation: lines.iter().any(|l| !l.1.is_empty()),
            lines,
            layout: PrintLayout::parse(&self.setting_or_default(PRINT_SETTING)),
            busy: false,
        };
        self.open_popin(Popin {
            title: t("lyrics.print_title"),
            icon: Some("lucide:printer"),
            body: PopinBody::LyricsPrint(Box::new(state)),
            size: PopinSize::Xl,
            bare: false,
            flush: true,
        });
        true
    }

    fn lyrics_print_layout(&mut self, change: impl FnOnce(&mut PrintLayout)) -> bool {
        let Some(s) = self.lyrics_print_state() else { return false };
        change(&mut s.layout);
        let value = s.layout.encode();
        self.set_setting(PRINT_SETTING, value);
        true
    }

    /// Écrit la page dans le dossier de l'application et l'ouvre dans le navigateur, qui
    /// affiche aussitôt sa fenêtre d'impression.
    fn lyrics_print(&mut self) -> bool {
        let lang = self.setting_or_default("language");
        let Some(s) = self.lyrics_print_state() else { return false };
        if s.busy {
            return false;
        }
        s.busy = true;
        let s = s.clone();
        let dir = crate::app::platform::paths::app_data_dir().join("print");
        self.backend.call(
            async move {
                tokio::task::spawn_blocking(move || {
                    let cover = s.shown_cover().and_then(|c| print_page::cover_src(c));
                    let doc_title = match &s.artist {
                        Some(a) => format!("{a} - {}", s.title),
                        None => s.title.clone(),
                    };
                    let page = PrintPage {
                        lang: &lang,
                        doc_title: &doc_title,
                        title: Some(s.title.as_str()).filter(|_| s.shows_title()),
                        artist: s.shown_artist(),
                        album: s.shown_album(),
                        cover: cover.as_deref(),
                        lines: &s.lines,
                        font_pt: s.layout.size.pt(),
                        centered: s.layout.centered,
                        columns: s.layout.columns,
                        translations: s.translations_shown(),
                    };
                    let path = dir.join("lyrics.html");
                    std::fs::create_dir_all(&dir)?;
                    std::fs::write(&path, print_page::html(&page))?;
                    Ok::<PathBuf, std::io::Error>(path)
                })
                .await
                .map_err(std::io::Error::other)
                .and_then(|r| r)
            },
            |me, r| {
                if let Some(s) = me.lyrics_print_state() {
                    s.busy = false;
                }
                match r {
                    Ok(path) => {
                        open_url(&path.to_string_lossy());
                        if me.lyrics_print_state().is_some() {
                            me.views.popin = None;
                        }
                        me.toast(ToastKind::Info, t("lyrics.print_opened"), Some(t("lyrics.print_opened_hint")));
                    }
                    Err(e) => me.toast_error(t("lyrics.print_failed"), AppError::from(e)),
                }
                true
            },
        );
        true
    }

    /// Les paroles en texte brut dans le dossier Téléchargements, sans écraser un fichier.
    pub(crate) fn lyrics_download(&mut self) -> bool {
        if self.views.lyrics.status != LyricsStatus::Ready {
            return false;
        }
        let lines = print_lines(&self.views.lyrics);
        if lines.is_empty() {
            return false;
        }
        let mut text = print_page::plain_text(&lines, true);
        if cfg!(windows) {
            text = text.replace('\n', "\r\n");
        }
        let info = self.lyrics_track_info();
        let stem = match info.artist {
            Some(a) => component(&format!("{a} - {}", info.title)),
            None => component(&info.title),
        };
        let stem = if stem.is_empty() { "lyrics".to_string() } else { stem };
        let Some(dir) = dirs::download_dir().or_else(dirs::home_dir) else { return false };
        self.backend.call(
            async move {
                tokio::task::spawn_blocking(move || print_page::save_unique(&dir, &stem, "txt", &text))
                    .await
                    .map_err(std::io::Error::other)
                    .and_then(|r| r)
            },
            |me, r| {
                match r {
                    Ok(path) => {
                        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
                        me.toast(ToastKind::Success, t("lyrics.downloaded"), name);
                    }
                    Err(e) => me.toast_error(t("lyrics.download_failed"), AppError::from(e)),
                }
                true
            },
        );
        false
    }
}
