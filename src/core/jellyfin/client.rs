//! Client Jellyfin et Emby : jeton de session obtenu à la connexion (le mot de passe n'est pas
//! gardé), ou clé d'API créée dans le tableau de bord.
//!
//! Jellyfin est né d'Emby et en garde l'API : bibliothèques, flux, favoris, écoutes et
//! playlists s'y demandent de la même façon. Seul change l'en-tête qui porte l'identité de
//! l'appli et le jeton.

use crate::helper::error::app_error::ErrorCode;
use std::time::Duration;

use serde_json::{json, Value};

use crate::core::remote::proxy::{send_error, HeaderEntry, ProxyHeaders};
use crate::core::remote::Kind;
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
    /// En-têtes privés (proxy inverse) ; vides le plus souvent.
    pub proxy: ProxyHeaders,
}

/// Identité de l'appli auprès du serveur (affichée dans ses « appareils »).
fn authorization(token: Option<&str>) -> String {
    let host = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "ordinateur".into());
    authorization_for(&host, token)
}

/// L'en-tête pour ce nom d'ordinateur. L'identifiant d'appareil vient du nom brut : le serveur
/// reconnaît le même appareil qu'avant.
fn authorization_for(host: &str, token: Option<&str>) -> String {
    let device_id = format!("{:x}", md5::compute(format!("rustmusic-{host}")));
    let device = header_field(host);
    let device = if device.is_empty() { "ordinateur".into() } else { device };
    let mut h = format!(
        "MediaBrowser Client=\"RustMusic\", Device=\"{device}\", DeviceId=\"{device_id}\", Version=\"{}\"",
        env!("CARGO_PKG_VERSION")
    );
    if let Some(t) = token {
        h.push_str(&format!(", Token=\"{}\"", header_field(t)));
    }
    h
}

/// Un en-tête HTTP n'accepte que l'ASCII visible (sinon reqwest refuse de construire la
/// requête : « builder error ») ; guillemets et barres obliques inverses casseraient `Clé="valeur"`.
fn header_field(raw: &str) -> String {
    raw.trim().chars().map(|c| if (c.is_ascii_graphic() || c == ' ') && c != '"' && c != '\\' { c } else { '_' }).collect()
}

/// Adresse saisie → base : sans `/web` ni `/` final.
fn trim_base(raw: &str) -> String {
    let mut s = raw.trim().trim_end_matches('/').to_string();
    if s.to_ascii_lowercase().ends_with("/web") {
        s.truncate(s.len() - 4);
    }
    s.trim_end_matches('/').to_string()
}

/// Réponse JSON, ou l'erreur qu'elle annonce (formulée comme pour Subsonic : « server unreachable »…).
async fn read(resp: Result<reqwest::Response, reqwest::Error>) -> Result<Value, String> {
    let resp = resp.map_err(|e| send_error(&e))?;
    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED {
        return Err(ErrorCode::BadCredentials.legacy().into());
    }
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err(ErrorCode::ItemNotOnServer.legacy().into());
    }
    let text = resp.text().await.map_err(|e| format!("server unreachable: {e}"))?;
    if !status.is_success() {
        return Err(http_error(status.as_u16(), &text));
    }
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|_| ErrorCode::NotAServer.legacy().to_string())
}

