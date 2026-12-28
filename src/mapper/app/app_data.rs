//! Les données de l'interface (profil, réglages,
//! bibliothèques, playlists, file, lecteur…), chargé par les commandes du moteur et mis
//! à jour par ses événements. Les vues en dérivent leurs modèles (`viewmodel`).

use crate::models::app::*;
use crate::entity::library::library::Library;
use crate::entity::queue::queue_track::QueueTrack;
use crate::query::queue::queue_state_row::QueueStateRow;
use crate::models::app::Route;
use crate::models::app::Section;
use karbon_ui::intl::{t, t_with};

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            path: None,
            audio: None,
            status: Status::Ready,
            position: 0.,
            duration: 0.,
            preparing: false,
            pipeline: None,
            seek_when_ready: None,
            stale_output: false,
            pause_seq: 0,
            resuming_at: None,
            volume_before_mute: 80,
            announced_next: None,
            media_sent: None,
            notified: None,
            media_unavailable: false,
            media_position: None,
            saved_position: 0.,
            counted: false,
            scrobbled: false,
            listen_started_at: 0,
            advanced_at: None,
            resumed_once: false,
            radio: None,
            closed: false,
            loops: Default::default(),
        }
    }
}

impl Default for QueueStateRow {
    fn default() -> Self {
        Self {
            profile_id: 0,
            current_index: -1,
            is_shuffled: false,
            repeat_mode: "off".into(),
            radio_url: None,
            tracks: Vec::new(),
        }
    }
}

/// Page ouverte par `--page <name>` (aperçu hors écran, ou fenêtre ouverte sur elle).
pub(crate) fn page_route(p: &str) -> Route {
    match p {
        "playlists" => Route::Playlists,
        "settings" => Route::Settings(SettingsPage::General),
        "appearance" => Route::Settings(SettingsPage::Appearance),
        "settings-audio" => Route::Settings(SettingsPage::Audio),
        "settings-network" => Route::Settings(SettingsPage::Network),
        "settings-servers" => Route::Settings(SettingsPage::Servers),
        "settings-online" => Route::Settings(SettingsPage::Online),
        "settings-remote" => Route::Settings(SettingsPage::Remote),
        "settings-storage" => Route::Settings(SettingsPage::Storage),
        "settings-shortcuts" => Route::Settings(SettingsPage::Shortcuts),
        "settings-guide" => Route::Settings(SettingsPage::Guide),
        "settings-about" => Route::Settings(SettingsPage::About),
        "import" => Route::Import,
        "feedback" => Route::Feedback,
        "stats" => Route::Stats,
        "liked" => Route::Liked,
        "recent" => Route::Recent,
        "podcasts" => Route::Podcasts,
        "subscriptions" => Route::PodcastSubscriptions,
        "downloads" => Route::PodcastDownloads,
        "radios" => Route::Radios,
        "audit" => Route::Tags(None),
        other => match other.split_once(':') {
            Some(("search", q)) => Route::Search(q.to_string()),
            Some(("album", id)) => Route::Album(id.to_string()),
            Some(("track", id)) => Route::Track(id.to_string()),
            Some(("tags", id)) => Route::Tags(Some(id.to_string())),
            Some(("artist", id)) => Route::Artist(id.to_string()),
            Some(("playlist", id)) => Route::Playlist(id.parse().unwrap_or(0)),
            Some(("genre", g)) => Route::Genre(g.to_string()),
            Some(("decade", d)) => Route::Decade(d.parse().unwrap_or(0)),
            Some(("mix", k)) => Route::Mix(k.to_string()),
            Some(("quality", q)) => {
                let (tier, group) = q.split_once(':').map_or((q, None), |(t, g)| (t, Some(g.to_string())));
                crate::models::quality::QualityTier::from_key(tier).map_or(Route::Home, |tier| Route::Quality(crate::models::quality::QualityPick { tier, group }))
            }
            Some(("composer", c)) => Route::Composer(c.to_string()),
            Some(("podcast", id)) => Route::Podcast(id.parse().unwrap_or(0)),
            _ => Section::from_key(other).map(Route::Library).unwrap_or(Route::Home),
        },
    }
}

impl Data {
    /// Un réglage, ou sa valeur par défaut.
    pub fn setting(&self, key: &str) -> Option<&str> {
        self.settings.get(key).map(String::as_str)
    }

    pub fn flag(&self, key: &str) -> bool {
        self.setting(key) == Some("true")
    }

