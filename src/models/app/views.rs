/// L'état des pages traduites à l'identique, une par route.
#[derive(Default)]
pub struct Views {
    /// L'accueil en mode « Personnaliser » : chaque bloc se masque ou se déplace.
    pub home_customizing: bool,
    /// Historique et geste en cours du mode « Personnaliser ».
    pub home_edit: crate::models::home::HomeEdit,
    /// Dialogue de fichiers ouvert et ce que deviendra son choix.
    pub dialog: Option<crate::models::layout::Choice>,
    /// Ordre de la file avant l'aléatoire, rendu en le quittant.
    pub queue_before_shuffle: Option<Vec<crate::entity::queue::queue_track::QueueTrack>>,
    pub tracks: Option<crate::models::tracks::TracksPage>,
    pub albums: Option<crate::models::albums::AlbumsPage>,
    pub album: Option<crate::models::albums::AlbumPage>,
    pub artists: Option<crate::models::artists::ArtistsPage>,
    pub artist: Option<crate::models::artists::ArtistPage>,
    pub genres: Option<crate::models::genres::GenresPage>,
    pub genre: Option<crate::models::genres::GenrePage>,
    pub years: Option<crate::models::years::YearsPage>,
    pub quality: Option<crate::models::quality::QualityPage>,
    pub folders: Option<crate::models::folders::FoldersPage>,
    pub playlists: crate::models::playlists::PlaylistsPage,
    pub playlist: Option<crate::models::playlists::PlaylistPage>,
    pub search: crate::models::search::SearchPage,
    pub radios: crate::models::radios::RadiosPage,
    pub podcasts: crate::models::podcasts::PodcastsPage,
    pub show: Option<crate::models::podcasts::ShowPage>,
    pub downloads: crate::models::podcasts::DownloadsPage,
    pub settings: crate::models::settings::SettingsState,
    /// Télécommande d'ampli : l'état publié par la session et celui du panneau.
    pub amp_remote: crate::models::amp_remote::AmpRemoteState,
    /// La carte dont le menu d'actions est ouvert (page Mix).
    pub mix_menu: Option<String>,
    /// `artist_name:jaquettes` : jaquettes par titre sur la page d'un artiste.
    pub artist_artwork: bool,
    /// Les carrousels de la page ouverte : géométrie et glissement demandé.
    pub carousels: std::collections::HashMap<&'static str, crate::models::shared::CarouselScroll>,
    /// Génération des carrousels : une autre page repart du début de chacun.
    pub carousel_view: u64,
    /// Dernier jeton de glissement demandé (tous carrousels confondus).
    pub carousel_token: u64,
    /// `album:jaquettes` : jaquettes masquées dans la grille des titres d'un album.
    pub without_artwork: bool,
    /// Grille ou liste, commun aux albums, artistes, playlists.
    pub view_mode: crate::models::albums::ViewMode,
    /// La fenêtre ouverte au-dessus de l'application.
    pub popin: Option<crate::models::layout::Popin>,
    /// Les nouveautés : diapo affichée, vues, masquées au lancement.
    pub whats_new: crate::models::updates::WhatsNewState,
    /// L'écran « Qui écoute ? ».
    pub profiles: Option<crate::models::profiles::ProfileScreen>,
    /// La confirmation au mot tapé.
    pub typed: Option<crate::models::layout::TypedConfirm>,
    /// La fiche d'une sortie audio.
    pub device_details: Option<crate::models::settings::DeviceDetails>,
    /// La recherche de pochette chez Deezer.
    pub cover_search: Option<crate::models::albums::CoverSearch>,
    /// La fenêtre « Séparer l'album ».
    pub album_split: Option<crate::models::albums::AlbumSplit>,
    /// La fenêtre « Playlists trouvées ».
    pub found_playlists: Option<crate::models::playlists::FoundPlaylists>,
    /// Les fichiers tirés au-dessus de la fenêtre.
    pub file_drop: Option<crate::models::file_drop::FileDrop>,
    /// Le mode sélection des listes de morceaux.
    pub selection: Option<crate::models::tracks::Selection>,
    /// Chemins à verser dans la sélection de l'atelier à son ouverture (banc d'essai).
    pub workshop_paths: Option<Vec<String>>,
    /// Cartes de soutien et de mise à jour.
    pub banners: crate::models::layout::Banners,
    /// Le choix des colonnes du tableau des morceaux.
    pub columns: Option<crate::models::tracks::ColumnsPopin>,
    /// Le menu « Gérer » ouvert depuis la liste de la barre latérale : la bibliothèque
    /// et ses dossiers (lus à l'ouverture).
    pub library_manage: Option<(i64, Vec<crate::entity::library::library_dirs::LibraryDir>)>,
    /// Ce menu « Gérer » est ouvert par-dessus la liste déroulante des bibliothèques (son
    /// bouton « … »), qui reste ouverte.
    pub library_manage_nested: bool,
    /// Menu « Affichage du lecteur » ouvert dans le panneau (sans fermer la file).
    pub stage_display: bool,
    /// Menu « ⋯ » des paroles ouvert (mode de suivi et actions).
    pub lyrics_menu: bool,
    /// File : titre saisi (`queue_id`), menu d'un titre.
    pub queue_grab: Option<String>,
    pub queue_menu: Option<crate::models::player::QueueMenu>,
    pub queue_writes: crate::models::player::QueueWrites,
    pub endless: crate::models::player::EndlessState,
    /// Reste d'un geste de molette sur le volume.
    pub volume_wheel: crate::models::player::WheelNotches,
    /// Les dossiers d'une bibliothèque.
    pub library_folders: Option<crate::models::library::LibraryFolders>,
    /// La vérification des artistes, en cours ou terminée.
    pub artist_check: crate::models::artists::ArtistCheck,
    pub toasts: crate::models::layout::Toasts,
    /// Nom saisi pour une première bibliothèque (page d'import).
    pub import_name: String,
    /// La fiche d'un morceau.
    pub track: Option<crate::models::tracks::TrackPage>,
    /// L'atelier de tags.
    pub tags: Option<crate::models::tags::WorkshopPage>,
    /// L'inventaire « À corriger » de l'atelier vide.
    pub tag_audit: crate::models::tags::TagAudit,
    /// La sélection et la catégorie ouverte de l'atelier.
    pub workshop: crate::models::tags::Workshop,
    /// Image agrandie : pochette du lecteur, d'un album, portrait d'un artiste.
    pub zoom: Option<crate::models::layout::ZoomedImage>,
    /// Menu du clic droit sur l'image agrandie.
    pub cover_menu: Option<crate::models::tracks::TrackMenuAt>,
    /// Menu du clic droit sur l'en-tête d'une colonne du tableau des morceaux.
    pub column_menu: Option<crate::models::tracks::ColumnMenu>,
    pub tab_menu: Option<crate::models::layout::TabMenu>,
    /// Le menu des qualités d'un album ou d'un titre.
    pub version_menu: Option<crate::models::quality::VersionMenu>,
    /// Titres à venir bâtis dans le volet de la file (ou celui du mini-lecteur).
    pub queue_window: crate::models::shared::ListWindow,
    /// Titres précédents de la file.
    pub queue_past: crate::models::player::QueuePast,
    /// Le menu contextuel d'un morceau ouvert.
    pub track_menu: Option<crate::models::tracks::TrackMenu>,
    /// Le menu d'une collection (album, genre, playlist) ouvert.
    pub collection_menu: Option<crate::models::library::CollectionMenu>,
    /// Le menu d'une station ouvert.
    pub radio_menu: Option<crate::models::radios::RadioMenu>,
    /// Le menu d'un podcast ouvert.
    pub podcast_menu: Option<crate::models::podcasts::PodcastMenu>,
    /// Le menu d'une playlist ouvert.
    pub playlist_menu: Option<crate::models::playlists::PlaylistMenu>,
    /// Barre latérale : épingles, morceau localisé, mode « Organiser », menu d'un épinglé.
    pub sidebar: crate::models::sidebar::SidebarState,
    /// Le panneau des paroles.
    pub lyrics: crate::models::player::LyricsState,
    /// L'épisode de podcast en cours : chapitres, vitesse.
    pub episode: crate::models::podcasts::EpisodePlayback,
    /// Le lot en cours (écriture de tags).
    pub batch: Option<crate::models::layout::BatchState>,
    /// Le mini-lecteur et le micro-lecteur.
    pub mini: crate::models::player::MiniState,
}
