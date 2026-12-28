//! `impl Application` : chargement, vue, messages, tâches et fenêtre.

use chrono::Utc;
use karbon_ui::{
    application::Resources,
    task::{TaskCommand, TaskResult},
    ui::prelude::*,
    ui::runtime::Key,
    window::{TopmostSupport, WindowCommand},
};
use crate::app::resources::assets::Assets;
use karbon_ui::task::Inbox;
use crate::helper::color::hex;
use crate::helper::string::string::hue;
use crate::helper::string::string::initial;
use crate::helper::covers::mosaic;
use karbon_ui::intl::t_count;
// Tous les composants des gabarits (`<PlayButton>`, `<SidebarRow>`…).
use crate::component::*;
use crate::app::resources::css;
use crate::models::app::Menu;
use crate::models::app::SleepTimer;
use crate::models::app::Msg;
use crate::models::app::Route;
use crate::models::app::Section;
use crate::models::app::SettingsPage;
use karbon_ui::intl::{t, t_with};
use crate::models::app::Choice;
use crate::models::app::Field;
use crate::models::library::LibraryMsg;
use crate::mapper::tracks::debug_key;
use crate::models::tracks::RowMsg;
use crate::models::tracks::Tier;
use crate::models::tracks::Widget;
use crate::models::albums::AlbumMsg;
use crate::models::albums::{AlbumSplitMsg, SplitNoteKind};
use crate::models::file_drop::DropView;
use crate::mapper::file_drop::file_drop::FORMATS;
use crate::models::artists::ArtistMsg;
use crate::models::genres::GenreMsg;
use crate::models::genres::GenresMsg;
use crate::models::years::YearsMsg;
use crate::models::quality::QualityMsg;
use crate::models::quality::QualityPick;
use crate::models::home::HomeMsg;
use crate::models::home::HomeCell;
use crate::mapper::home::DRAG_HOME;
use crate::mapper::home::Size;
use crate::models::folders::FoldersMsg;
use crate::models::amp_remote::{AmpRemoteMsg, AmpTab};
use crate::core::amp_remote::model::{Command, NavKey, Transport, Zone};
use crate::mapper::amp_remote::amp_remote_view::{wheel_nav, wheel_volume};
use karbon_ui::ui::drag_drop::PanEvent;
use crate::models::mixes::MixesMsg;
use crate::models::playlists::{FoundPlaylistsMsg, PlaylistsMsg};
use crate::models::playlists::PlaylistMsg;
use crate::models::search::SearchMsg;
use crate::models::search::RecentMsg;
use crate::models::radios::RadiosMsg;
use crate::models::podcasts::PodcastsMsg;
use crate::models::podcasts::ShowMsg;
use crate::models::podcasts::DownloadsMsg;
use crate::mapper::settings::note_color;
use crate::models::settings::Card;
use crate::models::settings::Ghost;
use crate::models::settings::Pill;
use crate::models::settings::ShownButton;
use crate::models::maintenance::MaintenanceMsg;
use crate::mapper::settings::about_support;
use crate::mapper::settings::badge_keys as guide_badge_keys;
use crate::mapper::settings::guide_badges;
use crate::mapper::settings::guide_terms;
use crate::mapper::settings::guide_modes;
use crate::mapper::tags::issue_label;
use crate::mapper::settings::amp_line;
use crate::mapper::settings::{active_icon, is_prerelease, version_line, version_tag};
use crate::models::settings::ScrobbleMsg;
use crate::models::tracks::TrackMsg;
use crate::models::tracks::TrackMenuAt;
use crate::models::tracks::DETAIL_MORE;
use crate::models::tracks::TrackMenuMsg;
use crate::models::library::CollectionMenuMsg;
use crate::models::library::CollectionSource;
use crate::models::podcasts::PodcastMenuMsg;
use crate::models::playlists::PlaylistMenuMsg;
use crate::models::sidebar::ItemMsg;
use crate::models::sidebar::PinKind;
use crate::models::sidebar::RowTarget;
use crate::models::sidebar::SidebarMsg;
use crate::models::sidebar::Section as SbSection;
use crate::mapper::sidebar::DRAG_PLAYLISTS;
use crate::mapper::sidebar::DRAG_SECTIONS;
use crate::mapper::sidebar::{tab_grip, DRAG_TABS};
use crate::mapper::sidebar::DRAG_TILES;
use crate::mapper::playlists::playlist_form::colors as playlist_form_colors;
use crate::mapper::playlists::playlist_form::icon_label as playlist_form_icon_label;
use crate::mapper::playlists::playlist_form::icons as playlist_form_icons;
use crate::mapper::playlists::playlist_form::preview as playlist_form_preview;
use crate::models::playlists::PlaylistFormMsg;
use crate::mapper::updates::update_whats_new::art_background as whats_new_art;
use crate::mapper::updates::update_whats_new::art_blob as whats_new_blob;
use crate::mapper::updates::update_whats_new::art_shadows as whats_new_shadows;
use crate::mapper::updates::update_whats_new::art_spot as whats_new_spot;
use crate::mapper::updates::update_whats_new::logo_rows as whats_new_logo_rows;
use crate::mapper::updates::update_whats_new::next_background as whats_new_next;
use crate::mapper::updates::update_whats_new::track as whats_new_track;
use crate::models::updates::WhatsNewMsg;
use crate::mapper::updates::update_whats_new::VERSION as WN_VERSION;
use crate::mapper::playlists::playlist_smart::cta as smart_cta;
use crate::mapper::playlists::playlist_smart::presets as smart_presets;
use crate::mapper::playlists::playlist_smart::sizes as smart_sizes;
use crate::mapper::playlists::playlist_smart::tile_background as smart_tile;
use crate::models::playlists::SmartMsg;
use crate::mapper::profiles::profile_list::can_delete as profile_can_delete;
use crate::mapper::profiles::profile_list::initial as profile_initial;
use crate::mapper::profiles::profile_list::tint as profile_tint;
use crate::mapper::profiles::profile_list::avatar_image as profile_avatar_image;
use crate::mapper::profiles::profile_list::avatar_preset as profile_avatar_preset;
use crate::mapper::profiles::profile_list::avatar_presets as profile_avatar_presets;
use crate::mapper::profiles::profile_list::is_admin as profile_is_admin;
use crate::mapper::profiles::profile_list::palette as profile_palette;
use crate::models::profiles::ProfileMode;
use crate::models::profiles::ProfileMsg;
use crate::models::profiles::ProfileScreen;
use crate::mapper::layout::layout_typed_confirm::word as typed_word;
use crate::models::layout::TypedMsg;
use crate::models::servers::DlnaMsg;
use crate::mapper::servers::found_detail as server_found_detail;
use crate::mapper::servers::rm_found_detail as server_rm_found_detail;
use crate::mapper::servers::kinds as server_kinds;
use crate::models::servers::ServerFormMsg;
use crate::models::servers::HeaderPreset;
use crate::mapper::podcasts::day_month as podcast_day_month;
use crate::models::podcasts::PodcastPreviewMsg;
use crate::mapper::podcasts::episode_date;
use crate::mapper::podcasts::episode_duration;
use crate::mapper::settings::failed as device_failed;
use crate::models::settings::Banner as DeviceBanner;
use crate::models::settings::DeviceMsg;
use crate::mapper::tags::changes_label as lookup_changes;
use crate::models::tags::LookupMsg;
use crate::mapper::tags::actions as tag_editor_actions;
use crate::mapper::tags::{field_label, tag_label};
use crate::mapper::tags::summary as tag_editor_summary;
use crate::mapper::tags::type_label as tag_editor_type;
use crate::models::tags::TagEditorMsg;
use crate::models::albums::CoverMsg;
use crate::service::external_server::track_service::is_remote as is_remote_path;
use crate::models::artists::PortraitMsg;
use crate::models::playlists::AutoExportMsg;
use crate::models::library::LibraryFormMsg;
use crate::models::player::AirplayCodeMsg;
use crate::models::tracks::SelectionMsg;
use crate::models::layout::BannerMsg;
use crate::models::layout::TabsMsg;
use crate::models::quality::{VersionMsg, VersionScope, ALBUM_VERSION, PLAYER_VERSION};
use crate::models::layout::Update;
use crate::models::tracks::ColumnsMsg;
use crate::models::library::LibraryFoldersMsg;
use crate::mapper::artists::artist_check::avatar as artist_avatar;
use crate::mapper::artists::artist_check::source_icon as artist_source_icon;
use crate::mapper::artists::artist_check::source_label as artist_source;
use crate::mapper::artists::artist_check::truncated as artist_truncated;
use crate::mapper::artists::artist_check::{pile_more, pile_shown};
use crate::models::artists::ArtistCheckMsg;
use crate::models::artists::RuleView as ArtistRule;
use crate::models::tags::CleanMsg;
use crate::models::tags::FixMsg;
use crate::mapper::shared::label::or_untitled;
use crate::models::tags::HistoryMsg;
use crate::mapper::tags::workshop_action;
use crate::mapper::tags::first_preset as rename_presets_first;
use crate::mapper::tags::pattern_fields as rename_fields;
use crate::models::tags::RenameMsg;
use crate::models::tags::BatchEditorMsg;
use crate::models::tags::BatchEditor;
use crate::models::tags::SourceMsg;
use crate::mapper::tags::plural as src_plural;
use crate::mapper::layout::layout_batch::failures_label as batch_failures_label;
use crate::mapper::layout::layout_batch::file_name as batch_file_name;
use crate::mapper::player::lyrics::lyrics_fallback;
use crate::mapper::player::lyrics_offset::{OFFSET_MAX, OFFSET_STEP};
use crate::mapper::player::queue_order::{drag_key, row_id, DRAG_QUEUE};
use crate::mapper::player::volume_wheel::volume_wheel;
use crate::models::player::{LyricsOffsetMsg, LyricsStatus};
use crate::models::player::{LyricsPrintMsg, PrintSize};
use crate::models::player::MiniMsg;
use crate::models::player::MiniTab;
use crate::controller::player::track_loop::PLAYER_LOOP;
use crate::mapper::player::track_loop::LOOP_STEP;
use crate::models::player::{LoopEdge, LoopMsg};
use crate::models::player::PlayingLink;
use crate::models::player::{QueueMsg, QueueShift};
use crate::models::player::StepTone;
use crate::mapper::radios::variant_label as radio_variant_label;
use crate::mapper::podcasts::{speed_label as podcast_speed_label, SPEEDS as PODCAST_SPEEDS, SPEED_STEP as PODCAST_SPEED_STEP};
use karbon_ui::ui::popover::ContextMenuRequest;
use karbon_ui::ui::scroll::ScrollMetrics;
use crate::models::shared::CarouselGeometry;
use crate::controller::tags::tracks_label as tags_tracks_label;
use crate::models::tags::TagsMsg;
use crate::mapper::settings::caps_of as shortcut_caps;
use crate::mapper::settings::describe as server_describe;
use crate::mapper::settings::quality_labels as server_quality_labels;
use crate::mapper::settings::quality_of as server_quality_of;
use crate::mapper::settings::synced_label as server_synced;
use crate::models::settings::ServerMsg;
use crate::mapper::settings::help_split;
use crate::models::settings::SettingsMsg;
use crate::models::artists::ArtistsMsg;
use crate::models::albums::AlbumsMsg;
use crate::models::albums::ViewMode;
use crate::models::tracks::TracksMsg;
use crate::models::tracks::PageKind;
use crate::models::home::PlaylistRow;
use crate::models::home::ViewModel;
use karbon_ui::ui::drag_drop::DropEvent;
use super::*;

