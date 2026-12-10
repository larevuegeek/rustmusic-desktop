//! Un serveur joint (OpenSubsonic, Jellyfin, DLNA, RustMusic Server) derrière une seule interface.

use crate::helper::error::app_error::ErrorCode;
use super::*;
use crate::core::dlna_client::client::Server as Dlna;
use crate::core::jellyfin::client::{Flavor, Server as Jellyfin};
use crate::core::rustmusic::client::Server as RustMusic;
use crate::core::subsonic::client::{Auth, Server as Subsonic};
use super::proxy::{HeaderEntry, ProxyHeaders};

/// Un serveur joint, quelle que soit sa sorte.
#[derive(Debug, Clone)]
pub enum Backend {
    Subsonic(Subsonic),
    Jellyfin(Jellyfin),
    Dlna(Dlna),
    RustMusic(RustMusic),
}

impl Backend {
    /// Joint le serveur : mot de passe (empreinte ou jeton de session) ou clé d'API.
    pub async fn connect(kind: Kind, url: &str, username: &str, password: Option<&str>, api_key: Option<&str>, headers: &[HeaderEntry]) -> Result<(Backend, ServerInfo), String> {
        let api_key = api_key.map(str::trim).filter(|k| !k.is_empty());
        match kind {
            Kind::Subsonic => {
                let auth = match (api_key, password.filter(|p| !p.is_empty())) {
                    (Some(key), _) => Auth::ApiKey(key.to_string()),
                    (None, Some(pw)) if !username.trim().is_empty() => Auth::from_password(username.trim(), pw),
                    _ => return Err(ErrorCode::CredentialsRequired.legacy().into()),
                };
                let (s, info) = Subsonic::connect(url, auth, headers).await?;
                Ok((Backend::Subsonic(s), info))
            }
            // Emby : même client que Jellyfin, son propre en-tête.
            Kind::Jellyfin | Kind::Emby => {
                if username.trim().is_empty() {
                    return Err(ErrorCode::UsernameRequired.legacy().into());
                }
                let flavor = if kind == Kind::Emby { Flavor::Emby } else { Flavor::Jellyfin };
                let (s, info) = Jellyfin::connect(flavor, url, username, password, api_key, headers).await?;
                Ok((Backend::Jellyfin(s), info))
            }
            // DLNA : ouvert au réseau local, sans identifiants.
            Kind::Dlna => {
                if !headers.is_empty() {
                    return Err(ErrorCode::ProxyHeaderReserved.legacy().into());
                }
                let (s, info) = Dlna::connect(url).await?;
                Ok((Backend::Dlna(s), info))
            }
            // Appairage ou connexion en plusieurs temps : `server_command::rustmusic_connect`.
            Kind::RustMusic => Err(ErrorCode::PairingRequired.legacy().into()),
        }
    }

    /// Le serveur enregistré, d'après ce qui a été gardé.
    pub fn restore(kind: Kind, url: String, username: String, stored: Stored) -> Result<Backend, String> {
        let missing = || "missing server credentials".to_string();
        // En-têtes enregistrés revérifiés : un réglage devenu invalide ne part pas tel quel.
        let proxy = ProxyHeaders::new(&url, &stored.headers, kind).map_err(|c| c.legacy().to_string())?;
        Ok(match kind {
            Kind::Subsonic => Backend::Subsonic(Subsonic {
                proxy,
                base: url,
                auth: match (stored.api_key, stored.token, stored.salt) {
                    (Some(key), _, _) => Auth::ApiKey(key),
                    (None, Some(token), Some(salt)) => Auth::Token { username, token, salt },
                    _ => return Err(missing()),
                },
            }),
            Kind::Jellyfin | Kind::Emby => {
                let user_id = stored.user_id.ok_or_else(missing)?;
                let flavor = if kind == Kind::Emby { Flavor::Emby } else { Flavor::Jellyfin };
                match (stored.api_key, stored.token) {
                    (Some(key), _) => Backend::Jellyfin(Jellyfin { base: url, token: key, user_id, api_key: true, flavor, proxy }),
                    (None, Some(token)) => Backend::Jellyfin(Jellyfin { base: url, token, user_id, api_key: false, flavor, proxy }),
                    _ => return Err(missing()),
                }
            }
            Kind::Dlna => Backend::Dlna(Dlna { location: url }),
            Kind::RustMusic => {
                let refresh = stored.token.ok_or_else(missing)?;
                Backend::RustMusic(RustMusic::restore(url, &refresh, stored.user_id.and_then(|p| p.parse().ok()), proxy))
            }
        })
    }

    /// Ce qu'il faut garder pour le rejoindre plus tard.
    pub fn stored(&self) -> Stored {
        let headers = self.proxy().map(ProxyHeaders::entries).unwrap_or_default();
        let stored = match self {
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
            Backend::Dlna(_) => Stored::default(),
            Backend::RustMusic(r) => Stored { token: Some(r.session.refresh_token()), user_id: r.profil.map(|p| p.to_string()), ..Default::default() },
        };
        Stored { headers, ..stored }
    }

