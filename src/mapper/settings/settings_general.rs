use crate::app::music_app::MusicApp;
use karbon_ui::intl::{t, t_with};
use crate::mapper::settings::matches;
use crate::models::settings::Control;
use crate::models::settings::OptionGroup;
use crate::models::settings::OptionRow;
use crate::models::settings::{Ghost, SettingsMsg};
use crate::models::app::Msg;

impl MusicApp {
    pub(crate) fn settings_general(&self) -> Vec<OptionGroup> {
        let system = if cfg!(target_os = "macos") {
            "macOS"
        } else if cfg!(target_os = "linux") {
            "Linux"
        } else {
            "Windows"
        };
        let txt = |key: &str| t(&format!("settings.{key}")).replace("{os}", system);
        let search = &self.views.settings.search;
        let language = OptionRow::new(
            "language",
            t("settings.language"),
            t("settings.language_desc"),
            Control::Select(
                "language",
                self.setting_or_default("language"),
                [("fr", "Français"), ("en", "English"), ("es", "Español"), ("de", "Deutsch"), ("it", "Italiano"), ("zh", "简体中文"), ("ru", "Русский")]
                    .into_iter()
                    .map(|(v, l)| (v.to_string(), l.to_string()))
                    .collect(),
            ),
        );
        let mut thresholds = vec![("auto".to_string(), t("settings.listen_threshold_auto"))];
        thresholds.extend(["25", "50", "75", "80", "90"].map(|n| (n.to_string(), t_with("settings.listen_threshold_pct", &[("n", n)]))));
        let threshold = OptionRow::new(
            "listen_threshold",
            t("settings.listen_threshold"),
            t("settings.listen_threshold_desc"),
            Control::Select("listen_threshold", self.setting_or_default("listen_threshold"), thresholds),
        );
        let formats = ["lrc", "lyricsfile", "both"].map(|f| (f.to_string(), txt(&format!("lyrics_format_{f}")))).to_vec();
        let save_format = OptionRow::new(
            "lyrics_save_format",
            txt("lyrics_save_format"),
            txt("lyrics_save_format_desc"),
            Control::Select("lyrics_save_format", self.setting_or_default("lyrics_save_format"), formats),
        );
        let recent_off = self.setting_or_default("search_recent") != "true";
        let styles = ["list", "tiles"].map(|v| (v.to_string(), txt(&format!("search_recent_style_{v}")))).to_vec();
        let style = OptionRow::new(
            "search_recent_style",
            txt("search_recent_style"),
            txt("search_recent_style_desc"),
            Control::Select("search_recent_style", self.setting_or_default("search_recent_style"), styles),
        )
        .disabled(recent_off);
        let counts = ["3", "5", "10"].map(|v| (v.to_string(), v.to_string())).to_vec();
        let count = OptionRow::new(
            "search_recent_count",
            txt("search_recent_count"),
            txt("search_recent_count_desc"),
            Control::Select("search_recent_count", self.setting_or_default("search_recent_count"), counts),
        )
        .disabled(recent_off);
        let clear = OptionRow::new(
            "search_recent_clear",
            t("search.clear_history"),
            t("search.clear_history_desc"),
            Control::Buttons(vec![Ghost::new(
                "material-symbols:history-off-rounded",
                t("search.clear_history_short"),
                Msg::Settings(SettingsMsg::ClearHistory("search", false)),
            )
            .danger()]),
        );
        let row = |key: &'static str, title: &str, desc: &str, words: &str| self.toggle_row(key, txt(title), txt(desc), words);
        vec![
            self.option_group(
                "language",
                None,
                None,
                None,
                vec![matches(search, &language.title, &language.desc, "language langue").then_some(language)],
            ),
            self.option_group(
                "startup",
                Some(txt("group_startup")),
                Some(txt("group_startup_hint")),
                Some("general-0"),
                vec![
                    row("auto_start", "autostart", "autostart_desc", ""),
                    row("check_updates", "check_updates", "check_updates_desc", "mise à jour update version"),
                    row("beta_updates", "beta_updates", "beta_updates_desc", "bêta beta préversion mise à jour update")
                        .map(|r| OptionRow { disabled: self.setting_or_default("check_updates") != "true", ..r }),
                    row("minimize_to_tray", "tray", "tray_desc", "tray"),
                    row("scan_on_startup", "scan_on_startup", "scan_on_startup_desc", "scan"),
                    row("play_on_start", "play_on_start", "play_on_start_desc", "lecture automatique autoplay /play"),
                ],
            ),
            self.option_group(
                "playback",
                Some(txt("group_playback")),
                Some(txt("group_playback_hint")),
                Some("general-1"),
                vec![
                    row("single_click_play", "single_click_play", "single_click_play_desc", ""),
                    row("resume_playback", "resume_playback", "resume_playback_desc", ""),
                    row("gapless", "gapless", "gapless_desc", "gapless"),
                    row(crate::controller::player::endless::KEY, "endless_play", "endless_play_desc", "autoplay radio mix suite continue infini endless"),
                    row("prevent_sleep", "prevent_sleep", "prevent_sleep_desc", "veille sleep suspend"),
                    matches(search, &threshold.title, &threshold.desc, "écoute compteur pourcentage play count").then_some(threshold),
                ],
            ),
            self.option_group(
                "system",
                Some(txt("group_system")),
                Some(txt("group_system_hint")),
                Some("general-2"),
                vec![
                    row("system_media_controls", "system_media_controls", "system_media_controls_desc", "smtc mpris"),
                    row("show_notifications", "notifications", "notifications_desc", ""),
                    row("show_whats_new_at_startup", "show_whats_new_at_startup", "show_whats_new_at_startup_desc", "nouveautés annonces démarrage lancement"),
                ],
            ),
            self.option_group(
                "lyrics",
                Some(txt("group_lyrics")),
                Some(txt("group_lyrics_hint")),
                Some("general-3"),
                vec![
                    row("lyrics_word_sync", "lyrics_word_sync", "lyrics_word_sync_desc", "paroles lyrics karaoké mot word lyricsfile"),
                    row("lyrics_autosave", "lyrics_autosave", "lyrics_autosave_desc", "paroles lyrics lrclib lrc enregistrer save"),
                    matches(search, &save_format.title, &save_format.desc, "paroles lyrics lrc lyricsfile yaml format fichier").then_some(save_format),
                    row("lyrics_synced_only", "lyrics_synced_only", "lyrics_synced_only_desc", "paroles lyrics synchronisées synced texte brut plain"),
                ],
            ),
            self.option_group(
                "search",
                Some(txt("group_search")),
                Some(txt("group_search_hint")),
                Some("general-4"),
                vec![
                    row("search_recent", "search_recent", "search_recent_desc", "recherche récent historique search recent history"),
                    self.keep(style, "recherche liste vignettes affichage search list tiles"),
                    self.keep(count, "recherche nombre éléments search count"),
                    self.keep(clear, "recherche historique effacer search history clear"),
                ],
            ),
        ]
    }
}
