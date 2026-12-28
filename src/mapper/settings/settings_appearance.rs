use crate::models::settings::*;
use std::sync::OnceLock;
use crate::app::music_app::MusicApp;
use karbon_ui::ui::prelude::Color;
use crate::helper::color::hex;
use karbon_ui::intl::t;
use crate::core::system::eco_mode;
use crate::mapper::settings::segments;
use crate::mapper::settings::set_msg;
use crate::mapper::settings::toggle_msg;
use crate::models::settings::Card;
use crate::models::settings::Control;
use crate::models::settings::OptionGroup;
use crate::models::settings::OptionRow;
use crate::models::settings::Pill;
use crate::models::settings::Preview;
use crate::models::settings::Swatch;
use crate::models::app::Msg;
use crate::models::settings::SettingsMsg;
use crate::models::home::ViewModel;

/// Couleur et libellé ; la première est celle d'origine.
pub const ACCENTS: [(&str, &str); 10] = [
    ("#22c55e", "settings.accent_green"),
    ("#14b8a6", "settings.accent_teal"),
    ("#06b6d4", "settings.accent_cyan"),
    ("#3b82f6", "settings.accent_blue"),
    ("#6366f1", "settings.accent_indigo"),
    ("#a855f7", "settings.accent_purple"),
    ("#ec4899", "settings.accent_pink"),
    ("#ef4444", "settings.accent_red"),
    ("#f97316", "settings.accent_orange"),
    ("#f59e0b", "settings.accent_amber"),
];

/// Clé et libellé, dans l'ordre de référence.
pub const LIBRARY_TABS: [(&str, &str); 10] = [
    ("tracks", "library.tracks"),
    ("artists", "library.artists"),
    ("albums", "library.albums"),
    ("genres", "library.genres"),
    ("years", "library.years"),
    ("quality", "library.quality"),
    ("folders", "nav.folders"),
    ("mixes", "library.mixes"),
    ("playlists", "nav.playlists"),
    ("workshop", "workshop.short"),
];