    /// En-têtes privés du serveur (DLNA : aucun).
    pub fn proxy(&self) -> Option<&ProxyHeaders> {
        match self {
            Backend::Subsonic(s) => Some(&s.proxy),
            Backend::Jellyfin(j) => Some(&j.proxy),
            Backend::Dlna(_) => None,
            Backend::RustMusic(r) => Some(&r.proxy),
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Backend::Subsonic(_) => Kind::Subsonic,
            Backend::Jellyfin(j) if j.flavor == Flavor::Emby => Kind::Emby,
            Backend::Jellyfin(_) => Kind::Jellyfin,
            Backend::Dlna(_) => Kind::Dlna,
            Backend::RustMusic(_) => Kind::RustMusic,
        }
    }

    pub fn base(&self) -> &str {
        match self {
            Backend::Subsonic(s) => &s.base,
            Backend::Jellyfin(j) => &j.base,
            Backend::Dlna(d) => &d.location,
            Backend::RustMusic(r) => &r.base,
        }
    }

    /// Le serveur tient des notes de 1 à 5 par utilisateur (Jellyfin, DLNA : non).
    pub fn has_ratings(&self) -> bool {
        matches!(self, Backend::Subsonic(_) | Backend::RustMusic(_))
    }

    pub async fn ping(&self) -> Result<ServerInfo, String> {
        match self {
            Backend::Subsonic(s) => s.ping().await,
            Backend::Jellyfin(j) => j.ping().await,
            Backend::Dlna(d) => d.ping().await,
            Backend::RustMusic(r) => r.ping().await,
        }
    }

    pub async fn music_folders(&self) -> Result<Vec<MusicFolder>, String> {
        match self {
            Backend::Subsonic(s) => s.music_folders().await,
            Backend::Jellyfin(j) => j.music_folders().await,
            Backend::Dlna(d) => Ok(d.folders("0").await?.into_iter().map(|f| MusicFolder { id: f.id, name: f.name }).collect()),
            Backend::RustMusic(r) => r.music_folders().await,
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
            Backend::Dlna(d) => d.all_songs(folder_id, progress).await,
            Backend::RustMusic(r) => r.all_songs(folder_id, progress).await,
        }
    }

    /// Le serveur sait ne lister que les morceaux réenregistrés depuis une date (Jellyfin et
    /// Emby, `MinDateLastSaved`) et donner ses favoris à part.
    pub fn lists_changes_since(&self) -> bool {
        matches!(self, Backend::Jellyfin(_))
    }

    /// Les morceaux réenregistrés depuis `since` ; tout le catalogue si le serveur ne sait pas filtrer.
    pub async fn songs_since(&self, folder_id: &str, since: chrono::DateTime<chrono::Utc>, progress: impl FnMut(usize)) -> Result<Vec<RemoteSong>, String> {
        match self {
            Backend::Jellyfin(j) => j.songs_since(folder_id, since, progress).await,
            _ => self.all_songs(folder_id, progress).await,
        }
    }

    /// Les favoris d'une bibliothèque, sans lister le reste (Jellyfin et Emby seulement).
    pub async fn favorite_songs(&self, folder_id: &str) -> Result<Vec<RemoteSong>, String> {
        match self {
            Backend::Jellyfin(j) => j.favorite_songs(folder_id).await,
            _ => Err("favorites can't be listed separately on this server".into()),
        }
    }

    pub async fn cover_art(&self, id: &str, size: u32) -> Option<Vec<u8>> {
        match self {
            Backend::Subsonic(s) => s.cover_art(id, size).await,
            Backend::Jellyfin(j) => j.cover_art(id, size).await,
            Backend::Dlna(d) => d.cover_art(id).await,
            Backend::RustMusic(r) => r.cover_art(id).await,
        }
    }

    /// Requête du flux : adresse et en-têtes (RustMusic Server : session et formats décodés).
    /// `offline` : le fichier pour l'écoute hors ligne (RustMusic Server : par son cache des
    /// conversions, taille connue et reprise possible).
    /// Les en-têtes privés suivent, liés à l'adresse du serveur.
    pub async fn stream_request(&self, song_id: &str, transcode: Option<(&str, i64)>, offline: bool) -> Result<(reqwest::Url, Vec<(String, String)>, ProxyHeaders), String> {
        let proxy = self.proxy().cloned().unwrap_or_default();
        match self {
            Backend::RustMusic(r) => Ok((r.stream_url(song_id, transcode, offline)?, r.auth_headers().await?, proxy)),
            _ => Ok((self.stream_url(song_id, transcode).await?, Vec::new(), proxy)),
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
            Backend::Dlna(d) => d.stream_url(song_id).await,
            Backend::RustMusic(r) => r.stream_url(song_id, transcode, false),
        }
    }

    /// Paroles du morceau ; `structured` : extension OpenSubsonic `songLyrics` annoncée.
    pub async fn lyrics(&self, song_id: &str, structured: bool, artist: &str, title: &str) -> Result<Option<ServerLyrics>, String> {
        match self {
            Backend::Subsonic(s) => s.lyrics(song_id, structured, artist, title).await,
            Backend::Jellyfin(j) => j.lyrics(song_id).await,
            Backend::Dlna(_) => Ok(None),
            Backend::RustMusic(r) => r.lyrics(song_id).await,
        }
    }
}
