//! Les pages de réglages : ce que chacune charge à l'ouverture et la réponse aux messages.

use crate::mapper::settings::*;
use crate::models::app::Msg;
use crate::models::settings::SettingsMsg;
use crate::app::music_app::MusicApp;
use crate::models::app::Route;
use crate::models::app::SettingsPage;
use crate::commands::app::settings_command;

impl MusicApp {
    /// À l'ouverture d'une page : ce qu'elle lit du moteur.
    pub(crate) fn settings_open(&mut self, page: SettingsPage) {
        self.views.settings.show_tabs = std::mem::take(&mut self.views.settings.tabs_asked);
        match page {
            SettingsPage::Audio => self.settings_audio_load(),
            SettingsPage::Network => self.settings_network_load(),
            SettingsPage::Servers => {
                self.settings_server_update(crate::models::settings::ServerMsg::Discover);
            }
            SettingsPage::Online => self.settings_online_load(),
            SettingsPage::Remote => self.settings_remote_load(),
            _ => {}
        }
    }

    pub(crate) fn settings_update(&mut self, msg: SettingsMsg) -> bool {
        match msg {
            SettingsMsg::Search(v) => self.views.settings.search = v,
            SettingsMsg::Fold(k) => {
                if !self.views.settings.replies.remove(k) {
                    self.views.settings.replies.insert(k);
                }
            }
            SettingsMsg::FoldAll(fold) => {
                let Route::Settings(page) = self.route().clone() else { return false };
                let keys: Vec<&'static str> = self.settings_view(page).groups.iter().filter_map(|g| g.fold).collect();
                for k in keys {
                    if fold {
                        self.views.settings.replies.insert(k);
                    } else {
                        self.views.settings.replies.remove(k);
                    }
                }
            }
            SettingsMsg::Restore => {
                let Route::Settings(page) = self.route().clone() else { return false };
                let Some(section) = SECTIONS.iter().find(|s| s.0 == page) else { return false };
                for k in section.6 {
                    let def = default_setting(k);
                    if self.data.setting(k).is_some_and(|v| v != def) {
                        self.set_setting(k, def);
                        if *k == "language" {
                            crate::app::resources::translations::set_language(def);
                            self.tray_refresh();
                        }
                    }
                }
            }
            SettingsMsg::Toggle(key) => {
                let on = self.setting_or_default(key) == "true";
                // Les effets propres à chaque clé (sortie exclusive, podcasts…) : `ToggleSetting`.
                return self.handle(Msg::ToggleSetting(key, on));
            }
            SettingsMsg::ClearHistory(kind, ok) => return self.settings_clear_history(kind, ok),
            SettingsMsg::Scrobble(m) => return self.settings_scrobble_update(m),
            m @ (SettingsMsg::ShortcutEdit(_)
            | SettingsMsg::ShortcutReset(_)
            | SettingsMsg::ShortcutResetAll
            | SettingsMsg::GlobalEdit(_)
            | SettingsMsg::GlobalClear(_)
            | SettingsMsg::GlobalConfigure) => {
                return self.settings_shortcut_update(m);
            }
            m @ (SettingsMsg::GuideMode(_) | SettingsMsg::GuideStep(_) | SettingsMsg::GuideTerm(_) | SettingsMsg::LicenseToggle | SettingsMsg::OpenUrl(_)) => {
                return self.settings_help_update(m);
            }
            SettingsMsg::Storage(task) => return self.settings_storage_update(task),
            SettingsMsg::Server(m) => return self.settings_server_update(m),
            SettingsMsg::BackupReplace => return self.backup_replace(),
            SettingsMsg::BackupConfirm => return self.backup_confirm(),
            m @ (SettingsMsg::AmpSearch | SettingsMsg::AmpSelect(_)) => return self.settings_remote_update(m),
            SettingsMsg::AirplayForget => return self.airplay_forget(),
            m @ (SettingsMsg::DlnaToggle | SettingsMsg::DlnaName(_) | SettingsMsg::DlnaPort(_) | SettingsMsg::DlnaSave) => {
                return self.settings_network_update(m);
            }
            m @ (SettingsMsg::RefreshDevices | SettingsMsg::Exclusive(_) | SettingsMsg::Quality(_) | SettingsMsg::ReplayGain(_) | SettingsMsg::DacTest) => {
                return self.settings_audio_update(m);
            }
            SettingsMsg::AccentPicker => self.views.settings.accent_open = !self.views.settings.accent_open,
            SettingsMsg::AccentColor(m) => return self.accent_color(m),
            SettingsMsg::Set(key, value) => {
                if key == "accent_color" {
                    self.views.settings.accent_open = false;
                }
                self.set_setting(key, value.clone());
                if key == "language" {
                    crate::app::resources::translations::set_language(&value);
                    self.tray_refresh();
                }
            }
        }
        true
    }
}

impl MusicApp {
    pub(crate) fn set_setting(&mut self, key: &str, value: impl Into<String>) {
        let value = value.into();
        // Lancement au démarrage : l'entrée du système suit le réglage.
        if key == crate::core::system::autostart::KEY {
            let enabled = value == "true";
            crate::app::platform::runtime::spawn_blocking(move || {
                if let Err(e) = crate::core::system::autostart::set(enabled) {
                    log::warn!("Lancement au démarrage : {e}");
                }
            });
        }
        self.data.settings.insert(key.to_string(), value.clone());
        // Réglages lus par le moteur : appliqués tout de suite, pas au prochain lancement.
        match key {
            "gapless" => crate::commands::audio::audio_command::set_gapless(value == "true"),
            "release_output_on_pause" => crate::commands::audio::audio_command::set_release_on_pause(value == "true"),
            "multichannel_dsd" => crate::commands::audio::audio_command::set_multichannel_dsd(Some(&value)),
            "system_media_controls" => {
                self.data.player.media_unavailable = false;
                self.media_controls_sync();
            }
            "preferred_quality" => {
                self.data.versions.policy = self.version_policy();
                self.versions_refresh();
            }
            "merge_versions" => self.load_library_data(),
            "global_hotkeys" | "global_shortcuts" => self.global_hotkeys_sync(),
            // Paroles rechargées pour suivre le réglage.
            "lyrics_synced_only" => {
                self.views.lyrics.path = None;
                self.lyrics_sync();
            }
            _ => {}
        }
        let app = self.backend.app.clone();
        let key = key.to_string();
        self.backend.fire(async move {
            if let Err(e) = settings_command::set_setting(app.state(), key.clone(), value).await {
                log::warn!("Réglage {key} : {e}");
            }
        });
    }
}
