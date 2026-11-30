//! Un serveur joint (OpenSubsonic, Jellyfin, DLNA) derrière une seule interface.

use super::*;
use crate::core::dlna_client::client::Server as Dlna;
use crate::core::emby::client::Server as Emby;
use crate::core::jellyfin::client::Server as Jellyfin;
use crate::core::subsonic::client::{Auth, Server as Subsonic};

/// Un serveur joint, quelle que soit sa sorte.
#[derive(Debug, Clone)]
pub enum Backend {
    Subsonic(Subsonic),
    Jellyfin(Jellyfin),
    Emby(Emby),
    Dlna(Dlna),
}

impl Backend {
    /// Joint le serveur : mot de passe (empreinte ou jeton de session) ou clé d'API.
    pub async fn connect(kind: Kind, url: &str, username: &str, password: Option<&str>, api_key: Option<&str>) -> Result<(Backend, ServerInfo), String> {
        let api_key = api_key.map(str::trim).filter(|k| !k.is_empty());
        match kind {
            Kind::Subsonic => {
                let auth = match (api_key, password.filter(|p| !p.is_empty())) {
                    (Some(key), _) => Auth::ApiKey(key.to_string()),
                    (None, Some(pw)) if !username.trim().is_empty() => Auth::from_password(username.trim(), pw),
                    _ => return Err("identifiant et mot de passe requis".into()),
                };
                let (s, info) = Subsonic::connect(url, auth).await?;
                Ok((Backend::Subsonic(s), info))
            }
            Kind::Jellyfin => {
                if username.trim().is_empty() {
                    return Err("nom d'utilisateur requis".into());
                }
                let (s, info) = Jellyfin::connect(url, username, password, api_key).await?;
                Ok((Backend::Jellyfin(s), info))
            }
            Kind::Emby => {
                if username.trim().is_empty() || !password.is_some_and(|p| !p.is_empty()) {
                    return Err("identifiant et mot de passe requis (la clé d'API n'est pas acceptée par Emby)".into());
                }
                if api_key.is_some() {
                    return Err("la clé d'API n'est pas acceptée par Emby : connectez-vous avec votre compte".into());
                }
                let (s, info) = Emby::connect(url, username, password).await?;
                Ok((Backend::Emby(s), info))
            }
            // DLNA : ouvert au réseau local, sans identifiants.
            Kind::Dlna => {
                let (s, info) = Dlna::connect(url).await?;
                Ok((Backend::Dlna(s), info))
            }
        }
    }

    /// Le serveur enregistré, d'après ce qui a été gardé.
    pub fn restore(kind: Kind, url: String, username: String, stored: Stored) -> Result<Backend, String> {
        let missing = || "identifiants du serveur manquants".to_string();
        Ok(match kind {
            Kind::Subsonic => Backend::Subsonic(Subsonic {
                base: url,
                auth: match (stored.api_key, stored.token, stored.salt) {
                    (Some(key), _, _) => Auth::ApiKey(key),
                    (None, Some(token), Some(salt)) => Auth::Token { username, token, salt },
                    _ => return Err(missing()),
                },
            }),
            Kind::Jellyfin => {
                let user_id = stored.user_id.ok_or_else(missing)?;
                match (stored.api_key, stored.token) {
                    (Some(key), _) => Backend::Jellyfin(Jellyfin { base: url, token: key, user_id, api_key: true }),
                    (None, Some(token)) => Backend::Jellyfin(Jellyfin { base: url, token, user_id, api_key: false }),
                    _ => return Err(missing()),
                }
            }
            Kind::Emby => Backend::Emby(Emby {
                base: url,
                token: stored.token.ok_or_else(missing)?,
                user_id: stored.user_id.ok_or_else(missing)?,
            }),
            Kind::Dlna => Backend::Dlna(Dlna { location: url }),
        })
    }

    /// Ce qu'il faut garder pour le rejoindre plus tard.
    pub fn stored(&self) -> Stored {
        match self {
            Backend::Subsonic(s) => match &s.auth {
                Auth::Token { token, salt, .. } => Stored { token: Some(token.clone()), salt: Some(salt.clone()), ..Default::default() },
                Auth::ApiKey(key) => Stored { api_key: Some(key.clone()), ..Default::default() },
            },
            Backend::Jellyfin(j) => Stored {
                token: (!j.api_key).then(|| j.token.clone()),
                api_key: j.api_key.then(|| j.token.clone()),
                user_id: Some(j.user_id.clone()),
                ..Default::default()
            },
            Backend::Emby(e) => Stored {
                token: Some(e.token.clone()),
                user_id: Some(e.user_id.clone()),
                ..Default::default()
            },
            Backend::Dlna(_) => Stored::default(),
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Backend::Subsonic(_) => Kind::Subsonic,
            Backend::Jellyfin(_) => Kind::Jellyfin,
            Backend::Emby(_) => Kind::Emby,
            Backend::Dlna(_) => Kind::Dlna,
        }
    }

