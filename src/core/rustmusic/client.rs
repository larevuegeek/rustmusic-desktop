//! Client de RustMusic Server (API native) : appairage par code ou connexion, session par
//! appareil (jeton d'accès de 15 min, jeton de renouvellement qui tourne à chaque usage),
//! profil d'écoute choisi par `X-Profil-Id`.
//!
//! Le jeton de renouvellement est la seule chose gardée en base (`media_servers.token`) ; le
//! jeton d'accès vit en mémoire. Chaque renouvellement consomme l'ancien : il est donc fait
//! une seule fois à la fois par session, et le nouveau est enregistré aussitôt (voir
//! [`Session::persist_with`]). Une session révoquée depuis le serveur (Réglages › Appareils
//! connectés) demande un nouvel appairage.

use crate::helper::error::app_error::ErrorCode;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use reqwest::{Method, RequestBuilder, StatusCode};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::core::remote::proxy::{send_error, ProxyHeaders};
use crate::core::subsonic::client::{MusicFolder, ServerInfo};

/// Ce que le serveur dit de lui (`GET /api/server`).
pub const PRODUCT: &str = "rustmusic-server";
/// Version d'API comprise par ce client.
pub const API_VERSION: i64 = 1;
/// Formats que le lecteur de RustMusic décode lui-même : le reste est converti par le
/// serveur (FLAC d'abord). Une piste d'image SACD part toujours convertie.
pub const CODECS: &str = "flac,alac,mp3,aac,vorbis,opus,wav,aiff,dsd";

/// Marge avant l'expiration du jeton d'accès : renouvelé un peu avant.
const EARLY_REFRESH: Duration = Duration::from_secs(60);

const SESSION_EXPIRED: &str = ErrorCode::ServerSessionRevoked.legacy();

/// Enregistre le nouveau jeton de renouvellement (en base).
pub type Persist = Arc<dyn Fn(String) -> Pin<Box<dyn Future<Output = ()> + Send>> + Send + Sync>;

#[derive(Default)]
struct Tokens {
    access: Option<(String, Instant)>,
    refresh: String,
}

/// La session de l'appareil sur un serveur, partagée par toutes les copies du client.
pub struct Session {
    tokens: Mutex<Tokens>,
    /// Un renouvellement à la fois : deux renouvellements simultanés feraient révoquer le second.
    refreshing: tokio::sync::Mutex<()>,
    persist: Mutex<Option<Persist>>,
}

impl Session {
    fn new(refresh: String, access: Option<(String, Instant)>) -> Arc<Session> {
        Arc::new(Session { tokens: Mutex::new(Tokens { access, refresh }), refreshing: Default::default(), persist: Mutex::new(None) })
    }

    pub fn refresh_token(&self) -> String {
        self.tokens.lock().unwrap_or_else(|e| e.into_inner()).refresh.clone()
    }

    /// Où enregistrer le jeton suivant (le serveur enregistré : sa ligne en base).
    pub fn persist_with(&self, persist: Persist) {
        *self.persist.lock().unwrap_or_else(|e| e.into_inner()) = Some(persist);
    }

    fn valid_access(&self) -> Option<String> {
        let tokens = self.tokens.lock().unwrap_or_else(|e| e.into_inner());
        tokens.access.as_ref().filter(|(_, until)| Instant::now() + EARLY_REFRESH < *until).map(|(t, _)| t.clone())
    }

    pub(crate) fn forget_access(&self) {
        self.tokens.lock().unwrap_or_else(|e| e.into_inner()).access = None;
    }
}

/// Les sessions connues, par jeton de renouvellement (l'actuel et les précédents) : un client
/// recréé depuis la base retrouve la session vivante et son jeton d'accès.
fn sessions() -> &'static Mutex<HashMap<String, Arc<Session>>> {
    static SESSIONS: OnceLock<Mutex<HashMap<String, Arc<Session>>>> = OnceLock::new();
    SESSIONS.get_or_init(Default::default)
}

fn session_for(refresh: &str) -> Arc<Session> {
    let mut map = sessions().lock().unwrap_or_else(|e| e.into_inner());
    map.entry(refresh.to_string()).or_insert_with(|| Session::new(refresh.to_string(), None)).clone()
}