    /// AirPlay 2 (à l'essai) : sans effet tant qu'AirPlay est éteint.
    pub fn airplay2(&self) -> bool {
        self.flag("airplay") && self.flag("airplay2")
    }

    /// Vrai sans réglage.
    pub fn flag_default_on(&self, key: &str) -> bool {
        self.setting(key) != Some("false")
    }

    pub fn profile_id(&self) -> Option<i64> {
        self.profile.as_ref().map(|p| p.id)
    }

    pub fn library(&self) -> Option<&Library> {
        let id = self.library_id?;
        self.libraries.iter().find(|l| l.id == id)
    }

    /// Le serveur de la bibliothèque ouverte, si elle est distante.
    pub fn library_server(&self) -> Option<&crate::entity::server::server::ServerEntry> {
        let id = self.library_id?;
        self.servers.iter().find(|s| s.libraries.iter().any(|l| l.id == id))
    }

    /// Le morceau courant de la file.
    pub fn current_track(&self) -> Option<&QueueTrack> {
        usize::try_from(self.queue.current_index)
            .ok()
            .and_then(|i| self.queue.tracks.get(i))
    }

    /// Le morceau qui suivra le courant à sa fin : lui-même en « répéter un », le premier de
    /// la file en « répéter tout » une fois au bout. Même règle que la fin de piste.
    pub fn following(&self) -> Option<(usize, &QueueTrack)> {
        let q = &self.queue;
        let index = crate::mapper::player::queue::following_index(q.current_index, q.tracks.len(), &q.repeat_mode)?;
        q.tracks.get(index).map(|t| (index, t))
    }

    /// Les morceaux de la file après le courant.
    pub fn upcoming(&self) -> impl Iterator<Item = (usize, &QueueTrack)> {
        let start = usize::try_from(self.queue.current_index + 1).unwrap_or(0);
        self.queue.tracks.iter().enumerate().skip(start)
    }

    /// La bibliothèque par défaut, sinon la première.
    pub fn pick_default_library(&self) -> Option<i64> {
        self.libraries
            .iter()
            .find(|l| l.is_default)
            .or_else(|| self.libraries.first())
            .map(|l| l.id)
    }

    /// Les onglets affichés (sections et « playlists »), dans l'ordre choisi par
    /// l'utilisateur ; abîmé ou sans aucune section, le défaut.
    pub fn tab_keys(&self) -> Vec<&'static str> {
        use crate::mapper::settings::LIBRARY_TABS;
        use crate::models::app::Section;
        let default = || vec!["tracks", "artists", "albums", "genres", "folders"];
        let Some(keys) = self.setting("library_tabs").and_then(|raw| serde_json::from_str::<Vec<String>>(raw).ok()) else {
            return default();
        };
        let mut out: Vec<&'static str> = Vec::new();
        for (key, _) in keys.iter().filter_map(|k| LIBRARY_TABS.iter().find(|(c, _)| c == k)) {
            if !out.contains(key) {
                out.push(key);
            }
        }
        if !out.iter().any(|k| Section::from_key(k).is_some()) {
            return default();
        }
        out
    }

    /// Les sections de bibliothèque affichées, dans l'ordre choisi.
    pub fn library_tabs(&self) -> Vec<crate::models::app::Section> {
        self.tab_keys().into_iter().filter_map(crate::models::app::Section::from_key).collect()
    }

    /// L'onglet « Playlists » est affiché : il mène à la page des playlists,
    /// hors des sections de la bibliothèque.
    pub fn playlists_tab(&self) -> bool {
        self.tab_keys().contains(&"playlists")
    }

    /// 0 à gauche (barre), 1 en haut, 2 les deux (défaut).
    pub fn tabs_placement(&self) -> u8 {
        match self.setting("library_tabs_position") {
            Some("sidebar") => 0,
            Some("top") => 1,
            _ => 2,
        }
    }
}