/// Les mêmes onglets, dans l'ordre d'origine.
pub(crate) fn default_order(keys: &[&'static str]) -> Vec<&'static str> {
    LIBRARY_TABS.iter().map(|(k, _)| *k).filter(|k| keys.contains(k)).collect()
}

pub(crate) fn tab_label(key: &str) -> String {
    LIBRARY_TABS.iter().find(|(k, _)| *k == key).map(|(_, label)| t(label)).unwrap_or_default()
}

/// Un bouton masquable : réglage, libellé, icônes du vrai bouton.
type ShownSpec = (&'static str, &'static str, &'static [&'static str]);

/// Boutons qu'on peut masquer, par zone : clé de la ligne, titre, puis les boutons.
pub const SHOWN_BUTTONS: [(&str, &str, &[ShownSpec]); 5] = [
    (
        "buttons_home",
        "settings.buttons_home",
        &[("show_home_customize", "home.customize", &["material-symbols:tune-rounded"]), ("show_home_add_music", "home.add_music", &["lucide:plus"])],
    ),
    (
        "buttons_top",
        "settings.buttons_top",
        &[
            ("show_top_sidebar_toggle", "settings.buttons_sidebar_toggle", &["material-symbols:left-panel-close-outline-rounded"]),
            ("show_top_history", "settings.buttons_history", &["heroicons:chevron-left", "heroicons:chevron-right"]),
            ("show_top_search", "settings.shortcut_search", &["mynaui:search"]),
            ("show_sleep_timer", "sleep.title", &["tabler:alarm-snooze"]),
            ("show_whats_new_button", "whats_new.title", &["material-symbols:campaign-outline-rounded"]),
            ("show_theme_toggle", "settings.buttons_theme", &["tabler:moon"]),
            ("show_top_mini", "settings.mini_group", &["lucide:picture-in-picture-2"]),
            ("show_top_profile", "settings.buttons_profile", &["material-symbols:account-circle-outline"]),
        ],
    ),
    (
        "buttons_expanded",
        "settings.buttons_expanded",
        &[
            ("show_open_buttons", "settings.open_buttons", &["material-symbols:audio-file-outline-rounded", "material-symbols:create-new-folder-outline-rounded"]),
            ("show_expanded_library", "library_head.switch", &["material-symbols:hard-drive-outline"]),
            ("show_expanded_folders", "sidebar.library_folders", &["material-symbols:folder-open-outline-rounded"]),
            ("show_expanded_rescan", "sidebar.rescan", &["material-symbols:refresh-rounded"]),
            ("show_expanded_settings", "sidebar.settings", &["material-symbols:settings-outline-rounded"]),
        ],
    ),
    (
        "buttons_collapsed",
        "settings.buttons_collapsed",
        &[
            ("show_collapsed_library", "library_head.switch", &["material-symbols:hard-drive-outline"]),
            ("show_collapsed_folders", "sidebar.library_folders", &["material-symbols:folder-open-outline-rounded"]),
            ("show_collapsed_rescan", "sidebar.rescan", &["material-symbols:refresh-rounded"]),
            ("show_collapsed_profile", "menu.change_profil", &["material-symbols:account-circle-outline"]),
        ],
    ),
    (
        "buttons_player",
        "settings.buttons_player",
        &[
            ("show_player_like", "player.like", &["material-symbols-light:favorite-rounded"]),
            ("show_player_queue", "player.queue", &["material-symbols-light:queue-music-rounded"]),
            ("show_player_lyrics", "player.lyrics", &["material-symbols-light:lyrics-outline-rounded"]),
            ("show_player_add", "menu.add_to_playlist", &["material-symbols-light:playlist-add-rounded"]),
            ("show_player_loop", "loop.title", &["material-symbols-light:repeat-one-rounded"]),
            ("show_player_output", "player.output_name", &["material-symbols-light:speaker-outline-rounded"]),
        ],
    ),
];

/// Tailles de l'interface proposées, en pour cent.
pub const ZOOMS: [u32; 9] = [75, 80, 90, 100, 110, 125, 150, 175, 200];

/// Le zoom de l'interface n'est appliqué par karbon-ui que sous Windows pour l'instant.
pub fn zoom_supported() -> bool {
    cfg!(target_os = "windows")
}

/// `palettes` de `ThemePreview` : clair ou sombre.
pub fn theme_palette(light: bool) -> Palette {
    if light {
        Palette { sb: hex("#efece5"), ct: hex("#f6f4ef"), pl: hex("#ffffff"), plbd: hex("#e2ddd3"), bar: hex("#d8d3c8"), hero: Color::oklch(0.9, 0.04, 25.0, 1.0) }
    } else {
        Palette { sb: hex("#0f1211"), ct: hex("#0b0d0c"), pl: hex("#141816"), plbd: hex("#222222"), bar: hex("#2a312d"), hero: Color::oklch(0.32, 0.07, 25.0, 1.0) }
    }
}

/// Clé du sélecteur de l'accent.
const ACCENT_PICKER: u64 = 73;

/// « #rrggbb ».
pub(crate) fn valid_accent(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Calculé une fois par lancement.
pub(crate) fn light_effects() -> &'static (bool, Option<String>) {
    static AUTO: OnceLock<(bool, Option<String>)> = OnceLock::new();
    AUTO.get_or_init(|| {
        let r = crate::commands::app::system_command::get_light_effects_auto();
        (r.light, r.reason)
    })
}

impl MusicApp {
    /// Le sélecteur de l'accent personnalisé, s'il est ouvert, à la couleur en cours.
    pub(crate) fn accent_picker(&self) -> Option<karbon_ui::ui::prelude::Element> {
        use karbon_ui::ui::editor::{ColorPicker, EditorPalette};
        if !self.views.settings.accent_open {
            return None;
        }
        let setting = self.data.setting("accent_color").unwrap_or_default().to_lowercase();
        let current = if valid_accent(&setting) { setting } else { ACCENTS[0].0.to_string() };
        let rgb = u32::from_str_radix(&current[1..], 16).unwrap_or(0x22c55e);
        let rgb = [16, 8, 0].map(|s| ((rgb >> s) & 0xff) as f32 / 255.);
        let base = if self.dark.get() { EditorPalette::DARK } else { EditorPalette::LIGHT };
        let palette = EditorPalette { accent: hex(&current), row_height: 28., font_size: 13., ..base };
        let picker = ColorPicker::new(ACCENT_PICKER, rgb, &self.views.settings.accent_colors, |m| Msg::Settings(SettingsMsg::AccentColor(m)));
        Some(picker.height(140.).palette(palette).element())
    }

    /// La taille de l'interface choisie, ramenée à l'une de `ZOOMS`.
    pub(crate) fn zoom_percent(&self) -> u32 {
        let v: u32 = self.setting_or_default("interface_zoom").parse().unwrap_or(100);
        ZOOMS.into_iter().min_by_key(|z| z.abs_diff(v)).unwrap_or(100)
    }

    /// La taille voisine (`step` : +1 ou -1), ou 100 % pour `step` nul.
    pub(crate) fn zoom_step(&mut self, step: i32) -> bool {
        if !zoom_supported() {
            return false;
        }
        let i = ZOOMS.iter().position(|z| *z == self.zoom_percent()).unwrap_or(3) as i32;
        let next = if step == 0 { 100 } else { ZOOMS[(i + step).clamp(0, ZOOMS.len() as i32 - 1) as usize] };
        if next == self.zoom_percent() {
            return false;
        }
        self.set_setting("interface_zoom", next.to_string());
        true
    }

    /// `visible` : sans réglage en base, le défaut est « visible ».
    pub(crate) fn visible(&self, key: &str) -> bool {
        self.data.setting(key) != Some("false")
    }

    /// Barre de recherche du haut centrée (défaut) plutôt qu'à gauche (#88).
    pub(crate) fn search_centered(&self) -> bool {
        self.data.setting("top_search_align") != Some("left")
    }

    /// Barre dépliée : un menu « ⋯ » peut accueillir « Replier la barre ».
    pub(crate) fn sidebar_menu_shown(&self, vm: &ViewModel) -> bool {
        let local = !vm.current_source.id.is_some_and(|i| i > 0);
        local && (vm.open_buttons || (!vm.current_library.is_empty() && self.visible("show_expanded_library")))
    }

    /// Les clés retenues, dans l'ordre choisi ; abîmé ou vide, le défaut.
    pub(crate) fn library_tab_keys(&self) -> Vec<&'static str> {
        self.data.tab_keys()
    }

    /// L'onglet peut être masqué : il reste une section de bibliothèque sans lui.
    pub(crate) fn tab_hideable(&self, key: &str) -> bool {
        self.library_tab_keys().iter().any(|k| *k != key && crate::models::app::Section::from_key(k).is_some())
    }

    /// L'ordre des onglets a été changé : « Ordre par défaut » est proposé.
    pub(crate) fn tabs_reordered(&self) -> bool {
        let keys = self.library_tab_keys();
        default_order(&keys) != keys
    }

    pub(crate) fn settings_appearance(&self) -> Vec<OptionGroup> {
        let s = |k: &str| self.setting_or_default(k);
        let theme = s("theme");

        // ─── Thème ───
        let themes = [("auto", "settings.theme_auto"), ("light", "settings.theme_light"), ("dark", "settings.theme_dark")];
        let theme_cards = OptionRow::block(
            "theme",
            Control::Cards(
                3,
                themes
                    .iter()
                    .map(|(v, key)| Card { label: t(key), title: None, selected: theme == *v, msg: set_msg("theme", v), preview: Preview::Theme(v) })
                    .collect(),
            ),
        );
        let theme_words = format!("{} {} theme", t("settings.theme"), themes.iter().map(|(_, k)| t(k)).collect::<Vec<_>>().join(" "));
        let accent = s("accent_color").to_lowercase();
        let current_item = if valid_accent(&accent) { accent } else { ACCENTS[0].0.to_string() };
        let free = !ACCENTS.iter().any(|(h, _)| *h == current_item);
        let pills = ACCENTS
            .iter()
            .enumerate()
            .map(|(i, (h, key))| Swatch {
                color: hex(h),
                label: t(key),
                selected: current_item == *h,
                msg: set_msg("accent_color", if i == 0 { "" } else { h }),
            })
            .collect();
        let accent_row = OptionRow::new("accent", t("settings.accent"), t("settings.accent_desc"), Control::Accent(pills, free.then(|| hex(&current_item))));
        let contrast = if s("contrast") == "high" { "high" } else { "normal" };
        let contrast_row = OptionRow::new(
            "contrast",
            t("settings.contrast"),
            t("settings.contrast_desc"),
            Control::Segmented(segments("contrast", contrast, &[("normal", t("settings.contrast_normal")), ("high", t("settings.contrast_high"))]), false),
        );

        let zoom_row = OptionRow::new(
            "interface_zoom",
            t("settings.interface_zoom"),
            t("settings.interface_zoom_desc"),
            Control::Select("interface_zoom", self.zoom_percent().to_string(), ZOOMS.iter().map(|z| (z.to_string(), format!("{z} %"))).collect()),
        );

        // Mode économe : devant les réglages de fond et d'animation, qui gardent leur valeur.
        let eco = self.eco_mode();
        let (light, reason) = light_effects();
        let advised = (*light && !eco).then(|| t("settings.eco_mode_advised").replace("{reason}", reason.as_deref().unwrap_or("")));
        let eco_row = OptionRow::new(
            eco_mode::KEY,
            t("settings.eco_mode"),
            [Some(t("settings.eco_mode_desc")), advised].into_iter().flatten().collect::<Vec<_>>().join(" "),
            Control::Toggle(set_msg(eco_mode::KEY, if eco { "false" } else { "true" }), eco),
        );
        let eco_restart = (eco != eco_mode::boot()).then(|| {
            OptionRow::new(
                "eco_restart",
                t("settings.restart_now_title"),
                t(if eco { "settings.eco_mode_restart_on" } else { "settings.eco_mode_restart_off" }),
                Control::Buttons(vec![Ghost::new("ph:arrow-clockwise-bold", t("settings.restart_now"), Msg::Restart)]),
            )
        });
        let under_eco = |mut row: OptionRow| {
            if eco {
                row.disabled = true;
                row.desc = t("settings.eco_mode_overrides");
            }
            row
        };

        // ─── Barre latérale ───
        let open_it = s("show_open_buttons") == "true";
        let playlists = self.visible("show_sidebar_playlists");
        let albums = self.visible("show_pinned_albums");
        let artists = self.visible("show_pinned_artists");
        let bar = [
            ("show_sidebar_playlists", "settings.sidebar_playlists", "settings.sidebar_playlists_desc", playlists),
            ("show_pinned_albums", "settings.pinned_albums", "settings.pinned_albums_desc", albums),
            ("show_pinned_artists", "settings.pinned_artists", "settings.pinned_artists_desc", artists),
        ];

        // ─── Listes automatiques ───
        let favorites = self.visible("show_favorites");
        let lists: [(&str, &str, i32, bool, Vec<(&'static str, String)>); 2] = [
            ("playlist_page.liked_title", "material-symbols:favorite-rounded", 10, !favorites, vec![("show_liked_in_playlists", t("nav.playlists"))]),
            (
                "playlist_page.recent_title",
                "material-symbols:history-rounded",
                230,
                false,
                vec![("show_recent_in_playlists", t("nav.playlists")), ("show_recent_in_home", t("nav.home"))],
            ),
        ];
        let mut list_rows: Vec<Option<OptionRow>> = lists
            .into_iter()
            .map(|(title, icon, tint, disabled, places)| {
                let hidden = places.iter().all(|(k, _)| !self.visible(k));
                let desc = if disabled {
                    t("settings.liked_needs_favorites")
                } else if hidden {
                    t("settings.builtin_playlists_hidden_note")
                } else {
                    String::new()
                };
                let words = places.iter().map(|(_, l)| l.clone()).collect::<Vec<_>>().join(" ");
                let pills = places
                    .into_iter()
                    .map(|(k, label)| Pill { label, checked: self.visible(k) && !disabled, disabled, title: None, msg: toggle_msg(k) })
                    .collect();
                self.keep(OptionRow::new(icon, t(title), desc, Control::Pills(pills)).lead(icon, tint), &words)
            })
            .collect();
        list_rows.push(self.keep(
            OptionRow::new("show_favorites", t("settings.favorites"), t("settings.favorites_desc"), Control::Toggle(toggle_msg("show_favorites"), favorites)),
            "favoris coeur like heart",
        ));

        // ─── Navigation de la bibliothèque ───
        let placement = match s("library_tabs_position").as_str() {
            "sidebar" => "sidebar",
            "top" => "top",
            _ => "both",
        };
        let placements = [("sidebar", "settings.library_nav_sidebar"), ("top", "settings.library_nav_top"), ("both", "settings.library_nav_both")];
        let nav_cards = OptionRow::block(
            "library_nav",
            Control::Cards(
                3,
                placements
                    .iter()
                    .map(|(v, key)| Card { label: t(key), title: None, selected: placement == *v, msg: set_msg("library_tabs_position", v), preview: Preview::Library(v) })
                    .collect(),
            ),
        );
        let nav_words = format!(
            "{} {} {}",
            t("settings.library_nav"),
            t("settings.library_nav_hint"),
            placements.iter().map(|(_, k)| t(k)).collect::<Vec<_>>().join(" ")
        );
        let tabs_row = OptionRow::new("library_tabs", t("settings.tabs_order"), t("settings.tabs_order_note"), Control::Block("library-tabs"));
        let tab_words = LIBRARY_TABS.iter().map(|(_, k)| t(k)).collect::<Vec<_>>().join(" ");

        // ─── Boutons affichés ───
        let mut button_rows: Vec<Option<OptionRow>> = SHOWN_BUTTONS
            .iter()
            .enumerate()
            .map(|(i, (row, title, buttons))| {
                let shown = buttons
                    .iter()
                    .map(|(k, label, icons)| {
                        // J'aime suit le réglage des favoris.
                        let unliked = *k == "show_player_like" && !favorites;
                        // Le profil du haut reste : son menu mène aux réglages (#92).
                        let kept = *k == "show_top_profile";
                        ShownButton {
                            label: t(label),
                            icons,
                            wide: *row == "buttons_home",
                            checked: (self.visible(k) || kept) && !unliked,
                            disabled: unliked || kept,
                            title: if unliked {
                                Some(t("settings.liked_needs_favorites"))
                            } else {
                                kept.then(|| t("settings.buttons_keep_settings"))
                            },
                            msg: toggle_msg(k),
                        }
                    })
                    .collect();
                // La disposition actuelle de la barre latérale est signalée sur sa ligne.
                let current = (*row == "buttons_expanded" && !self.sidebar_collapsed) || (*row == "buttons_collapsed" && self.sidebar_collapsed);
                let desc = if i == 0 {
                    t("settings.buttons_note")
                } else if *row == "buttons_top" && !self.visible("show_top_sidebar_toggle") {
                    // Masqué, il passe dans la barre latérale (#89).
                    t("settings.buttons_sidebar_toggle_moved")
                } else if *row == "buttons_collapsed" && self.sidebar_empty_when_collapsed() {
                    // Rien à montrer : repliée, elle disparaît.
                    t("settings.buttons_collapsed_empty")
                } else if current {
                    t("settings.buttons_current")
                } else {
                    String::new()
                };
                let words = buttons.iter().map(|(_, l, _)| t(l)).collect::<Vec<_>>().join(" ");
                self.keep(OptionRow::new(row, t(title), desc, Control::Shown(shown)), &format!("{words} boutons buttons"))
            })
            .collect();
        // Alignement de la recherche, juste sous la barre du haut (#88).
        let align = if self.search_centered() { "center" } else { "left" };
        let align_row = OptionRow::new(
            "top_search_align",
            t("settings.top_search_align"),
            t("settings.top_search_align_desc"),
            Control::Segmented(
                segments("top_search_align", align, &[("center", t("settings.top_search_center")), ("left", t("settings.top_search_left"))])
                    .into_iter()
                    .zip(["lucide:align-center", "lucide:align-left"])
                    .map(|(choice, icon)| crate::models::app::Choice { icon: icon.into(), ..choice })
                    .collect(),
                false,
            ),
        );
        let top = SHOWN_BUTTONS.iter().position(|(row, ..)| *row == "buttons_top").map_or(button_rows.len(), |i| i + 1);
        button_rows.insert(top, self.keep(align_row, "recherche search centrer center gauche left aligner align"));

        // ─── Fenêtre : « Auto » montre le style du système détecté ───
        let (system, name) = if cfg!(target_os = "macos") {
            ("macos", "macOS")
        } else if cfg!(target_os = "linux") {
            ("linux", "Linux")
        } else {
            ("windows", "Windows")
        };
        let left = s("window_controls_position") == "left";
        let style = self.data.setting("window_controls_style").filter(|v| !v.is_empty()).unwrap_or("auto").to_string();
        let mut styles = vec![Card {
            label: t("settings.window_controls_auto"),
            title: Some(t("settings.window_controls_auto_hint").replace("{os}", name)),
            selected: style == "auto",
            msg: set_msg("window_controls_style", "auto"),
            preview: Preview::Window(system, left),
        }];
        styles.extend([("macos", "macOS"), ("windows", "Windows"), ("linux", "Linux")].map(|(v, l)| Card {
            label: l.into(),
            title: None,
            selected: style == v,
            msg: set_msg("window_controls_style", v),
            preview: Preview::Window(v, left),
        }));
        let position = OptionRow::new(
            "window_controls_position",
            t("settings.window_controls_position"),
            t("settings.window_controls_position_desc"),
            Control::Segmented(
                segments("window_controls_position", if left { "left" } else { "right" }, &[("left", t("settings.left")), ("right", t("settings.right"))]),
                false,
            ),
        );

        // ─── Lecteur ───
        let player_artists = if s("player_artists") == "album" { "album" } else { "track" };
        let artists_row = OptionRow::new(
            "player_artists",
            t("settings.player_artists"),
            t("settings.player_artists_desc"),
            Control::Segmented(
                segments("player_artists", player_artists, &[("track", t("settings.player_artists_track")), ("album", t("settings.player_artists_album"))]),
                false,
            ),
        );

        let pane = if s("now_playing_pane") == "blur" { "blur" } else { "stage" };
        let pane_row = OptionRow::new(
            "now_playing_pane",
            t("settings.now_playing_pane"),
            t("settings.now_playing_pane_desc"),
            Control::Segmented(segments("now_playing_pane", pane, &[("stage", t("settings.now_playing_pane_stage")), ("blur", t("settings.now_playing_pane_blur"))]), false),
        );

        let backdrop = if s("now_playing_backdrop") == "cover" { "cover" } else { "interface" };
        let backdrop_row = OptionRow::new(
            "now_playing_backdrop",
            t("settings.now_playing_backdrop"),
            t("settings.now_playing_backdrop_desc"),
            Control::Segmented(
                segments("now_playing_backdrop", backdrop, &[("interface", t("settings.now_playing_backdrop_interface")), ("cover", t("settings.now_playing_backdrop_cover"))]),
                false,
            ),
        );

        let motion = if s("now_playing_motion") == "fade" { "fade" } else { "shutters" };
        let motion_row = OptionRow::new(
            "now_playing_motion",
            t("settings.now_playing_motion"),
            t("settings.now_playing_motion_desc"),
            Control::Segmented(
                segments("now_playing_motion", motion, &[("shutters", t("settings.now_playing_motion_shutters")), ("fade", t("settings.now_playing_motion_fade"))]),
                false,
            ),
        );

        // ─── Mini-lecteur ───
        let mini = if s("mini_volume_layout") == "horizontal" { "horizontal" } else { "vertical" };
        let mini_row = OptionRow::new(
            "mini_volume_layout",
            t("settings.mini_volume_layout"),
            t("settings.mini_volume_layout_desc"),
            Control::Segmented(segments("mini_volume_layout", mini, &[("vertical", t("settings.vertical")), ("horizontal", t("settings.horizontal"))]), false),
        );

        // ─── Options expert ───
        // Mode de rendu : appliqué au prochain démarrage.
        let render = s(crate::core::system::render_mode::KEY);
        let render_mode = crate::core::system::render_mode::RenderMode::parse_or_auto(Some(&render));
        let pending = render_mode != crate::core::system::render_mode::boot_mode();
        let vm = crate::commands::app::system_command::detect_virt_kind()
            .map(|kind| t("settings.render_mode_vm_detected").replace("{kind}", &kind));
        let gpu_crashed = (render_mode == crate::core::system::render_mode::RenderMode::Auto
            && s(crate::core::system::gpu_sentinel::GPU_BOOT_FAILED_KEY) == "1")
            .then(|| t("settings.render_mode_gpu_crashed"));
        let render_desc = [Some(t("settings.render_mode_desc")), vm, gpu_crashed, pending.then(|| t("settings.render_mode_restart_required"))]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        let render_row = OptionRow::new(
            "render_mode",
            t("settings.render_mode"),
            render_desc,
            Control::Segmented(
                segments(
                    crate::core::system::render_mode::KEY,
                    render_mode.as_str(),
                    &[("auto", t("settings.auto")), ("force-gpu", "GPU".into()), ("force-software", t("settings.render_mode_software_short"))],
                ),
                false,
            ),
        );
        let restart_row = OptionRow::new(
            "render_restart",
            t("settings.restart_now_title"),
            t("settings.render_mode_restart_required"),
            Control::Buttons(vec![Ghost::new("ph:arrow-clockwise-bold", t("settings.restart_now"), Msg::Restart)]),
        );
        let mut expert = vec![self.keep(render_row, "rendu gpu logiciel software vulkan direct2d metal cairo lent vm")];
        if pending {
            expert.push(self.keep(restart_row, "relancer redémarrer"));
        }

        vec![
            self.option_group(
                "theme",
                Some(t("settings.theme")),
                Some(t("settings.theme_desc")),
                Some("settings.theme"),
                vec![
                    self.keep(theme_cards, &theme_words),
                    self.keep(accent_row, "accent couleur color"),
                    self.keep(contrast_row, "contrast"),
                    self.keep(eco_row, "effets visuels flou fondu animation lent performance vieux pc vm eco econome leger light slow"),
                    eco_restart.and_then(|row| self.keep(row, "relancer redémarrer eco")),
                    if zoom_supported() { self.keep(zoom_row, "zoom taille size echelle scale agrandir") } else { None },
                    self.toggle_row("show_help_bubbles", t("settings.help_bubbles"), t("settings.help_bubbles_desc"), "aide help glossary dac dsd"),
                ],
            ),
            self.option_group(
                "sidebar",
                Some(t("settings.sidebar_group")),
                Some(t("settings.sidebar_group_hint")),
                Some("settings.sidebar_group"),
                bar
                    .iter()
                    .map(|(k, title, desc, on)| self.keep(OptionRow::new(k, t(title), t(desc), Control::Toggle(toggle_msg(k), *on)), "sidebar"))
                    .collect(),
            )
            .with_sidebar([open_it, playlists, albums, artists]),
            self.option_group("lists", Some(t("settings.lists_group")), Some(t("settings.lists_group_hint")), Some("settings.lists_group"), list_rows),
            self.option_group(
                "library_nav",
                Some(t("settings.library_nav")),
                Some(t("settings.library_nav_hint")),
                Some("settings.library_nav"),
                vec![self.keep(nav_cards, &nav_words), self.keep(tabs_row, &tab_words)],
            ),
            self.option_group("buttons", Some(t("settings.buttons_group")), Some(t("settings.buttons_group_hint")), Some("settings.buttons_group"), button_rows),
            self.option_group(
                "window",
                Some(t("settings.window_group")),
                Some(t("settings.window_group_hint")),
                Some("settings.window_group"),
                vec![
                    self.keep(
                        OptionRow::block("window_style", Control::Cards(4, styles)),
                        &format!("{} {} macos windows linux", t("settings.window_controls_style"), t("settings.window_group_hint")),
                    ),
                    self.keep(position, ""),
                ],
            ),
            self.option_group(
                "player",
                Some(t("settings.player_group")),
                Some(t("settings.player_group_hint")),
                Some("settings.player_group"),
                vec![self.keep(artists_row, "artistes artists album"), self.keep(pane_row, "en cours now playing file queue paroles lyrics flou blur"), self.keep(under_eco(backdrop_row), "en cours now playing fond pochette cover flou blur transparence"), self.keep(under_eco(motion_row), "en cours now playing animation volets fondu fade motion")],
            ),
            self.option_group("mini", Some(t("settings.mini_group")), Some(t("settings.mini_group_hint")), Some("settings.mini_group"), vec![self.keep(mini_row, "mini volume")]),
            self.option_group(
                "expert",
                Some(t("settings.expert_group")),
                Some(t("settings.expert_group_hint")),
                Some("settings.expert_group"),
                expert,
            ),
        ]
    }
}