    pub fn base(&self) -> &str {
        match self {
            Backend::Subsonic(s) => &s.base,
            Backend::Jellyfin(j) => &j.base,
            Backend::Emby(e) => &e.base,
            Backend::Dlna(d) => &d.location,
        }
    }

    /// Le serveur tient des notes de 1 à 5 par utilisateur (Jellyfin, DLNA : non).
    pub fn has_ratings(&self) -> bool {
        matches!(self, Backend::Subsonic(_))
    }

    pub async fn ping(&self) -> Result<ServerInfo, String> {
        match self {
            Backend::Subsonic(s) => s.ping().await,
            Backend::Jellyfin(j) => j.ping().await,
            Backend::Emby(e) => e.ping().await,
            Backend::Dlna(d) => d.ping().await,
        }
    }

    pub async fn music_folders(&self) -> Result<Vec<MusicFolder>, String> {
        match self {
            Backend::Subsonic(s) => s.music_folders().await,
            Backend::Jellyfin(j) => j.music_folders().await,
            Backend::Emby(e) => e.music_folders().await,
            Backend::Dlna(d) => Ok(d.folders("0").await?.into_iter().map(|f| MusicFolder { id: f.id, name: f.name }).collect()),
        }
    }

    /// Les dossiers choisis, nommés : DLNA les prend n'importe où dans l'arborescence.
    pub async fn folders_by_id(&self, ids: &[String]) -> Result<Vec<MusicFolder>, String> {
        match self {
            Backend::Dlna(d) => {
                let mut out = Vec::new();
                for id in ids {
                    out.push(d.folder(id).await?);
                }
                Ok(out)
            }
            _ => Ok(self.music_folders().await?.into_iter().filter(|f| ids.contains(&f.id)).collect()),
        }
    }

    pub async fn all_songs(&self, folder_id: &str, progress: impl FnMut(usize)) -> Result<Vec<RemoteSong>, String> {
        match self {
            Backend::Subsonic(s) => s.all_songs(folder_id, progress).await,
            Backend::Jellyfin(j) => j.all_songs(folder_id, progress).await,
            Backend::Emby(e) => e.all_songs(folder_id, progress).await,
            Backend::Dlna(d) => d.all_songs(folder_id, progress).await,
        }
    }

    pub async fn cover_art(&self, id: &str, size: u32) -> Option<Vec<u8>> {
        match self {
            Backend::Subsonic(s) => s.cover_art(id, size).await,
            Backend::Jellyfin(j) => j.cover_art(id, size).await,
            Backend::Emby(e) => e.cover_art(id, size).await,
            Backend::Dlna(d) => d.cover_art(id).await,
        }
    }

    /// Adresse du flux : le fichier d'origine, ou transcodé (format, débit en kbit/s ; DLNA : jamais).
    pub async fn stream_url(&self, song_id: &str, transcode: Option<(&str, i64)>) -> Result<reqwest::Url, String> {
        match self {
            Backend::Subsonic(s) => {
                let bitrate = transcode.map(|(_, k)| k.to_string()).unwrap_or_default();
                let params: Vec<(&str, &str)> = match transcode {
                    Some((format, _)) => vec![("id", song_id), ("format", format), ("maxBitRate", &bitrate)],
                    None => vec![("id", song_id), ("format", "raw")],
                };
                s.url("stream", &params)
            }
            Backend::Jellyfin(j) => j.stream_url(song_id, transcode),
            Backend::Emby(e) => e.stream_url(song_id, transcode),
            Backend::Dlna(d) => d.stream_url(song_id).await,
        }
    }

    /// Paroles du morceau ; `structured` : extension OpenSubsonic `songLyrics` annoncée.
    pub async fn lyrics(&self, song_id: &str, structured: bool, artist: &str, title: &str) -> Result<Option<ServerLyrics>, String> {
        match self {
            Backend::Subsonic(s) => s.lyrics(song_id, structured, artist, title).await,
            Backend::Jellyfin(j) => j.lyrics(song_id).await,
            Backend::Emby(e) => e.lyrics(song_id).await,
            Backend::Dlna(_) => Ok(None),
        }
    }
}
