//! Catalogue de RustMusic Server : morceaux d'une bibliothèque (par pages), playlists, paroles,
//! pochettes, et ce que RustMusic renvoie (favoris, notes, écoutes, contenu des playlists).
//!
//! Un morceau est désigné par son identifiant sur le serveur ; les routes qui veulent son chemin
//! (favori, écoute, paroles) le reçoivent d'un petit cache rempli à la synchronisation, à défaut
//! de sa fiche demandée au serveur.

use crate::helper::error::app_error::ErrorCode;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use serde_json::{json, Value};

use super::client::Server;
use crate::core::remote::{RemotePlaylist, RemoteSong, ServerLyrics};

/// Morceaux demandés par page (le serveur en rend 1 000 au plus).
const PAGE: usize = 500;

/// Extensions que le lecteur lit telles quelles (voir `client::CODECS`) ; le serveur convertit
/// les autres en FLAC.
const PLAYED_AS_IS: [&str; 11] = ["mp3", "flac", "wav", "ogg", "opus", "m4a", "aac", "aiff", "aif", "dsf", "dff"];

/// Chemin sur le serveur de chaque morceau vu, par identifiant.
fn paths() -> &'static Mutex<HashMap<String, String>> {
    static PATHS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    PATHS.get_or_init(Default::default)
}

/// Une piste d'image SACD (`album.iso#sacd:stereo/3`) : jamais servie telle quelle.
fn is_image_track(path: &str) -> bool {
    path.contains("#sacd:")
}

/// Extension du fichier que RustMusic recevra : l'original s'il le lit, sinon le FLAC du serveur.
pub fn served_suffix(extension: &str, path: &str, audio_format: Option<&str>) -> String {
    let ext = extension.trim_start_matches('.').to_ascii_lowercase();
    // DSD compressé (DST) : les décodeurs DSD de RustMusic ne le lisent pas, le serveur le convertit.
    let dst = audio_format.is_some_and(|f| f.to_ascii_uppercase().contains("DST"));
    if is_image_track(path) || dst || !PLAYED_AS_IS.contains(&ext.as_str()) {
        "flac".into()
    } else {
        ext
    }
}

fn text(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn positive(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64).filter(|n| *n > 0.0)
}

/// Une ligne de morceau du serveur → morceau à indexer.
pub fn parse_track(t: &Value) -> Option<RemoteSong> {
    let id = text(t, "id")?;
    let path = text(t, "path").unwrap_or_default();
    let extension = text(t, "extension").unwrap_or_default();
    let audio_format = text(t, "audio_format");
    let bit_rate = t.get("bitrate").and_then(Value::as_i64).filter(|b| *b > 0).map(|b| if b > 10_000 { b / 1000 } else { b } as u32);
    // « 1997 », « 1997-05-12 » : l'année.
    let year = text(t, "year").and_then(|y| y.get(..4).and_then(|y| y.parse::<i64>().ok())).filter(|y| *y > 0);
    let rating = positive(t, "rating");
    Some(RemoteSong {
        title: text(t, "title").unwrap_or_else(|| text(t, "filename").unwrap_or_else(|| id.clone())),
        album_id: text(t, "album_id"),
        artist: text(t, "artist"),
        album: text(t, "album"),
        album_artist: text(t, "album_artist"),
        year,
        genre: text(t, "genre"),
        track: positive(t, "track_number").map(|n| n as u16),
        disc: positive(t, "disc_number").map(|n| n as u16),
        duration: positive(t, "duration"),
        bit_rate,
        bit_depth: positive(t, "bits_per_sample").map(|n| n as u32),
        sampling_rate: positive(t, "sample_rate").map(|n| n as u32),
        channels: positive(t, "channels").map(|n| n as u32),
        suffix: Some(served_suffix(&extension, &path, audio_format.as_deref())),
        size: t.get("file_size").or_else(|| t.get("size")).and_then(Value::as_i64).filter(|s| *s > 0),
        cover_art: text(t, "thumbnail_path"),
        user_rating: rating,
        // Rempli par `all_songs` depuis les coups de cœur du profil.
        starred: false,
        server_path: (!path.is_empty()).then_some(path),
        // Le serveur ne donne pas la date d'ajout.
        date_added: None,
        id,
    })
}

fn remember(songs: &[RemoteSong]) {
    let mut map = paths().lock().unwrap_or_else(|e| e.into_inner());
    for s in songs {
        if let Some(p) = &s.server_path {
            map.insert(s.id.clone(), p.clone());
        }
    }
}

