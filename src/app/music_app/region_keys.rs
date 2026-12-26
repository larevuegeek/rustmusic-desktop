//! Clés de mémoire (`memo={…}`) des grandes zones stables de la fenêtre : barre latérale,
//! lecteur, recherche et actions de la barre de titre. Une reconstruction de la vue (un
//! lot de morceaux qui arrive, un message quelconque) reprend ces zones telles quelles.
//!
//! Chaque clé doit couvrir **tout** ce que la zone lit, gestionnaires de clic compris :
//! une donnée oubliée ici laisserait la zone périmée à l'écran. Leur forme `Debug` suffit,
//! ces zones lisent peu de données. Réglages en entier : les zones en lisent une vingtaine
//! et ils changent rarement. Pochettes par leur identité dans le cache : la zone est
//! refaite quand l'image arrive.

use std::fmt::Write;

use crate::app::music_app::MusicApp;
use crate::app::resources::assets::Assets;
use crate::models::sidebar::PinKind;
use crate::models::home::ViewModel;

impl MusicApp {
    /// Ce qui compte pour toutes les zones : langue, thème, réglages, menu ouvert.
    fn region_key(&self) -> String {
        format!(
            "{:?}{:?}{:?}{:?}",
            karbon_ui::intl::locale(),
            self.dark,
            self.menu,
            self.data.settings
        )
    }

    /// Identités des pochettes dans le cache, grandes et vignettes.
    fn covers_key<'a>(assets: &Assets, out: &mut String, paths: impl Iterator<Item = &'a Option<String>>) {
        for path in paths {
            let _ = write!(out, ",{},{}", assets.cover_id(path), assets.cover_small_id(path));
        }
    }

    /// `sidebar/Sidebar.ui` et ses menus.
    pub fn sidebar_key(&self, vm: &ViewModel, assets: &Assets) -> String {
        let mut key = self.region_key();
        let sidebar = &self.views.sidebar;
        let tags = self.data.player.audio.as_ref().map(|a| (&a.tags.album, &a.tags.album_artist, &a.tags.artist));
        let _ = write!(
            key,
            "|{:?}{:?}{:?}{:?}{:?}{:?}",
            self.route(),
            self.sidebar_collapsed,
            self.footer_collapsed,
            self.source,
            self.data.library_id,
            self.data.tabs_placement(),
        );
        let _ = write!(
            key,
            "|{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
            sidebar.pins_library, sidebar.pins, sidebar.place, (sidebar.organize, sidebar.edit_tiles), sidebar.item_menu, self.sidebar_podcast_favs(), tags, self.data.player.path, self.data.player.status,
        );
        let _ = write!(
            key,
            "|{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
            vm.sidebar_playlists,
            vm.tabs,
            vm.shortcuts,
            vm.scan,
            vm.first_name,
            vm.initial,
            vm.tiles,
            vm.sources,
            vm.current_source,
            vm.libraries,
            vm.library,
            vm.current_library,
            vm.open_buttons,
            vm.podcast_covers,
            vm.podcasts_detail,
            (&vm.radios_detail, &vm.radio_logo),
        );
        // Avatar du profil actif (pied de la barre) : son nom, et si son image est chargée.
        let _ = write!(key, "|{:?}", vm.profile_avatar);
        // Menu « Gérer » ouvert par-dessus la liste des bibliothèques : sans changer
        // `self.menu` (la liste reste ouverte), sa bibliothèque et ses dossiers lus.
        let _ = write!(key, "|{:?}{:?}", self.views.library_manage, self.views.library_manage_nested);
        Self::covers_key(assets, &mut key, std::iter::once(&vm.profile_avatar));
        // Épingles en vignette (160 px) ; vignettes et logo par leur clé de cache.
        for pin in [PinKind::Album, PinKind::Artist].into_iter().flat_map(|kind| self.sidebar_pins(kind)) {
            let _ = write!(key, ",{}", assets.cover_small_id(&pin.cover));
        }
        let podcasts: Vec<String> = self.sidebar_podcast_favs().into_iter().filter_map(|p| p.cover).collect();
        let keys = vm.podcast_covers.iter().chain(vm.sidebar_playlists.iter().flat_map(|p| &p.covers)).chain(&podcasts);
        for cover in keys.chain(vm.radio_logo.as_ref()) {
            let _ = write!(key, ",{}", assets.image_id(cover));
        }
        key
    }

    /// `player/Player.ui` : le temps de lecture y est, la zone suit donc la lecture.
    pub fn player_key(&self, vm: &ViewModel, assets: &Assets) -> String {
        let mut key = self.region_key();
        let queue = &self.data.queue;
        let _ = write!(
            key,
            "|{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
            self.data.player.radio.as_ref().map(|r| (&r.station.stream_url, &r.logo, r.phase, &r.title, r.behind_secs.round() as i64, r.bitrate)),
            self.views.sidebar.place,
            self.views.sidebar.place_artists,
            self.data.radios.iter().map(|f| f.id).collect::<Vec<_>>(),
            self.data.player.pipeline,
            vm.details,
            vm.statut,
            vm.output,
            vm.outputs,
            vm.exclusive,
            vm.dop,
            vm.liked,
            vm.network,
            self.data.volume,
            (&queue.repeat_mode, &queue.is_shuffled),
            self.data.player.position.to_bits(),
            self.data.player.status,
        );
        let _ = write!(key, "|{:?}{:?}", self.playing_version(), self.views.version_menu.is_some());
        // Boucle A-B : ses points, et si elle est proposée.
        let _ = write!(key, "|{:?}{}{}", self.data.player.loops, self.loop_available(), self.data.player.duration);
        // Pastilles des tâches (scan, import, pochettes, portraits) : elles avancent aussi sans lecture.
        let _ = write!(key, "|{:?}{:?}", vm.import, self.data.fetches);
        let logo = self.data.player.radio.as_ref().and_then(|r| r.logo.clone());
        Self::covers_key(assets, &mut key, [&vm.details.cover_path, &logo].into_iter());
        key
    }

    /// `search/SearchAutocomplete.ui`.
    pub fn search_key(&self, vm: &ViewModel, assets: &Assets) -> String {
        let mut key = self.region_key();
        let _ = write!(key, "|{:?}{:?}{:?}{}", self.search, self.suggestion, vm.results, self.search_focus);
        Self::covers_key(assets, &mut key, vm.results.iter().map(|r| &r.cover_path));
        key
    }

    /// Actions à droite de la barre de titre : minuteur, nouveautés, thème, profil (son
    /// image, et si elle est chargée).
    pub fn title_actions_key(&self, vm: &ViewModel, assets: &Assets) -> String {
        let mut key = self.region_key();
        let _ = write!(
            key,
            "|{:?}{:?}{:?}{:?}{:?}{:?}",
            self.sleep_timer,
            self.sleep_input,
            self.sleep_remaining(),
            self.views.whats_new.viewed,
            vm.initial,
            vm.first_name,
        );
        Self::covers_key(assets, &mut key, std::iter::once(&vm.profile_avatar));
        key
    }
}