impl Section {
    /// Clé, clé de traduction du libellé et icône de chaque onglet, dans l'ordre de référence.
    pub const ALL: [(Section, &'static str, &'static str, &'static str); 8] = [
        (Section::Tracks, "tracks", "library.tracks", "material-symbols:music-note-rounded"),
        (
            Section::Artists,
            "artists",
            "library.artists",
            "material-symbols:mic-external-on-outline-rounded",
        ),
        (Section::Albums, "albums", "library.albums", "material-symbols:album-outline-rounded"),
        (Section::Genres, "genres", "library.genres", "material-symbols:sell-outline-rounded"),
        (
            Section::Years,
            "years",
            "library.years",
            "material-symbols:calendar-month-outline-rounded",
        ),
        (Section::Quality, "quality", "library.quality", "material-symbols:graphic-eq-rounded"),
        (Section::Folders, "folders", "nav.folders", "material-symbols:folder-outline-rounded"),
        (Section::Mixes, "mixes", "library.mixes", "material-symbols:shuffle-rounded"),
    ];

    /// Le libellé traduit de l'onglet.
    pub fn label(self) -> String {
        Self::ALL.iter().find(|(s, ..)| *s == self).map(|(_, _, l, _)| t(l)).unwrap_or_default()
    }

    pub fn key(self) -> &'static str {
        Self::ALL.iter().find(|(s, ..)| *s == self).map(|(_, k, ..)| *k).unwrap_or("tracks")
    }

    pub fn from_key(key: &str) -> Option<Section> {
        Self::ALL.iter().find(|(_, k, ..)| *k == key).map(|(s, ..)| *s)
    }
}

impl Route {
    /// `/settings…` : les pages pleine largeur, sans la barre latérale de l'app ; la barre du
    /// haut et les onglets restent.
    pub fn is_full_page(&self) -> bool {
        matches!(self, Route::Settings(_))
    }

    /// La section ouverte, pour la tuile allumée dans la navigation.
    pub fn section(&self) -> Option<Section> {
        match self {
            Route::Library(s) => Some(*s),
            Route::Album(_) => Some(Section::Albums),
            Route::Artist(_) | Route::Composer(_) => Some(Section::Artists),
            Route::Genre(_) => Some(Section::Genres),
            Route::Decade(_) => Some(Section::Years),
            Route::Mix(_) => Some(Section::Mixes),
            Route::Quality(_) => Some(Section::Quality),
            Route::Folder(..) => Some(Section::Folders),
            Route::Track(_) => Some(Section::Tracks),
            // L'atelier d'un album ; versé depuis un dossier ou une sélection, aucun onglet.
            Route::Tags(Some(_)) => Some(Section::Albums),
            _ => None,
        }
    }

    /// Titre de la page, pour les pages génériques (en-tête, page en attente).
    pub fn title(&self) -> String {
        let named = |key: &str, name: &str| format!("{} {name}", t(key));
        match self {
            Route::Home => t("nav.home"),
            Route::Library(s) => s.label(),
            Route::Album(id) => named("album_view.type_album", id),
            Route::Artist(id) => named("artist_view.kicker", id),
            Route::Genre(g) => named("genre_view.kicker", g),
            Route::Composer(c) => named("composers_view.kicker", c),
            Route::Decade(d) => t_with("home.decade_name", &[("d", &d.to_string())]),
            Route::Mix(_) => t("library.mixes"),
            Route::Quality(pick) => pick.label(),
            Route::Track(id) => named("track_view.kicker", id),
            Route::Tags(_) => t("workshop.title"),
            Route::Folder(_, name) => name.clone(),
            Route::Playlists => t("nav.playlists"),
            Route::Playlist(id) => named("home.playlist", &id.to_string()),
            Route::Liked => t("playlist_page.liked_title"),
            Route::Recent => t("playlist_page.recent_title"),
            Route::Podcasts => t("podcasts.title"),
            Route::Podcast(id) => named("podcasts.kicker_podcast", &id.to_string()),
            Route::PodcastDownloads => t("podcasts.downloads"),
            Route::PodcastSubscriptions => t("podcasts.subscriptions"),
            Route::Radios => t("radios.title"),
            Route::Search(q) => t_with("search.title_query", &[("q", q)]),
            Route::Settings(_) => t("sidebar.settings"),
            Route::Stats => t("stats.title"),
            Route::Import => t("settings.import_btn"),
            Route::Feedback => t("feedback.title"),
        }
    }
}

impl Views {
    /// Les pochettes que la page de cette route montre.
    pub fn covers(&self, route: &Route) -> Vec<String> {
        match route {
            Route::Library(Section::Tracks) => self
                .tracks
                .iter()
                .flat_map(|p| p.tracks.iter().filter_map(|t| t.thumbnail_path.as_deref().map(crate::app::resources::assets::small_key)))
                .collect(),
            _ => Vec::new(),
        }
    }
}