impl Server {
    /// Tous les morceaux de la bibliothèque `folder_id`, par pages.
    pub async fn all_songs(&self, folder_id: &str, mut progress: impl FnMut(usize)) -> Result<Vec<RemoteSong>, String> {
        let mut out: Vec<RemoteSong> = Vec::new();
        let mut offset = 0usize;
        loop {
            let page = self.get(&format!("libraries/{folder_id}/tracks?offset={offset}&limit={PAGE}&sort_by=path&sort_dir=asc")).await?;
            let rows = page.get("tracks").and_then(Value::as_array).cloned().unwrap_or_default();
            let total = page.get("total").and_then(Value::as_u64).unwrap_or(0) as usize;
            let n = rows.len();
            out.extend(rows.iter().filter_map(parse_track));
            offset += n;
            progress(out.len());
            if n == 0 || offset >= total {
                break;
            }
        }
        // Les favoris du serveur sont les coups de cœur du profil (par chemin), pas un champ de la piste.
        let liked = self.liked_paths().await?;
        for song in &mut out {
            song.starred = song.server_path.as_ref().is_some_and(|p| liked.contains(p));
        }
        remember(&out);
        Ok(out)
    }

    /// Chemins des coups de cœur du profil.
    pub async fn liked_paths(&self) -> Result<HashSet<String>, String> {
        let list = self.get("playlists/liked").await?;
        Ok(list.as_array().into_iter().flatten().filter_map(|l| text(l, "path")).collect())
    }

    /// Le chemin d'un morceau sur le serveur : du cache, sinon de sa fiche (bibliothèque par
    /// bibliothèque du profil).
    pub async fn track_path(&self, track_id: &str) -> Result<String, String> {
        if let Some(p) = paths().lock().unwrap_or_else(|e| e.into_inner()).get(track_id).cloned() {
            return Ok(p);
        }
        for folder in self.music_folders().await? {
            if let Ok(detail) = self.get(&format!("libraries/{}/tracks/{}", folder.id, urlencoding::encode(track_id))).await {
                if let Some(p) = text(&detail, "path") {
                    paths().lock().unwrap_or_else(|e| e.into_inner()).insert(track_id.to_string(), p.clone());
                    return Ok(p);
                }
            }
        }
        Err(ErrorCode::ItemNotOnServer.legacy().into())
    }

    pub async fn cover_art(&self, thumbnail_path: &str) -> Option<Vec<u8>> {
        self.bytes(&format!("covers?path={}", urlencoding::encode(thumbnail_path))).await
    }

    /// Adresse d'écoute : l'original quand RustMusic le lit (formats annoncés), sinon converti
    /// en FLAC ; `aac` : AAC au débit donné (réseau lent). `offline` : le fichier par le cache
    /// des conversions du serveur (taille connue, reprise d'un téléchargement coupé).
    pub fn stream_url(&self, track_id: &str, transcode: Option<(&str, i64)>, offline: bool) -> Result<reqwest::Url, String> {
        let id = urlencoding::encode(track_id);
        let mut query = vec![("codecs", super::client::CODECS.to_string())];
        if let Some(p) = self.profil {
            query.push(("profil", p.to_string()));
        }
        if let Some((_, kbps)) = transcode {
            query.push(("format", "aac".into()));
            query.push(("bitrate", kbps.clamp(32, 320).to_string()));
        } else if offline {
            query.push(("format", "auto".into()));
        }
        let path = if offline { format!("stream/{id}/download") } else { format!("stream/{id}") };
        reqwest::Url::parse_with_params(&self.url(&path), &query).map_err(|e| e.to_string())
    }

    pub async fn lyrics(&self, track_id: &str) -> Result<Option<ServerLyrics>, String> {
        let path = self.track_path(track_id).await?;
        let found = self.get(&format!("tags/lyrics?path={}", urlencoding::encode(&path))).await?;
        if found.is_null() {
            return Ok(None);
        }
        let lyrics = ServerLyrics { plain: text(&found, "plain"), synced: text(&found, "synced") };
        Ok((lyrics.plain.is_some() || lyrics.synced.is_some()).then_some(lyrics))
    }

    /// Les playlists du profil (pas les intelligentes ni les mix, calculées par le serveur).
    pub async fn playlists(&self) -> Result<Vec<RemotePlaylist>, String> {
        let list = self.get("playlists").await?;
        let mut out = Vec::new();
        for p in list.as_array().into_iter().flatten() {
            let computed = p.get("is_smart").and_then(Value::as_bool).unwrap_or(false) || p.get("is_mix").and_then(Value::as_bool).unwrap_or(false);
            let Some(id) = p.get("id").and_then(Value::as_i64) else { continue };
            if computed {
                continue;
            }
            let rows = self.get(&format!("playlists/{id}/tracks")).await?;
            let rows = rows.get("tracks").or(Some(&rows)).and_then(Value::as_array).cloned().unwrap_or_default();
            let songs: Vec<RemoteSong> = rows.iter().filter_map(parse_track).collect();
            remember(&songs);
            out.push(RemotePlaylist { id: id.to_string(), name: text(p, "name").unwrap_or_else(|| id.to_string()), comment: text(p, "description"), songs });
        }
        Ok(out)
    }

