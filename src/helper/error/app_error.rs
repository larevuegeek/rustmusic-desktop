//! L'erreur rendue à l'interface : un code qu'elle traduit, ou un texte venu d'ailleurs rangé
//! par famille (réseau, base, fichier), pour en dire l'essentiel dans la langue choisie.

/// Erreurs connues, traduites par l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    /// Un import est déjà en cours.
    ImportBusy,
    /// Une vérification des artistes est déjà en cours.
    Busy,
    NotAnImage,
    BadUrl,
    /// Wikipédia n'a répondu dans aucune langue.
    Wikipedia,
    /// Le nom ne ressemble pas à plusieurs artistes.
    NotDoubtful,
    /// Le nouveau dossier d'une bibliothèque déplacée est introuvable.
    FolderNotFound,
    /// Un morceau local ne va pas dans une playlist d'un serveur.
    ServerPlaylistForeignTrack,
    /// Des fichiers locaux ne vont pas dans une bibliothèque d'un serveur.
    ServerLibraryLocalFiles,
    LastfmExpired,
    LastfmNoKey,
    LastfmBadKey,
    ListenbrainzTokenRefused,
    ListenbrainzNoAccount,
    /// Le profil administrateur ne se supprime pas.
    AdminProfile,
    /// La bibliothèque n'a aucun dossier.
    NoFolder,
    /// Ce dossier n'est pas dans la bibliothèque.
    FolderNotInLibrary,
    /// Le nom est vide.
    EmptyName,
    /// L'image est introuvable.
    ImageNotFound,
    /// Aucune image référencée : nettoyage annulé par prudence.
    CleanupAborted,
    /// La télécommande est désactivée dans les réglages.
    AmpRemoteDisabled,
    /// Le port est invalide.
    BadPort,
    /// Les lecteurs réseau sont désactivés dans les réglages.
    NetworkPlayersDisabled,
    /// L'adresse du serveur est vide.
    EmptyAddress,
    /// Aucune bibliothèque choisie.
    NoLibraryChosen,
    /// Aucune radio en cours.
    NoRadio,
    /// Aucun dossier de destination.
    NoDestination,
    /// Aucun déplacement à appliquer.
    NothingToMove,
    /// Ce lot a déjà été annulé.
    AlreadyUndone,
    /// L'image est vide.
    EmptyImage,
    /// Ce fichier, album ou artiste n'est plus dans la bibliothèque.
    NotInLibrary,
    /// La playlist n'existe plus.
    PlaylistNotFound,
    /// Le serveur n'existe plus.
    ServerNotFound,
    /// Le serveur est désactivé dans les réglages.
    ServerDisabled,
    /// La connexion au serveur a expiré.
    SessionExpired,
    /// Le lecteur réseau n'est plus trouvé.
    PlayerNotFound,
    /// Les podcasts sont désactivés dans les réglages.
    PodcastsDisabled,
    /// Les radios sont désactivées dans les réglages.
    RadiosDisabled,
    /// Le podcast n'existe plus.
    PodcastNotFound,
    /// L'épisode n'existe plus.
    EpisodeNotFound,
    /// La radio n'existe plus.
    RadioNotFound,
    /// Le flux n'a rien renvoyé.
    EmptyFeed,
    /// Un serveur DLNA n'a pas de playlists.
    NoServerPlaylists,
    /// Au moins deux artistes pour séparer un nom.
    TwoArtistsNeeded,
    /// Aucune parole LRCLIB à enregistrer.
    NoLyricsToSave,
    /// Piste d'une feuille CUE : son fichier porte tout l'album, rien ne s'y écrit.
    CueTrackReadOnly,
    /// Piste d'une feuille CUE : ses bornes sont introuvables, la feuille a changé.
    CueTrackNotPlayable,
    /// Le lot est introuvable.
    BatchNotFound,
    /// Le fichier n'est pas un export RustMusic.
    NotAnExport,
    /// L'export vient d'une version plus récente.
    ExportTooNew,
    /// Identifiants refusés par le serveur.
    BadCredentials,
    /// L'adresse ne mène pas au type de serveur choisi.
    NotAServer,
    /// Serveur plus récent que l'application.
    ServerTooNew,
    /// Serveur trop ancien pour les sessions d'application.
    ServerTooOld,
    /// Serveur pas encore installé.
    ServerNotInstalled,
    /// Identifiant et mot de passe requis.
    CredentialsRequired,
    /// Nom d'utilisateur requis.
    UsernameRequired,
    /// RustMusic Server se connecte par appairage.
    PairingRequired,
    /// Utilisateur introuvable sur le serveur.
    UserNotFound,
    /// Élément introuvable sur le serveur.
    ItemNotOnServer,
    /// L'adresse n'est pas un flux de podcast.
    NotAFeed,
    /// Flux trop volumineux.
    FeedTooLarge,
    /// L'adresse n'est pas un flux audio.
    NotAStream,
    /// Aucun lecteur réseau choisi.
    NoPlayerChosen,
    /// Le lecteur réseau ne lit pas ce format.
    PlayerUnsupportedFormat,
    /// Pas de DSD en AirPlay.
    /// L'appareil AirPlay ne répond pas.
    AirplayUnreachable,
    /// L'appareil AirPlay sert un autre émetteur.
    AirplayBusy,
    /// L'appareil AirPlay demande un mot de passe.
    AirplayPassword,
    /// L'appareil AirPlay refuse la lecture.
    AirplayRefused,
    /// L'appareil AirPlay a coupé pendant la lecture.
    AirplayLost,
    /// AirPlay 2 : l'appareil veut être associé, ou a oublié l'association.
    AirplayPairingRequired,
    /// AirPlay 2 : code d'association faux.
    AirplayWrongCode,
    /// AirPlay 2 : l'appareil refuse de s'associer.
    AirplayPairingRefused,
    /// AirPlay 2 : l'appareil n'a pas pu suivre notre horloge.
    AirplayClock,
    /// Aucun ampli piloté.
    NoAmp,
    /// Le service en ligne est surchargé.
    ServiceBusy,
    /// Identifiant invalide pour le service.
    BadId,
    /// Piste absente de l'édition choisie.
    TrackNotInRelease,
    /// Trop de règles dans une playlist intelligente.
    TooManyRules,
    /// Groupes de règles trop imbriqués.
    RulesTooDeep,
    /// Une règle attend une valeur.
    RuleNeedsValue,
    /// Une règle attend un nombre.
    RuleNeedsNumber,
    /// L'opérateur « entre » attend deux valeurs.
    RuleNeedsTwoValues,
    /// Le classement demande au moins un rang.
    RankNeedsOne,
    /// Écriture des tags impossible pour ce format.
    TagsUnsupportedFormat,
    /// Le lecteur réseau n'a pas démarré la lecture.
    PlayerDidNotStart,
    /// Code d'appairage inconnu ou expiré.
    PairingCodeInvalid,
    /// Session RustMusic Server révoquée ou expirée.
    ServerSessionRevoked,
    /// Le serveur refuse le mot de passe, il veut une clé d'API.
    ServerNeedsApiKey,
    /// Méthode de connexion refusée.
    AuthMethodRefused,
    /// Accès refusé pour cet utilisateur.
    AccessDenied,
    /// La radio a coupé ou terminé sa diffusion.
    RadioStreamEnded,
    /// Nom d'en-tête privé invalide.
    ProxyHeaderName,
    /// Valeur d'en-tête privé invalide.
    ProxyHeaderValue,
    /// En-tête géré par RustMusic lui-même.
    ProxyHeaderReserved,
    /// En-tête privé en double.
    ProxyHeaderDuplicate,
    /// Trop d'en-têtes privés.
    ProxyHeadersTooMany,
    /// En-têtes privés : HTTPS exigé hors réseau local.
    ProxyHeadersNeedHttps,
    /// Redirection vers une autre adresse refusée.
    ProxyRedirectRefused,
}