/// Un serveur joint : adresse, profil d'écoute, session.
#[derive(Clone)]
pub struct Server {
    pub base: String,
    /// Profil d'écoute (`X-Profil-Id`) ; `None` : le premier du compte.
    pub profil: Option<i64>,
    pub session: Arc<Session>,
    /// En-têtes privés (proxy inverse) ; vides le plus souvent.
    pub proxy: ProxyHeaders,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RustMusicServer").field("base", &self.base).field("profil", &self.profil).finish_non_exhaustive()
    }
}

/// Comment se connecter.
#[derive(Debug, Clone)]
pub enum Credentials {
    /// Code affiché par le serveur (Réglages › Applications › Connecter un appareil).
    Pairing(String),
    Password { login: String, password: String },
    /// Suite d'une connexion par mot de passe : code de l'application d'authentification.
    TwoFactor { challenge: String, code: String },
}

/// Issue d'une connexion.
pub enum Connected {
    Ready(Server),
    /// Double authentification : `challenge` à renvoyer avec le code.
    TwoFactor { challenge: String },
}

/// Un profil d'écoute du compte.
#[derive(Debug, Clone, PartialEq)]
pub struct Profil {
    pub id: i64,
    pub name: String,
}

/// Le compte connecté et ses profils.
#[derive(Debug, Clone)]
pub struct Account {
    pub login: String,
    pub profils: Vec<Profil>,
}

#[derive(Deserialize)]
struct AppSession {
    access_token: String,
    expires_in: i64,
    refresh_token: String,
}

/// Erreur réseau : formulée pour que la boîte d'envoi la reconnaisse (`is_unreachable`).
fn unreachable(e: reqwest::Error) -> String {
    send_error(&e)
}

/// Adresse saisie → base (`http://hôte:port`, sans `/api` ni `/` final) ; `http://` par défaut.
pub fn trim_base(raw: &str) -> String {
    let mut s = raw.trim().trim_end_matches('/').to_string();
    for suffix in ["/api", "/account", "/auth/login"] {
        if s.to_ascii_lowercase().ends_with(suffix) {
            s.truncate(s.len() - suffix.len());
        }
    }
    let s = s.trim_end_matches('/').to_string();
    if s.contains("://") { s } else { format!("http://{s}") }
}

/// Le nom de cet ordinateur, montré dans les appareils connectés du serveur.
pub fn device_name() -> String {
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok());
    device_label(host.as_deref())
}

/// Un en-tête HTTP n'accepte que l'ASCII visible : sinon reqwest refuse de construire la requête.
fn device_label(host: Option<&str>) -> String {
    let host: String = host
        .unwrap_or_default()
        .trim()
        .chars()
        .map(|c| if c.is_ascii_graphic() || c == ' ' { c } else { '_' })
        .collect();
    if host.is_empty() { "RustMusic Desktop".into() } else { format!("RustMusic - {host}") }
}

