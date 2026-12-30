//! Événements du moteur : `emit`, demandes de la fenêtre, sortie.

use karbon_ui::{
    ui::prelude::*,
    window::WindowCommand,
};
use crate::models::app::ScanProgress;
use crate::models::app::Msg;
use crate::app::{Event, WindowRequest};
use super::*;

impl MusicApp {
    // ─── Événements du moteur ───────────────────────────────────────────────

    pub(crate) fn on_engine(&mut self, event: Event) -> bool {
        match event {
            Event::Emit { name, payload } => self.on_emit(&name, payload),
            // Seconde instance : comme « Afficher » du menu de l'icône.
            Event::Window(WindowRequest::Show) => {
                self.show_main_window();
                false
            }
            Event::Window(WindowRequest::Hide) => {
                self.hide_main_window();
                false
            }
            Event::Window(WindowRequest::Toggle) => {
                self.toggle_main_window();
                false
            }
            Event::Window(WindowRequest::CompactSize(..)) => false,
            Event::Exit(_) => {
                self.exiting = true;
                self.window_commands.push(WindowCommand::Exit);
                false
            }
            Event::Restart => {
                // Avant de lancer la nouvelle instance : elle prendrait le témoin pour un plantage.
                crate::core::system::gpu_sentinel::disarm();
                // Sinon la nouvelle instance passerait la main à celle-ci, qui se ferme.
                crate::app::platform::single_instance::release();
                crate::core::system::program::relaunch();
                self.exiting = true;
                self.window_commands.push(WindowCommand::Exit);
                false
            }
        }
    }

