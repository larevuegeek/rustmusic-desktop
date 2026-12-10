use crate::models::servers::HeaderPreset;

#[derive(Debug, Clone, PartialEq)]
pub enum ServerFormMsg {
    /// Subsonic, Jellyfin, Emby ou DLNA.
    OpenAdd,
    /// Connecter RustMusic Server, sur ce serveur trouvé s'il y en a un.
    OpenRustMusic(Option<String>),
    /// RustMusic Server : saisir une autre adresse que celles trouvées.
    OtherAddress,
    OpenFolders(i64),
    Kind(usize),
    Url(String),
    User(String),
    Pass(String),
    Key(String),
    /// Clé d'API (`true`) ou mot de passe.
    WithKey(bool),
    /// Mot de passe affiché ou masqué.
    ToggleReveal,
    /// Touche dans un champ : Entrée valide, Échap annule.
    KeyDown(karbon_ui::ui::runtime::Key),
    Discover,
    /// Un serveur trouvé sur le réseau : sa page de connexion.
    Found(usize),
    Connect,
    /// « Retour » après la connexion, ou « Annuler ».
    Back,
    Name(String),
    Toggle(String),
    Submit,
    /// RustMusic Server : code d'appairage (ou lien du QR code) tapé.
    Code(String),
    /// Code de double authentification tapé.
    Totp(String),
    /// Code d'appairage ↔ identifiant et mot de passe.
    TogglePairing,
    /// Un serveur RustMusic trouvé sur le réseau : son adresse.
    RmFound(usize),
    /// Profil d'écoute choisi : ses bibliothèques.
    Profil(i64),
    /// Section « Accès derrière un proxy » ouverte ou fermée.
    ProxyToggle,
    HeaderAdd(HeaderPreset),
    HeaderName(usize, String),
    HeaderValue(usize, String),
    HeaderUser(usize, String),
    HeaderRemove(usize),
    /// Valeurs des en-têtes affichées ou masquées.
    HeadersReveal,
}