/// La page et la popin sont compilées à part de la fenêtre : un seul gabarit pour tout
/// dépasse la limite de jetons d'une macro dans rust-analyzer.
impl MusicApp {
    fn page_view(&self, cx: &TemplateContext<'_, Assets>, vm: &ViewModel) -> Option<Element> {
        let route = self.route();
        if let (Route::Library(_), Some(p)) = (route, vm.import.as_ref().filter(|p| p.loader)) {
            return Some(ui_file!("/ui/templates/library/LibraryImportingLoader.ui", context = cx, styles = css));
        }
        Some(match route {
            Route::Home => ui_file!("/ui/templates/home/Home.ui", context = cx, styles = css),
            Route::Library(Section::Tracks) => ui_file!("/ui/templates/tracks/TrackList.ui", context = cx, styles = css),
            Route::Library(Section::Albums) => ui_file!("/ui/templates/albums/AlbumList.ui", context = cx, styles = css),
            Route::Library(Section::Artists) => ui_file!("/ui/templates/artists/ArtistList.ui", context = cx, styles = css),
            Route::Library(Section::Genres) => ui_file!("/ui/templates/genres/GenreList.ui", context = cx, styles = css),
            Route::Podcasts => ui_file!("/ui/templates/podcasts/PodcastList.ui", context = cx, styles = css),
            Route::PodcastSubscriptions => ui_file!("/ui/templates/podcasts/PodcastSubscriptions.ui", context = cx, styles = css),
            Route::Settings(_) => {
                let sv = self.active_settings_view()?;
                ui_file!("/ui/templates/settings/Settings.ui", context = cx, styles = css)
            }
            Route::Stats => ui_file!("/ui/templates/library/LibraryStats.ui", context = cx, styles = css),
            Route::PodcastDownloads => ui_file!("/ui/templates/podcasts/PodcastDownloads.ui", context = cx, styles = css),
            Route::Podcast(_) => ui_file!("/ui/templates/podcasts/PodcastShow.ui", context = cx, styles = css),
            Route::Radios => ui_file!("/ui/templates/radios/RadioList.ui", context = cx, styles = css),
            Route::Search(_) => ui_file!("/ui/templates/search/SearchPage.ui", context = cx, styles = css),
            Route::Playlist(_) | Route::Liked | Route::Recent => ui_file!("/ui/templates/playlists/PlaylistDetail.ui", context = cx, styles = css),
            Route::Import => ui_file!("/ui/templates/library/LibraryImport.ui", context = cx, styles = css),
            Route::Feedback => ui_file!("/ui/templates/feedback/Feedback.ui", context = cx, styles = css),
            Route::Playlists => ui_file!("/ui/templates/playlists/PlaylistList.ui", context = cx, styles = css),
            Route::Library(Section::Mixes) => ui_file!("/ui/templates/mixes/Mixes.ui", context = cx, styles = css),
            Route::Library(Section::Folders) => ui_file!("/ui/templates/folders/Folders.ui", context = cx, styles = css),
            Route::Library(Section::Years) => ui_file!("/ui/templates/years/Years.ui", context = cx, styles = css),
            Route::Library(Section::Quality) => ui_file!("/ui/templates/quality/Quality.ui", context = cx, styles = css),
            Route::Genre(_) | Route::Decade(_) | Route::Composer(_) | Route::Mix(_) | Route::Quality(_) => ui_file!("/ui/templates/genres/GenreDetail.ui", context = cx, styles = css),
            Route::Artist(_) => ui_file!("/ui/templates/artists/ArtistDetail.ui", context = cx, styles = css),
            Route::Tags(_) => ui_file!("/ui/templates/tags/TagWorkshop.ui", context = cx, styles = css),
            Route::Track(_) => ui_file!("/ui/templates/tracks/TrackDetail.ui", context = cx, styles = css),
            Route::Album(_) => ui_file!("/ui/templates/albums/AlbumDetail.ui", context = cx, styles = css),
            _ => {
                let page = self.current_page()?;
                match page.kind {
                    PageKind::Tracks => ui_file!("/ui/templates/tracks/TrackPage.ui", context = cx, styles = css),
                    PageKind::Loading => ui_file!("/ui/templates/layout/PageLoading.ui", context = cx, styles = css),
                    PageKind::Placeholder => {
                        let route_title = route.title();
                        ui_file!("/ui/templates/layout/Placeholder.ui", context = cx, styles = css)
                    }
                }
            }
        })
    }