    pub(crate) fn on_emit(&mut self, name: &str, payload: serde_json::Value) -> bool {
        match name {
            "playback-preparing" => {
                self.data.player.preparing = payload.as_bool().unwrap_or(false);
                if !self.data.player.preparing {
                    self.seek_if_resumed();
                }
                true
            }
            "playback-failed" => self.resume_failed(payload.as_str().unwrap_or_default()),
            "audio-output-lost" => self.output_lost(&payload),
            "audio-output-yielded" => self.output_yielded(&payload),
            "network-player-lost" => {
                self.network_player_lost(payload.as_str().unwrap_or_default().to_string());
                true
            }
            "network-player-error" => {
                self.network_player_error(payload.as_str().unwrap_or_default().to_string());
                true
            }
            "podcast-error" | "server-play-error" | "cue-play-error" => {
                let title = if name == "server-play-error" { "servers.error_play" } else { "podcasts.error_play" };
                self.play_error(title, payload.as_str().unwrap_or_default());
                true
            }
            "playback-ended" => {
                let path = payload.as_str().unwrap_or("").to_string();
                self.on_track_ended(&path);
                true
            }
            "playback-pipeline" => {
                // Nul : le morceau part tel quel vers un lecteur réseau, qui le décode.
                self.data.player.pipeline = (!payload.is_null()).then_some(payload);
                true
            }
            "track-advanced" => {
                // Enchaînement sans blanc : le moteur est passé au morceau suivant.
                if let Some(path) = payload.as_str() {
                    // La suite annoncée d'abord (répétition comprise), sinon le morceau dans la file.
                    let next = self
                        .data
                        .following()
                        .filter(|(_, t)| t.path == path)
                        .or_else(|| self.data.upcoming().find(|(_, t)| t.path == path))
                        .map(|(i, _)| i);
                    self.data.player.announced_next = None;
                    if let Some(index) = next {
                        self.queue_moved_to(index);
                        // Chemin vidé : `restore_current_track` le repose et recharge la fiche
                        // audio, la durée et les contrôles média (sinon la ligne d'état reste vide).
                        self.data.player.path = None;
                        self.data.player.position = 0.;
                        self.data.player.advanced_at = Some(std::time::Instant::now());
                        self.data.player.audio = None;
                        self.restore_current_track();
                        // Enchaîné sans blanc : une écoute comme une autre (historique, compteurs).
                        self.listen_started();
                    } else {
                        log::warn!("⏭  Morceau enchaîné absent de la file : {path}");
                    }
                }
                true
            }
            "rescan-start" | "import-start" => {
                let import = name.starts_with("import");
                self.data.scan = Some(ScanProgress {
                    label: if import { "Import" } else { "Scan" }.into(),
                    import,
                    library_id: payload.get("library_id").and_then(|v| v.as_i64()),
                    directory: payload.get("directory").and_then(|v| v.as_str()).unwrap_or_default().into(),
                    started: Some(std::time::Instant::now()),
                    ..Default::default()
                });
                // Fenêtre des dossiers ouverte : le dossier ajouté y paraît tout de suite, « en cours ».
                if let Some(f) = self.views.library_folders.as_mut() {
                    f.importing = payload.get("directory").and_then(|v| v.as_str()).map(String::from);
                    self.library_folders_load();
                }
                true
            }
            "import-listing" => {
                let scan = self.data.scan.get_or_insert_with(|| ScanProgress {
                    label: "Import".into(),
                    import: true,
                    started: Some(std::time::Instant::now()),
                    ..Default::default()
                });
                scan.listing = true;
                scan.found = payload.get("found").and_then(|v| v.as_i64()).unwrap_or(0);
                if let Some(dir) = payload.get("directory").and_then(|v| v.as_str()) {
                    scan.directory = dir.into();
                }
                true
            }
            "batch-progress" | "batch-done" => self.batch_event(name, &payload),
            "artist-check-progress" | "artist-check-done" => self.artist_event(name, &payload),
            "rescan-progress" | "import-progress" => {
                let current = payload.get("current").and_then(|v| v.as_i64()).unwrap_or(0);
                let total = payload.get("total").and_then(|v| v.as_i64()).unwrap_or(0);
                let scan = self.data.scan.get_or_insert_with(|| ScanProgress {
                    started: Some(std::time::Instant::now()),
                    ..Default::default()
                });
                scan.current = current;
                scan.total = total;
                scan.listing = false;
                let text = |k: &str| payload.get(k).and_then(|v| v.as_str()).map(str::to_string);
                if let Some(file) = text("file_name") {
                    scan.file_name = file;
                }
                if let Some(dir) = text("directory") {
                    scan.directory = dir;
                }
                if name.starts_with("import") {
                    scan.import = true;
                    scan.added = payload.get("added").and_then(|v| v.as_i64()).unwrap_or(scan.added);
                    if scan.library_id.is_none() {
                        scan.library_id = payload.get("library_id").and_then(|v| v.as_i64());
                    }
                }
                true
            }
            "rescan-complete" | "import-complete" => {
                self.data.scan = None;
                if let Some(f) = self.views.library_folders.as_mut() {
                    f.importing = None;
                    self.library_folders_load();
                }
                if let Some(assets) = self.assets.as_mut() {
                    assets.covers.forget_failures();
                }
                self.load_profile_data();
                // Réglages › Stockage : les noms douteux arrivés avec le scan, vérifiés en arrière-plan.
                if self.data.flag("artist_check_auto") {
                    self.artist_check_start();
                }
                true
            }
            "smtc-command" | "cli-command" => self.remote_command(payload.as_str().unwrap_or("")),
            "global-hotkey" => self.global_hotkey_event(&payload),
            "amp-remote-state" => self.amp_remote_refresh(),
            "amp-remote-cover" => self.amp_remote_cover(),
            "systeme-veille" => {
                if payload.as_bool() == Some(true) && self.playing() {
                    self.toggle_play();
                }
                true
            }
            "library-dirs-unavailable" => self.library_unavailable(&payload),
            "playlists-found" => {
                self.playlists_found(&payload);
                true
            }
            "artist-image-ready" => {
                let id = payload["artist_id"].as_str().unwrap_or_default().to_string();
                let path = payload["image_url"].as_str().unwrap_or_default().to_string();
                self.artist_portrait_ready(&id, &path);
                if let Some(f) = self.data.fetches.iter_mut().find(|f| f.kind == crate::models::library::FetchKind::Portraits) {
                    f.found += 1;
                }
                true
            }
            "album-cover-progress" | "album-cover-ready" | "album-cover-complete" | "artist-image-progress" | "artist-image-complete" => {
                self.fetch_event(name, &payload)
            }
            "radio-titles-updated" => {
                self.radio_titles_reload();
                false
            }
            "offline-changed" => {
                self.offline_load();
                false
            }
            "podcasts-updated" | "radios-recent-updated" | "library-rechecked" => {
                self.load_profile_data();
                true
            }
            other => {
                log::debug!("Événement non traité par l'interface : {other} {payload}");
                self.data.last_event = Some(other.to_string());
                false
            }
        }
    }

    /// Commande venue des touches multimédia du système ou de la ligne de commande.
    pub(crate) fn remote_command(&mut self, command: &str) -> bool {
        let msg = match command {
            "play" if !self.playing() => Msg::TogglePlay,
            "pause" if self.playing() => Msg::TogglePlay,
            "toggle" => Msg::TogglePlay,
            "next" => Msg::Next,
            "previous" => Msg::Previous,
            "stop" => Msg::Stop,
            "quit" => Msg::Quit,
            _ => return false,
        };
        self.update(msg)
    }
}
