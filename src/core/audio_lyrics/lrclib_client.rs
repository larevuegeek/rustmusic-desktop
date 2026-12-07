use serde::Deserialize;

const LRCLIB_GET_URL: &str = "https://lrclib.net/api/get";
const LRCLIB_SEARCH_URL: &str = "https://lrclib.net/api/search";
const USER_AGENT: &str = concat!("RustMusic/", env!("CARGO_PKG_VERSION"), " (https://rustmusic.dev)");

/// Réponse brute renvoyée par LRCLIB.
#[derive(Debug, Deserialize, Clone)]
pub struct LrclibResponse {
    pub id: Option<i64>,
    #[serde(rename = "plainLyrics")]
    pub plain_lyrics: Option<String>,
    #[serde(rename = "syncedLyrics")]
    pub synced_lyrics: Option<String>,
    pub instrumental: Option<bool>,
    pub duration: Option<f64>,
    /// Le Lyricsfile porte des instants par mot.
    #[serde(rename = "hasWordSync", default)]
    pub has_word_sync: bool,
    /// Document Lyricsfile (YAML), présent sur chaque enregistrement.
    pub lyricsfile: Option<String>,
}

impl LrclibResponse {
    fn has_synced(&self) -> bool {
        self.synced_lyrics.as_ref().is_some_and(|s| !s.is_empty())
    }

    /// Le Lyricsfile s'il est mot à mot, sinon vide (demandé, rien de mot à mot).
    pub fn word_lyricsfile(&self) -> String {
        match &self.lyricsfile {
            Some(l) if self.has_word_sync => l.clone(),
            _ => String::new(),
        }
    }
}

/// Un enregistrement par son identifiant LRCLIB : `None` s'il n'existe plus.
pub async fn fetch_by_id(id: i64) -> Result<Option<LrclibResponse>, String> {
    let response = client()?
        .get(format!("{LRCLIB_GET_URL}/{id}"))
        .send()
        .await
        .map_err(|e| format!("LRCLIB /get/{id} failed: {e}"))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(format!("LRCLIB /get/{id} returned {}", response.status()));
    }
    response.json().await.map(Some).map_err(|e| format!("LRCLIB /get/{id} JSON parse error: {e}"))
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))
}

/// Récupère les paroles d'un morceau sur LRCLIB avec stratégie en cascade :
/// 1. /api/get strict (artist + title + album + duration) — match exact rapide
/// 2. Si /get a renvoyé un record SANS synced, /api/search pour trouver une
///    version synchronisée parmi les multiples records
/// 3. /api/search direct si /get a renvoyé 404
///
/// Retourne le meilleur match disponible (synced > plain), ou None si rien.
pub async fn fetch_lyrics(
    artist: &str,
    title: &str,
    album: Option<&str>,
    duration: u32,
) -> Result<Option<LrclibResponse>, String> {

    let client = client()?;

    // ─── 1. Tentative /api/get strict ───
    let get_result = try_get(&client, artist, title, album, duration).await?;

    // Si on a déjà du synced, on ne va pas plus loin
    if get_result.as_ref().is_some_and(LrclibResponse::has_synced) {
        return Ok(get_result);
    }

    // ─── 2. Fallback /api/search pour trouver une version avec synced ───
    let search_results = try_search(&client, artist, title).await?;

    // Cherche le meilleur match : préfère les versions avec syncedLyrics
    // et durée proche de la nôtre
    let best = pick_best(&search_results, duration);

    // Si on a trouvé une meilleure version (avec synced) → on la prend
    if let Some(found) = best.filter(LrclibResponse::has_synced) {
        return Ok(Some(found));
    }

    // Sinon on garde ce qu'on avait au /get (plain seulement)
    Ok(get_result)
}