impl ErrorCode {
    pub const ALL: [ErrorCode; 99] = [
        Self::ImportBusy,
        Self::Busy,
        Self::NotAnImage,
        Self::BadUrl,
        Self::Wikipedia,
        Self::NotDoubtful,
        Self::FolderNotFound,
        Self::ServerPlaylistForeignTrack,
        Self::ServerLibraryLocalFiles,
        Self::LastfmExpired,
        Self::LastfmNoKey,
        Self::LastfmBadKey,
        Self::ListenbrainzTokenRefused,
        Self::ListenbrainzNoAccount,
        Self::AdminProfile,
        Self::NoFolder,
        Self::FolderNotInLibrary,
        Self::EmptyName,
        Self::ImageNotFound,
        Self::CleanupAborted,
        Self::AmpRemoteDisabled,
        Self::BadPort,
        Self::NetworkPlayersDisabled,
        Self::EmptyAddress,
        Self::NoLibraryChosen,
        Self::NoRadio,
        Self::NoDestination,
        Self::NothingToMove,
        Self::AlreadyUndone,
        Self::EmptyImage,
        Self::NotInLibrary,
        Self::PlaylistNotFound,
        Self::ServerNotFound,
        Self::ServerDisabled,
        Self::SessionExpired,
        Self::PlayerNotFound,
        Self::PodcastsDisabled,
        Self::RadiosDisabled,
        Self::PodcastNotFound,
        Self::EpisodeNotFound,
        Self::RadioNotFound,
        Self::EmptyFeed,
        Self::NoServerPlaylists,
        Self::TwoArtistsNeeded,
        Self::NoLyricsToSave,
        Self::CueTrackReadOnly,
        Self::CueTrackNotPlayable,
        Self::BatchNotFound,
        Self::NotAnExport,
        Self::ExportTooNew,
        Self::BadCredentials,
        Self::NotAServer,
        Self::ServerTooNew,
        Self::ServerTooOld,
        Self::ServerNotInstalled,
        Self::CredentialsRequired,
        Self::UsernameRequired,
        Self::PairingRequired,
        Self::UserNotFound,
        Self::ItemNotOnServer,
        Self::NotAFeed,
        Self::FeedTooLarge,
        Self::NotAStream,
        Self::NoPlayerChosen,
        Self::PlayerUnsupportedFormat,
        Self::AirplayUnreachable,
        Self::AirplayBusy,
        Self::AirplayPassword,
        Self::AirplayRefused,
        Self::AirplayLost,
        Self::AirplayPairingRequired,
        Self::AirplayWrongCode,
        Self::AirplayPairingRefused,
        Self::AirplayClock,
        Self::NoAmp,
        Self::ServiceBusy,
        Self::BadId,
        Self::TrackNotInRelease,
        Self::TooManyRules,
        Self::RulesTooDeep,
        Self::RuleNeedsValue,
        Self::RuleNeedsNumber,
        Self::RuleNeedsTwoValues,
        Self::RankNeedsOne,
        Self::TagsUnsupportedFormat,
        Self::PlayerDidNotStart,
        Self::PairingCodeInvalid,
        Self::ServerSessionRevoked,
        Self::ServerNeedsApiKey,
        Self::AuthMethodRefused,
        Self::AccessDenied,
        Self::RadioStreamEnded,
        Self::ProxyHeaderName,
        Self::ProxyHeaderValue,
        Self::ProxyHeaderReserved,
        Self::ProxyHeaderDuplicate,
        Self::ProxyHeadersTooMany,
        Self::ProxyHeadersNeedHttps,
        Self::ProxyRedirectRefused,
    ];