    fn popin_view(&self, cx: &TemplateContext<'_, Assets>) -> Option<Element> {
        let popin = self.views.popin.as_ref()?;
        Some(ui_file!("/ui/templates/layout/Popin.ui", context = cx, styles = css))
    }
}

impl Application for MusicApp {
    type Message = Msg;

    fn fonts(&self) -> &[FontAsset] {
        &crate::app::resources::assets::FONTS
    }

    fn load(&mut self, resources: &dyn Resources) -> karbon_ui::Result<()> {
        self.assets = Some(Assets::load(resources)?);
        self.start();
        if self.export {
            self.settle(std::time::Duration::from_secs(30));
            // Lieu du morceau en cours (liens du lecteur) : la boucle du lecteur ne tourne pas ici.
            self.sidebar_sync();
            self.settle(std::time::Duration::from_secs(10));
            if let Some(route) = self.export_route.take() {
                self.history.push(route);
                self.load_page();
                self.settle(std::time::Duration::from_secs(20));
                // L'atelier lit tous ses fichiers d'un bloc : un gros lot dépasse le calme
                // d'une seconde et demie.
                let start = std::time::Instant::now();
                while self.views.tags.as_ref().is_some_and(|p| p.loading) && start.elapsed() < std::time::Duration::from_secs(900) {
                    self.settle(std::time::Duration::from_secs(20));
                }
            }
            for msg in std::mem::take(&mut self.export_msgs) {
                self.update(msg);
                self.settle(std::time::Duration::from_secs(20));
            }
            for (choice, path) in std::mem::take(&mut self.export_picks) {
                self.dialog_picked(choice, vec![path]);
                self.settle(std::time::Duration::from_secs(20));
            }
            if let Some(kind) = self.export_radio.take() {
                self.radio_preview(&kind);
            }
            if let Some(path) = self.export_episode.take() {
                self.episode_preview(path);
                self.settle(std::time::Duration::from_secs(20));
            }
            if let Some((mini, case)) = self.export_lyrics.take() {
                self.lyrics_preview(mini, case);
                self.settle(std::time::Duration::from_secs(10));
            }
            if let Some((kind, at)) = self.export_row_menu.take() {
                self.row_menu_preview(kind, at);
            }
            if let Some(query) = self.export_search.take() {
                self.update(Msg::Search(query));
                self.settle(std::time::Duration::from_secs(10));
            }
            if let Some(id) = self.export_popup.take() {
                self.menu = Some(Menu::Popup(id));
            }
            if let Some(menu) = self.export_open.take() {
                self.menu = Some(menu);
                if menu == Menu::Output {
                    self.settle(std::time::Duration::from_secs(5));
                }
            }
            // En dernier : une attente de plus les retirerait.
            if std::mem::take(&mut self.export_toast) {
                self.toast_error(karbon_ui::intl::t("notify.error"), "serveur injoignable : builder error for url (http://nas:8096/Users)");
                self.toast_error(karbon_ui::intl::t("notify.error"), "deja_en_cours");
            }
        }
        Ok(())
    }

