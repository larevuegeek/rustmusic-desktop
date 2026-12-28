use crate::models::app::*;
use karbon_ui::ui::runtime::Key;
use crate::models::app::Menu;
use crate::models::app::SleepTimer;
use crate::models::app::Route;

#[rustfmt::skip]
#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Noop,

    // ─── Navigation ───
    Go(Route),
    Back,
    /// Retour des réglages : la page d'avant les réglages, quelle que soit la section.
    SettingsBack,
    Forward,

    // ─── Fenêtre et barre de titre ───
    Minimize, Maximize, Close, Quit,
    /// Relance l'application (mode de rendu changé).
    Restart,
    /// Mini-lecteur et micro-lecteur.
    Mini(crate::models::player::MiniMsg),
    ToggleSidebar, ToggleTheme, ToggleFooter,
    /// Réduit le lecteur à une vignette, ou l'agrandit.
    TogglePlayer,

    // ─── Menus ───
    /// Ouvre un menu, ou le ferme s'il est déjà ouvert (son déclencheur).
    Menu(Menu),
    /// `onclose` du popover ouvert.
    CloseMenu,
    /// Menu « Affichage du lecteur » du panneau, ouvert par-dessus la file ou les paroles.
    StageDisplay(bool),
    /// Menu « ⋯ » des paroles, ouvert ou fermé.
    LyricsMenu(bool),
    /// Ouvre un dialogue de fichiers ; son choix sera traité selon ce qu'il demande.
    Ask(crate::models::layout::Choice),

    // ─── Recherche ───
    Search(String),
    /// Saisie dans un champ de page.
    Input(Field, String),
    /// Pages de bibliothèque : en-tête, morceaux.
    Library(crate::models::library::LibraryMsg),
    Tracks(crate::models::tracks::TracksMsg),
    Albums(crate::models::albums::AlbumsMsg),
    /// Les filtres Genre, Année, Qualité de la page ouverte.
    Album(crate::models::albums::AlbumMsg),
    Artist(crate::models::artists::ArtistMsg),
    Genres(crate::models::genres::GenresMsg),
    Genre(crate::models::genres::GenreMsg),
    Years(crate::models::years::YearsMsg),
    Quality(crate::models::quality::QualityMsg),
    Home(crate::models::home::HomeMsg),
    Folders(crate::models::folders::FoldersMsg),
    Mixes(crate::models::mixes::MixesMsg),
    Playlists(crate::models::playlists::PlaylistsMsg),
    Playlist(crate::models::playlists::PlaylistMsg),
    SearchPage(crate::models::search::SearchMsg),
    Radios(crate::models::radios::RadiosMsg),
    Podcasts(crate::models::podcasts::PodcastsMsg),
    Show(crate::models::podcasts::ShowMsg),
    Downloads(crate::models::podcasts::DownloadsMsg),
    Settings(crate::models::settings::SettingsMsg),
    AmpRemote(crate::models::amp_remote::AmpRemoteMsg),
    PlayArtist(String),
    /// Carrousel : une page de cartes en avant ou en arrière (identifiant, avant, nombre).
    Slide(&'static str, bool, usize),
    /// Carrousel : sa zone a défilé ou changé de taille.
    CarouselScrolled(&'static str, crate::models::shared::CarouselGeometry),
    EnqueueArtist(String),
    PlayComposer(String),
    EnqueueComposer(String),
    Artists(crate::models::artists::ArtistsMsg),
    /// Lignes et en-tête de la table des morceaux.
    Row(crate::models::tracks::RowMsg),
    SearchKey(Key),
    SearchClear,
    /// Résultat choisi (index dans `Data::search`).
    SearchPick(usize),
    SearchAll,
    Recent(crate::models::search::RecentMsg),

    // ─── Lecteur ───
    /// Lecture / pause du morceau chargé ; sans morceau, le premier de la file.
    TogglePlay,
    Stop,
    /// Arrête et décharge le morceau du lecteur ; la file reste.
    CloseTrack,
    Next,
    Previous,
    Seek(f64),
    SeekBy(f64),
    Volume(f64),
    /// Molette sur le volume.
    VolumeWheel(crate::models::player::VolumeWheel),
    /// Préampli du Replay Gain : pendant le glissement, puis au relâchement.
    Preamp(f64),
    /// Fenêtre (`Popin`) : fermer, ou confirmer son action.
    ClosePopin,
    PopinConfirm,
    /// Toast fermé par ✕.
    ToastClose(u64),
    /// Le bouton d'un avis (« Annuler »).
    ToastAct(u64),
    /// Nom d'une première bibliothèque, saisi sur la page d'import.
    ImportName(String),
    /// Fiche d'un morceau.
    Track(crate::models::tracks::TrackMsg),
    /// Atelier de tags.
    Tags(crate::models::tags::TagsMsg),
    PreampSet(f64),
    Mute,
    /// Aime ou n'aime plus ce morceau (chemin).
    Like(String),
    /// Bouton du lecteur : le morceau affiché (chemin) dans une playlist.
    PlayerAddToPlaylist(String),
    /// Titres confirmés : aimés (`true`) ou retirés des titres likés.
    LikeMany(Vec<String>, bool),
    /// Épisode en cours : nouvelle vitesse ; début d'un chapitre.
    EpisodeSpeed(f32),
    Chapter(usize),
    /// Ouvre un lien dans le navigateur.
    OpenUrl(String),
    Shuffle,
    Repeat,
    /// Un morceau de la file, par index.
    PlayQueue(usize),
    /// Volet de la file : vider, retirer un titre (`queue_id`), titres à bâtir (demandés
    /// par la grille fenêtrée).
    QueueClear,
    QueueRemove(String),
    QueueRange(std::ops::Range<usize>),
    /// Réordonner les titres à venir.
    Queue(crate::models::player::QueueMsg),
    /// Titres précédents : plier ou déplier, titres à bâtir ; défilement de la file.
    QueuePast,
    QueuePastRange(std::ops::Range<usize>),
    QueueScrolled(f32),
    /// Pochette du morceau en cours agrandie, ou refermée.
    CoverZoom(bool),
    /// Agrandit une image (pochette d'album, portrait d'artiste rond).
    ImageZoom(String, bool),
    /// Menu du clic droit sur la pochette agrandie, ou fermé.
    CoverMenu(Option<crate::models::tracks::TrackMenuAt>),
    /// Copie de la pochette agrandie dans le presse-papiers.
    CoverCopy,
    /// Détail de la chaîne audio, sous la qualité du lecteur : ouvert ou refermé.
    ChainMenu,
    /// Ce texte dans le presse-papiers.
    CopyText(String),
    /// Menu contextuel d'un morceau.
    TrackMenu(crate::models::tracks::TrackMenuMsg),
    /// Menu d'une collection : ouverture (position, titre, source), puis ses actions.
    CollOpen(crate::models::tracks::TrackMenuAt, String, crate::models::library::CollectionSource),
    CollectionMenu(crate::models::library::CollectionMenuMsg),
    /// Menu d'un podcast.
    PodcastMenu(crate::models::podcasts::PodcastMenuMsg),
    /// Menu d'une playlist.
    PlaylistMenu(crate::models::playlists::PlaylistMenuMsg),
    /// Barre latérale : menus des lignes et des sections, épingles, « Organiser ».
    Sidebar(crate::models::sidebar::SidebarMsg),
    /// Paroles : chercher à nouveau (en ligne), réessayer après une erreur.
    LyricsRefresh,
    LyricsRetry,
    /// Paroles : écrire à côté du morceau, suivre les mots (`true`) ou les lignes.
    LyricsSave,
    LyricsWords(bool),
    /// Paroles : aller à une ligne (ms), décalage pour la sortie qui joue.
    LyricsSeek(f64),
    LyricsOffset(crate::models::player::LyricsOffsetMsg),
    /// Paroles : texte brut dans le dossier Téléchargements, fenêtre d'impression.
    LyricsDownload,
    LyricsPrint(crate::models::player::LyricsPrintMsg),
    /// Hauteur des lignes de titres, partout.
    Density(crate::models::albums::RowDensity),
    /// Taille des cartes des grilles.
    CardDensity(crate::models::albums::RowDensity),
    /// Panneau des lots : annuler, fermer.
    BatchCancel,
    BatchDismiss,
    /// Formulaire d'une playlist (création, modification).
    PlaylistForm(crate::models::playlists::PlaylistFormMsg),
    /// Les nouveautés de la version.
    WhatsNew(crate::models::updates::WhatsNewMsg),
    /// Écran de mise à jour du démarrage.
    Maintenance(crate::models::maintenance::MaintenanceMsg),
    /// Playlist auto ou mix : règles, recettes, compte vivant.
    Smart(crate::models::playlists::SmartMsg),
    /// L'écran des profils.
    Profiles(crate::models::profiles::ProfileMsg),
    /// Confirmation au mot tapé (réinitialiser, retirer un serveur).
    Typed(crate::models::layout::TypedMsg),
    /// Fenêtres de serveur (ajout, dossiers).
    ServerForm(crate::models::servers::ServerFormMsg),
    /// Sélecteur de dossiers DLNA.
    Dlna(crate::models::servers::DlnaMsg),
    /// Aperçu d'une émission.
    PodcastPreview(crate::models::podcasts::PodcastPreviewMsg),
    /// Fiche d'une sortie audio.
    Device(crate::models::settings::DeviceMsg),
    /// Éditeur de tags d'un fichier.
    TagEditor(crate::models::tags::TagEditorMsg),
    /// Sa recherche Deezer / MusicBrainz.
    Lookup(crate::models::tags::LookupMsg),
    /// Recherche de pochette.
    Cover(crate::models::albums::CoverMsg),
    AlbumSplit(crate::models::albums::AlbumSplitMsg),
    /// Les playlists trouvées pendant l'analyse.
    FoundPlaylists(crate::models::playlists::FoundPlaylistsMsg),
    /// Fichiers tirés depuis l'Explorateur.
    FileDrop(crate::models::file_drop::FileDropMsg),
    /// Bibliothèque suivie vers le nouveau montage de son partage : bibliothèque, ancienne
    /// racine, nouvelle.
    Relocate(i64, String, String),
    /// Export automatique des playlists.
    AutoExport(crate::models::playlists::AutoExportMsg),
    /// Fenêtre du portrait d'un artiste.
    Portrait(crate::models::artists::PortraitMsg),
    /// Créer, renommer, supprimer une bibliothèque.
    LibraryForm(crate::models::library::LibraryFormMsg),
    /// Mode sélection.
    Selection(crate::models::tracks::SelectionMsg),
    /// Cartes de soutien et de mise à jour.
    Banner(crate::models::layout::BannerMsg),
    /// Onglets de la bibliothèque : ordre, affichage, menu.
    Tabs(crate::models::layout::TabsMsg),
    Version(crate::models::quality::VersionMsg),
    /// Colonnes du tableau des morceaux.
    Columns(crate::models::tracks::ColumnsMsg),
    /// Dossiers d'une bibliothèque.
    LibraryFolders(crate::models::library::LibraryFoldersMsg),
    /// Vérification des artistes.
    ArtistCheck(crate::models::artists::ArtistCheckMsg),
    /// Nettoyage des tags de l'atelier.
    Clean(crate::models::tags::CleanMsg),
    /// Historique des lots.
    History(crate::models::tags::HistoryMsg),
    /// Renommer les fichiers de l'atelier.
    Rename(crate::models::tags::RenameMsg),
    /// Tags de plusieurs fichiers.
    BatchEditor(crate::models::tags::BatchEditorMsg),
    /// Compléter en ligne (atelier).
    Source(crate::models::tags::SourceMsg),
    Fix(crate::models::tags::FixMsg),
    /// Boucle A-B du titre en cours.
    Loop(crate::models::player::LoopMsg),
    /// Un morceau par son chemin, la file remplacée par `queue` (chemins) s'il y en a.
    PlayPath(String),
    /// Un morceau récent : la file devient l'historique.
    PlayRecent(String),
    /// Un album entier, par identifiant, depuis le début.
    PlayAlbum(String),
    /// L'album de ce morceau (chemin) : depuis le début (`true`) ou depuis lui.
    PlayAlbumOf(String, bool),
    /// Le mix « Pour vous » numéro `n`.
    PlayMix(usize),
    /// Mix de « Pour vous » (rang) : à la fin de la file, enregistré en playlist.
    EnqueueMix(usize),
    KeepMix(usize),
    /// Un morceau au hasard de « Ensuite » (chemin), la file devient le tirage.
    PlayRandom(String),

    // ─── Minuteur de veille ───
    SleepTimer(Option<SleepTimer>),
    SleepInput(String),
    SleepCustom,

    // ─── Barre latérale ───
    /// Index dans les sources (`viewmodel::sources`).
    ChooseSource(usize),
    /// Bibliothèque par identifiant.
    ChooseLibrary(i64),
    TabPlacement(u8),
    /// Index dans `Section::ALL`.
    ToggleTab(usize),
    HideOpen,
    /// 0 : Titres likés, 1 : Récemment joués.
    ToggleShortcut(usize),
    Rescan,
    /// Arrête l'import ou le scan en cours (ce qui est importé reste).
    StopScan,
    /// Arrêter une récupération de pochettes ou de portraits.
    StopFetch(crate::models::library::FetchKind),
    /// Page d'import : dossier ou fichiers à importer (`ImportWelcome.importer`).
    AddDirectory,
    AddFiles,
    /// Barre latérale : lire un fichier ou un dossier.
    OpenFile,
    OpenFolder,
    /// Accueil, « Ajouter de la musique ».
    AddMusic,

    // ─── Sortie audio et réseau ───
    /// Index dans `Data::devices`.
    ChooseOutput(usize),
    ToggleExclusive,
    ToggleDop,
    /// 0 : lecteurs UPnP/DLNA, 1 : AirPlay, 2 : AirPlay 2 (à l'essai), 3 : serveur DLNA.
    ToggleNetwork(usize),
    /// Relance la recherche des lecteurs réseau.
    SearchNetworkPlayers,
    /// Index dans les lecteurs réseau du menu de sortie.
    ChooseNetworkPlayer(usize),
    /// Code affiché par un appareil AirPlay 2.
    AirplayCode(crate::models::player::AirplayCodeMsg),

    // ─── Accueil ───
    RenewMixes,
    /// Un morceau de la page ouverte, par index : la file devient la page.
    PlayPage(usize),
    /// Une radio favorite, par identifiant.
    PlayRadio(i64),
    /// Bascule un réglage booléen (clé, valeur par défaut).
    ToggleSetting(&'static str, bool),
    /// Montre ce fichier dans le gestionnaire de fichiers du système.
    Reveal(String),
    ClearHistory,
}
