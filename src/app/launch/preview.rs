//! Aperçu hors écran (`--export`) et banc d'essai (`--bench`).

use crate::app::*;
use crate::mapper::app::app_data::page_route;
use std::sync::mpsc::Receiver;
use crate::app::{AppHandle, Event};

/// Aperçu hors écran : charge les vraies données comme au lancement, puis rend une image
/// PNG sans ouvrir de fenêtre (`--export x.png [--size 1280x900] [--scale 1.5]`).
pub fn export(
    app: AppHandle,
    events: Receiver<Event>,
    path: &std::path::Path,
    size: (u32, u32),
    scale: f32,
    renderer: karbon_ui::window::RenderMode,
) -> karbon_ui::Result<()> {
    use karbon_ui::diagnostics::{self, BenchmarkOptions};
    let args: Vec<String> = std::env::args().collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let mut music = MusicApp::new(app, events);
    music.export = true;
    music.export_radio = value("--radio");
    music.export_episode = value("--episode");
    music.export_toast = value("--open").as_deref() == Some("error-toast");
    music.export_lyrics = value("--open").and_then(|o| match o.as_str() {
        "lyrics-words" => Some((false, "")),
        "lyrics-words:more" => Some((false, "more")),
        "lyrics-words:mini" => Some((true, "")),
        "lyrics-words:file" => Some((false, "file")),
        "lyrics-hidden" => Some((false, "hidden")),
        "lyrics-hidden:mini" => Some((true, "hidden")),
        _ => None,
    });
    music.export_open = value("--open").and_then(|m| match m.as_str() {
        "sleep" => Some(crate::models::app::Menu::Timer),
        "profile" => Some(crate::models::app::Menu::Profile),
        "source" => Some(crate::models::app::Menu::Source),
        "open" => Some(crate::models::app::Menu::Open),
        "library" => Some(crate::models::app::Menu::Library),
        "display" => Some(crate::models::app::Menu::Display),
        "mix" => Some(crate::models::app::Menu::Mix(0)),
        "output" => Some(crate::models::app::Menu::Output),
        "queue" => Some(crate::models::app::Menu::File),
        "network" => Some(crate::models::app::Menu::Network),
        _ => None,
    });
    // Morceau fermé par la croix de la ligne d'état (« --open close-track »), une fois la file chargée.
    if value("--open").as_deref() == Some("close-track") {
        music.backend.call(async { tokio::time::sleep(std::time::Duration::from_millis(800)).await }, |me, ()| {
            me.close_track();
            true
        });
    }
    // Boucle A-B du lecteur, points d'exemple (« --open loop[:closed|:empty|:empty:closed|:tags|:mini|:micro|:stage] »).
    if let Some(case) = value("--open").filter(|o| o == "loop" || o.starts_with("loop:")) {
        use crate::models::app::{Menu, Msg};
        use crate::models::player::MiniMsg;
        match case.as_str() {
            "loop:mini" => music.export_msgs.push(Msg::Mini(MiniMsg::Toggle)),
            "loop:micro" => music.export_msgs.extend([Msg::Mini(MiniMsg::Toggle), Msg::Mini(MiniMsg::Micro)]),
            "loop:stage" => music.export_msgs.push(Msg::Menu(Menu::File)),
            _ => {}
        }
        music.backend.call(async { tokio::time::sleep(std::time::Duration::from_millis(800)).await }, move |me, ()| {
            me.loop_preview(&case);
            true
        });
    }
    // Source choisie après l'ouverture (« --source 1 ») : cet ordinateur 0, puis les serveurs.
    if let Some(i) = value("--source").and_then(|v| v.parse().ok()) {
        music.export_msgs.push(crate::models::app::Msg::ChooseSource(i));
    }
    // Sélecteur de l'accent personnalisé ouvert (« --open accent-picker »).
    if value("--open").as_deref() == Some("accent-picker") {
        music.export_msgs.push(crate::models::app::Msg::Settings(crate::models::settings::SettingsMsg::AccentPicker));
    }
    // Accueil en mode « Personnaliser » (« --open home-customize »).
    if value("--open").as_deref() == Some("home-customize") {
        music.export_msgs.push(crate::models::app::Msg::Home(crate::models::home::HomeMsg::Customize(true)));
    }
    // Page Genres préparée (« --genres q=ro;pick=Rock;down;min=50;decade=1990;tier=hires;format=FLAC;untagged;open=Jazz »).
    for part in value("--genres").unwrap_or_default().split(';').filter(|p| !p.is_empty()) {
        use crate::models::app::Msg;
        use crate::models::genres::{GenresMsg, GENRE_MIN_STEPS};
        let (k, v) = part.split_once('=').unwrap_or((part, ""));
        let msg = match k {
            "q" => Msg::Input(crate::models::app::Field::GenresSearch, v.into()),
            "pick" => Msg::Genres(GenresMsg::Pick(v.into())),
            "down" => Msg::Genres(GenresMsg::SearchKey(karbon_ui::ui::runtime::Key::Down)),
            "min" => Msg::Genres(GenresMsg::MinStep(GENRE_MIN_STEPS.iter().position(|s| v.parse() == Ok(*s)).unwrap_or(0))),
            "decade" => match v.parse() {
                Ok(d) => Msg::Genres(GenresMsg::Decade(d)),
                Err(_) => continue,
            },
            "tier" => match crate::models::quality::QualityTier::from_key(v) {
                Some(x) => Msg::Genres(GenresMsg::Tier(x)),
                None => continue,
            },
            "format" => Msg::Genres(GenresMsg::Format(v.into())),
            "untagged" => Msg::Genres(GenresMsg::Untagged),
            "open" => Msg::Genres(GenresMsg::Open(v.into())),
            _ => continue,
        };
        music.export_msgs.push(msg);
    }
    // Panneau Filtres de la page (« --filters genre=Rock;g=ro;decade=1990;type=compilation;tier=hires;format=FLAC;nocover;untagged;fav;noportrait;gopen »).
    {
        use crate::models::app::Msg;
        use crate::models::shared::FilterMsg;
        let wrap: fn(FilterMsg) -> Msg = match value("--page").as_deref() {
            Some("tracks") => |m| Msg::Tracks(crate::models::tracks::TracksMsg::Filter(m)),
            Some("artists") => |m| Msg::Artists(crate::models::artists::ArtistsMsg::Filter(m)),
            _ => |m| Msg::Albums(crate::models::albums::AlbumsMsg::Filter(m)),
        };
        for part in value("--filters").or_else(|| value("--albums")).unwrap_or_default().split(';').filter(|p| !p.is_empty()) {
            let (k, v) = part.split_once('=').unwrap_or((part, ""));
            let msg = match k {
                "genre" => FilterMsg::Genre(v.into()),
                "g" => {
                    music.export_msgs.push(Msg::Input(crate::models::app::Field::FilterGenres, v.into()));
                    continue;
                }
                "decade" => match v.parse() {
                    Ok(d) => FilterMsg::Decade(d),
                    Err(_) => continue,
                },
                "type" => FilterMsg::Type(v.into()),
                "tier" => match crate::models::quality::QualityTier::from_key(v) {
                    Some(x) => FilterMsg::Tier(x),
                    None => continue,
                },
                "format" => FilterMsg::Format(v.into()),
                "nocover" => FilterMsg::NoCover,
                "untagged" => FilterMsg::Untagged,
                "fav" => FilterMsg::Favorites,
                "noportrait" => FilterMsg::NoPortrait,
                "gopen" => FilterMsg::GenreList,
                _ => continue,
            };
            music.export_msgs.push(wrap(msg));
        }
    }
    // Mini-lecteur (« --open mini-player[:queue|:lyrics|:volume] ») et micro-lecteur
    // (« --open micro-player ») : la vue du mode, à la taille donnée par --size.
    if let Some(o) = value("--open").filter(|o| o.starts_with("mini-player") || o == "micro-player") {
        // « --topmost menu|none » : l'épingle sous Wayland.
        music.views.mini.topmost = value("--topmost").map(|t| match t.as_str() {
            "none" => karbon_ui::window::TopmostSupport::None,
            _ => karbon_ui::window::TopmostSupport::WindowMenu,
        });
        use crate::models::player::MiniMsg;
        use crate::models::player::MiniTab;
        music.export_msgs.push(crate::models::app::Msg::Mini(MiniMsg::Toggle));
        match o.as_str() {
            "micro-player" => music.export_msgs.push(crate::models::app::Msg::Mini(MiniMsg::Micro)),
            "mini-player:queue" => music.export_msgs.push(crate::models::app::Msg::Mini(MiniMsg::Tab(MiniTab::Queue))),
            "mini-player:queue-menu" => {
                music.export_msgs.push(crate::models::app::Msg::Mini(MiniMsg::Tab(MiniTab::Queue)));
                music.export_row_menu = Some(("queue", (90., 420.)));
            }
            "mini-player:lyrics" => music.export_msgs.push(crate::models::app::Msg::Mini(MiniMsg::Tab(MiniTab::Lyrics))),
            "mini-player:volume" => music.export_msgs.push(crate::models::app::Msg::Mini(MiniMsg::VolumeMenu(true))),
            _ => {}
        }
    }
    // Titres précédents de la file dépliés (« --past »).
    if args.iter().any(|a| a == "--past") {
        music.export_msgs.push(crate::models::app::Msg::QueuePast);
    }
    // Menu d'une carte « À écouter » (« --open listen-menu:<épisode> »).
    if let Some(id) = value("--open").and_then(|o| o.strip_prefix("listen-menu:").and_then(|i| i.parse::<i64>().ok())) {
        use crate::models::podcasts::PodcastMenuMsg;
        let at = crate::models::tracks::TrackMenuAt::Named(format!("podcasts.latest.more.{id}"));
        music.export_msgs.push(crate::models::app::Msg::PodcastMenu(PodcastMenuMsg::OpenEpisode(at, id)));
    }
    // Menu d'une playlist (« --open playlist-menu:<id> »), au milieu de la page.
    if let Some(id) = value("--open").and_then(|o| o.strip_prefix("playlist-menu:").and_then(|i| i.parse::<i64>().ok())) {
        use crate::models::playlists::PlaylistMenuMsg;
        let at = crate::models::tracks::TrackMenuAt::Point(620., 300.);
        music.export_msgs.push(crate::models::app::Msg::PlaylistMenu(PlaylistMenuMsg::Open(at, id)));
    }
    // Dossiers introuvables au scan (« --open unavailable » ou « --open remount » : partage
    // GVFS remonté sous un autre nom).
    if let Some(o) = value("--open").filter(|o| o == "unavailable" || o == "remount") {
        let old = "/run/user/1000/gvfs/smb-share:server=10.0.0.170,share=music";
        let new = "/run/user/1000/gvfs/smb-share:server=nas.local,share=music";
        let remount = (o == "remount").then(|| serde_json::json!({ "old_root": old, "new_root": new }));
        let payload = serde_json::json!({ "library_id": 4, "dirs": [{ "dir_id": "x", "path": format!("{old}/Flac"), "remount": remount }] });
        // Après le chargement des traductions, comme l'événement réel.
        music.backend.call(async { tokio::time::sleep(std::time::Duration::from_millis(300)).await }, move |me, ()| me.library_unavailable(&payload));
    }
    // Onglet d'une page genre ou compositeur (« --tab morceaux »).
    if let Some(v) = value("--tab") {
        music.export_msgs.push(crate::models::app::Msg::Genre(crate::models::genres::GenreMsg::View(Box::leak(v.into_boxed_str()))));
    }
    // Cœur de l'en-tête d'un album (« --open like-all ») : sa confirmation.
    if value("--open").as_deref() == Some("like-all") {
        music.export_msgs.push(crate::models::app::Msg::Album(crate::models::albums::AlbumMsg::LikeAll));
    }
    // Récupération de pochettes en cours (« --open fetch »).
    if value("--open").as_deref() == Some("fetch") {
        use crate::models::library::{FetchKind, FetchProgress};
        music.data.fetches.push(FetchProgress { kind: FetchKind::Covers, current: 12, total: 85, name: "Greatest Hits".into(), found: 7, stopping: false });
    }
    // Inventaire « À corriger » : verse la catégorie n dans l'atelier (« --open audit-pick:<n> »).
    if let Some(n) = value("--open").and_then(|o| o.strip_prefix("audit-pick:").and_then(|i| i.parse::<usize>().ok())) {
        music.export_msgs.push(crate::models::app::Msg::Tags(crate::models::tags::TagsMsg::AuditPick(n)));
    }
    // File ou paroles avec le panneau « En cours » ou le fond flouté (« --open queue:stage »,
    // « queue:blur », « lyrics:stage », « lyrics:blur »), « :display » : menu Affichage ouvert,
    // « :more » : menu « ⋯ » des paroles ouvert.
    let open = value("--open").unwrap_or_default();
    let (open, more) = open.strip_suffix(":more").map_or((open.as_str(), false), |o| (o, true));
    let (open, display) = open.strip_suffix(":display").map_or((open, false), |o| (o, true));
    if let Some((panel, pane)) = open.split_once(':').filter(|(p, m)| matches!(*p, "queue" | "lyrics") && matches!(*m, "stage" | "blur")) {
        use crate::models::app::{Menu, Msg};
        music.export_msgs.push(Msg::Settings(crate::models::settings::SettingsMsg::Set("now_playing_pane", pane.into())));
        music.export_msgs.push(Msg::Menu(if panel == "queue" { Menu::File } else { Menu::Lyrics }));
        if display {
            music.export_msgs.push(Msg::StageDisplay(true));
        }
        if more {
            music.export_msgs.push(Msg::LyricsMenu(true));
        }
    }
    // Paroles : ouvertes par un message, qui lance aussi leur chargement.
    if value("--open").as_deref() == Some("lyrics") {
        music.export_msgs.push(crate::models::app::Msg::Menu(crate::models::app::Menu::Lyrics));
    }
    // Menu d'un titre à venir (« --open queue-menu »), d'un dossier (« --open folder-menu »).
    if value("--open").as_deref() == Some("queue-menu") {
        music.export_msgs.push(crate::models::app::Msg::Menu(crate::models::app::Menu::File));
        let width = value("--size").and_then(|s| s.split('x').next()?.parse::<f32>().ok()).unwrap_or(1280.);
        music.export_row_menu = Some(("queue", (width - 420., 420.)));
    }
    if value("--open").as_deref() == Some("folder-menu") {
        music.export_row_menu = Some(("folder", (420., 330.)));
    }
    // Impression des paroles (« --open lyrics-print[:small|large|karaoke][:center][:2] »).
    if let Some(rest) = value("--open").and_then(|o| o.strip_prefix("lyrics-print").map(String::from)) {
        use crate::models::app::Msg;
        use crate::models::player::{LyricsPrintMsg, PrintSize};
        music.export_msgs.push(Msg::Menu(crate::models::app::Menu::Lyrics));
        music.export_msgs.push(Msg::LyricsPrint(LyricsPrintMsg::Open));
        for part in rest.split(':').filter(|p| !p.is_empty()) {
            music.export_msgs.push(Msg::LyricsPrint(match part {
                "small" => LyricsPrintMsg::Size(PrintSize::Small),
                "large" => LyricsPrintMsg::Size(PrintSize::Large),
                "karaoke" => LyricsPrintMsg::Size(PrintSize::Karaoke),
                "center" => LyricsPrintMsg::Centered(true),
                "2" => LyricsPrintMsg::Columns(2),
                _ => LyricsPrintMsg::Size(PrintSize::Medium),
            }));
        }
    }
    // Bouton « Ajouter à une playlist » du lecteur, menu ouvert (« --open player-add[:recherche] »).
    if let Some(query) = value("--open").and_then(|o| o.strip_prefix("player-add").map(|q| q.trim_start_matches(':').to_string())) {
        music.export_msgs.push(crate::models::app::Msg::PlayerAddToPlaylist(String::new()));
        if !query.is_empty() {
            music.export_msgs.push(crate::models::app::Msg::TrackMenu(crate::models::tracks::TrackMenuMsg::PlaylistQuery(query)));
        }
    }
    // Nouveautés (« --open whats-new[:diapo] »).
    if let Some(i) = value("--open").and_then(|v| v.strip_prefix("whats-new").map(|r| r.trim_start_matches(':').parse().unwrap_or(0))) {
        music.export_msgs.push(crate::models::app::Msg::WhatsNew(crate::models::updates::WhatsNewMsg::Open));
        music.export_msgs.push(crate::models::app::Msg::WhatsNew(crate::models::updates::WhatsNewMsg::Go(i)));
    }
    // Playlist auto ou mix (« --open smart », « --open new-mix », « --open smart:<id> »).
    if let Some(o) = value("--open").filter(|o| o.starts_with("smart") || o == "new-mix") {
        let id = o.strip_prefix("smart:").and_then(|i| i.parse().ok());
        music.export_msgs.push(crate::models::app::Msg::Smart(crate::models::playlists::SmartMsg::Open(id, o == "new-mix")));
    }
    // Écran des profils (« --open profiles », « --open profile-manage », « --open profile-new »,
    // « --open profile:<id> »).
    if let Some(o) = value("--open").filter(|o| o.starts_with("profile")) {
        if o != "profile" {
            music.export_msgs.push(crate::models::app::Msg::Profiles(crate::models::profiles::ProfileMsg::Open));
        }
        if o == "profile-manage" {
            music.export_msgs.push(crate::models::app::Msg::Profiles(crate::models::profiles::ProfileMsg::Manage(true)));
        } else if o == "profile-new" {
            music.export_msgs.push(crate::models::app::Msg::Profiles(crate::models::profiles::ProfileMsg::Create));
        } else if let Some(id) = o.strip_prefix("profile:").and_then(|i| i.parse().ok()) {
            music.export_msgs.push(crate::models::app::Msg::Profiles(crate::models::profiles::ProfileMsg::Edit(id)));
        }
    }
    // Import en cours (« --open import-progress », « --open import-listing ») : chargeur de
    // la bibliothèque et pastille de la barre d'état.
    if let Some(o) = value("--open").filter(|o| o.starts_with("import-")) {
        let listing = o == "import-listing";
        music.data.scan = Some(crate::models::app::ScanProgress {
            label: "Import".into(),
            import: true,
            listing,
            found: 9440,
            current: if listing { 0 } else { 3120 },
            total: if listing { 0 } else { 9440 },
            directory: "/home/david/Musique".into(),
            file_name: "03 Nirvana - Been a Son.flac".into(),
            started: std::time::Instant::now().checked_sub(std::time::Duration::from_secs(95)),
            ..Default::default()
        });
    }
    // Confirmation au mot tapé (« --open reset », « --open remove-server:<id> »).
    if value("--open").as_deref() == Some("reset") {
        music.export_msgs.push(crate::models::app::Msg::Typed(crate::models::layout::TypedMsg::Reset));
    }
    if let Some(id) = value("--open").and_then(|o| o.strip_prefix("remove-server:").and_then(|i| i.parse().ok())) {
        music.export_msgs.push(crate::models::app::Msg::Typed(crate::models::layout::TypedMsg::RemoveServer(id)));
    }
    // Fenêtres de serveur (« --open add-server », « --open server-folders:<id> »).
    if value("--open").as_deref() == Some("add-server") {
        music.export_msgs.push(crate::models::app::Msg::ServerForm(crate::models::servers::ServerFormMsg::OpenAdd));
        // « --hit <n> » : la sorte de serveur choisie (indice de `KINDS` : 1 Subsonic, 2 Jellyfin,
        // 3 DLNA, 4 Emby).
        if let Some(k) = value("--hit").and_then(|n| n.parse().ok()) {
            music.export_msgs.push(crate::models::app::Msg::ServerForm(crate::models::servers::ServerFormMsg::Kind(k)));
        }
    }
    // « --open add-rustmusic » : connecter RustMusic Server ; « --code <texte> », un code déjà tapé.
    if value("--open").as_deref() == Some("add-rustmusic") {
        music.export_msgs.push(crate::models::app::Msg::ServerForm(crate::models::servers::ServerFormMsg::OpenRustMusic(None)));
        if let Some(code) = value("--code") {
            music.export_msgs.push(crate::models::app::Msg::ServerForm(crate::models::servers::ServerFormMsg::Code(code)));
        }
    }
    // « --proxy open|filled|error » : section des en-têtes privés du formulaire (vide, remplie, ligne refusée).
    if let Some(mode) = value("--proxy") {
        use crate::models::servers::{HeaderPreset, ServerFormMsg as F};
        let mut m = vec![F::ProxyToggle];
        if mode != "open" {
            m = vec![
                F::HeaderAdd(HeaderPreset::Cloudflare),
                F::HeaderValue(0, "4f2a9c1e.access".into()),
                F::HeaderValue(1, "cf-secret-demo".into()),
                F::HeaderAdd(HeaderPreset::Basic),
                F::HeaderUser(2, "david".into()),
                F::HeaderValue(2, "basic-demo".into()),
            ];
        }
        if mode == "error" {
            m.extend([F::HeaderAdd(HeaderPreset::Custom), F::HeaderName(3, "Host".into()), F::HeaderValue(3, "nas".into())]);
            m.extend([F::Url("https://music.example.com".into()), F::User("demo".into()), F::Pass("demo".into()), F::Connect]);
        }
        music.export_msgs.extend(m.into_iter().map(crate::models::app::Msg::ServerForm));
    }
    if let Some(id) = value("--open").and_then(|o| o.strip_prefix("server-folders:").and_then(|i| i.parse().ok())) {
        music.export_msgs.push(crate::models::app::Msg::ServerForm(crate::models::servers::ServerFormMsg::OpenFolders(id)));
    }
    // Confirmation avant de se désabonner (« --open unsubscribe:<id> »).
    if let Some(id) = value("--open").and_then(|o| o.strip_prefix("unsubscribe:").and_then(|i| i.parse().ok())) {
        let at = crate::models::tracks::TrackMenuAt::Point(400., 300.);
        music.export_msgs.push(crate::models::app::Msg::PodcastMenu(crate::models::podcasts::PodcastMenuMsg::OpenFollowed(at, id)));
        music.export_msgs.push(crate::models::app::Msg::PodcastMenu(crate::models::podcasts::PodcastMenuMsg::Unfollow));
    }
    // Aperçu d'un podcast suivi (« --open pod-preview:<id> »).
    if let Some(id) = value("--open").and_then(|o| o.strip_prefix("pod-preview:").and_then(|i| i.parse().ok())) {
        music.export_msgs.push(crate::models::app::Msg::PodcastMenu(crate::models::podcasts::PodcastMenuMsg::OpenFollowed(crate::models::tracks::TrackMenuAt::Point(400., 300.), id)));
        music.export_msgs.push(crate::models::app::Msg::PodcastPreview(crate::models::podcasts::PodcastPreviewMsg::Open));
    }
    // Fiche d'une sortie audio (« --page settings-audio --open device:<n> »).
    if let Some(i) = value("--open").and_then(|o| o.strip_prefix("device:").and_then(|i| i.parse().ok())) {
        music.export_msgs.push(crate::models::app::Msg::Device(crate::models::settings::DeviceMsg::Open(i)));
    }
    // Éditeur de tags d'un fichier (« --open tags-edit:<chemin> »).
    if let Some(p) = value("--open").and_then(|o| o.strip_prefix("tags-edit:").map(str::to_string)) {
        music.export_msgs.push(crate::models::app::Msg::TagEditor(crate::models::tags::TagEditorMsg::Open(p)));
    }
    // Éditeur de tags d'un fichier, première image agrandie (« --open tags-zoom:<chemin> »).
    if let Some(p) = value("--open").and_then(|o| o.strip_prefix("tags-zoom:").map(str::to_string)) {
        use crate::models::tags::TagEditorMsg;
        music.export_msgs.push(crate::models::app::Msg::TagEditor(TagEditorMsg::Open(p)));
        music.export_msgs.push(crate::models::app::Msg::TagEditor(TagEditorMsg::Zoom(Some(0))));
    }
    // Édition de plusieurs fichiers (« --open batch-edit:<chemin>|<chemin> »).
    if let Some(p) = value("--open").and_then(|o| o.strip_prefix("batch-edit:").map(str::to_string)) {
        music.export_msgs.push(crate::models::app::Msg::BatchEditor(crate::models::tags::BatchEditorMsg::Open(p.split('|').map(str::to_string).collect())));
    }
    // Recherche de pochette (« --open cover-search:<album> »).
    if let Some(id) = value("--open").and_then(|o| o.strip_prefix("cover-search:").map(str::to_string)) {
        music.export_msgs.push(crate::models::app::Msg::Cover(crate::models::albums::CoverMsg::Open(id, "Stone Temple Pilots Core".into())));
    }
    // Séparer l'album (« --open album-split:<album>[|<message>…] », messages : manual, by-artist, new, move:<n>, <titre>).
    if let Some(p) = value("--open").and_then(|o| o.strip_prefix("album-split:").map(str::to_string)) {
        use crate::models::albums::AlbumSplitMsg as S;
        let mut steps = p.split('|');
        let mut m = vec![S::Open(steps.next().unwrap_or_default().to_string(), "Greatest Hits".into())];
        m.extend(steps.map(|s| match s {
            "manual" => S::Manual(true),
            "by-artist" => S::ByArtist,
            "new" => S::MoveNew,
            "apply" => S::Apply,
            s if s.starts_with("move:") => S::Move(s[5..].parse().unwrap_or(0)),
            n => S::Toggle(n.parse().unwrap_or(0)),
        }));
        music.export_msgs.extend(m.into_iter().map(crate::models::app::Msg::AlbumSplit));
    }
    // Dépôt de fichiers (« --open drop:<chemin>|<chemin> », « drop-right: », puis déposés « dropped: », « dropped-right: », ajoutés « drop-keep: »).
    if let Some((kind, paths)) = value("--open").filter(|o| o.starts_with("drop")).and_then(|o| o.split_once(':').map(|(a, b)| (a.to_string(), b.to_string()))) {
        use crate::models::file_drop::{DropKeep, DropSide, FileDropMsg as D};
        let files: std::sync::Arc<[std::path::PathBuf]> = paths.split('|').map(std::path::PathBuf::from).collect();
        let side = if kind.ends_with("-right") { DropSide::Right } else { DropSide::Left };
        let msg = match kind.as_str() {
            "drop" | "drop-right" => D::Over(files, side),
            "drop-keep" => D::Keep(Box::new(DropKeep { library: value("--library").and_then(|l| l.parse().ok()).unwrap_or(1), folders: paths.split('|').map(str::to_string).collect(), files: Vec::new() })),
            _ => D::Drop(files, side),
        };
        music.export_msgs.push(crate::models::app::Msg::FileDrop(msg));    }
    // Playlists trouvées pendant l'analyse (« --open found-playlists:<bibliothèque> »).
    if let Some(id) = value("--open").and_then(|o| o.strip_prefix("found-playlists:")?.parse().ok()) {
        music.export_msgs.push(crate::models::app::Msg::FoundPlaylists(crate::models::playlists::FoundPlaylistsMsg::Open(id)));
    }
    // Bibliothèque (« --open new-library », « --open rename-library »).
    match value("--open").as_deref() {
        Some("new-library") => music.export_msgs.push(crate::models::app::Msg::LibraryForm(crate::models::library::LibraryFormMsg::Create)),
        Some("rename-library") => music.export_msgs.push(crate::models::app::Msg::LibraryForm(crate::models::library::LibraryFormMsg::Rename)),
        _ => {}
    }
    // Mode sélection, lignes cochées (« --open select:0,2 »).
    if let Some(rows) = value("--open").and_then(|o| o.strip_prefix("select:").map(str::to_string)) {
        music.export_msgs.push(crate::models::app::Msg::Selection(crate::models::tracks::SelectionMsg::Toggle));
        for n in rows.split(',').filter_map(|n| n.parse().ok()) {
            music.export_msgs.push(crate::models::app::Msg::Row(crate::models::tracks::RowMsg::Click(n)));
        }
    }
    // Mode sélection, cartes cochées (« --open pick:0,2 » : albums, artistes, genres, playlists, années, mix).
    if let Some(cards) = value("--open").and_then(|o| o.strip_prefix("pick:").map(str::to_string)) {
        music.export_msgs.push(crate::models::app::Msg::Selection(crate::models::tracks::SelectionMsg::Toggle));
        for n in cards.split(',').filter_map(|n| n.parse().ok()) {
            music.export_msgs.push(crate::models::app::Msg::Selection(crate::models::tracks::SelectionMsg::PickNth(n)));
        }
    }
    // Cartes (« --open support », « --open update:available|downloading|error »).
    match value("--open").as_deref() {
        Some("support") => music.views.banners.support = true,
        Some("update:available") => music.views.banners.update = crate::models::layout::Update::Available("0.4.4".into()),
        Some("update:downloading") => music.views.banners.update = crate::models::layout::Update::Downloading("0.4.4".into(), 12_582_912, Some(31_457_280)),
        Some("update:error") => music.views.banners.update = crate::models::layout::Update::Error("Signature invalide".into()),
        _ => {}
    }
    // Colonnes du tableau (« --open columns »).
    if value("--open").as_deref() == Some("columns") {
        music.export_msgs.push(crate::models::app::Msg::Columns(crate::models::tracks::ColumnsMsg::Open));
    }
    // Colonne en cours de redimensionnement (« --open column-resize:<clé>:<largeur> »).
    if let Some((key, width)) = value("--open").and_then(|o| {
        let (key, width) = o.strip_prefix("column-resize:")?.rsplit_once(':')?;
        Some((key.to_string(), width.parse::<f32>().ok()?))
    }) {
        music.column_resize = Some(crate::models::tracks::ColumnResize { key, start: width, width });
    }
    // Menu du clic droit sur l'en-tête d'une colonne (« --open column-menu:<clé> »).
    if let Some(key) = value("--open").and_then(|o| o.strip_prefix("column-menu:").map(str::to_string)) {
        let at = crate::models::tracks::TrackMenuAt::Point(560., 300.);
        music.export_msgs.push(crate::models::app::Msg::Columns(crate::models::tracks::ColumnsMsg::Menu(key, at)));
    }
    // Menu d'un onglet de la bibliothèque (« --open tab-menu:<clé> »), réglage des onglets (« --open tabs-organize »).
    if let Some(key) = value("--open").and_then(|o| o.strip_prefix("tab-menu:").map(str::to_string)) {
        let key = crate::mapper::settings::LIBRARY_TABS.iter().map(|(k, _)| *k).find(|k| *k == key);
        let at = crate::models::tracks::TrackMenuAt::Point(560., 100.);
        music.export_msgs.push(crate::models::app::Msg::Tabs(crate::models::layout::TabsMsg::Menu(key, at)));
    }
    if value("--open").as_deref() == Some("tabs-organize") {
        music.export_msgs.push(crate::models::app::Msg::Tabs(crate::models::layout::TabsMsg::Organize));
    }
    // Menu des qualités (« --open version:album:<id> », « version:playing », « version:song:<ancre>:<chemin> »).
    if let Some(o) = value("--open").and_then(|o| o.strip_prefix("version:").map(str::to_string)) {
        use crate::models::quality::{VersionMsg, VersionScope, ALBUM_VERSION, PLAYER_VERSION};
        let open = match o.split_once(':') {
            Some(("album", id)) => Some((VersionScope::Album(id.into()), ALBUM_VERSION.to_string())),
            Some(("song", rest)) => rest.split_once(':').map(|(at, path)| (VersionScope::Song(path.into()), at.to_string())),
            _ => Some((VersionScope::Playing, PLAYER_VERSION.to_string())),
        };
        if let Some((scope, at)) = open {
            let at = crate::models::tracks::TrackMenuAt::Named(at);
            music.export_msgs.push(crate::models::app::Msg::Version(VersionMsg::Open(scope, at)));
        }
    }
    // Menu « Gérer » d'une bibliothèque de la barre latérale (« --open lib-manage:<id> »).
    if let Some(id) = value("--open").and_then(|o| o.strip_prefix("lib-manage:").and_then(|i| i.parse().ok())) {
        music.export_msgs.push(crate::models::app::Msg::Library(crate::models::library::LibraryMsg::Manage(id)));
    }
    // Télécommande d'ampli avec un ampli fictif (« --open amp-remote[:mini|:sound|:nav|:standby] »).
    if let Some(variant) = value("--open").and_then(|o| o.strip_prefix("amp-remote").map(|v| v.trim_start_matches(':').to_string())) {
        music.views.amp_remote.view = Some(preview_amp(&variant));
        music.views.amp_remote.tab = match variant.as_str() {
            "sound" => crate::models::amp_remote::AmpTab::Sound,
            "nav" => crate::models::amp_remote::AmpTab::Nav,
            _ => crate::models::amp_remote::AmpTab::Sources,
        };
        // « left », « left-closed » : collée au bord gauche, plus bas.
        if variant.starts_with("left") {
            music.views.amp_remote.dock = Some(crate::models::amp_remote::AmpDock { left: true, inset: 20., top: 160. });
        }
        music.export_amp = Some(Box::leak(variant.into_boxed_str()));
    }
    // Accueil en cours de chargement (« --open home-loading »).
    music.export_skeleton = value("--open").as_deref() == Some("home-loading");
    // Écran de chargement (« --open boot »).
    music.export_boot = value("--open").as_deref() == Some("boot");
    // Dossiers de la bibliothèque (« --open lib-folders »).
    if value("--open").as_deref() == Some("lib-folders") {
        music.export_msgs.push(crate::models::app::Msg::LibraryFolders(crate::models::library::LibraryFoldersMsg::Open));
    }
    // Bilan de la vérification des artistes (« --open artist-report »).
    if value("--open").as_deref() == Some("artist-report") {
        music.export_msgs.push(crate::models::app::Msg::ArtistCheck(crate::models::artists::ArtistCheckMsg::Report));
    }
    // Atelier : nettoyage, historique (« --open clean », « --open history »).
    match value("--open").as_deref() {
        Some("clean") => music.export_msgs.push(crate::models::app::Msg::Clean(crate::models::tags::CleanMsg::Open)),
        Some("history") => music.export_msgs.push(crate::models::app::Msg::History(crate::models::tags::HistoryMsg::Open)),
        Some("rename") => music.export_msgs.push(crate::models::app::Msg::Rename(crate::models::tags::RenameMsg::Open)),
        Some("tag-source") => music.export_msgs.push(crate::models::app::Msg::Source(crate::models::tags::SourceMsg::Open)),
        Some("tag-source:2") => {
            music.export_msgs.push(crate::models::app::Msg::Source(crate::models::tags::SourceMsg::Open));
            music.export_msgs.push(crate::models::app::Msg::Source(crate::models::tags::SourceMsg::Auto));
        }
        Some("batch-tags") => {
            music.export_msgs.push(crate::models::app::Msg::Selection(crate::models::tracks::SelectionMsg::Toggle));
            for n in 0..3 {
                music.export_msgs.push(crate::models::app::Msg::Row(crate::models::tracks::RowMsg::Click(n)));
            }
            music.export_msgs.push(crate::models::app::Msg::Selection(crate::models::tracks::SelectionMsg::EditTags));
        }
        _ => {}
    }
    // Page Morceaux : pages suivantes chargées (« --open tracks-next:3 »).
    if let Some(n) = value("--open").and_then(|o| o.strip_prefix("tracks-next:").and_then(|n| n.parse::<usize>().ok())) {
        for _ in 0..n {
            music.export_msgs.push(crate::models::app::Msg::Tracks(crate::models::tracks::TracksMsg::LoadNext));
        }
    }
    // Chaîne audio d'exemple, DSD64 converti puis rééchantillonné (« --open pipeline ») :
    // pastilles sans lecture en cours ; son détail ouvert (« --open pipeline:menu »).
    if let Some(o) = value("--open").filter(|o| o.starts_with("pipeline")) {
        if o.split(':').any(|part| part == "menu") {
            music.export_msgs.push(crate::models::app::Msg::ChainMenu);
        }
        let mut sample = serde_json::json!({
            "source_format": "DSD64", "source_sample_rate": 2_822_400, "source_bits": 1, "source_channels": 2,
            "dsd_to_pcm": 176_400, "dsd_filter_taps": 128, "dsd_decimation": 16,
            "output_sample_rate": 48_000, "output_channels": 2, "device_name": "Haut-parleurs (Realtek(R) Audio)",
            "resampler_active": true, "quality_profile": "high", "api": "WASAPI", "exclusive": false, "dop": false, "bit_perfect": false,
        });
        // Raison d'un repli (« --open pipeline:menu:dop_refused »).
        if let Some(code) = o.split(':').skip(1).find(|part| *part != "menu") {
            sample["fallback"] = code.into();
        }
        music.data.player.pipeline = Some(sample);
    }
    // Code d'un appareil AirPlay 2, sans réseau (« --open airplay-code[:asking|:error|:checking|:failed][:both] »).
    if let Some(o) = value("--open").filter(|o| o.starts_with("airplay-code")) {
        music.backend.call(async { tokio::time::sleep(std::time::Duration::from_millis(800)).await }, move |me, ()| {
            use crate::models::layout::{Popin, PopinBody};
            use crate::models::player::{AirplayCode, AirplayCodeStep};
            use karbon_ui::intl::t;
            let has = |part: &str| o.split(':').any(|p| p == part);
            let device = crate::commands::network::network_player_command::CodeNeeded { id: String::new(), name: "Apple TV du salon".into(), airplay1: has("both") };
            let mut form = AirplayCode::new(device);
            (form.step, form.code, form.error) = match () {
                () if has("asking") => (AirplayCodeStep::Asking, String::new(), None),
                () if has("error") => (AirplayCodeStep::Ready, String::new(), Some(t("errors.airplay_wrong_code"))),
                () if has("checking") => (AirplayCodeStep::Checking, "4821".into(), None),
                () if has("failed") => (AirplayCodeStep::Failed, String::new(), Some(t("errors.airplay_pairing_refused"))),
                () => (AirplayCodeStep::Ready, "4821".into(), None),
            };
            let popin = Popin::new(t("network_player.code_title"), PopinBody::AirplayCode(Box::new(form)));
            me.open_popin(Popin { icon: Some("material-symbols-light:airplay-rounded"), ..popin });
            true
        });
    }
    // Menu de sortie avec des appareils AirPlay d'exemple, l'un joué en AirPlay 2 (« --open airplay-output »).
    if value("--open").as_deref() == Some("airplay-output") {
        music.backend.call(async { tokio::time::sleep(std::time::Duration::from_millis(800)).await }, |me, ()| {
            let device = |name: &str, model: &str| crate::commands::network::network_player_command::DeviceView {
                id: name.into(),
                name: name.into(),
                manufacturer: String::new(),
                model: model.into(),
                icon_url: None,
                ip: "192.0.2.1".into(),
                kind: "airplay",
            };
            me.data.network.devices = vec![device("Apple TV du salon", "AppleTV14,1"), device("Ampli", "TX-RZ900")];
            me.data.network.searched = true;
            me.handle(crate::models::app::Msg::Menu(crate::models::app::Menu::Output));
            me.data.network.selected = me.data.network.devices.first().cloned();
            me.data.player.pipeline = Some(serde_json::json!({ "api": "AirPlay 2", "output_sample_rate": 44_100, "output_bits": 16, "output_channels": 2 }));
            true
        });
    }
    // ALAC envoyé en WAV à un lecteur réseau (« --open pipeline-wav[:menu] »).
    if value("--open").is_some_and(|o| o.starts_with("pipeline-wav")) {
        music.data.player.pipeline = Some(serde_json::json!({
            "converted_to": "WAV 24 bit", "source_format": "ALAC", "source_sample_rate": 96_000, "source_bits": 24, "source_channels": 2,
            "output_sample_rate": 96_000, "output_bits": 24, "output_channels": 2, "device_name": "Marantz NR1200",
        }));
    }
    // Image d'une page agrandie (« --open image-zoom:<chemin>[:round] »).
    if let Some(rest) = value("--open").and_then(|o| o.strip_prefix("image-zoom:").map(String::from)) {
        let (src, round) = match rest.strip_suffix(":round") { Some(s) => (s.to_string(), true), None => (rest, false) };
        music.export_msgs.push(crate::models::app::Msg::ImageZoom(src, round));
    }
    // Pochette du lecteur agrandie (« --open cover-zoom »), avec son menu (« cover-zoom:menu »).
    if let Some(o) = value("--open").filter(|o| o.starts_with("cover-zoom")) {
        music.export_msgs.push(crate::models::app::Msg::CoverZoom(true));
        if o.ends_with(":menu") {
            let at = crate::models::tracks::TrackMenuAt::Point(1000., 500.);
            music.export_msgs.push(crate::models::app::Msg::CoverMenu(Some(at)));
        }
    }
    // Saut à une lettre de l'index (« --open tracks-letter:M », albums-, artists-, genres-).
    if let Some((list, l)) = value("--open").and_then(|o| o.split_once("-letter:").map(|(a, b)| (a.to_string(), b.to_string()))) {
        use crate::models::app::Msg;
        match list.as_str() {
            "tracks" => music.export_msgs.push(Msg::Tracks(crate::models::tracks::TracksMsg::Letter(l))),
            "albums" => music.export_msgs.push(Msg::Albums(crate::models::albums::AlbumsMsg::Letter(l))),
            "artists" => music.export_msgs.push(Msg::Artists(crate::models::artists::ArtistsMsg::Letter(l))),
            "genres" => music.export_msgs.push(Msg::Genres(crate::models::genres::GenresMsg::Letter(l))),
            _ => {}
        }
    }
    // Albums d'un niveau de qualité (« --open quality-pick:hires », « --open quality-pick:hires:24/96 »).
    if let Some(pick) = value("--open").and_then(|o| o.strip_prefix("quality-pick:").map(str::to_string)) {
        use crate::models::quality::{QualityPick, QualityTier};
        let (tier, group) = match pick.split_once(':') {
            Some((t, g)) => (t.to_string(), Some(g.to_string())),
            None => (pick, None),
        };
        if let Some(tier) = QualityTier::from_key(&tier) {
            music.export_msgs.push(crate::models::app::Msg::Quality(crate::models::quality::QualityMsg::Open(QualityPick { tier, group })));
        }
    }
    // Filtres d'une fiche genre, période, qualité (« --filter genre:Rock,decade:1990,year:1994,tier:hires,format:FLAC »).
    if let Some(list) = value("--filter") {
        use crate::models::shared::FilterMsg;
        for f in list.split(',') {
            let msg = match f.split_once(':') {
                Some(("genre", g)) => Some(FilterMsg::Genre(g.to_string())),
                Some(("decade", d)) => d.parse().ok().map(FilterMsg::Decade),
                Some(("year", y)) => y.parse().ok().map(FilterMsg::Year),
                Some(("tier", x)) => crate::models::quality::QualityTier::from_key(x).map(FilterMsg::Tier),
                Some(("format", x)) => Some(FilterMsg::Format(x.to_uppercase())),
                Some(("untagged", _)) => Some(FilterMsg::Untagged),
                _ => None,
            };
            music.export_msgs.extend(msg.map(|m| crate::models::app::Msg::Genre(crate::models::genres::GenreMsg::Filter(m))));
        }
    }
    // Barre latérale : menus des lignes et des sections, « Organiser » (voir crate::ui::pages::sidebar).
    if let Some(o) = value("--open") {
        music.export_msgs.extend(crate::mapper::sidebar::export_msgs(&o));
    }
        // Formulaire d'une nouvelle playlist (« --open new-playlist »).
    if value("--open").as_deref() == Some("new-playlist") {
        music.export_msgs.push(crate::models::app::Msg::PlaylistForm(crate::models::playlists::PlaylistFormMsg::New(None)));
    }
    music.export_search = value("--search");
    if let Some((kind, path)) = value("--pick").as_deref().and_then(|p| p.split_once(':')) {
        use crate::models::layout::Choice;
        let choice = match kind {
            "backup-export" => Some(Choice::BackupExport),
            "backup-import" => Some(Choice::BackupImport),
            "opml-import" => Some(Choice::OpmlImport),
            "m3u-import" => Some(Choice::M3uImport),
            "tag-image" => Some(Choice::TagImage(None)),
            "batch-cover" => Some(Choice::BatchCover),
            "workshop-cover" => Some(Choice::WorkshopCover),
            "portrait" => Some(Choice::ArtistPortrait),
            "export-dir" => Some(Choice::PlaylistExportDir(None)),
            _ => None,
        };
        music.export_picks.extend(choice.map(|c| (c, path.to_string())));
        // Dossier ajouté à une bibliothèque (« --pick import-folder:<id>:<chemin> ») : écrit dans la copie.
        if let Some((library, dir)) = path.split_once(':').filter(|_| kind == "import-folder").and_then(|(l, d)| Some((l.parse().ok()?, d))) {
            music.export_picks.push((Choice::ImportFolder { library, redirect: false }, dir.to_string()));
        }
    }
    music.export_offset = value("--offset").and_then(|v| v.parse().ok()).unwrap_or(0.);
    // Menu `Menu::Popup(id)` ouvert dans l'aperçu (« tracks.sort »…).
    if let Some(id) = value("--popup") {
        music.export_popup = Some(Box::leak(id.into_boxed_str()));
    }
    // Menu contextuel d'un morceau ouvert sur la ligne n (« --track-menu 2 »), sous-liste
    // des playlists dépliée si « --track-menu 2+ ».
    if let Some(n) = value("--track-menu") {
        let sub = n.ends_with('+');
        let n = n.trim_end_matches('+').parse().unwrap_or(0);
        music.export_msgs.push(crate::models::app::Msg::Row(crate::models::tracks::RowMsg::Menu(n, crate::models::tracks::TrackMenuAt::Point(620., 300.))));
        if sub {
            music.export_msgs.push(crate::models::app::Msg::TrackMenu(crate::models::tracks::TrackMenuMsg::Sub));
        }
        // « --track-menu 0 --remove » : choisit « Retirer » (playlist ou historique).
        if value("--remove").is_some() || std::env::args().any(|a| a == "--remove") {
            music.export_msgs.push(crate::models::app::Msg::TrackMenu(crate::models::tracks::TrackMenuMsg::Remove));
        }
    }
    // Menu d'un album ouvert (« --album-menu <id>[:<titre>] »), sous-listes dépliées.
    if let Some(spec) = value("--album-menu") {
        let (id, title) = spec.split_once(':').map(|(i, t)| (i.to_string(), t.to_string())).unwrap_or((spec, "Core (2017 Remaster)".into()));
        music.export_msgs.push(crate::models::app::Msg::CollOpen(
            crate::models::tracks::TrackMenuAt::Point(620., 260.),
            title,
            crate::models::library::CollectionSource::Album { id, artist: None },
        ));
        music.export_msgs.push(crate::models::app::Msg::CollectionMenu(crate::models::library::CollectionMenuMsg::SubPlaylists));
        music.export_msgs.push(crate::models::app::Msg::CollectionMenu(crate::models::library::CollectionMenuMsg::SubCover));
    }
    // Fichiers versés dans l'atelier, comme « Éditer les tags » d'un dossier
    // (« --page audit --open workshop-files:<p1>|<p2> », ou « workshop-files:@liste.txt »,
    // un chemin par ligne, pour un gros lot).
    if let Some(p) = value("--open").and_then(|o| o.strip_prefix("workshop-files:").map(str::to_string)) {
        let paths: Vec<String> = match p.strip_prefix('@') {
            Some(file) => std::fs::read_to_string(file).unwrap_or_default().lines().filter(|l| !l.is_empty()).map(str::to_string).collect(),
            None => p.split('|').map(str::to_string).collect(),
        };
        music.views.workshop_paths = Some(paths);
    }
    // « Compléter ce morceau » (« --open fix:<chemin> », « fix-online:<chemin> »).
    if let Some(o) = value("--open").filter(|o| o.starts_with("fix")) {
        use crate::models::tags::FixMsg;
        let (online, auto, path) = match (o.strip_prefix("fix-online:"), o.strip_prefix("fix-pick:")) {
            (Some(p), _) => (true, false, p.to_string()),
            (_, Some(p)) => (true, true, p.to_string()),
            _ => (false, false, o.trim_start_matches("fix:").to_string()),
        };
        music.export_msgs.push(crate::models::app::Msg::Fix(FixMsg::Open(path)));
        if auto {
            music.export_msgs.push(crate::models::app::Msg::Fix(FixMsg::Auto));
        }
        if online {
            music.export_msgs.push(crate::models::app::Msg::Fix(FixMsg::Online(true)));
        }
    }
    // Case de l'atelier en édition, puis touches (« --workshop-edit 2:1:down,down »).
    if let Some(spec) = value("--workshop-edit") {
        use crate::models::tags::TagsMsg;
        use karbon_ui::ui::runtime::Key;
        let mut parts = spec.split(':');
        let row = parts.next().and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
        let field = parts.next().and_then(|x| x.parse::<usize>().ok()).unwrap_or(1);
        if let Some(path) = music.views.workshop_paths.as_ref().and_then(|p| p.get(row)).cloned() {
            music.export_msgs.push(crate::models::app::Msg::Tags(TagsMsg::Edit(path, field)));
        }
        for k in parts.next().unwrap_or_default().split(',').filter(|k| !k.is_empty()) {
            let msg = match k {
                "down" => TagsMsg::CellKey(Key::Down),
                "up" => TagsMsg::CellKey(Key::Up),
                "tab" => TagsMsg::CellKey(Key::Tab),
                // Clic sur une autre ligne, sans Entrée (#83).
                "away" => match music.views.workshop_paths.as_ref().and_then(|p| p.first()).cloned() {
                    Some(first) => TagsMsg::Pick(first),
                    None => continue,
                },
                typed => TagsMsg::Draft(typed.to_string()),
            };
            music.export_msgs.push(crate::models::app::Msg::Tags(msg));
        }
    }
    // Recherches récentes, n-ième surlignée (« --open search-recent[:n] »).
    if let Some(o) = value("--open").filter(|o| o.starts_with("search-recent")) {
        use crate::models::app::Msg;
        music.export_msgs.push(Msg::Recent(crate::models::search::RecentMsg::Focus(true)));
        let n = o.strip_prefix("search-recent:").and_then(|n| n.parse().ok()).unwrap_or(0);
        music.export_msgs.extend((0..n).map(|_| Msg::SearchKey(karbon_ui::ui::runtime::Key::Down)));
    }
    // Menu de la barre de l'atelier de tags (« --open workshop:tags|files|issues|columns »).
    if let Some(m) = value("--open").and_then(|o| o.strip_prefix("workshop:").map(str::to_string)) {
        music.export_msgs.push(crate::models::app::Msg::Tags(crate::models::tags::TagsMsg::Menu(Some(m))));
    }
    // « … » d'une fiche (« --open detail-more:track|artist:<id>:<nom>|genre:<nom>|composer:<nom> »).
    if let Some(o) = value("--open").and_then(|o| o.strip_prefix("detail-more:").map(str::to_string)) {
        use crate::models::app::Msg;
        use crate::models::library::CollectionSource;
        let at = crate::models::tracks::TrackMenuAt::Named(crate::models::tracks::DETAIL_MORE.into());
        let (kind, rest) = o.split_once(':').unwrap_or((o.as_str(), ""));
        music.export_msgs.push(match kind {
            "artist" => {
                let (id, name) = rest.split_once(':').unwrap_or((rest, rest));
                Msg::Sidebar(crate::models::sidebar::SidebarMsg::ItemOpen(at, crate::models::sidebar::PinKind::Artist, id.into(), name.into()))
            }
            "genre" => Msg::CollOpen(at, rest.into(), CollectionSource::Genre(rest.into())),
            "composer" => Msg::CollOpen(at, rest.into(), CollectionSource::Composer(rest.into())),
            _ => Msg::Track(crate::models::tracks::TrackMsg::Menu),
        });
    }
    // Bibliothèque ouverte (« --library <id> »), avant tout le reste.
    if let Some(id) = value("--library").and_then(|v| v.parse().ok()) {
        music.export_msgs.insert(0, crate::models::app::Msg::ChooseLibrary(id));
    }
    // Fenêtre du portrait d'un artiste (« --open portrait:<id>:<nom> »).
    if let Some(o) = value("--open").and_then(|o| o.strip_prefix("portrait:").map(str::to_string)) {
        use crate::models::sidebar::{ItemMsg, PinKind, SidebarMsg};
        let (id, name) = o.split_once(':').unwrap_or((o.as_str(), o.as_str()));
        let at = crate::models::tracks::TrackMenuAt::Named(crate::models::tracks::DETAIL_MORE.into());
        music.export_msgs.push(crate::models::app::Msg::Sidebar(SidebarMsg::ItemOpen(at, PinKind::Artist, id.into(), name.into())));
        music.export_msgs.push(crate::models::app::Msg::Sidebar(SidebarMsg::Item(ItemMsg::Portrait)));
        // Un portrait trouvé, sélectionné (« --hit <n> »).
        if let Some(n) = value("--hit").and_then(|n| n.parse().ok()) {
            music.export_msgs.push(crate::models::app::Msg::Portrait(crate::models::artists::PortraitMsg::Select(n)));
        }
    }
    if let Some(path) = value("--folder") {
        let name = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string();
        music.export_msgs.push(crate::models::app::Msg::Folders(crate::models::folders::FoldersMsg::Open(path, name)));
    }
    // Menu « Playlist » de la barre de sélection (« --open select:0,2 --selection-playlists »).
    if args.iter().any(|a| a == "--selection-playlists") {
        music.export_msgs.push(crate::models::app::Msg::Selection(crate::models::tracks::SelectionMsg::PlaylistMenu));
    }
    // Lecteur réduit à sa vignette (« --open player-collapsed »).
    if value("--open").as_deref() == Some("player-collapsed") {
        music.player_collapsed = true;
    }
    // Vue en liste des pages qui ont le choix grille / liste.
    if value("--view").as_deref() == Some("list") {
        music.views.view_mode = crate::models::albums::ViewMode::List;
    }
    // Réglages de l'aperçu, non enregistrés (« --setting theme=light --setting contrast=high »).
    music.export_settings = args.windows(2).filter(|w| w[0] == "--setting").filter_map(|w| w[1].split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect();
    // Atelier : fenêtre d'une pastille du volet replié (« --workshop-flyout essential »),
    // catégorie ouverte (« --workshop-pick 0 »), recherche de la sélection
    // (« --workshop-search nirvana »), puis l'ajout du menu ouvert (« --workshop-add »), en
    // dernier : son avis ne doit pas attendre.
    if let Some(s) = value("--workshop-flyout") {
        music.views.workshop.flyout = Some(s);
    }
    if let Some(n) = value("--workshop-pick").and_then(|v| v.parse::<usize>().ok()) {
        music.export_msgs.push(crate::models::app::Msg::Tags(crate::models::tags::TagsMsg::AuditPick(n)));
    }
    if let Some(q) = value("--workshop-search") {
        use crate::models::tags::TagsMsg;
        music.export_msgs.push(crate::models::app::Msg::Tags(TagsMsg::SearchOpen));
        music.export_msgs.push(crate::models::app::Msg::Tags(TagsMsg::SearchInput(q)));
    }
    if args.iter().any(|a| a == "--workshop-add") {
        let msg = if value("--album-menu").is_some() {
            crate::models::app::Msg::CollectionMenu(crate::models::library::CollectionMenuMsg::Workshop)
        } else {
            crate::models::app::Msg::TrackMenu(crate::models::tracks::TrackMenuMsg::Workshop)
        };
        music.export_msgs.push(msg);
    }
    music.export_route = value("--page").map(|p| page_route(&p));
    // Banc d'essai (« --bench <images> ») : repeinture statique, défilement à la molette
    // au milieu de la page, reconstruction, survol, puis animation (horloge simulée à
    // 60 Hz, après un clic en « --click x,y » : « Suivant » des nouveautés…), rapport JSON
    // de karbon-ui sur la sortie standard.
    if let Some(frames) = value("--bench").and_then(|v| v.parse().ok()) {
        let click = value("--click").and_then(|v| {
            let (x, y) = v.split_once(',')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        });
        let report = diagnostics::render_benchmark(
            BenchmarkOptions { width: size.0, height: size.1, scale, title_bar: false, renderer, frames, click, ..Default::default() },
            music,
        )?;
        println!("{}", report.to_json());
        return Ok(());
    }
    // Le petit lecteur de la zone de notification (« --open tray-player »), seul, avec un
    // morceau d'exemple : sa fenêtre n'existe qu'à côté de la principale.
    if value("--open").as_deref() == Some("tray-player") {
        let state = crate::models::tray::TraySnapshot {
            has_track: true,
            title: "Been a Son - solo acoustic, 1990".into(),
            artist: "Nirvana".into(),
            cover: value("--cover"),
            playing: true,
            progress: 0.42,
        };
        let player = crate::app::tray_player::TrayPlayer::new(state, music.inbox.sender(), karbon_ui::task::Inbox::new());
        let image = diagnostics::render_preview(
            BenchmarkOptions { width: size.0, height: size.1, scale, title_bar: false, reduced_motion: true, renderer, ..Default::default() },
            player,
        )?;
        diagnostics::write_png(&image, path)?;
        println!("Aperçu : {} ({} × {})", path.display(), image.width, image.height);
        return Ok(());
    }
    let image = diagnostics::render_preview(
        BenchmarkOptions {
            width: size.0,
            height: size.1,
            scale,
            title_bar: false,
            reduced_motion: true,
            renderer,
            pointer: value("--hover").and_then(|v| {
                let (x, y) = v.split_once(',')?;
                Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
            }),
            ..Default::default()
        },
        music,
    )?;
    diagnostics::write_png(&image, path)?;
    println!("Aperçu : {} ({} × {})", path.display(), image.width, image.height);
    Ok(())
}

/// Un ampli Onkyo fictif pour l'aperçu de la télécommande : allumé sur CD (ou sur NET avec
/// une liste et une lecture), Stéréo, zone 2 allumée ; en veille pour « standby ».
fn preview_amp(variant: &str) -> crate::core::amp_remote::session::View {
    use crate::core::amp_remote::model::*;
    let mut caps = crate::core::amp_remote::onkyo::default_caps();
    caps.zone2 = true;
    // « v100 » : volume sur 100, trois chiffres à l'afficheur (TX-RZ900…).
    if variant == "v100" {
        caps.volume_max = 100.;
    }
    let input = |name: &str| caps.inputs.iter().find(|i| i.name.eq_ignore_ascii_case(name)).or(caps.inputs.first()).map(|i| i.id.clone());
    let main_input = if variant == "nav" { input("NET") } else { input("CD") };
    let mut net = Net::default();
    if variant == "nav" {
        net.title = "Spotify".into();
        net.count = 24;
        net.cursor = Some(1);
        let lines = [("Mes titres", "folder"), ("Daft Punk", "artist"), ("Random Access Memories", "album"), ("Get Lucky", "track"), ("Playlists", "playlist")];
        net.lines = lines.iter().map(|(text, kind)| NetLine { text: (*text).into(), kind: (*kind).into() }).collect();
        net.track = "Get Lucky".into();
        net.artist = "Daft Punk".into();
        net.album = "Random Access Memories".into();
        net.time = "02:41 / 06:09".into();
        net.status = "play".into();
    }
    let on = variant != "standby";
    let connected = variant != "offline";
    let state = State {
        connected,
        main: ZoneState { power: on, volume: Some(if variant == "v100" { 36. } else { 42. }), muted: false, input: main_input },
        zone2: Some(ZoneState { power: true, volume: Some(30.), muted: false, input: input("TUNER") }),
        mode: caps.modes.first().cloned(),
        bass: Some(2),
        treble: Some(0),
        net,
    };
    let amp = Amp { id: "onkyo:preview".into(), name: "TX-NR686".into(), brand: Brand::Onkyo, model: "TX-NR686".into(), ip: "192.168.1.20".into(), port: 60128 };
    crate::core::amp_remote::session::View { amp, status: Status { caps, state, cover: None } }
}
