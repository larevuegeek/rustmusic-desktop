//! Catalogue Jellyfin : morceaux d'une bibliothèque (par pages), pochettes, flux, paroles, favoris et écoutes.

use std::time::Duration;

use serde_json::{json, Value};

use super::client::{Flavor, Server};
use crate::core::podcast::fetch::client;
use crate::core::remote::RemotePlaylist;
use crate::core::subsonic::catalog::RemoteSong;
use crate::core::subsonic::lyrics::ServerLyrics;

const PAGE: usize = 500;
const FIELDS: &str = "MediaSources,Path,Genres,ProductionYear,ParentIndexNumber,IndexNumber,UserData,AlbumArtists,Artists";
/// Les durées Jellyfin sont en « ticks » de 100 ns.
pub(crate) const TICKS_PER_SECOND: f64 = 10_000_000.0;

pub(crate) fn parse_song(s: &Value) -> Option<RemoteSong> {
    let text = |k: &str| s.get(k).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
    let id = text("Id")?;
    let source = s.pointer("/MediaSources/0");
    let audio = source
        .and_then(|m| m.get("MediaStreams"))
        .and_then(Value::as_array)
        .and_then(|l| l.iter().find(|st| st.get("Type").and_then(Value::as_str) == Some("Audio")));
    let num = |v: Option<&Value>| v.and_then(Value::as_f64).filter(|n| *n > 0.0);
    let artists: Vec<&str> = s.get("Artists").and_then(Value::as_array).map(|l| l.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    // La pochette de l'album, sinon celle du morceau.
    let cover_art = if s.get("AlbumPrimaryImageTag").is_some_and(|t| !t.is_null()) {
        text("AlbumId")
    } else if s.pointer("/ImageTags/Primary").is_some() {
        Some(id.clone())
    } else {
        None
    };
    Some(RemoteSong {
        title: text("Name").unwrap_or_else(|| id.clone()),
        album_id: text("AlbumId"),
        artist: (!artists.is_empty()).then(|| artists.join("; ")),
        album: text("Album"),
        album_artist: text("AlbumArtist"),
        year: num(s.get("ProductionYear")).map(|y| y as i64),
        genre: s.get("Genres").and_then(Value::as_array).and_then(|g| g.first()).and_then(Value::as_str).map(str::to_string),
        track: num(s.get("IndexNumber")).map(|n| n as u16),
        disc: num(s.get("ParentIndexNumber")).map(|n| n as u16),
        duration: num(s.get("RunTimeTicks")).map(|t| t / TICKS_PER_SECOND),
        bit_rate: num(source.and_then(|m| m.get("Bitrate"))).map(|b| (b / 1000.0) as u32),
        bit_depth: num(audio.and_then(|a| a.get("BitDepth"))).map(|b| b as u32),
        sampling_rate: num(audio.and_then(|a| a.get("SampleRate"))).map(|r| r as u32),
        channels: num(audio.and_then(|a| a.get("Channels"))).map(|c| c as u32),
        suffix: source.and_then(|m| m.get("Container")).and_then(Value::as_str).or_else(|| s.get("Container").and_then(Value::as_str)).map(|c| c.to_ascii_lowercase()),
        size: num(source.and_then(|m| m.get("Size"))).map(|n| n as i64),
        cover_art,
        // Jellyfin n'a pas de note de 1 à 5 par utilisateur.
        user_rating: None,
        starred: s.pointer("/UserData/IsFavorite").and_then(Value::as_bool).unwrap_or(false),
        server_path: text("Path"),
        id,
    })
}

/// Paroles Jellyfin (`/Audio/{id}/Lyrics`) : lignes horodatées en ticks.
fn parse_lyrics(v: &Value) -> Option<ServerLyrics> {
    let lines = v.get("Lyrics")?.as_array()?;
    let text: Vec<&str> = lines.iter().filter_map(|l| l.get("Text").and_then(Value::as_str)).collect();
    if text.iter().all(|t| t.trim().is_empty()) {
        return None;
    }
    let synced = v.pointer("/Metadata/IsSynced").and_then(Value::as_bool).unwrap_or(false);
    if !synced {
        return Some(ServerLyrics { plain: Some(text.join("\n")), synced: None });
    }
    let lrc = lines
        .iter()
        .map(|l| {
            let ms = l.get("Start").and_then(Value::as_i64).unwrap_or(0) / 10_000;
            format!("[{:02}:{:02}.{:02}]{}", ms / 60_000, (ms / 1000) % 60, (ms % 1000) / 10, l.get("Text").and_then(Value::as_str).unwrap_or(""))
        })
        .collect::<Vec<_>>()
        .join("\n");
    Some(ServerLyrics { plain: None, synced: Some(lrc) })
}

/// Une ligne de paroles LRC commence par `[mm:ss.cc]` ; les tags `[ar:…]` / `[ti:…]` ne le sont pas.
fn is_lrc_time_line(line: &str) -> bool {
    line.starts_with('[') && line.split(']').next().and_then(|t| t.chars().nth(1)).is_some_and(|c| c.is_ascii_digit())
}

/// LRC brut tel qu'Emby le range dans `MediaStreams[].Extradata` (flux « Lyrics »).
fn parse_lrc_text(text: &str) -> Option<ServerLyrics> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        return None;
    }
    // Garde les lignes de paroles (horodatées ou non), écarte les tags [ar:]/[ti:]…
    let content: Vec<&str> = lines.iter().copied().filter(|l| !l.starts_with('[') || is_lrc_time_line(l)).collect();
    if content.iter().any(|l| is_lrc_time_line(l)) {
        Some(ServerLyrics { plain: None, synced: Some(content.join("\n")) })
    } else {
        let plain: Vec<&str> = content.iter().copied().filter(|l| !l.starts_with('[')).collect();
        (!plain.is_empty()).then(|| ServerLyrics { plain: Some(plain.join("\n")), synced: None })
    }
}

