use crate::models::servers::*;
use crate::models::servers::DlnaPick;
use crate::core::dlna_client::client::Found;
use crate::core::rustmusic::discovery::Found as RustMusicFound;

#[derive(Debug, Clone)]
pub struct AddServer {
    pub kind: usize,
    /// Fenêtre « Connecter RustMusic Server » : pas de choix de type.
    pub dedicated: bool,
    /// RustMusic Server : adresse saisie à la main plutôt qu'un serveur trouvé.
    pub manual: bool,
    pub url: String,
    pub username: String,
    pub password: String,
    pub api_key: String,
    pub with_key: bool,
    /// Mot de passe affiché en clair.
    pub reveal: bool,
    pub probe: Option<Probe>,
    pub name: String,
    pub chosen: Vec<String>,
    pub dlna: Option<DlnaPick>,
    pub found: Vec<Found>,
    pub searching: bool,
    pub busy: bool,
    pub error: Option<String>,
    /// RustMusic Server : code d'appairage (sinon identifiant et mot de passe).
    pub pairing: bool,
    pub code: String,
    /// Double authentification demandée : le défi, et le code tapé.
    pub challenge: Option<String>,
    pub totp: String,
    /// Serveurs RustMusic trouvés sur le réseau (mDNS).
    pub rm_found: Vec<RustMusicFound>,
    /// Profils d'écoute du compte (identifiant, nom), et celui choisi.
    pub profils: Vec<(i64, String)>,
    pub profil: Option<i64>,
    /// Section « Accès derrière un proxy » ouverte.
    pub proxy_open: bool,
    /// En-têtes privés saisis (jamais relus d'un serveur enregistré).
    pub headers: Vec<HeaderDraft>,
    /// Ligne refusée à la vérification.
    pub bad_header: Option<usize>,
    /// Valeurs des en-têtes affichées en clair.
    pub headers_reveal: bool,
}