/// Une réponse JSON lue : l'enveloppe `{ valid, data, errors }`, ou le message d'une erreur HTTP.
async fn read(resp: reqwest::Response) -> Result<Value, String> {
    let status = resp.status();
    let body: Value = resp.json().await.unwrap_or(Value::Null);
    if status == StatusCode::UNAUTHORIZED {
        return Err(SESSION_EXPIRED.into());
    }
    if !status.is_success() {
        let message = body.get("message").and_then(Value::as_str).map(str::to_string);
        return Err(match status.as_u16() {
            403 => message.unwrap_or_else(|| "accès refusé pour ce profil".into()),
            404 => message.unwrap_or_else(|| ErrorCode::ItemNotOnServer.legacy().into()),
            // Mise à jour du serveur, proxy en panne : la boîte d'envoi réessaiera.
            502..=504 => format!("server: HTTP {}", status.as_u16()),
            code => message.unwrap_or_else(|| format!("erreur du serveur ({code})")),
        });
    }
    if body.get("valid").and_then(Value::as_bool) == Some(false) {
        let errors: Vec<String> = body
            .get("errors")
            .and_then(Value::as_object)
            .map(|m| m.values().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        return Err(if errors.is_empty() { "request refused by the server".into() } else { errors.join(" ") });
    }
    if body.get("valid").is_none() {
        return Err(ErrorCode::NotAServer.legacy().into());
    }
    Ok(body.get("data").cloned().unwrap_or(Value::Null))
}

/// `GET /api/server` : identité du serveur, sans session.
pub async fn identify(base: &str, proxy: &ProxyHeaders) -> Result<ServerInfo, String> {
    let resp = proxy
        .get(&format!("{base}/api/server"))
        .timeout(Duration::from_secs(8))
        .send()
        .await
        .map_err(unreachable)?;
    if !resp.status().is_success() {
        return Err(ErrorCode::NotAServer.legacy().into());
    }
    let data = read(resp).await?;
    if data.get("product").and_then(Value::as_str) != Some(PRODUCT) {
        return Err(ErrorCode::NotAServer.legacy().into());
    }
    if data.get("api").and_then(Value::as_i64).is_some_and(|v| v > API_VERSION) {
        return Err(ErrorCode::ServerTooNew.legacy().into());
    }
    if data.get("installed").and_then(Value::as_bool) == Some(false) {
        return Err(ErrorCode::ServerNotInstalled.legacy().into());
    }
    Ok(ServerInfo {
        name: data.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).map(str::to_string),
        device_id: data.get("id").and_then(Value::as_str).map(str::to_string),
        kind: Some("RustMusic Server".into()),
        ..Default::default()
    })
}

/// En-têtes d'une application : jetons rendus dans le corps, appareil nommé.
fn as_app(req: RequestBuilder) -> RequestBuilder {
    req.header("X-RustMusic-Client", "desktop").header("X-RustMusic-Device", device_name())
}

/// Code d'appairage tel que tapé, ou adresse `rustmusic://pair?url=…&code=…` collée en entier
/// (le contenu du QR code) : (adresse du serveur s'il y en a une, code).
pub fn parse_pairing(input: &str) -> (Option<String>, String) {
    let input = input.trim();
    if let Some(query) = input.strip_prefix("rustmusic://pair?") {
        let mut url = None;
        let mut code = String::new();
        for pair in query.split('&') {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            let v = urlencoding::decode(v).map(|v| v.into_owned()).unwrap_or_default();
            match k {
                "url" => url = Some(v),
                "code" => code = v,
                _ => {}
            }
        }
        return (url, code);
    }
    (None, input.to_string())
}

/// Se connecte : appairage, mot de passe ou code de double authentification.
pub async fn connect(base: &str, credentials: Credentials, proxy: ProxyHeaders) -> Result<Connected, String> {
    let (path, body) = match &credentials {
        Credentials::Pairing(code) => ("pairing/claim", json!({ "code": parse_pairing(code).1 })),
        Credentials::Password { login, password } => ("login", json!({ "login": login, "password": password })),
        Credentials::TwoFactor { challenge, code } => ("2fa/verify", json!({ "challenge": challenge, "code": code.trim() })),
    };
    let resp = as_app(proxy.post(&format!("{base}/api/auth/{path}")))
        .json(&body)
        .send()
        .await
        .map_err(unreachable)?;
    let data = read(resp).await.map_err(|e| match credentials {
        Credentials::Pairing(_) if e == SESSION_EXPIRED => ErrorCode::PairingCodeInvalid.legacy().to_string(),
        _ => e,
    })?;
    if data.get("two_factor").and_then(Value::as_bool) == Some(true) {
        let challenge = data.get("challenge").and_then(Value::as_str).ok_or("two-factor authentication without a challenge")?;
        return Ok(Connected::TwoFactor { challenge: challenge.to_string() });
    }
    let session: AppSession = serde_json::from_value(data.get("session").cloned().unwrap_or(Value::Null))
        .map_err(|_| ErrorCode::ServerTooOld.legacy().to_string())?;
    let until = Instant::now() + Duration::from_secs(session.expires_in.max(60) as u64);
    let cell = Session::new(session.refresh_token.clone(), Some((session.access_token, until)));
    sessions().lock().unwrap_or_else(|e| e.into_inner()).insert(session.refresh_token, cell.clone());
    Ok(Connected::Ready(Server { base: base.to_string(), profil: None, session: cell, proxy }))
}