    /// Le code écrit par les services qui rendent encore une `String`, et le nom au journal.
    pub const fn legacy(self) -> &'static str {
        match self {
            Self::ImportBusy => "deja_en_cours",
            Self::Busy => "busy",
            Self::NotAnImage => "not_an_image",
            Self::BadUrl => "bad_url",
            Self::Wikipedia => "wikipedia",
            Self::NotDoubtful => "not_doubtful",
            Self::FolderNotFound => "nouveau_dossier_introuvable",
            Self::ServerPlaylistForeignTrack => "server_playlist_foreign_track",
            Self::ServerLibraryLocalFiles => "server_library_local_files",
            Self::LastfmExpired => "expired",
            Self::LastfmNoKey => "no_key",
            Self::LastfmBadKey => "bad_key",
            Self::ListenbrainzTokenRefused => "token_refused",
            Self::ListenbrainzNoAccount => "no_account",
            Self::AdminProfile => "admin_profile",
            Self::NoFolder => "no_folder",
            Self::FolderNotInLibrary => "folder_not_in_library",
            Self::EmptyName => "empty_name",
            Self::ImageNotFound => "image_not_found",
            Self::CleanupAborted => "cleanup_aborted",
            Self::AmpRemoteDisabled => "amp_remote_disabled",
            Self::BadPort => "bad_port",
            Self::NetworkPlayersDisabled => "network_players_disabled",
            Self::EmptyAddress => "empty_address",
            Self::NoLibraryChosen => "no_library_chosen",
            Self::NoRadio => "no_radio",
            Self::NoDestination => "no_destination",
            Self::NothingToMove => "nothing_to_move",
            Self::AlreadyUndone => "already_undone",
            Self::EmptyImage => "empty_image",
            Self::NotInLibrary => "not_in_library",
            Self::PlaylistNotFound => "playlist_not_found",
            Self::ServerNotFound => "server_not_found",
            Self::ServerDisabled => "server_disabled",
            Self::SessionExpired => "session_expired",
            Self::PlayerNotFound => "player_not_found",
            Self::PodcastsDisabled => "podcasts_disabled",
            Self::RadiosDisabled => "radios_disabled",
            Self::PodcastNotFound => "podcast_not_found",
            Self::EpisodeNotFound => "episode_not_found",
            Self::RadioNotFound => "radio_not_found",
            Self::EmptyFeed => "empty_feed",
            Self::NoServerPlaylists => "no_server_playlists",
            Self::TwoArtistsNeeded => "two_artists_needed",
            Self::NoLyricsToSave => "no_lyrics_to_save",
            Self::CueTrackReadOnly => "cue_track_read_only",
            Self::CueTrackNotPlayable => "cue_track_not_playable",
            Self::BatchNotFound => "batch_not_found",
            Self::NotAnExport => "not_an_export",
            Self::ExportTooNew => "export_too_new",
            Self::BadCredentials => "bad_credentials",
            Self::NotAServer => "not_a_server",
            Self::ServerTooNew => "server_too_new",
            Self::ServerTooOld => "server_too_old",
            Self::ServerNotInstalled => "server_not_installed",
            Self::CredentialsRequired => "credentials_required",
            Self::UsernameRequired => "username_required",
            Self::PairingRequired => "pairing_required",
            Self::UserNotFound => "user_not_found",
            Self::ItemNotOnServer => "item_not_on_server",
            Self::NotAFeed => "not_a_feed",
            Self::FeedTooLarge => "feed_too_large",
            Self::NotAStream => "not_a_stream",
            Self::NoPlayerChosen => "no_player_chosen",
            Self::PlayerUnsupportedFormat => "player_unsupported_format",
            Self::AirplayUnreachable => "airplay_unreachable",
            Self::AirplayBusy => "airplay_busy",
            Self::AirplayPassword => "airplay_password",
            Self::AirplayRefused => "airplay_refused",
            Self::AirplayLost => "airplay_lost",
            Self::AirplayPairingRequired => "airplay_pairing_required",
            Self::AirplayWrongCode => "airplay_wrong_code",
            Self::AirplayPairingRefused => "airplay_pairing_refused",
            Self::AirplayClock => "airplay_clock",
            Self::NoAmp => "no_amp",
            Self::ServiceBusy => "service_busy",
            Self::BadId => "bad_id",
            Self::TrackNotInRelease => "track_not_in_release",
            Self::TooManyRules => "too_many_rules",
            Self::RulesTooDeep => "rules_too_deep",
            Self::RuleNeedsValue => "rule_needs_value",
            Self::RuleNeedsNumber => "rule_needs_number",
            Self::RuleNeedsTwoValues => "rule_needs_two_values",
            Self::RankNeedsOne => "rank_needs_one",
            Self::TagsUnsupportedFormat => "tags_unsupported_format",
            Self::PlayerDidNotStart => "player_did_not_start",
            Self::PairingCodeInvalid => "pairing_code_invalid",
            Self::ServerSessionRevoked => "server_session_revoked",
            Self::ServerNeedsApiKey => "server_needs_api_key",
            Self::AuthMethodRefused => "auth_method_refused",
            Self::AccessDenied => "access_denied",
            Self::RadioStreamEnded => "radio_stream_ended",
            Self::ProxyHeaderName => "proxy_header_name",
            Self::ProxyHeaderValue => "proxy_header_value",
            Self::ProxyHeaderReserved => "proxy_header_reserved",
            Self::ProxyHeaderDuplicate => "proxy_header_duplicate",
            Self::ProxyHeadersTooMany => "proxy_headers_too_many",
            Self::ProxyHeadersNeedHttps => "proxy_headers_need_https",
            Self::ProxyRedirectRefused => "proxy_redirect_refused",
        }
    }

    pub fn from_legacy(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.legacy() == code)
    }
}

