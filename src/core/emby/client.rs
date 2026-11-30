//! Client Emby : session obtenue par identifiant/mot de passe (le mot de passe n'est jamais gardé).
//!
//! Emby et Jellyfin partagent leur ascendance REST, mais Emby utilise son propre en-tête
//! `X-Emby-Authorization`. Les clés d'API sont volontairement refusées : le plugin Playback
//! Reporting attribue alors les lectures à un utilisateur « unknown ». Ce client ne garde
//! donc qu'un jeton de session utilisateur, jamais de clé d'API, et n'utilise aucun
//! paramètre `?api_key=`.

use std::time::Duration;

use serde_json::{json, Value};

use crate::core::podcast::fetch::client;
use crate::core::subsonic::client::{MusicFolder, ServerInfo};

/// Un serveur joint : adresse de base, jeton de session utilisateur et utilisateur.
#[derive(Debug, Clone, PartialEq)]
pub struct Server {
    pub base: String,
    pub token: String,
    pub user_id: String,
}

/// Identité de l'appli auprès d'Emby.
fn authorization(token: Option<&str>) -> String {
    let host = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "ordinateur".into());
    let device_id = format!("{:x}", md5::compute(format!("rustmusic-{host}")));
    let mut h = format!(
        "MediaBrowser Client=\"RustMusic\", Device=\"{host}\", DeviceId=\"{device_id}\", Version=\"{}\"",
        env!("CARGO_PKG_VERSION")
    );
    if let Some(t) = token {
        h.push_str(&format!(", Token=\"{t}\""));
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

/// Réponse JSON, ou l'erreur qu'elle annonce.
async fn read(resp: Result<reqwest::Response, reqwest::Error>) -> Result<Value, String> {
    let resp = resp.map_err(|e| format!("serveur injoignable : {e}"))?;
    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED {
        return Err("identifiant, mot de passe ou jeton refusé".into());
    }
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err("élément introuvable sur le serveur".into());
    }
    if !status.is_success() {
        return Err(format!("serveur : HTTP {}", status.as_u16()));
    }
    let text = resp.text().await.map_err(|e| format!("serveur injoignable : {e}"))?;
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|_| "ce n'est pas un serveur Emby".into())
}

fn info_of(v: &Value) -> ServerInfo {
    ServerInfo {
        kind: Some("emby".into()),
        name: None,
        device_id: None,
        version: v.get("Version").and_then(Value::as_str).map(str::to_string),
        open_subsonic: false,
        extensions: Vec::new(),
    }
}

impl Server {
    /// Joint le serveur avec identifiant et mot de passe ; aucune clé d'API n'est acceptée.
    pub async fn connect(raw_url: &str, username: &str, password: Option<&str>) -> Result<(Server, ServerInfo), String> {
        let base = trim_base(raw_url);
        if base.is_empty() {
            return Err("adresse du serveur vide".into());
        }
        let candidates = if base.contains("://") { vec![base] } else { vec![format!("https://{base}"), format!("http://{base}")] };
        let mut last = String::new();
        for base in candidates {
            match Self::login(&base, username, password).await {
                Ok(found) => return Ok(found),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    async fn login(base: &str, username: &str, password: Option<&str>) -> Result<(Server, ServerInfo), String> {
        reqwest::Url::parse(base).map_err(|_| "adresse du serveur invalide".to_string())?;
        if username.trim().is_empty() {
            return Err("nom d'utilisateur requis".into());
        }
        let public = read(client().get(format!("{base}/System/Info/Public")).timeout(Duration::from_secs(10)).send().await).await?;
        if public.get("Id").is_none() {
            return Err("ce n'est pas un serveur Emby".into());
        }
        let info = info_of(&public);
        let auth = read(
            client()
                .post(format!("{base}/Users/AuthenticateByName"))
                .header("X-Emby-Authorization", authorization(None))
                .json(&json!({ "Username": username.trim(), "Pw": password.unwrap_or("") }))
                .timeout(Duration::from_secs(15))
                .send()
                .await,
        )
        .await?;
        let token = auth.get("AccessToken").and_then(Value::as_str).ok_or("le serveur n'a pas rendu de jeton")?;
        let user_id = auth.pointer("/User/Id").and_then(Value::as_str).ok_or("le serveur n'a pas rendu l'utilisateur")?;
        Ok((Server { base: base.to_string(), token: token.to_string(), user_id: user_id.to_string() }, info))
    }

    /// Valeur de l'en-tête Emby, pour les requêtes qui ne peuvent pas passer par `send`.
    pub(crate) fn auth_header(&self) -> String {
        authorization(Some(&self.token))
    }

    /// Adresse complète, **sans** jeton dans l'URL : l'authentification passe par l'en-tête.
    pub(crate) fn url(&self, path: &str, params: &[(&str, &str)]) -> Result<reqwest::Url, String> {
        reqwest::Url::parse_with_params(&format!("{}{path}", self.base), params).map_err(|e| e.to_string())
    }

    pub(crate) async fn get(&self, path: &str, params: &[(&str, &str)]) -> Result<Value, String> {
        let url = self.url(path, params)?;
        read(client().get(url).header("X-Emby-Authorization", self.auth_header()).timeout(Duration::from_secs(30)).send().await).await
    }

    pub(crate) async fn send(&self, method: reqwest::Method, path: &str, params: &[(&str, &str)], body: Option<Value>) -> Result<Value, String> {
        let url = self.url(path, params)?;
        let mut req = client().request(method, url).header("X-Emby-Authorization", self.auth_header()).timeout(Duration::from_secs(30));
        if let Some(b) = body {
            req = req.json(&b);
        }
        read(req.send().await).await
    }

    /// Vérifie la connexion et le jeton.
    pub async fn ping(&self) -> Result<ServerInfo, String> {
        Ok(info_of(&self.get("/System/Info", &[]).await?))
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
    fn trims_the_entered_address() {
        assert_eq!(trim_base(" http://nas:8096/web/ "), "http://nas:8096");
        assert_eq!(trim_base("emby.example.com/"), "emby.example.com");
    }

    #[test]
    fn identifies_the_app_with_the_emby_header() {
        let h = authorization(Some("abc"));
        assert!(h.starts_with("MediaBrowser Client=\"RustMusic\""));
        assert!(h.ends_with("Token=\"abc\""));
    }
}