    fn color_preferences(&self) -> ColorPreferences {
        // `light`, `dark` ou `auto` (le système), `dark` par défaut ;
        // contraste `normal` par défaut.
        ColorPreferences {
            scheme: match self.data.setting("theme") {
                Some("light") => ColorScheme::Light,
                Some("auto") => ColorScheme::System,
                _ => ColorScheme::Dark,
            },
            high_contrast: self.data.setting("contrast") == Some("high"),
        }
    }

    fn view(&self, context: &ViewContext) -> Element {
        self.viewport.set((context.width, context.height));
        let assets = self.assets.as_ref().expect("Application::load precedes view");
        let (dark, contrast) = color_scheme();
        self.dark.set(dark);
        let mut vm = ViewModel::build(&self.data, self.route(), self.source, Utc::now());
        if let Some(b) = self.workshop_badge() {
            for tile in vm.tiles.iter_mut().filter(|x| x.key == "workshop") {
                tile.badge = Some(b.clone());
            }
        }
        // Variantes du thème (voir assets/css/theme-modes.css) ; l'état de référence (sombre,
        // contraste élevé) garde les valeurs de `:root` compilées.
        let accent = super::accent::custom(self.data.setting("accent_color")).is_some();
        let variables = (!(dark && contrast) || accent || self.eco_mode()).then(|| self.theme_variables(assets, &vm, dark, contrast));
        let cx = TemplateContext::new(assets, "rustmusic");
        let cx = match &variables {
            Some(variables) => cx.with_variables(variables),
            None => cx,
        };
        self.covers_due.set(true);
        let volume = (f64::from(self.data.volume) / 100.) as f32;
        let muted = self.data.volume == 0;
        let full_page = self.route().is_full_page();
        // Curseur de position : karbon-ui ferme la fenêtre sur une valeur hors de [0, max].
        let (seek_max, seek_value, progress) = crate::mapper::player::seek::seek_range(self.data.player.position, vm.details.duration);
        // En mode mini, la fenêtre n'affiche que le mini ou le micro-lecteur.
        if self.views.mini.active {
            return ui_file!("/ui/templates/player/mini/Mini.ui", context = cx, styles = css);
        }
        ui_file!("/ui/templates/layout/Layout.ui", context = cx, styles = css)
    }