/// Code écrit par les services d'écoute quand le service ne répond pas.
pub const UNREACHABLE: &str = "unreachable";

/// Une erreur à montrer : un code connu, ou le texte d'origine avec sa famille.
#[derive(Debug, Clone, PartialEq)]
pub enum AppError {
    Code(ErrorCode),
    /// Serveur ou service injoignable, réponse illisible.
    Network(String),
    Database(String),
    File(std::io::ErrorKind, String),
    /// Texte d'une commande pas encore convertie, montré en détail.
    Text(String),
}

/// Préfixes des anciens messages, rangés par famille.
// Les formes françaises restent pour les textes déjà enregistrés (boîte d'envoi des serveurs).
const NETWORK_PREFIXES: [&str; 6] = ["server unreachable", "http client", "unreadable response", "serveur injoignable", "client http", "réponse illisible"];
const DATABASE_PREFIXES: [&str; 3] = ["db error", "db upsert error", "db delete error"];

impl From<String> for AppError {
    fn from(text: String) -> Self {
        let text = text.trim().to_string();
        if let Some(code) = ErrorCode::from_legacy(&text) {
            return Self::Code(code);
        }
        if text == UNREACHABLE {
            return Self::Network(String::new());
        }
        let low = text.to_lowercase();
        let rest = |prefix: &str| text[prefix.len()..].trim_start_matches([' ', ':']).trim().to_string();
        if let Some(p) = NETWORK_PREFIXES.iter().find(|p| low.starts_with(*p)) {
            return Self::Network(rest(p));
        }
        if let Some(p) = DATABASE_PREFIXES.iter().find(|p| low.starts_with(*p)) {
            return Self::Database(rest(p));
        }
        Self::Text(text)
    }
}