impl Server {
    /// Le serveur enregistré : son jeton de renouvellement et son profil.
    pub fn restore(base: String, refresh: &str, profil: Option<i64>, proxy: ProxyHeaders) -> Server {
        Server { base, profil, session: session_for(refresh), proxy }
    }

    /// Un jeton d'accès valable : celui en mémoire, sinon renouvelé (une fois pour toutes les
    /// demandes simultanées).
    pub async fn access_token(&self) -> Result<String, String> {
        if let Some(t) = self.session.valid_access() {
            return Ok(t);
        }
        let _guard = self.session.refreshing.lock().await;
        // Un autre l'a renouvelé pendant l'attente.
        if let Some(t) = self.session.valid_access() {
            return Ok(t);
        }
        let refresh = self.session.refresh_token();
        let resp = self
            .proxy
            .post(&format!("{}/api/auth/refresh", self.base))
            .header("X-RustMusic-Client", "desktop")
            .json(&json!({ "refresh_token": refresh }))
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .map_err(unreachable)?;
        let data = read(resp).await?;
        let session: AppSession = serde_json::from_value(data).map_err(|_| "unreadable session renewal".to_string())?;
        let until = Instant::now() + Duration::from_secs(session.expires_in.max(60) as u64);
        {
            let mut tokens = self.session.tokens.lock().unwrap_or_else(|e| e.into_inner());
            tokens.access = Some((session.access_token.clone(), until));
            tokens.refresh = session.refresh_token.clone();
        }
        sessions().lock().unwrap_or_else(|e| e.into_inner()).insert(session.refresh_token.clone(), self.session.clone());
        let persist = self.session.persist.lock().unwrap_or_else(|e| e.into_inner()).clone();
        match persist {
            Some(save) => save(session.refresh_token).await,
            None => log::warn!("☁️  Jeton de session renouvelé sans serveur enregistré ({})", self.base),
        }
        Ok(session.access_token)
    }