impl Server {
    /// Tous les morceaux d'une bibliothèque ; `progress` reçoit le nombre déjà listé.
    pub async fn all_songs(&self, folder_id: &str, mut progress: impl FnMut(usize)) -> Result<Vec<RemoteSong>, String> {
        let mut songs = Vec::new();
        loop {
            let start = songs.len().to_string();
            let limit = PAGE.to_string();
            let page = self
                .get(
                    &format!("/Users/{}/Items", self.user_id),
                    &[("ParentId", folder_id), ("IncludeItemTypes", "Audio"), ("Recursive", "true"), ("Fields", FIELDS), ("StartIndex", &start), ("Limit", &limit), ("SortBy", "SortName")],
                )
                .await?;
            let items = page["Items"].as_array().cloned().unwrap_or_default();
            let got = items.len();
            songs.extend(items.iter().filter_map(parse_song));
            progress(songs.len());
            let total = page["TotalRecordCount"].as_u64().unwrap_or(0) as usize;
            if got < PAGE || songs.len() >= total {
                break;
            }
        }
        Ok(songs)
    }

    /// La pochette (`size` pixels de côté au plus) ; `None` si le serveur n'en a pas.
    pub async fn cover_art(&self, id: &str, size: u32) -> Option<Vec<u8>> {
        let url = self.url(&format!("/Items/{id}/Images/Primary"), &[("maxWidth", &size.to_string()), ("quality", "90")]).ok()?;
        let resp = client().get(url).timeout(Duration::from_secs(20)).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.bytes().await.ok().map(|b| b.to_vec())
    }

    /// Adresse du flux : le fichier d'origine, ou transcodé (format, débit en kbit/s).
    pub fn stream_url(&self, song_id: &str, transcode: Option<(&str, i64)>) -> Result<reqwest::Url, String> {
        match transcode {
            None => self.url(&format!("/Audio/{song_id}/stream"), &[("static", "true")]),
            Some((format, kbps)) => {
                let bitrate = (kbps * 1000).to_string();
                self.url(&format!("/Audio/{song_id}/stream.{format}"), &[("audioCodec", format), ("audioBitRate", &bitrate), ("static", "false")])
            }
        }
    }