impl From<&str> for AppError {
    fn from(text: &str) -> Self {
        text.to_string().into()
    }
}

impl From<ErrorCode> for AppError {
    fn from(code: ErrorCode) -> Self {
        Self::Code(code)
    }
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        Self::Database(e.to_string())
    }
}

impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        Self::Network(e.to_string())
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        Self::File(e.kind(), e.to_string())
    }
}

impl From<tokio::task::JoinError> for AppError {
    fn from(e: tokio::task::JoinError) -> Self {
        Self::Text(e.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        Self::Text(e.to_string())
    }
}

impl From<Box<dyn std::error::Error>> for AppError {
    fn from(e: Box<dyn std::error::Error>) -> Self {
        Self::Text(e.to_string())
    }
}

impl From<Box<dyn std::error::Error + Send + Sync>> for AppError {
    fn from(e: Box<dyn std::error::Error + Send + Sync>) -> Self {
        Self::Text(e.to_string())
    }
}

impl AppError {
    /// Une erreur d'une bibliothèque tierce sans famille connue : son texte en détail.
    pub fn text(e: impl std::fmt::Display) -> Self {
        Self::Text(e.to_string())
    }

    /// Violation d'unicité en base : un nom déjà pris.
    pub fn is_duplicate(&self) -> bool {
        matches!(self, Self::Database(t) | Self::Text(t) if t.contains("UNIQUE") || t.contains("duplicate"))
    }
}

impl std::fmt::Display for AppError {
    /// Pour le journal : le code ou le texte d'origine.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Code(c) => f.write_str(c.legacy()),
            Self::Network(t) if t.is_empty() => f.write_str(UNREACHABLE),
            Self::Network(t) | Self::Database(t) | Self::File(_, t) | Self::Text(t) => f.write_str(t),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_legacy_code_comes_back_as_its_code() {
        for code in ErrorCode::ALL {
            assert_eq!(AppError::from(code.legacy()), AppError::Code(code));
        }
    }

    #[test]
    fn old_messages_are_sorted_by_family() {
        assert_eq!(AppError::from("serveur injoignable : builder error"), AppError::Network("builder error".into()));
        assert_eq!(AppError::from("DB error : locked"), AppError::Database("locked".into()));
        assert_eq!(AppError::from("DB error: locked"), AppError::Database("locked".into()));
        assert_eq!(AppError::from(UNREACHABLE), AppError::Network(String::new()));
        assert_eq!(AppError::from("Nom vide"), AppError::Text("Nom vide".into()));
    }

    /// Chaque code brut écrit dans le code (`Err` suivi d'un code entre guillemets) doit être connu : sinon il
    /// arriverait tel quel à l'écran.
    #[test]
    fn every_raw_code_in_the_sources_is_known() {
        fn visit(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    visit(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for part in text.split("Err(\"").skip(1) {
                        let code: String = part.chars().take_while(|c| *c != '"').collect();
                        let snake = code.contains('_') || code.chars().all(|c| c.is_ascii_lowercase());
                        if !code.is_empty() && snake && code.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
                            out.push((path.display().to_string(), code));
                        }
                    }
                }
            }
        }
        let mut found = Vec::new();
        visit(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
        assert!(found.iter().any(|(_, c)| c == "expired"), "le parcours ne trouve rien");
        let unknown: Vec<_> = found.iter().filter(|(_, c)| ErrorCode::from_legacy(c).is_none() && c != UNREACHABLE).collect();
        assert!(unknown.is_empty(), "codes d'erreur sans traduction (ErrorCode) : {unknown:?}");
    }