async fn try_get(
    client: &reqwest::Client,
    artist: &str,
    title: &str,
    album: Option<&str>,
    duration: u32,
) -> Result<Option<LrclibResponse>, String> {

    let mut url = format!(
        "{}?artist_name={}&track_name={}",
        LRCLIB_GET_URL,
        urlencoding::encode(artist),
        urlencoding::encode(title),
    );

    if let Some(a) = album {
        if !a.is_empty() {
            url.push_str(&format!("&album_name={}", urlencoding::encode(a)));
        }
    }

    if duration > 0 {
        url.push_str(&format!("&duration={}", duration));
    }

    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("LRCLIB /get failed: {}", e))?;

    let status = response.status();

    if status == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(format!("LRCLIB /get returned {}", status));
    }

    let body: LrclibResponse = response
        .json()
        .await
        .map_err(|e| format!("LRCLIB /get JSON parse error: {}", e))?;

    if body.plain_lyrics.is_none() && body.synced_lyrics.is_none() {
        return Ok(None);
    }

    Ok(Some(body))
}

async fn try_search(
    client: &reqwest::Client,
    artist: &str,
    title: &str,
) -> Result<Vec<LrclibResponse>, String> {

    let url = format!(
        "{}?artist_name={}&track_name={}",
        LRCLIB_SEARCH_URL,
        urlencoding::encode(artist),
        urlencoding::encode(title),
    );

    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("LRCLIB /search failed: {}", e))?;

    if !response.status().is_success() {
        return Ok(vec![]);
    }

    let results: Vec<LrclibResponse> = response
        .json()
        .await
        .map_err(|e| format!("LRCLIB /search JSON parse error: {}", e))?;

    Ok(results)
}

/// Écart de durée en deçà duquel deux versions passent pour le même enregistrement.
const SAME_DURATION: f64 = 3.;

/// Choisit le meilleur record parmi les résultats de search.
/// Préfère :
/// 1. Ceux avec syncedLyrics non-vide
/// 2. À durée voisine (3 s), une version mot à mot
/// 3. Durée la plus proche de la nôtre
fn pick_best(results: &[LrclibResponse], target_duration: u32) -> Option<LrclibResponse> {
    let synced = results.iter().any(LrclibResponse::has_synced);
    let pool = results.iter().filter(|r| !synced || r.has_synced());
    let gap = |r: &LrclibResponse| if target_duration == 0 { 0. } else { (r.duration.unwrap_or(0.) - target_duration as f64).abs() };
    pool.min_by(|a, b| {
        let key = |r: &LrclibResponse| (gap(r) > SAME_DURATION, !r.has_word_sync);
        key(a).cmp(&key(b)).then(gap(a).total_cmp(&gap(b)))
    })
    .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: i64, duration: f64, synced: bool, words: bool) -> LrclibResponse {
        LrclibResponse {
            id: Some(id),
            plain_lyrics: Some("Un".into()),
            synced_lyrics: synced.then(|| "[00:01.00] Un".into()),
            instrumental: Some(false),
            duration: Some(duration),
            has_word_sync: words,
            lyricsfile: Some("version: '1.0'".into()),
        }
    }

    #[test]
    fn a_word_synced_version_wins_at_the_same_duration() {
        let results = [record(1, 200., true, false), record(2, 201., true, true), record(3, 200., false, false)];
        assert_eq!(pick_best(&results, 200).and_then(|r| r.id), Some(2));
    }

    #[test]
    fn the_duration_still_comes_before_word_sync() {
        let results = [record(1, 200., true, false), record(2, 260., true, true)];
        assert_eq!(pick_best(&results, 200).and_then(|r| r.id), Some(1));
        assert_eq!(pick_best(&[], 200).map(|r| r.id), None);
    }

    #[test]
    fn only_a_word_synced_record_keeps_its_lyricsfile() {
        assert_eq!(record(1, 200., true, false).word_lyricsfile(), "");
        assert_eq!(record(1, 200., true, true).word_lyricsfile(), "version: '1.0'");
    }

    #[test]
    fn the_api_fields_are_read() {
        let json = r#"{"id":7,"plainLyrics":"Un","syncedLyrics":"[00:01.00] Un","instrumental":false,"duration":200,"hasWordSync":true,"lyricsfile":"version: '1.0'"}"#;
        let r: LrclibResponse = serde_json::from_str(json).unwrap();
        assert!(r.has_word_sync);
        assert_eq!(r.word_lyricsfile(), "version: '1.0'");
        let old: LrclibResponse = serde_json::from_str(r#"{"id":7,"plainLyrics":"Un"}"#).unwrap();
        assert!(!old.has_word_sync);
    }
}
