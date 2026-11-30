//! Catalogue Emby : morceaux, pochettes, flux, paroles, favoris, écoutes et sessions de lecture.
//!
//! L'authentification passe uniquement par l'en-tête `X-Emby-Authorization` : aucune URL
//! ne contient `?api_key=`. Les paroles d'Emby sont dans `MediaStreams[].Extradata` (flux
//! `Subtitle` intitulé « Lyrics »), pas dans `/Audio/{id}/Lyrics`.

use std::time::Duration;

use serde_json::{json, Value};

use super::client::Server;
use crate::core::podcast::fetch::client;
use crate::core::remote::RemotePlaylist;
use crate::core::subsonic::catalog::RemoteSong;
use crate::core::subsonic::lyrics::ServerLyrics;

const PAGE: usize = 500;
// Ne PAS demander MediaStreams ici : sur une grosse bibliothèque (70k+ titres),
// ce champ gonfle chaque page de 500 titres et la liste met plusieurs minutes.
// Les paroles sont récupérées à la demande, titre par titre, par `lyrics()`.
const FIELDS: &str = "MediaSources,Path,Genres,ProductionYear,ParentIndexNumber,IndexNumber,UserData,AlbumArtists,Artists";
/// Les durées Emby sont en « ticks » de 100 ns.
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
        user_rating: None,
        starred: s.pointer("/UserData/IsFavorite").and_then(Value::as_bool).unwrap_or(false),
        server_path: text("Path"),
        id,
    })
}

/// LRC brut tel qu'Emby le range dans `MediaStreams[].Extradata` (flux « Lyrics »).
fn is_lrc_time_line(line: &str) -> bool {
    line.starts_with('[') && line.split(']').next().and_then(|t| t.chars().nth(1)).is_some_and(|c| c.is_ascii_digit())
}

fn parse_lrc_text(text: &str) -> Option<ServerLyrics> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        return None;
    }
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

    /// La pochette, tirée par Rust avec l'en-tête Emby (aucun jeton dans l'URL).
    pub async fn cover_art(&self, id: &str, size: u32) -> Option<Vec<u8>> {
        let url = self.url(&format!("/Items/{id}/Images/Primary"), &[("maxWidth", &size.to_string()), ("quality", "90")]).ok()?;
        let resp = client().get(url).header("X-Emby-Authorization", self.auth_header()).timeout(Duration::from_secs(20)).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.bytes().await.ok().map(|b| b.to_vec())
    }

    /// Adresse du flux : le fichier d'origine, ou transcodé. Le téléchargement ajoute l'en-tête.
    pub fn stream_url(&self, song_id: &str, transcode: Option<(&str, i64)>) -> Result<reqwest::Url, String> {
        match transcode {
            None => self.url(&format!("/Audio/{song_id}/stream"), &[("static", "true")]),
            Some((format, kbps)) => {
                let bitrate = (kbps * 1000).to_string();
                self.url(&format!("/Audio/{song_id}/stream.{format}"), &[("audioCodec", format), ("audioBitRate", &bitrate), ("static", "false")])
            }
        }
    }

    /// Paroles Emby : flux `Subtitle`/`Title=Lyrics`, dont `Extradata` est du LRC.
    pub async fn lyrics(&self, song_id: &str) -> Result<Option<ServerLyrics>, String> {
        let item = self.get(&format!("/Users/{}/Items/{song_id}", self.user_id), &[("Fields", "MediaStreams")]).await?;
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
        let list = self.get(&format!("/Users/{}/Items", self.user_id), &[("IncludeItemTypes", "Playlist"), ("Recursive", "true"), ("Fields", "Overview")]).await?;
        let mut out = Vec::new();
        for p in list["Items"].as_array().into_iter().flatten() {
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

    /// Renomme la playlist et/ou remplace tout son contenu.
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

    /// Emby répond 400 à un POST sans corps : `{}` suffit.
    pub async fn set_favorite(&self, song_id: &str, on: bool) -> Result<(), String> {
        let method = if on { reqwest::Method::POST } else { reqwest::Method::DELETE };
        let body = on.then(|| json!({}));
        self.send(method, &format!("/Users/{}/FavoriteItems/{song_id}", self.user_id), &[], body).await.map(|_| ())
    }

    /// Écoute comptée : Emby rejette `datePlayed`.
    pub async fn mark_played(&self, song_id: &str, _at_ms: i64) -> Result<(), String> {
        self.send(reqwest::Method::POST, &format!("/Users/{}/PlayedItems/{song_id}", self.user_id), &[], Some(json!({}))).await.map(|_| ())
    }

    /// « En cours de lecture », avec l'identifiant repris par Progress et Stopped.
    pub async fn now_playing(&self, song_id: &str, play_session_id: &str) -> Result<(), String> {
        let body = json!({ "ItemId": song_id, "CanSeek": true, "PlaySessionId": play_session_id, "PositionTicks": 0 });
        self.send(reqwest::Method::POST, "/Sessions/Playing", &[], Some(body)).await.map(|_| ())
    }

    pub async fn report_progress(&self, song_id: &str, play_session_id: &str, position_ticks: i64) -> Result<(), String> {
        let body = json!({ "ItemId": song_id, "CanSeek": true, "PlaySessionId": play_session_id, "PositionTicks": position_ticks, "IsPaused": false });
        self.send(reqwest::Method::POST, "/Sessions/Playing/Progress", &[], Some(body)).await.map(|_| ())
    }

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
        assert!((s.duration.unwrap() - 267.546122).abs() < 0.001);
    }

    #[test]
    fn reads_embedded_lrc_from_media_streams() {
        let lrc = "[00:01.00]Première ligne\n[00:03.50]Deuxième ligne";
        assert_eq!(parse_lrc_text(lrc).unwrap().synced.as_deref(), Some(lrc));
        assert_eq!(parse_lrc_text("Première ligne\nDeuxième ligne").unwrap().plain.as_deref(), Some("Première ligne\nDeuxième ligne"));
        assert!(parse_lrc_text("").is_none());
    }
}
