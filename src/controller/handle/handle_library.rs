//! Messages des sources et de la bibliothèque : serveurs, onglets, ajout de musique,
//! sorties audio, réseau, réglages, historique.

use chrono::Utc;
use crate::models::app::Msg;
use crate::models::app::Route;
use crate::models::app::Section;
use crate::models::app::SettingsPage;
use crate::models::home::ViewModel;
use crate::commands::audio::wasapi_command;
use crate::commands::online::{podcast_command, radio_command};
use crate::commands::playback::{recent_command, volume_command};
use crate::app::music_app::*;

impl MusicApp {
    /// Suite de `handle_player` : sources, bibliothèques, sorties, réglages.
    pub(crate) fn handle_library(&mut self, message: Msg) -> bool {
        match message {
            Msg::ChooseSource(i) => {
                self.source = i;
                self.menu = None;
                let vm = ViewModel::build(&self.data, self.route(), self.source, Utc::now());
                let source = vm.sources.get(i).and_then(|s| s.id);
                // Source sans bibliothèque : l'ancienne se ferme, ses pages avec (#97).
                let target = crate::mapper::library::library_scope::library_in_source(&self.data.libraries, self.data.library_id, source);
                if target != self.data.library_id {
                    self.data.library_id = target;
                    self.load_library_data();
                    if target.is_none() && self.route().section().is_some() {
                        self.history.push(Route::Home);
                    }
                    self.load_page();
                }
                self.load_playlists();
                self.load_recent();
            }
            Msg::ChooseLibrary(id) => {
                self.menu = None;
                if self.data.library_id != Some(id) {
                    self.data.library_id = Some(id);
                    self.load_library_data();
                    self.load_page();
                }
            }
            Msg::TabPlacement(p) => {
                self.set_setting(
                    "library_tabs_position",
                    match p {
                        0 => "sidebar",
                        1 => "top",
                        _ => "both",
                    },
                );
            }
            Msg::ToggleTab(i) => {
                let Some((_, key, ..)) = Section::ALL.get(i) else {
                    return false;
                };
                self.toggle_library_tab(key);
            }
            Msg::HideOpen => {
                self.set_setting("show_open_buttons", "false");
                self.menu = None;
            }
            Msg::ToggleShortcut(i) => {
                let key = if i == 0 { "show_liked_in_playlists" } else { "show_recent_in_playlists" };
                let on = self.data.flag_default_on(key);
                self.set_setting(key, if on { "false" } else { "true" });
            }
            Msg::Rescan => self.rescan(),
            Msg::StopFetch(kind) => return self.fetch_cancel(kind),
            Msg::StopScan => {
                let Some(scan) = self.data.scan.as_mut() else {
                    return false;
                };
                scan.stopping = true;
                crate::commands::library::library_command::cancel_task("import".into());
            }
            Msg::AddDirectory => self.ask(crate::models::layout::Choice::PageImport { folder: true }),
            Msg::AddFiles => self.ask(crate::models::layout::Choice::PageImport { folder: false }),
            Msg::OpenFile => self.ask(crate::models::layout::Choice::PlayFile),
            Msg::Ask(choice) => self.ask(choice),
            Msg::OpenFolder => self.ask(crate::models::layout::Choice::PlayFolder),
            Msg::AddMusic => self.ask_import(self.import_library_id(), true, true),

            Msg::ChooseOutput(i) => {
                self.menu = None;
                let Some(device) = self.data.devices.get(i).map(|d| d.name.clone()) else {
                    return false;
                };
                for (j, d) in self.data.devices.iter_mut().enumerate() {
                    d.is_selected = i == j;
                }
                if self.data.network.selected.is_some() {
                    self.network_choose(None, Some(device));
                } else {
                    self.backend.fire(async move { volume_command::set_device(Some(device)).await });
                }
            }
            Msg::SearchNetworkPlayers => self.network_search(),
            Msg::ChooseNetworkPlayer(i) => {
                let Some(id) = crate::mapper::player::outputs::network_devices(&self.data).get(i).map(|d| d.id.clone()) else {
                    return false;
                };
                self.network_choose(Some(id), None);
            }
            Msg::ToggleExclusive => {
                let on = !self.data.flag("wasapi_exclusive");
                self.set_setting("wasapi_exclusive", if on { "true" } else { "false" });
                wasapi_command::set_wasapi_exclusive_preference(on);
            }
            Msg::ToggleDop => {
                let on = !self.data.flag("dsd_dop");
                self.set_setting("dsd_dop", if on { "true" } else { "false" });
                wasapi_command::set_dop_preference(on);
            }
            Msg::ToggleNetwork(i) => {
                let key = ["network_players", "airplay", "airplay2", "dlna_enabled"][i.min(3)];
                // AirPlay 2 dépend d'AirPlay.
                if key == "airplay2" && !self.data.flag("airplay") {
                    return false;
                }
                let on = !self.data.flag(key);
                self.set_setting(key, if on { "true" } else { "false" });
                match i {
                    0 => self.network_family_toggled("upnp", on),
                    1 => self.network_family_toggled("airplay", on),
                    2 => self.network_family_toggled("airplay2", on),
                    _ => {
                        let app = self.backend.app.clone();
                        self.backend.fire(async move {
                            let _ = if on {
                                crate::commands::network::dlna_command::dlna_start(app.state()).await
                            } else {
                                crate::commands::network::dlna_command::dlna_stop(app.state()).await
                            };
                        });
                    }
                }
            }

            Msg::PlayPage(index) => {
                let Some(page) = self.data.page.as_ref().filter(|p| p.route == *self.history.current()) else {
                    return false;
                };
                let queue = page.queue.clone();
                let Some(path) = queue.get(index).map(|t| t.path.clone()) else {
                    return false;
                };
                self.play_list(queue, &path);
            }
            Msg::PlayRadio(id) => self.play_radio(id),
            Msg::ToggleSetting(key, default_on) => {
                let on = if default_on { self.data.flag_default_on(key) } else { self.data.flag(key) };
                let next = !on;
                self.set_setting(key, if next { "true" } else { "false" });
                match key {
                    "sidebar_collapsed" => self.sidebar_collapsed = next,
                    "wasapi_exclusive" => crate::commands::audio::wasapi_command::set_wasapi_exclusive_preference(next),
                    "dsd_dop" => crate::commands::audio::wasapi_command::set_dop_preference(next),
                    "podcasts" => podcast_command::set_podcasts_enabled(next),
                    "radios" => radio_command::set_radios_enabled(next),
                    "amp_remote" => {
                        let app = self.backend.app.clone();
                        self.backend.call(
                            async move { crate::commands::network::amp_remote_command::set_amp_remote_enabled(app.state(), next).await },
                            move |me, _| {
                                if next && matches!(me.route(), Route::Settings(SettingsPage::Remote)) {
                                    me.settings_remote_load();
                                }
                                true
                            },
                        );
                    }
                    // Historique coupé : effacé.
                    "search_recent" if !next => self.recent_clear_all(),
                    "network_players" => self.network_family_toggled("upnp", next),
                    "airplay" => self.network_family_toggled("airplay", next),
                    "airplay2" => self.network_family_toggled("airplay2", next),
                    "dlna_enabled" => {
                        let app = self.backend.app.clone();
                        self.backend.fire(async move {
                            let _ = if next {
                                crate::commands::network::dlna_command::dlna_start(app.state()).await
                            } else {
                                crate::commands::network::dlna_command::dlna_stop(app.state()).await
                            };
                        });
                    }
                    _ => {}
                }
            }
            Msg::Reveal(path) => {
                reveal(&path);
                return false;
            }
            Msg::RenewMixes => {
                self.data.mixes.clear();
                self.draw_mixes();
            }
            Msg::ClearHistory => {
                self.data.recent.clear();
                if let Some(profile) = self.data.profile_id() {
                    let app = self.backend.app.clone();
                    let source = self.source_id();
                    self.backend.fire(async move {
                        let _ = recent_command::clear_recent_files(app.state(), profile, source).await;
                    });
                }
            }
            _ => return false,
        }
        true
    }
}
