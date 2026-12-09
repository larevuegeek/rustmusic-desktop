use crate::models::player::*;
use crate::app::music_app::MusicApp;
use crate::helper::lrc::parse_lrc;
use crate::helper::lyricsfile::parse_lyricsfile;
use crate::models::app::Menu;
use crate::models::layout::ToastKind;
use crate::commands::tags::lyrics_command;
use crate::core::audio_lyrics::sidecar::SaveFormat;
use karbon_ui::intl::t;

impl MusicApp {
    /// Charge les paroles du morceau en cours si le volet est ouvert et qu'il a changé.
    pub(crate) fn lyrics_sync(&mut self) -> bool {
        if self.menu != Some(Menu::Lyrics) && !self.views.mini.lyrics_open() {
            return false;
        }
        let path = self.data.player.path.clone();
        if path == self.views.lyrics.path {
            return false;
        }
        self.views.lyrics = LyricsState { path: path.clone(), ..Default::default() };
        let Some(path) = path else { return true };
        self.lyrics_fetch(path, false);
        true
    }

    pub(crate) fn lyrics_fetch(&mut self, path: String, refresh: bool) {
        let l = &mut self.views.lyrics;
        if refresh {
            l.refreshing = true;
        } else {
            l.status = LyricsStatus::Loading;
        }
        l.error = None;
        let app = self.backend.app.clone();
        let request = path.clone();
        self.backend.call(
            async move {
                let on_disk = { let p = request.clone(); tokio::task::spawn_blocking(move || std::path::Path::new(&p).is_file()).await.unwrap_or(false) };
                let r = if refresh {
                    lyrics_command::refresh_lyrics(app.state(), request).await
                } else {
                    lyrics_command::get_lyrics(app.state(), request).await
                };
                (r, on_disk)
            },
            move |me, (r, on_disk)| {
                let l = &mut me.views.lyrics;
                if l.path.as_deref() != Some(path.as_str()) {
                    return false;
                }
                l.refreshing = false;
                l.words.clear();
                l.savable = false;
                l.words_file = false;
                l.lines_from_words = false;
                match r {
                    Ok(Some(p)) => {
                        let source = serde_json::to_value(&p.source).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
                        let doc = p.words().and_then(parse_lyricsfile).unwrap_or_default();
                        let synced = p.synced.as_deref().map(parse_lrc).filter(|l| !l.is_empty());
                        l.lines_from_words = synced.is_none() && !doc.lines.is_empty();
                        l.words_file = p.words().is_some() && matches!(source.as_str(), "embedded" | "sidecar");
                        let lines = synced.unwrap_or_else(|| doc.lines.clone());
                        let plain = p.plain.clone().or(doc.plain.clone());
                        if source == "none" || (plain.is_none() && lines.is_empty()) {
                            l.status = LyricsStatus::Empty;
                        } else {
                            if doc.has_words() {
                                l.words = doc.lines;
                            }
                            l.lines = lines;
                            l.plain = plain;
                            l.savable = source == "lrclib" && on_disk;
                            l.source = source;
                            l.status = LyricsStatus::Ready;
                            if l.savable && me.setting_or_default("lyrics_autosave") == "true" {
                                me.lyrics_save(path, true);
                            }
                        }
                    }
                    Ok(None) => l.status = LyricsStatus::Empty,
                    Err(e) => {
                        l.status = LyricsStatus::Error;
                        l.error = Some(e.full());
                    }
                }
                true
            },
        );
    }

    /// Export : paroles mot à mot inventées, en milieu de ligne, sans recherche en ligne.
    pub(crate) fn lyrics_preview(&mut self, mini: bool) {
        let line = |at: f64, words: &[&str]| LyricLine {
            at,
            text: words.concat().trim().to_string(),
            words: words.iter().enumerate().map(|(j, w)| LyricWord { at: at + j as f64 * 420., end: at + (j + 1) as f64 * 420., text: w.to_string() }).collect(),
            ..Default::default()
        };
        let words = vec![
            line(4_000., &["Les ", "néons ", "s'allument ", "sur ", "la ", "ville"]),
            line(8_000., &["Et ", "la ", "nuit ", "nous ", "tend ", "la ", "main"]),
            line(12_000., &["On ", "marche ", "au ", "rythme ", "des ", "pavés ", "mouillés"]),
            line(16_000., &["Jusqu'au ", "petit ", "matin"]),
            line(20_000., &["Garde ", "la ", "chanson ", "pour ", "demain"]),
        ];
        let lines = words.iter().map(|l| LyricLine { words: Vec::new(), ..l.clone() }).collect();
        // Le morceau de la file, pour que l'ouverture du volet ne relance pas de recherche.
        let path = self.data.player.path.clone().or_else(|| self.data.current_track().map(|t| t.path.clone())).unwrap_or_else(|| "demo".into());
        self.data.player.path = Some(path.clone());
        self.views.lyrics = LyricsState {
            path: Some(path),
            status: LyricsStatus::Ready,
            lines,
            words,
            source: "lrclib".into(),
            savable: true,
            ..Default::default()
        };
        self.data.player.position = 13.5;
        if mini {
            self.mini_update(MiniMsg::Toggle);
            self.mini_update(MiniMsg::Tab(MiniTab::Lyrics));
        } else {
            self.menu = Some(Menu::Lyrics);
        }
    }

    /// Écrit les paroles LRCLIB à côté du morceau ; `quiet` (enregistrement automatique) :
    /// sans message, sauf l'erreur dans le journal.
    pub(crate) fn lyrics_save(&mut self, path: String, quiet: bool) {
        if self.views.lyrics.saving || !self.views.lyrics.savable {
            return;
        }
        self.views.lyrics.saving = true;
        let format = SaveFormat::parse(&self.setting_or_default("lyrics_save_format"));
        let app = self.backend.app.clone();
        let request = path.clone();
        self.backend.call(
            async move { lyrics_command::save_lyrics(app.state(), request, format).await },
            move |me, r| {
                let mine = me.views.lyrics.path.as_deref() == Some(path.as_str());
                if mine {
                    me.views.lyrics.saving = false;
                }
                match r {
                    Ok(names) => {
                        if mine {
                            let l = &mut me.views.lyrics;
                            l.savable = false;
                            if !names.is_empty() {
                                l.source = "sidecar".into();
                                l.words_file |= names.iter().any(|n| n.ends_with(crate::core::audio_lyrics::sidecar::LYRICSFILE_EXT));
                            }
                        }
                        if !quiet {
                            match names.is_empty() {
                                true => me.toast(ToastKind::Info, t("lyrics.save_exists"), None),
                                false => me.toast(ToastKind::Success, t("lyrics.saved"), Some(names.join(" · "))),
                            }
                        }
                    }
                    Err(e) => {
                        log::warn!("Paroles non enregistrées pour {path} : {e}");
                        if !quiet {
                            me.toast_error(t("lyrics.save_failed"), e);
                        }
                    }
                }
                true
            },
        );
    }
}
