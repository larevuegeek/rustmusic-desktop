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
}

impl ErrorCode {
    pub const ALL: [ErrorCode; 29] = [
        Self::ImportBusy,
        Self::Busy,
        Self::NotAnImage,
        Self::BadUrl,
        Self::Wikipedia,
        Self::NotDoubtful,
        Self::FolderNotFound,
        Self::ServerPlaylistForeignTrack,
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
    ];

    /// Le code écrit par les services qui rendent encore une `String`, et le nom au journal.
    pub fn legacy(self) -> &'static str {
        match self {
            Self::ImportBusy => "deja_en_cours",
            Self::Busy => "busy",
            Self::NotAnImage => "not_an_image",
            Self::BadUrl => "bad_url",
            Self::Wikipedia => "wikipedia",
            Self::NotDoubtful => "not_doubtful",
            Self::FolderNotFound => "nouveau_dossier_introuvable",
            Self::ServerPlaylistForeignTrack => "server_playlist_foreign_track",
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
const NETWORK_PREFIXES: [&str; 3] = ["serveur injoignable", "client http", "réponse illisible"];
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
}