    /// En-têtes d'une requête authentifiée (flux, pochettes) : jeton, profil, formats décodés.
    pub async fn auth_headers(&self) -> Result<Vec<(String, String)>, String> {
        let mut headers = vec![("Authorization".to_string(), format!("Bearer {}", self.access_token().await?))];
        if let Some(p) = self.profil {
            headers.push(("X-Profil-Id".into(), p.to_string()));
        }
        headers.push(("X-RustMusic-Codecs".into(), CODECS.into()));
        Ok(headers)
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}/api/{}", self.base, path.trim_start_matches('/'))
    }

    fn builder(&self, method: Method, path: &str, token: &str) -> RequestBuilder {
        let mut req = self.proxy.request(method, &self.url(path)).bearer_auth(token);
        if let Some(p) = self.profil {
            req = req.header("X-Profil-Id", p.to_string());
        }
        req
    }

    /// Envoie la requête ; un 401 (jeton expiré entre-temps) renouvelle la session et réessaie une fois.
    async fn send(&self, method: Method, path: &str, body: Option<&Value>) -> Result<reqwest::Response, String> {
        for attempt in 0..2 {
            let token = self.access_token().await?;
            let mut req = self.builder(method.clone(), path, &token);
            if let Some(b) = body {
                req = req.json(b);
            }
            let resp = req.send().await.map_err(unreachable)?;
            if resp.status() == StatusCode::UNAUTHORIZED && attempt == 0 {
                self.session.forget_access();
                continue;
            }
            return Ok(resp);
        }
        Err(SESSION_EXPIRED.into())
    }

    pub async fn get(&self, path: &str) -> Result<Value, String> {
        read(self.send(Method::GET, path, None).await?).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value, String> {
        read(self.send(Method::POST, path, Some(&body)).await?).await
    }

    pub async fn put(&self, path: &str, body: Value) -> Result<Value, String> {
        read(self.send(Method::PUT, path, Some(&body)).await?).await
    }

    pub async fn delete(&self, path: &str) -> Result<Value, String> {
        read(self.send(Method::DELETE, path, None).await?).await
    }

    /// Octets d'une réponse (image) ; `None` si refusée.
    pub async fn bytes(&self, path: &str) -> Option<Vec<u8>> {
        let resp = self.send(Method::GET, path, None).await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.bytes().await.ok().map(|b| b.to_vec())
    }

    /// Le serveur répond, et la session tient toujours.
    pub async fn ping(&self) -> Result<ServerInfo, String> {
        let info = identify(&self.base, &self.proxy).await?;
        self.access_token().await?;
        Ok(info)
    }

    /// Le compte connecté et ses profils.
    pub async fn account(&self) -> Result<Account, String> {
        let me = self.get("account/me").await?;
        let login = me["user"]["username"].as_str().or_else(|| me["user"]["email"].as_str()).unwrap_or_default().to_string();
        let profils = me["profils"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p.get("is_active").and_then(Value::as_bool) != Some(false))
            .filter_map(|p| Some(Profil { id: p.get("id")?.as_i64()?, name: p.get("name").and_then(Value::as_str).unwrap_or_default().to_string() }))
            .collect();
        Ok(Account { login, profils })
    }

    /// Les bibliothèques du profil : une bibliothèque côté RustMusic chacune.
    pub async fn music_folders(&self) -> Result<Vec<MusicFolder>, String> {
        let list = self.get("libraries").await?;
        Ok(list
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|l| Some(MusicFolder { id: l.get("id")?.as_i64()?.to_string(), name: l.get("name").and_then(Value::as_str).unwrap_or_default().to_string() }))
            .collect())
    }

    /// Ferme la session de cet appareil sur le serveur (il disparaît de ses appareils connectés).
    pub async fn logout(&self) {
        let refresh = self.session.refresh_token();
        let _ = as_app(self.proxy.post(&format!("{}/api/auth/logout", self.base)))
            .json(&json!({ "refresh_token": refresh }))
            .timeout(Duration::from_secs(4))
            .send()
            .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_keep_their_port_and_get_a_scheme() {
        assert_eq!(trim_base("192.168.1.20:3000/"), "http://192.168.1.20:3000");
        assert_eq!(trim_base("https://music.example.com/api"), "https://music.example.com");
        assert_eq!(trim_base(" http://nas:3000/auth/login "), "http://nas:3000");
    }

    #[test]
    fn a_pasted_qr_link_gives_the_address_and_the_code() {
        let (url, code) = parse_pairing("rustmusic://pair?url=http%3A%2F%2F192.168.1.20%3A3000&id=abc&code=ABCDEFGHJK");
        assert_eq!(url.as_deref(), Some("http://192.168.1.20:3000"));
        assert_eq!(code, "ABCDEFGHJK");
        assert_eq!(parse_pairing(" abcde-fghjk "), (None, "abcde-fghjk".to_string()));
    }

    #[test]
    fn a_restored_client_finds_the_live_session() {
        let a = Server::restore("http://nas:3000".into(), "r-test-1", Some(2), Default::default());
        a.session.tokens.lock().unwrap().access = Some(("acc".into(), Instant::now() + Duration::from_secs(600)));
        let b = Server::restore("http://nas:3000".into(), "r-test-1", Some(2), Default::default());
        assert_eq!(b.session.valid_access().as_deref(), Some("acc"));
        // Bientôt expiré : renouvelé avant.
        b.session.tokens.lock().unwrap().access = Some(("old".into(), Instant::now() + Duration::from_secs(10)));
        assert_eq!(a.session.valid_access(), None);
    }

    #[tokio::test]
    async fn envelopes_and_http_errors_read_clearly() {
        // Pas de serveur : l'erreur est classée « injoignable » (la boîte d'envoi réessaiera).
        let err = identify("http://127.0.0.1:9", &Default::default()).await.unwrap_err();
        assert!(crate::core::subsonic::client::is_unreachable(&err), "{err}");
    }

    #[test]
    fn the_device_header_always_builds() {
        assert_eq!(device_label(Some("Bureau-Jérôme
")), "RustMusic - Bureau-J_r_me");
        assert_eq!(device_label(Some("  ")), "RustMusic Desktop");
        assert_eq!(device_label(None), "RustMusic Desktop");
        for host in [Some("Bureau-Jérôme"), Some("ノート"), None] {
            let req = as_app(reqwest::Client::new().post("http://127.0.0.1/x")).header("X-Probe", device_label(host)).build();
            assert!(req.is_ok(), "{host:?}");
        }
    }
}
