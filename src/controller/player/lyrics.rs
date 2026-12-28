use crate::models::player::*;
use crate::app::music_app::MusicApp;
use crate::helper::lrc::parse_lrc;
use crate::helper::lyricsfile::parse_lyricsfile;
use crate::mapper::player::lyrics_offset::{seek_target, OFFSETS_KEY};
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
                let synced_only = me.setting_or_default("lyrics_synced_only") == "true";
                let l = &mut me.views.lyrics;
                if l.path.as_deref() != Some(path.as_str()) {
                    return false;
                }
                l.refreshing = false;
                l.words.clear();
                l.savable = false;
                l.words_file = false;
                l.lines_from_words = false;
                l.words_online = false;
                l.plain_hidden = false;
                match r {
                    Ok(Some(p)) => {
                        let source = serde_json::to_value(&p.source).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
                        let doc = p.words().and_then(parse_lyricsfile).unwrap_or_default();
                        let synced = p.synced.as_deref().map(parse_lrc).filter(|l| !l.is_empty());
                        l.lines_from_words = synced.is_none() && !doc.lines.is_empty();
                        l.words_file = p.words().is_some() && matches!(source.as_str(), "embedded" | "sidecar");
                        let lines = synced.unwrap_or_else(|| doc.lines.clone());
                        let plain = p.plain.clone().or(doc.plain.clone());
                        // Mots du fichier, sinon ceux de LRCLIB posés sur ses lignes (#70).
                        let words = p.shown_words().and_then(parse_lyricsfile).filter(|d| d.has_words()).map(|d| d.lines).unwrap_or_default();
                        if source == "none" || (plain.is_none() && lines.is_empty()) {
                            l.status = LyricsStatus::Empty;
                        } else if synced_only && lines.is_empty() && words.is_empty() {
                            l.status = LyricsStatus::Empty;
                            l.plain_hidden = true;
                        } else {
                            l.words = words;
                            l.words_online = p.words_online;
                            l.lines = lines;
                            l.plain = plain;
                            l.savable = (source == "lrclib" || p.words_online) && on_disk;
                            l.source = source;
                            l.status = LyricsStatus::Ready;
                            if p.words_lookup {
                                me.lyrics_lookup_words(path.clone(), on_disk);
                            }
                            if me.lyrics_autosave_wanted() {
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

    /// Mot à mot de LRCLIB pour des paroles du fichier, cherché après leur affichage ; posé
    /// sur les lignes déjà là s'il arrive, puis enregistré si le réglage le veut.
    fn lyrics_lookup_words(&mut self, path: String, on_disk: bool) {
        let app = self.backend.app.clone();
        let request = path.clone();
        self.backend.call(
            async move { lyrics_command::lookup_words(app.state(), request).await },
            move |me, r| {
                let words = match r {
                    Ok(Some(p)) if p.words_online => p.shown_words().and_then(parse_lyricsfile).map(|d| d.lines).unwrap_or_default(),
                    Ok(_) => return false,
                    Err(e) => {
                        log::warn!("Mot à mot LRCLIB non cherché pour {path} : {e}");
                        return false;
                    }
                };
                let l = &mut me.views.lyrics;
                if l.path.as_deref() != Some(path.as_str()) || l.status != LyricsStatus::Ready || words.is_empty() || !l.words.is_empty() {
                    return false;
                }
                l.words = words;
                l.words_online = true;
                l.savable = on_disk;
                if me.lyrics_autosave_wanted() {
                    me.lyrics_save(path, true);
                }
                true
            },
        );
    }

    /// Enregistrement automatique : des paroles LRCLIB, ou les mots LRCLIB de paroles du
    /// fichier si le format choisi garde les mots.
    fn lyrics_autosave_wanted(&self) -> bool {
        let l = &self.views.lyrics;
        l.savable && self.setting_or_default("lyrics_autosave") == "true" && (!l.words_online || self.setting_or_default("lyrics_save_format") != "lrc")
    }

    /// Export : paroles mot à mot inventées, en milieu de ligne, sans recherche en ligne.
    /// `case` : `file` (lignes d'un `.lrc`, mots de LRCLIB), `hidden` (texte brut masqué).
    pub(crate) fn lyrics_preview(&mut self, mini: bool, case: &str) {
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
        match case {
            "file" => {
                self.views.lyrics.source = "sidecar".into();
                self.views.lyrics.words_online = true;
            }
            "hidden" => self.views.lyrics = LyricsState { path: self.views.lyrics.path.take(), status: LyricsStatus::Empty, plain_hidden: true, ..Default::default() },
            "more" => self.views.lyrics_menu = true,
            _ => {}
        }
        self.data.player.position = 13.5;
        if mini {
            self.mini_update(MiniMsg::Toggle);
            self.mini_update(MiniMsg::Tab(MiniTab::Lyrics));
        } else {
            self.menu = Some(Menu::Lyrics);
        }
    }

    /// Va au début d'une ligne cliquée (`at` en ms).
    pub(crate) fn lyrics_seek(&mut self, at: f64) {
        self.seek(seek_target(at, self.lyrics_offset()) / 1000.);
        self.views.lyrics.clicked = Some(at);
    }

    /// Décalage des paroles pour la sortie qui joue ; enregistré au relâchement.
    pub(crate) fn lyrics_offset_update(&mut self, message: LyricsOffsetMsg) -> bool {
        match message {
            LyricsOffsetMsg::Slide(ms) => {
                let all = self.lyrics_offsets_with(ms);
                self.data.settings.insert(OFFSETS_KEY.into(), all);
            }
            LyricsOffsetMsg::Set(ms) => {
                let all = self.lyrics_offsets_with(ms);
                self.set_setting(OFFSETS_KEY, all);
            }
        }
        true
    }

    /// Écrit les paroles LRCLIB à côté du morceau ; `quiet` (enregistrement automatique) :
    /// sans message, sauf l'erreur dans le journal.
    pub(crate) fn lyrics_save(&mut self, path: String, quiet: bool) {
        if self.views.lyrics.saving || !self.views.lyrics.savable {
            return;
        }
        self.views.lyrics.saving = true;
        // Mots de LRCLIB sur des paroles du fichier : seul le Lyricsfile est à écrire.
        let format = match self.views.lyrics.words_online {
            true => SaveFormat::Lyricsfile,
            false => SaveFormat::parse(&self.setting_or_default("lyrics_save_format")),
        };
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
                            if !names.is_empty() && l.words_online {
                                // Mots posés à côté des lignes du fichier, qui restent les mêmes.
                                l.words_online = false;
                                l.words_file = true;
                            } else if !names.is_empty() {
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