    pub async fn create_playlist(&self, name: &str) -> Result<String, String> {
        let created = self.post("playlists", json!({ "name": name })).await?;
        created.get("id").and_then(Value::as_i64).map(|id| id.to_string()).ok_or_else(|| "no id for the created playlist".into())
    }

    /// Remplace le contenu de la playlist : ses éléments retirés, puis les morceaux dans l'ordre.
    pub async fn set_playlist_tracks(&self, playlist_id: &str, track_ids: &[String]) -> Result<(), String> {
        let items = self.get(&format!("playlists/{playlist_id}/items")).await?;
        let current: Vec<(i64, String)> = items
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|i| Some((i.get("playlist_item_id")?.as_i64()?, text(i, "library_track_id")?)))
            .collect();
        // Déjà dans cet ordre : rien à faire.
        if current.iter().map(|(_, t)| t).eq(track_ids.iter()) {
            return Ok(());
        }
        for (item, _) in current {
            self.delete(&format!("playlists/items/{item}")).await?;
        }
        for t in track_ids {
            self.post(&format!("playlists/{playlist_id}/tracks"), json!({ "track_id": t })).await?;
        }
        Ok(())
    }

    /// Nom et description ; la couleur et l'icône choisies sur le serveur sont gardées.
    pub async fn update_playlist_info(&self, playlist_id: &str, name: &str, description: Option<&str>) -> Result<(), String> {
        let current = self.get(&format!("playlists/{playlist_id}")).await?;
        let mut body = json!({ "name": name, "description": description });
        for k in ["color", "icon"] {
            if let Some(v) = current.get(k).filter(|v| v.is_string()) {
                body[k] = v.clone();
            }
        }
        self.put(&format!("playlists/{playlist_id}"), body).await.map(|_| ())
    }

    pub async fn delete_playlist(&self, playlist_id: &str) -> Result<(), String> {
        self.delete(&format!("playlists/{playlist_id}")).await.map(|_| ())
    }

    pub async fn set_favorite(&self, track_id: &str, on: bool) -> Result<(), String> {
        let path = self.track_path(track_id).await?;
        let route = if on { "playlists/liked" } else { "playlists/liked/remove" };
        self.post(route, json!({ "path": path })).await.map(|_| ())
    }

    /// Note de 0,5 à 5 ; `None` l'efface.
    pub async fn set_rating(&self, track_id: &str, rating: Option<f64>) -> Result<(), String> {
        self.put(&format!("libraries/tracks/{}/rating", urlencoding::encode(track_id)), json!({ "rating": rating })).await.map(|_| ())
    }

    /// Écoute menée au bout : compteur et date de dernière écoute du serveur.
    pub async fn mark_played(&self, track_id: &str) -> Result<(), String> {
        let path = self.track_path(track_id).await?;
        self.post("libraries/played", json!({ "path": path })).await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_rustmusic_reads_stays_as_is_the_rest_comes_as_flac() {
        assert_eq!(served_suffix("FLAC", "/m/a.flac", None), "flac");
        assert_eq!(served_suffix("dsf", "/m/a.dsf", Some("DSF")), "dsf");
        assert_eq!(served_suffix("dff", "/m/a.dff", Some("DFF (DST)")), "flac");
        assert_eq!(served_suffix("ape", "/m/a.ape", None), "flac");
        assert_eq!(served_suffix("wv", "/m/a.wv", None), "flac");
        assert_eq!(served_suffix("iso", "/m/Disc.iso#sacd:stereo/3", None), "flac");
    }

    #[test]
    fn a_server_row_becomes_an_indexable_song() {
        let row = json!({
            "id": "6f1c", "path": "/music/Daft Punk/RAM/08 Get Lucky.flac", "filename": "08 Get Lucky.flac", "extension": "flac",
            "title": "Get Lucky", "artist": "Daft Punk", "album": "Random Access Memories", "album_artist": "Daft Punk",
            "album_id": "al-1", "year": "2013-05-17", "genre": "Disco", "track_number": 8, "disc_number": 1,
            "duration": 369.6, "bitrate": 2_304_000, "bits_per_sample": 24, "sample_rate": 88200, "channels": 2,
            "file_size": 106_000_000, "thumbnail_path": "covers/al-1.jpg", "rating": 4.5, "favorite": true, "play_count": 3
        });
        let s = parse_track(&row).unwrap();
        assert_eq!((s.id.as_str(), s.title.as_str(), s.year, s.track, s.disc), ("6f1c", "Get Lucky", Some(2013), Some(8), Some(1)));
        assert_eq!((s.bit_rate, s.bit_depth, s.sampling_rate), (Some(2304), Some(24), Some(88200)));
        assert_eq!((s.suffix.as_deref(), s.cover_art.as_deref(), s.user_rating), (Some("flac"), Some("covers/al-1.jpg"), Some(4.5)));
        assert_eq!(s.server_path.as_deref(), Some("/music/Daft Punk/RAM/08 Get Lucky.flac"));
        // Sans note : `None`, pas 0.
        assert_eq!(parse_track(&json!({ "id": "x", "rating": null })).unwrap().user_rating, None);
    }

    /// Contre un vrai serveur : `RUSTMUSIC_TEST_URL`, `RUSTMUSIC_TEST_LOGIN`, `RUSTMUSIC_TEST_PASSWORD`
    /// (`cargo test --lib real_rustmusic -- --ignored --nocapture --test-threads=1` : le client HTTP
    /// partagé de l'appli ne passe pas d'un runtime de test à l'autre).
    #[tokio::test]
    #[ignore]
    async fn real_rustmusic_server() {
        use crate::core::rustmusic::client::{connect, identify, Connected, Credentials};
        let env = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} manquant"));
        let base = super::super::client::trim_base(&env("RUSTMUSIC_TEST_URL"));
        let info = identify(&base, &Default::default()).await.unwrap();
        println!("serveur {:?} ({:?})", info.name, info.device_id);
        let Connected::Ready(mut server) = connect(&base, Credentials::Password { login: env("RUSTMUSIC_TEST_LOGIN"), password: env("RUSTMUSIC_TEST_PASSWORD") }, Default::default()).await.unwrap() else {
            panic!("double authentification inattendue")
        };
        let account = server.account().await.unwrap();
        server.profil = account.profils.first().map(|p| p.id);
        println!("compte {} : {:?}", account.login, account.profils);
        let folders = server.music_folders().await.unwrap();
        assert!(!folders.is_empty());
        let songs = server.all_songs(&folders[0].id, |_| {}).await.unwrap();
        println!("{} morceaux dans « {} »", songs.len(), folders[0].name);
        let song = songs.first().expect("bibliothèque vide").clone();
        println!("premier : {} — {:?} {:?}/{:?} → {:?}", song.title, song.artist, song.bit_depth, song.sampling_rate, song.suffix);

        // Écoute : en-têtes de session, fichier audio servi.
        let url = server.stream_url(&song.id, None, false).unwrap();
        let mut req = crate::core::podcast::fetch::client().get(url.as_str()).header("Range", "bytes=0-1023");
        for (k, v) in server.auth_headers().await.unwrap() {
            req = req.header(k, v);
        }
        let resp = req.send().await.unwrap();
        println!("flux : HTTP {} {:?}", resp.status(), resp.headers().get("content-type"));
        assert!(resp.status().is_success());
        assert!(resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").starts_with("audio/"));

        if let Some(cover) = &song.cover_art {
            assert!(server.cover_art(cover).await.is_some_and(|b| b.len() > 100), "pochette");
        }
        let _ = server.lyrics(&song.id).await.unwrap();
        let playlists = server.playlists().await.unwrap();
        println!("{} playlist(s)", playlists.len());

        // Retours : favori posé puis retiré, note posée puis effacée, écoute comptée.
        server.set_favorite(&song.id, true).await.unwrap();
        server.set_favorite(&song.id, false).await.unwrap();
        server.set_rating(&song.id, Some(4.0)).await.unwrap();
        server.set_rating(&song.id, None).await.unwrap();
        server.mark_played(&song.id).await.unwrap();

        // Le jeton d'accès perdu : la session se renouvelle (le jeton tourne).
        let before = server.session.refresh_token();
        server.session.forget_access();
        server.music_folders().await.unwrap();
        assert_ne!(server.session.refresh_token(), before);
        server.logout().await;
    }

    #[test]
    fn stream_addresses_declare_what_rustmusic_decodes() {
        let s = Server::restore("http://nas:3000".into(), "r-catalog", Some(3), Default::default());
        let play = s.stream_url("t1", None, false).unwrap();
        assert_eq!(play.path(), "/api/stream/t1");
        assert!(play.query().unwrap().contains("codecs=flac%2Calac"));
        assert!(play.query().unwrap().contains("profil=3"));
        let offline = s.stream_url("t1", None, true).unwrap();
        assert_eq!(offline.path(), "/api/stream/t1/download");
        assert!(offline.query().unwrap().contains("format=auto"));
        let mobile = s.stream_url("t1", Some(("mp3", 500)), false).unwrap();
        assert!(mobile.query().unwrap().contains("format=aac") && mobile.query().unwrap().contains("bitrate=320"));
    }
}