    fn update(&mut self, message: Msg) -> bool {
        let before = self.history.current().clone();
        let changed = self.handle(message);
        self.loop_sync();
        self.tray_sync();
        self.tray_menu_sync();
        self.follow_route(&before) || changed
    }

    fn take_task_commands(&mut self) -> Vec<TaskCommand> {
        self.task_commands()
    }

    fn task_completed(&mut self, result: TaskResult) -> bool {
        let changed = self.on_task(result);
        self.tray_sync();
        self.tray_menu_sync();
        // Fenêtre ouverte sur une page (`--page tracks`, mesures de fluidité à la main) :
        // la page s'ouvre une fois la bibliothèque connue, comme après un clic.
        if !self.export && self.data.library_id.is_some() {
            if let Some(route) = self.export_route.take() {
                return self.update(Msg::Go(route)) || changed;
            }
        }
        changed
    }

    /// La taille de l'interface (Réglages › Apparence) ; le mini-lecteur garde la sienne.
    fn interface_zoom(&self) -> f32 {
        if self.views.mini.active || !crate::mapper::settings::settings_appearance::zoom_supported() {
            return 1.;
        }
        self.zoom_percent() as f32 / 100.
    }

    fn take_window_commands(&mut self) -> Vec<WindowCommand> {
        std::mem::take(&mut self.window_commands)
    }