    /// Paroles du morceau, s'il en a (Jellyfin : `/Audio/{id}/Lyrics`).
    pub async fn lyrics(&self, song_id: &str) -> Result<Option<ServerLyrics>, String> {
        match self.get(&format!("/Audio/{song_id}/Lyrics"), &[]).await {
            Ok(v) => Ok(parse_lyrics(&v)),
            Err(e) if e.starts_with("élément introuvable") => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Paroles Emby : même intégrées au fichier, elles sont exposées dans un flux
    /// `MediaStreams` de type `Subtitle` intitulé « Lyrics », dont `Extradata` est du LRC brut.
    pub async fn lyrics_from_streams(&self, song_id: &str) -> Result<Option<ServerLyrics>, String> {
        let item = self
            .get(&format!("/Users/{}/Items/{song_id}", self.user_id), &[("Fields", "MediaStreams")])
            .await?;
        let found = item["MediaStreams"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|s| {
                s.get("Type").and_then(Value::as_str) == Some("Subtitle")
                    && s.get("Title").and_then(Value::as_str).is_some_and(|t| t.eq_ignore_ascii_case("lyrics"))
            })
            .and_then(|s| s.get("Extradata").and_then(Value::as_str))
            .and_then(parse_lrc_text);
        Ok(found)
    }

    /// Les playlists musicales de l'utilisateur, avec leurs morceaux.
    pub async fn playlists(&self) -> Result<Vec<RemotePlaylist>, String> {
        let list = self
            .get(&format!("/Users/{}/Items", self.user_id), &[("IncludeItemTypes", "Playlist"), ("Recursive", "true"), ("Fields", "Overview")])
            .await?;
        let mut out = Vec::new();
        for p in list["Items"].as_array().into_iter().flatten() {
            // Les playlists de vidéos ne nous concernent pas.
            if p.get("MediaType").and_then(Value::as_str).is_some_and(|m| !m.eq_ignore_ascii_case("Audio")) {
                continue;
            }
            let Some(id) = p.get("Id").and_then(Value::as_str) else { continue };
            let items = self.get(&format!("/Playlists/{id}/Items"), &[("UserId", &self.user_id), ("Fields", FIELDS)]).await?;
            let text = |k: &str| p.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
            out.push(RemotePlaylist {
                name: text("Name").unwrap_or_else(|| id.to_string()),
                comment: text("Overview"),
                songs: items["Items"].as_array().into_iter().flatten().filter_map(parse_song).collect(),
                id: id.to_string(),
            });
        }
        Ok(out)
    }

    /// Crée une playlist musicale vide ; rend son identifiant.
    pub async fn create_playlist(&self, name: &str) -> Result<String, String> {
        let body = json!({ "Name": name, "UserId": self.user_id, "MediaType": "Audio", "Ids": [] });
        let created = self.send(reqwest::Method::POST, "/Playlists", &[], Some(body)).await?;
        created.get("Id").and_then(Value::as_str).map(str::to_string).ok_or_else(|| "le serveur n'a pas rendu la playlist créée".into())
    }

    /// Renomme la playlist et/ou remplace tout son contenu (Jellyfin 10.9 et plus).
    pub async fn update_playlist(&self, id: &str, name: Option<&str>, song_ids: Option<&[String]>) -> Result<(), String> {
        let mut body = json!({});
        if let Some(n) = name {
            body["Name"] = json!(n);
        }
        if let Some(ids) = song_ids {
            body["Ids"] = json!(ids);
        }
        self.send(reqwest::Method::POST, &format!("/Playlists/{id}"), &[], Some(body)).await.map(|_| ())
    }

    pub async fn delete_item(&self, id: &str) -> Result<(), String> {
        self.send(reqwest::Method::DELETE, &format!("/Items/{id}"), &[], None).await.map(|_| ())
    }

    pub async fn set_favorite(&self, song_id: &str, on: bool) -> Result<(), String> {
        let method = if on { reqwest::Method::POST } else { reqwest::Method::DELETE };
        // Emby répond 400 à un POST sans corps ; `{}` suffit et passe aussi sur Jellyfin.
        let body = on.then(|| json!({}));
        self.send(method, &format!("/Users/{}/FavoriteItems/{song_id}", self.user_id), &[], body).await.map(|_| ())
    }

    /// Écoute comptée, à l'instant donné (millisecondes).
    pub async fn mark_played(&self, song_id: &str, at_ms: i64) -> Result<(), String> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if self.flavor != Flavor::Emby {
            // Jellyfin accepte ce format ; Emby le rejette : on compte l'écoute « maintenant ».
            let at = chrono::DateTime::from_timestamp_millis(at_ms).unwrap_or_else(chrono::Utc::now).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
            params.push(("datePlayed", at));
        }
        let params: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.send(reqwest::Method::POST, &format!("/Users/{}/PlayedItems/{song_id}", self.user_id), &params, Some(json!({}))).await.map(|_| ())
    }

    /// « En cours de lecture », pour les autres applis du serveur.
    ///
    /// `play_session_id` est celui que le serveur verra aussi dans les `Progress` et le
    /// `Stopped` : c'est cette clé qui permet au plugin Playback Reporting de rattacher
    /// les trois appels à une seule lecture.
    pub async fn now_playing(&self, song_id: &str, play_session_id: &str) -> Result<(), String> {
        // Emby exige un `PlaySessionId` (sinon 400 « Value cannot be null (key) »).
        let body = json!({ "ItemId": song_id, "CanSeek": true, "PlaySessionId": play_session_id, "PositionTicks": 0 });
        self.send(reqwest::Method::POST, "/Sessions/Playing", &[], Some(body)).await.map(|_| ())
    }

    /// Position envoyée pendant la lecture (toutes les quelques secondes).
    pub async fn report_progress(&self, song_id: &str, play_session_id: &str, position_ticks: i64) -> Result<(), String> {
        let body = json!({ "ItemId": song_id, "CanSeek": true, "PlaySessionId": play_session_id, "PositionTicks": position_ticks, "IsPaused": false });
        self.send(reqwest::Method::POST, "/Sessions/Playing/Progress", &[], Some(body)).await.map(|_| ())
    }

    /// Fin de lecture, avec la position réellement atteinte : c'est cette valeur que
    /// le plugin Playback Reporting utilise comme durée écoutée.
    pub async fn report_stopped(&self, song_id: &str, play_session_id: &str, position_ticks: i64) -> Result<(), String> {
        let body = json!({ "ItemId": song_id, "CanSeek": true, "PlaySessionId": play_session_id, "PositionTicks": position_ticks });
        self.send(reqwest::Method::POST, "/Sessions/Playing/Stopped", &[], Some(body)).await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_song() {
        let item = json!({
            "Id": "a79", "Name": "Bend", "Album": "You Can't Stop Da Funk", "AlbumId": "f21", "AlbumArtist": "Binaerpilot",
            "Artists": ["Binaerpilot", "Invité"], "ProductionYear": 2006, "Genres": ["Electronic"], "IndexNumber": 1,
            "RunTimeTicks": 2_675_461_220_i64, "UserData": { "IsFavorite": true }, "AlbumPrimaryImageTag": "95b", "Path": "/media/Music/bend.mp3",
            "MediaSources": [{ "Container": "flac", "Size": 6_429_605, "Bitrate": 1_011_000,
                "MediaStreams": [{ "Type": "Audio", "Codec": "flac", "BitDepth": 24, "SampleRate": 96000, "Channels": 2 }] }]
        });
        let s = parse_song(&item).unwrap();
        assert_eq!((s.id.as_str(), s.title.as_str(), s.album_id.as_deref(), s.cover_art.as_deref()), ("a79", "Bend", Some("f21"), Some("f21")));
        assert_eq!(s.artist.as_deref(), Some("Binaerpilot; Invité"));
        assert_eq!((s.track, s.disc, s.year), (Some(1), None, Some(2006)));
        assert_eq!((s.bit_rate, s.bit_depth, s.sampling_rate, s.channels), (Some(1011), Some(24), Some(96000), Some(2)));
        assert_eq!(s.suffix.as_deref(), Some("flac"));
        assert!((s.duration.unwrap() - 267.546122).abs() < 0.001);
        assert!(s.starred && s.user_rating.is_none());
    }

    #[test]
    fn synced_lyrics_become_lrc() {
        let v = json!({ "Metadata": { "IsSynced": true }, "Lyrics": [{ "Text": "Premier", "Start": 11_000_000 }, { "Text": "Second", "Start": 654_300_000 }] });
        assert_eq!(parse_lyrics(&v).unwrap().synced.as_deref(), Some("[00:01.10]Premier\n[01:05.43]Second"));
        let plain = json!({ "Metadata": { "IsSynced": false }, "Lyrics": [{ "Text": "a" }, { "Text": "b" }] });
        assert_eq!(parse_lyrics(&plain).unwrap().plain.as_deref(), Some("a\nb"));
    }

    #[tokio::test]
    #[ignore = "réseau"]
    async fn real_demo_catalog() {
        let (server, _) = Server::connect(crate::core::jellyfin::client::Flavor::Jellyfin, "demo.jellyfin.org/stable", "demo", Some(""), None).await.unwrap();
        let folder = server.music_folders().await.unwrap().remove(0);
        let songs = server.all_songs(&folder.id, |_| {}).await.unwrap();
        let s = &songs[0];
        println!("{} morceaux ; premier : {} — {:?} ({:?}, {:?} kbit/s)", songs.len(), s.title, s.artist, s.suffix, s.bit_rate);
        assert!(!songs.is_empty());
        if let Some(id) = s.cover_art.as_deref() {
            assert!(server.cover_art(id, 300).await.is_some_and(|b| b.len() > 100));
        }
        let url = server.stream_url(&s.id, None).unwrap();
        let resp = client().get(url).header("Range", "bytes=0-1023").send().await.unwrap();
        println!("flux : HTTP {} {:?}", resp.status(), resp.headers().get("content-type"));
        assert!(resp.status().is_success());
    }

    /// Serveur factice reproduisant le contrat d'écriture d'Emby 4.10 : POST sans corps → 400,
    /// `datePlayed` → 400, `Sessions/Playing` sans `PlaySessionId` → 400. `strict = false`
    /// simule Jellyfin, qui attend au contraire `datePlayed` sur `PlayedItems`.
    async fn mock_write_server(strict: bool) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        use axum::{extract::Request, http::StatusCode, Router};
        use std::sync::{Arc, Mutex};

        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        let app = Router::new().fallback(move |req: Request| {
            let log = log.clone();
            async move {
                let method = req.method().to_string();
                let uri = req.uri().to_string();
                let raw = axum::body::to_bytes(req.into_body(), 1_048_576).await.unwrap_or_default();
                let body = String::from_utf8_lossy(&raw).to_string();
                log.lock().unwrap().push(format!("{method} {uri} {body}"));

                let mut invalid = method == "POST" && body.trim().is_empty();
                if strict {
                    invalid |= uri.contains("datePlayed");
                } else if uri.contains("/PlayedItems/") && !uri.contains("datePlayed") {
                    invalid = true;
                }
                if uri.contains("/Sessions/Playing") && !body.contains("PlaySessionId") {
                    invalid = true;
                }
                if uri.contains("/Sessions/Playing/") && !body.contains("PositionTicks") {
                    invalid = true;
                }
                let status = if invalid { StatusCode::BAD_REQUEST } else { StatusCode::OK };
                (status, "{}".to_string())
            }
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        (format!("http://{addr}"), seen)
    }

    #[tokio::test]
    async fn emby_writes_satisfy_the_strict_contract() {
        let (base, seen) = mock_write_server(true).await;
        let server = Server { base, token: "tok".into(), user_id: "u1".into(), api_key: true, flavor: Flavor::Emby };

        server.set_favorite("s1", true).await.unwrap();
        server.set_favorite("s1", false).await.unwrap();
        server.mark_played("s1", 1_794_988_458_775).await.unwrap();
        let sid = "session-de-lecture";
        server.now_playing("s1", sid).await.unwrap();
        server.report_progress("s1", sid, 60 * 10_000_000).await.unwrap();
        server.report_stopped("s1", sid, 245 * 10_000_000).await.unwrap();

        let calls = seen.lock().unwrap().clone();
        assert_eq!(calls.len(), 6, "{calls:?}");
        assert!(calls[0].starts_with("POST /Users/u1/FavoriteItems/s1?") && calls[0].ends_with("{}"), "{calls:?}");
        assert!(calls[1].starts_with("DELETE /Users/u1/FavoriteItems/s1?"), "{calls:?}");
        assert!(calls[2].starts_with("POST /Users/u1/PlayedItems/s1?") && calls[2].ends_with("{}"), "{calls:?}");
        assert!(!calls[2].contains("datePlayed"), "Emby rejette datePlayed : {calls:?}");
        assert!(calls[3].starts_with("POST /Sessions/Playing?") && calls[3].contains(sid), "{calls:?}");
        assert!(calls[4].starts_with("POST /Sessions/Playing/Progress?") && calls[4].contains(sid) && calls[4].contains("600000000"), "{calls:?}");
        assert!(calls[5].starts_with("POST /Sessions/Playing/Stopped?") && calls[5].contains(sid) && calls[5].contains("2450000000"), "{calls:?}");
    }

    #[tokio::test]
    async fn jellyfin_writes_keep_their_date_played() {
        let (base, seen) = mock_write_server(false).await;
        let server = Server { base, token: "tok".into(), user_id: "u1".into(), api_key: true, flavor: Flavor::Jellyfin };

        server.mark_played("s1", 1_794_988_458_775).await.unwrap();
        server.set_favorite("s1", true).await.unwrap();

        let calls = seen.lock().unwrap().clone();
        assert_eq!(calls.len(), 2, "{calls:?}");
        assert!(calls[0].contains("datePlayed=2026-11-18T07%3A54%3A18.775Z"), "{calls:?}");
        assert!(calls[0].starts_with("POST /Users/u1/PlayedItems/s1?") && calls[0].ends_with("{}"), "{calls:?}");
        assert!(calls[1].starts_with("POST /Users/u1/FavoriteItems/s1?") && calls[1].ends_with("{}"), "{calls:?}");
    }

    #[test]
    fn emby_raw_lrc_extradata_becomes_synced_lyrics() {
        let raw = "[ar:Artiste]\n[ti:Titre]\n[00:01.00]Premier\n[00:02.50]Deuxième";
        let parsed = parse_lrc_text(raw).unwrap();
        assert_eq!(parsed.plain, None);
        assert_eq!(parsed.synced.as_deref(), Some("[00:01.00]Premier\n[00:02.50]Deuxième"));
        assert_eq!(parse_lrc_text("[ar:Artiste]\n[ti:Titre]"), None);
    }

    #[tokio::test]
    async fn emby_lyrics_come_from_media_streams() {
        use axum::{extract::Request, http::StatusCode, Router};

        let app = Router::new().fallback(|_req: Request| async move {
            (StatusCode::OK, r#"{"MediaStreams":[{"Type":"Audio","Codec":"flac"},{"Type":"Subtitle","Title":"Lyrics","Extradata":"[00:03.00]Reflet"}]}"#.to_string())
        });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let server = Server { base: format!("http://{addr}"), token: "tok".into(), user_id: "u1".into(), api_key: true, flavor: Flavor::Emby };

        let found = server.lyrics_from_streams("s1").await.unwrap().unwrap();
        assert_eq!(found.synced.as_deref(), Some("[00:03.00]Reflet"));
    }
}
