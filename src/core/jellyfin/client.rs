//! Client Jellyfin et Emby : jeton de session obtenu à la connexion (le mot de passe n'est pas
//! gardé), ou clé d'API créée dans le tableau de bord.
//!
//! Jellyfin est né d'Emby et en garde l'API : bibliothèques, flux, favoris, écoutes et
//! playlists s'y demandent de la même façon. Seul change l'en-tête qui porte l'identité de
//! l'appli et le jeton.

use std::time::Duration;

use serde_json::{json, Value};

use crate::core::podcast::fetch::client;
use crate::core::subsonic::client::{MusicFolder, ServerInfo};

/// Jellyfin ou Emby.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Flavor {
    #[default]
    Jellyfin,
    Emby,
}

impl Flavor {
    /// En-tête d'authentification : Emby ne lit que le sien.
    fn header(self) -> &'static str {
        match self {
            Flavor::Jellyfin => "Authorization",
            Flavor::Emby => "X-Emby-Authorization",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Flavor::Jellyfin => "Jellyfin",
            Flavor::Emby => "Emby",
        }
    }
}

/// Un serveur joint : adresse de base, jeton (ou clé d'API) et utilisateur.
#[derive(Debug, Clone, PartialEq)]
pub struct Server {
    pub base: String,
    pub token: String,
    pub user_id: String,
    /// Le jeton est une clé d'API (sinon un jeton de session).
    pub api_key: bool,
    pub flavor: Flavor,
}

/// Une valeur de champ d'en-tête MediaBrowser : seuls les caractères ASCII imprimables
/// sont autorisés dans un `HeaderValue` (voir `http::header::HeaderValue::from_str`).
/// Un nom de machine non ASCII (ex. « RONG的笔记本 ») fait sinon échouer la construction
/// de la requête : reqwest renvoie alors `ErrorKind::Builder` (« builder error »).
/// Les caractères interdits sont remplacés par `_` ; on exclut aussi les guillemets et
/// la barre oblique inverse, qui casserait la syntaxe `Clé="valeur"` de l'en-tête.
fn header_value(raw: &str) -> String {
    raw.chars()
        .map(|c| if c.is_ascii() && !c.is_ascii_control() && c != '"' && c != '\\' { c } else { '_' })
        .collect()
}

/// Identité de l'appli auprès du serveur (affichée dans ses « appareils »).
fn authorization(token: Option<&str>) -> String {
    let raw_host = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "ordinateur".into());
    let host = header_value(&raw_host);
    let host = if host.trim().is_empty() { "ordinateur".to_string() } else { host };
    let device_id = format!("{:x}", md5::compute(format!("rustmusic-{raw_host}")));
    let mut h = format!(
        "MediaBrowser Client=\"RustMusic\", Device=\"{host}\", DeviceId=\"{device_id}\", Version=\"{}\"",
        env!("CARGO_PKG_VERSION")
    );
    if let Some(t) = token {
        h.push_str(&format!(", Token=\"{}\"", header_value(t)));
    }
    h
}

/// Adresse saisie → base : sans `/web` ni `/` final.
fn trim_base(raw: &str) -> String {
    let mut s = raw.trim().trim_end_matches('/').to_string();
    if s.to_ascii_lowercase().ends_with("/web") {
        s.truncate(s.len() - 4);
    }
    s.trim_end_matches('/').to_string()
}

/// Réponse JSON, ou l'erreur qu'elle annonce (formulée comme pour Subsonic : « serveur injoignable »…).
async fn read(resp: Result<reqwest::Response, reqwest::Error>, flavor: Flavor) -> Result<Value, String> {
    let resp = resp.map_err(|e| format!("serveur injoignable : {e}"))?;
    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED {
        return Err("identifiant, mot de passe ou jeton refusé".into());
    }
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err("élément introuvable sur le serveur".into());
    }
    let text = resp.text().await.map_err(|e| format!("serveur injoignable : {e}"))?;
    if !status.is_success() {
        return Err(http_error(status.as_u16(), &text));
    }
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|_| format!("ce n'est pas un serveur {}", flavor.name()))
}

/// « serveur : HTTP 500 — message du serveur », sur une ligne et sans dépasser 180 caractères.
fn http_error(code: u16, body: &str) -> String {
    let head = format!("serveur : HTTP {code}");
    let message = body.split_whitespace().collect::<Vec<_>>().join(" ");
    if message.is_empty() {
        return head;
    }
    let room = 180usize.saturating_sub(head.chars().count() + 3);
    let message = if message.chars().count() > room { format!("{}…", message.chars().take(room.saturating_sub(1)).collect::<String>()) } else { message };
    format!("{head} — {message}")
}