    fn has_frame_work(&self) -> bool {
        self.tracks_has_frame_work() || self.lists_growing()
    }

    fn frame_work(&mut self) -> bool {
        let tracks = self.tracks_frame_work();
        let lists = self.lists_frame_work();
        tracks || lists
    }

    /// Une image exportée garde l'erreur : elle montrerait une autre page.
    fn view_rejected(&mut self, error: karbon_ui::Error) -> karbon_ui::Result<bool> {
        if self.export { Err(error) } else { Ok(self.leave_refused_page(&error)) }
    }

    fn window_changed(&mut self, state: karbon_ui::window::WindowState) -> bool {
        self.mini_window(state)
    }

    /// Les touches de la fenêtre hors des champs de saisie : raccourcis de RustMusic.
    fn key(&mut self, press: karbon_ui::ui::runtime::KeyPress) -> bool {
        self.key_pressed(press)
    }

    fn tray_event(&mut self, event: karbon_ui::window::TrayEvent) -> bool {
        let changed = self.tray_handle(event);
        self.tray_sync();
        self.tray_menu_sync();
        changed
    }

    /// Le chargeur des pochettes : karbon-ui ordonnance ses tâches et lui livre leurs
    /// résultats.
    fn image_loader(&self) -> Option<karbon_ui::resources::ImageLoader> {
        self.assets.as_ref().map(|a| a.covers.clone())
    }
    /// Hors aperçu (qui attend ses données au chargement) et hors sortie.
    fn inbox(&self) -> Option<Inbox<Self>> {
        (!self.export && !self.exiting).then(|| self.inbox.clone())
    }
}