/// « serveur : HTTP 500 — message du serveur », sur une ligne et sans dépasser 180 caractères.
fn http_error(code: u16, body: &str) -> String {
    let head = format!("server: HTTP {code}");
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
    pub async fn connect(flavor: Flavor, raw_url: &str, username: &str, password: Option<&str>, api_key: Option<&str>, headers: &[HeaderEntry]) -> Result<(Server, ServerInfo), String> {
        let base = trim_base(raw_url);
        if base.is_empty() {
            return Err(ErrorCode::EmptyAddress.legacy().into());
        }
        let candidates = if base.contains("://") { vec![base] } else { vec![format!("https://{base}"), format!("http://{base}")] };
        let mut last = String::new();
        let kind = if flavor == Flavor::Emby { Kind::Emby } else { Kind::Jellyfin };
        for base in candidates {
            // HTTP refusé aux en-têtes privés : l'erreur de l'essai en HTTPS reste la plus parlante.
            let proxy = match ProxyHeaders::new(&base, headers, kind) {
                Ok(p) => p,
                Err(code) => {
                    if last.is_empty() {
                        last = code.legacy().into();
                    }
                    continue;
                }
            };
            match Self::login(flavor, &base, username, password, api_key, proxy).await {
                Ok(found) => return Ok(found),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    async fn login(flavor: Flavor, base: &str, username: &str, password: Option<&str>, api_key: Option<&str>, proxy: ProxyHeaders) -> Result<(Server, ServerInfo), String> {
        reqwest::Url::parse(base).map_err(|_| ErrorCode::BadUrl.legacy().to_string())?;
        let public = read(proxy.get(&format!("{base}/System/Info/Public")).timeout(Duration::from_secs(10)).send().await).await?;
        if public.get("Id").is_none() {
            return Err(ErrorCode::NotAServer.legacy().to_string());
        }
        let info = info_of(&public, flavor);
        if let Some(key) = api_key.map(str::trim).filter(|k| !k.is_empty()) {
            // Clé d'API : l'utilisateur est retrouvé par son nom.
            let users = read(proxy.get(&format!("{base}/Users")).header(flavor.header(), authorization(Some(key))).timeout(Duration::from_secs(10)).send().await).await?;
            let user = users
                .as_array()
                .and_then(|l| l.iter().find(|u| u.get("Name").and_then(Value::as_str).is_some_and(|n| n.eq_ignore_ascii_case(username.trim()))))
                .ok_or(ErrorCode::UserNotFound.legacy())?;
            let user_id = user.get("Id").and_then(Value::as_str).ok_or("user without id")?.to_string();
            return Ok((Server { base: base.to_string(), token: key.to_string(), user_id, api_key: true, flavor, proxy }, info));
        }
        let auth = read(
            proxy
                .post(&format!("{base}/Users/AuthenticateByName"))
                .header(flavor.header(), authorization(None))
                .json(&json!({ "Username": username.trim(), "Pw": password.unwrap_or("") }))
                .timeout(Duration::from_secs(15))
                .send()
                .await,
        )
        .await?;
        let token = auth.get("AccessToken").and_then(Value::as_str).ok_or("no token in the response")?;
        let user_id = auth.pointer("/User/Id").and_then(Value::as_str).ok_or("no user in the response")?;
        Ok((Server { base: base.to_string(), token: token.to_string(), user_id: user_id.to_string(), api_key: false, flavor, proxy }, info))
    }

    /// Adresse complète, jeton en paramètre (flux, images : sans en-tête possible côté lecteur).
    pub(crate) fn url(&self, path: &str, params: &[(&str, &str)]) -> Result<reqwest::Url, String> {
        let mut all: Vec<(&str, &str)> = params.to_vec();
        all.push(("api_key", &self.token));
        reqwest::Url::parse_with_params(&format!("{}{path}", self.base), &all).map_err(|e| e.to_string())
    }

    pub(crate) async fn get(&self, path: &str, params: &[(&str, &str)]) -> Result<Value, String> {
        let url = reqwest::Url::parse_with_params(&format!("{}{path}", self.base), params).map_err(|e| e.to_string())?;
        read(self.proxy.get(url.as_str()).header(self.flavor.header(), authorization(Some(&self.token))).timeout(Duration::from_secs(30)).send().await).await
    }

    pub(crate) async fn send(&self, method: reqwest::Method, path: &str, params: &[(&str, &str)], body: Option<Value>) -> Result<Value, String> {
        let url = reqwest::Url::parse_with_params(&format!("{}{path}", self.base), params).map_err(|e| e.to_string())?;
        // Emby, derrière certains proxys, refuse un POST sans corps (HTTP 400) ; `{}` passe partout.
        let body = body.or_else(|| matches!(method, reqwest::Method::POST | reqwest::Method::PUT).then(|| json!({})));
        let mut req = self.proxy.request(method, url.as_str()).header(self.flavor.header(), authorization(Some(&self.token))).timeout(Duration::from_secs(30));
        if let Some(b) = body {
            req = req.json(&b);
        }
        read(req.send().await).await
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
        assert_eq!(http_error(400, "  "), "server: HTTP 400");
        assert_eq!(
            http_error(500, "String '2026' was not
 recognized as a valid DateTime."),
            "server: HTTP 500 — String '2026' was not recognized as a valid DateTime."
        );
        let long = http_error(500, &"x".repeat(500));
        assert_eq!(long.chars().count(), 180);
        assert!(long.ends_with('…'));
        assert!(!crate::core::subsonic::client::is_unreachable("server: HTTP 400"));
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
    fn a_non_ascii_computer_name_still_builds_the_request() {
        let h = authorization_for("RONG的笔记本", Some("abc"));
        assert!(h.contains("Device=\"RONG____\""));
        assert!(reqwest::Client::new().get("http://localhost").header("Authorization", h.as_str()).build().is_ok());
        // Même appareil pour le serveur qu'avant la correction : l'identifiant vient du nom brut.
        assert!(h.contains(&format!("DeviceId=\"{:x}\"", md5::compute("rustmusic-RONG的笔记本"))));
        assert!(authorization_for("a\"b\\c", None).contains("Device=\"a_b_c\""));
        assert!(authorization_for("  ", None).contains("Device=\"ordinateur\""));
    }

    #[tokio::test]
    #[ignore = "réseau"]
    async fn real_demo_login() {
        let (server, info) = Server::connect(Flavor::Jellyfin, "demo.jellyfin.org/stable", "demo", Some(""), None, &[]).await.unwrap();
        let folders = server.music_folders().await.unwrap();
        println!("Jellyfin {:?} ; utilisateur {} ; bibliothèques {folders:?}", info.version, server.user_id);
        assert!(!folders.is_empty());
        assert!(server.ping().await.is_ok());
    }
}