fn info_of(v: &Value, flavor: Flavor) -> ServerInfo {
    ServerInfo {
        kind: Some(flavor.name().to_ascii_lowercase()),
        name: None,
        device_id: None,
        version: v.get("Version").and_then(Value::as_str).map(str::to_string),
        open_subsonic: false,
        extensions: Vec::new(),
    }
}

impl Server {
    /// Joint le serveur ; `password` (jeton de session) ou `api_key` (et le nom d'utilisateur pour s'y rattacher).
    pub async fn connect(flavor: Flavor, raw_url: &str, username: &str, password: Option<&str>, api_key: Option<&str>) -> Result<(Server, ServerInfo), String> {
        let base = trim_base(raw_url);
        if base.is_empty() {
            return Err("adresse du serveur vide".into());
        }
        let candidates = if base.contains("://") { vec![base] } else { vec![format!("https://{base}"), format!("http://{base}")] };
        let mut last = String::new();
        for base in candidates {
            match Self::login(flavor, &base, username, password, api_key).await {
                Ok(found) => return Ok(found),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    async fn login(flavor: Flavor, base: &str, username: &str, password: Option<&str>, api_key: Option<&str>) -> Result<(Server, ServerInfo), String> {
        reqwest::Url::parse(base).map_err(|_| "adresse du serveur invalide".to_string())?;
        let public = read(client().get(format!("{base}/System/Info/Public")).timeout(Duration::from_secs(10)).send().await, flavor).await?;
        if public.get("Id").is_none() {
            return Err(format!("ce n'est pas un serveur {}", flavor.name()));
        }
        let info = info_of(&public, flavor);
        if let Some(key) = api_key.map(str::trim).filter(|k| !k.is_empty()) {
            // Clé d'API : l'utilisateur est retrouvé par son nom.
            let users = read(client().get(format!("{base}/Users")).header(flavor.header(), authorization(Some(key))).timeout(Duration::from_secs(10)).send().await, flavor).await?;
            let user = users
                .as_array()
                .and_then(|l| l.iter().find(|u| u.get("Name").and_then(Value::as_str).is_some_and(|n| n.eq_ignore_ascii_case(username.trim()))))
                .ok_or("utilisateur introuvable sur ce serveur")?;
            let user_id = user.get("Id").and_then(Value::as_str).ok_or("utilisateur sans identifiant")?.to_string();
            return Ok((Server { base: base.to_string(), token: key.to_string(), user_id, api_key: true, flavor }, info));
        }
        let auth = read(
            client()
                .post(format!("{base}/Users/AuthenticateByName"))
                .header(flavor.header(), authorization(None))
                .json(&json!({ "Username": username.trim(), "Pw": password.unwrap_or("") }))
                .timeout(Duration::from_secs(15))
                .send()
                .await,
            flavor,
        )
        .await?;
        let token = auth.get("AccessToken").and_then(Value::as_str).ok_or("le serveur n'a pas rendu de jeton")?;
        let user_id = auth.pointer("/User/Id").and_then(Value::as_str).ok_or("le serveur n'a pas rendu l'utilisateur")?;
        Ok((Server { base: base.to_string(), token: token.to_string(), user_id: user_id.to_string(), api_key: false, flavor }, info))
    }

    /// Adresse complète, jeton en paramètre (flux, images : sans en-tête possible côté lecteur).
    pub(crate) fn url(&self, path: &str, params: &[(&str, &str)]) -> Result<reqwest::Url, String> {
        let mut all: Vec<(&str, &str)> = params.to_vec();
        all.push(("api_key", &self.token));
        reqwest::Url::parse_with_params(&format!("{}{path}", self.base), &all).map_err(|e| e.to_string())
    }

    pub(crate) async fn get(&self, path: &str, params: &[(&str, &str)]) -> Result<Value, String> {
        let url = reqwest::Url::parse_with_params(&format!("{}{path}", self.base), params).map_err(|e| e.to_string())?;
        read(client().get(url).header(self.flavor.header(), authorization(Some(&self.token))).timeout(Duration::from_secs(30)).send().await, self.flavor).await
    }

    pub(crate) async fn send(&self, method: reqwest::Method, path: &str, params: &[(&str, &str)], body: Option<Value>) -> Result<Value, String> {
        let url = reqwest::Url::parse_with_params(&format!("{}{path}", self.base), params).map_err(|e| e.to_string())?;
        // Emby, derrière certains proxys, refuse un POST sans corps (HTTP 400) ; `{}` passe partout.
        let body = body.or_else(|| matches!(method, reqwest::Method::POST | reqwest::Method::PUT).then(|| json!({})));
        let mut req = client().request(method, url).header(self.flavor.header(), authorization(Some(&self.token))).timeout(Duration::from_secs(30));
        if let Some(b) = body {
            req = req.json(&b);
        }
        read(req.send().await, self.flavor).await
    }

    /// Vérifie la connexion et le jeton.
    pub async fn ping(&self) -> Result<ServerInfo, String> {
        Ok(info_of(&self.get("/System/Info", &[]).await?, self.flavor))
    }

    /// Les bibliothèques musicales de l'utilisateur.
    pub async fn music_folders(&self) -> Result<Vec<MusicFolder>, String> {
        let views = self.get(&format!("/Users/{}/Views", self.user_id), &[]).await?;
        Ok(views["Items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| v.get("CollectionType").and_then(Value::as_str) == Some("music"))
            .filter_map(|v| {
                Some(MusicFolder { id: v.get("Id")?.as_str()?.to_string(), name: v.get("Name").and_then(Value::as_str).unwrap_or("Musique").to_string() })
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_error_keeps_its_message() {
        assert_eq!(http_error(400, "  "), "serveur : HTTP 400");
        assert_eq!(
            http_error(500, "String '2026' was not
 recognized as a valid DateTime."),
            "serveur : HTTP 500 — String '2026' was not recognized as a valid DateTime."
        );
        let long = http_error(500, &"x".repeat(500));
        assert_eq!(long.chars().count(), 180);
        assert!(long.ends_with('…'));
        assert!(!crate::core::subsonic::client::is_unreachable("serveur : HTTP 400"));
    }

    #[test]
    fn trims_the_entered_address() {
        assert_eq!(trim_base(" http://nas:8096/web/ "), "http://nas:8096");
        assert_eq!(trim_base("jellyfin.example.com/"), "jellyfin.example.com");
    }

    #[test]
    fn each_flavor_has_its_own_header() {
        assert_eq!(Flavor::Jellyfin.header(), "Authorization");
        assert_eq!(Flavor::Emby.header(), "X-Emby-Authorization");
        assert_eq!(info_of(&json!({ "Version": "4.8" }), Flavor::Emby).kind.as_deref(), Some("emby"));
    }

    #[test]
    fn identifies_the_app() {
        let h = authorization(Some("abc"));
        assert!(h.starts_with("MediaBrowser Client=\"RustMusic\""));
        assert!(h.ends_with("Token=\"abc\""));
    }

    #[test]
    fn nonascii_host_is_sanitized_into_a_valid_header() {
        // Un nom de machine chinois (ex. celui de l'utilisateur) doit produire un
        // en-tête ASCII valide, sinon reqwest échoue avec « builder error ».
        assert_eq!(header_value("RONG的笔记本"), "RONG____");
        assert_eq!(header_value("PC\"\\truc"), "PC__truc");
        assert_eq!(header_value("ascii-PC_01"), "ascii-PC_01");
        assert_eq!(header_value("\n\t"), "__");

        let h = authorization(Some("abc"));
        assert!(h.is_ascii(), "en-tête non ASCII : {h}");
        assert!(h.ends_with("Token=\"abc\""));
    }

    #[test]
    fn nonascii_host_still_builds_a_reqwest_request() {
        // Vérification de bout en bout : avec un Device non ASCII, la requête devait
        // être rejetée par reqwest (ErrorKind::Builder) ; après sanitization elle passe.
        let safe = header_value("RONG的笔记本");
        let h = format!("MediaBrowser Client=\"RustMusic\", Device=\"{safe}\"");
        let req = reqwest::Client::new()
            .get("http://127.0.0.1:1/System/Info/Public")
            .header("X-Emby-Authorization", &h)
            .build();
        assert!(req.is_ok(), "la requête doit être construite : {req:?}");
    }

    #[tokio::test]
    #[ignore = "réseau"]
    async fn real_demo_login() {
        let (server, info) = Server::connect(Flavor::Jellyfin, "demo.jellyfin.org/stable", "demo", Some(""), None).await.unwrap();
        let folders = server.music_folders().await.unwrap();
        println!("Jellyfin {:?} ; utilisateur {} ; bibliothèques {folders:?}", info.version, server.user_id);
        assert!(!folders.is_empty());
        assert!(server.ping().await.is_ok());
    }
}