    /// Les commandes et les services n'écrivent pas de phrase d'erreur : elle arriverait telle
    /// quelle à l'écran, dans une seule langue. Un cas connu est un `ErrorCode`, un texte
    /// technique passe par `AppError::text`.
    #[test]
    fn no_hand_written_error_sentence_in_commands_and_services() {
        // Erreurs gardées en texte : la boîte d'envoi des serveurs y reconnaît « serveur injoignable ».
        const KEPT: [&str; 1] = ["feedback_service.rs"];
        const OPENINGS: [&str; 6] = ["Err(\"", "Err(format!(\"", "ok_or(\"", "ok_or_else(|| \"", "ok_or_else(|| format!(\"", "map_err(|e| format!(\""];
        fn visit(dir: &std::path::Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                if path.is_dir() {
                    visit(&path, out);
                } else if name.ends_with(".rs") && name != "tests.rs" && !KEPT.contains(&name) {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for (n, line) in text.lines().enumerate() {
                        for opening in OPENINGS {
                            for part in line.split(opening).skip(1) {
                                let literal: String = part.chars().take_while(|c| *c != '"').collect();
                                if literal.contains(' ') {
                                    out.push(format!("{}:{} {literal}", path.display(), n + 1));
                                }
                            }
                        }
                    }
                }
            }
        }
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        visit(&src.join("commands"), &mut found);
        visit(&src.join("service"), &mut found);
        assert!(found.is_empty(), "phrases d'erreur écrites à la main : {found:#?}");
    }

    /// Un champ d'erreur des vues reçoit un texte traduit (`full()`, `t(…)`) ou une clé, jamais le texte brut.
    #[test]
    fn error_fields_get_translated_text() {
        const ALLOWED: [&str; 4] = [".full()", "t(", "pattern_error_message(", "service_error("];
        fn visit(dir: &std::path::Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    visit(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for (n, line) in text.lines().enumerate() {
                        let Some((_, value)) = line.split_once("error = Some(") else { continue };
                        let key = value.split('"').skip(1).step_by(2).any(|s| s.contains('.') && !s.contains(' '));
                        if !key && !ALLOWED.iter().any(|a| value.contains(a)) {
                            out.push(format!("{}:{} {}", path.display(), n + 1, line.trim()));
                        }
                    }
                }
            }
        }
        let mut found = Vec::new();
        visit(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("controller"), &mut found);
        assert!(found.is_empty(), "erreurs affichées sans traduction : {found:#?}");
    }

    /// Le cœur rend un code ou un détail technique en anglais, jamais une phrase en français.
    #[test]
    fn no_french_error_text_in_core() {
        const MARKERS: [&str; 10] = ["Err(", "ok_or", "map_err", "Malformed(", "InvalidRequest(", "UnsupportedFormat(", "InitFailed(", "io::Error::new(", "io::Error::other(", "last_error ="];
        fn french(s: &str) -> bool {
            s.contains(" : ") || s.chars().any(|c| "àâçéèêëîïôûùœ«»".contains(c))
        }
        fn visit(dir: &std::path::Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                if path.is_dir() {
                    visit(&path, out);
                } else if name.ends_with(".rs") && name != "tests.rs" {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let lines: Vec<&str> = text.lines().collect();
                    for (n, line) in lines.iter().enumerate() {
                        // Un module de tests en ligne : la suite n'est pas du code livré.
                        if line.trim() == "#[cfg(test)]" && lines.get(n + 1).is_some_and(|l| l.trim_start().starts_with("mod ") && l.trim_end().ends_with('{')) {
                            break;
                        }
                        let code = line.split("//").next().unwrap_or_default();
                        if code.contains("log::") {
                            continue;
                        }
                        let prev = if n > 0 { lines[n - 1].split("//").next().unwrap_or_default().trim_end() } else { "" };
                        let watched = MARKERS.iter().any(|m| code.contains(m)) || (prev.ends_with('(') && MARKERS.iter().any(|m| prev.contains(m)));
                        if watched && code.split('"').skip(1).step_by(2).any(french) {
                            out.push(format!("{}:{} {}", path.display(), n + 1, line.trim()));
                        }
                    }
                }
            }
        }
        let mut found = Vec::new();
        visit(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("core"), &mut found);
        assert!(found.is_empty(), "erreurs en français dans le cœur : {found:#?}");
    }
}
