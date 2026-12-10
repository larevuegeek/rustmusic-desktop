//! En-têtes privés d'un serveur (proxy inverse, Cloudflare Access, authentification Basic) :
//! envoyés à son adresse seulement, jamais à une autre, ni en clair sur Internet.

use std::net::IpAddr;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use reqwest::header::{HeaderName, HeaderValue};
use reqwest::{Method, RequestBuilder, Url};
use serde::{Deserialize, Serialize};

use super::Kind;
use crate::helper::error::app_error::ErrorCode;

pub const MAX_HEADERS: usize = 16;
const MAX_NAME: usize = 64;
const MAX_VALUE: usize = 4096;
const MAX_HOPS: usize = 10;

/// Gérés par la connexion elle-même, ou par RustMusic auprès du serveur.
const RESERVED: [&str; 17] = [
    "host",
    "content-length",
    "content-type",
    "content-encoding",
    "transfer-encoding",
    "connection",
    "keep-alive",
    "upgrade",
    "te",
    "trailer",
    "expect",
    "range",
    "accept-encoding",
    "user-agent",
    "origin",
    "referer",
    "x-profil-id",
];
const RESERVED_PREFIXES: [&str; 5] = ["x-rustmusic-", "x-emby-", "x-mediabrowser-", "sec-", "proxy-connection"];

/// Un en-tête tel qu'enregistré (JSON de `media_servers.custom_headers`).
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HeaderEntry {
    pub name: String,
    pub value: String,
}

/// La valeur est un secret : jamais dans un journal.
impl std::fmt::Debug for HeaderEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: ***", self.name)
    }
}

impl HeaderEntry {
    pub fn new(name: &str, value: &str) -> Self {
        Self { name: name.trim().to_string(), value: value.trim().to_string() }
    }

    /// `Authorization: Basic …` pour cet identifiant et ce mot de passe.
    pub fn basic(user: &str, password: &str) -> Self {
        use base64::Engine;
        let token = base64::engine::general_purpose::STANDARD.encode(format!("{}:{password}", user.trim()));
        Self { name: "Authorization".into(), value: format!("Basic {token}") }
    }
}

/// Lit le JSON enregistré ; vide ou absent : aucun en-tête.
pub fn parse_stored(json: Option<&str>) -> Result<Vec<HeaderEntry>, ErrorCode> {
    match json.map(str::trim).filter(|j| !j.is_empty()) {
        None => Ok(Vec::new()),
        Some(j) => serde_json::from_str(j).map_err(|_| ErrorCode::ProxyHeaderValue),
    }
}

pub fn to_stored(entries: &[HeaderEntry]) -> Option<String> {
    (!entries.is_empty()).then(|| serde_json::to_string(entries).unwrap_or_default())
}

/// Caractère permis dans un nom d'en-tête (`token` de la RFC 9110).
fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c)
}

/// L'en-tête Authorization porte déjà le jeton de Jellyfin et de RustMusic Server.
fn reserved(name: &str, kind: Kind) -> bool {
    RESERVED.contains(&name)
        || RESERVED_PREFIXES.iter().any(|p| name.starts_with(p))
        || (name == "authorization" && matches!(kind, Kind::Jellyfin | Kind::RustMusic))
}

/// Nom tel que saisi, nom et valeur prêts à envoyer (valeur marquée sensible).
pub type Prepared = (String, HeaderName, HeaderValue);

/// Vérifie la liste ; l'erreur désigne la ligne fautive.
pub fn validate(entries: &[HeaderEntry], kind: Kind) -> Result<Vec<Prepared>, (usize, ErrorCode)> {
    if entries.len() > MAX_HEADERS {
        return Err((MAX_HEADERS, ErrorCode::ProxyHeadersTooMany));
    }
    if kind == Kind::Dlna && !entries.is_empty() {
        return Err((0, ErrorCode::ProxyHeaderReserved));
    }
    let mut out: Vec<Prepared> = Vec::with_capacity(entries.len());
    for (i, e) in entries.iter().enumerate() {
        let (name, value) = (e.name.trim(), e.value.trim());
        if name.is_empty() || name.len() > MAX_NAME || !name.chars().all(token_char) {
            return Err((i, ErrorCode::ProxyHeaderName));
        }
        let lower = name.to_ascii_lowercase();
        if reserved(&lower, kind) {
            return Err((i, ErrorCode::ProxyHeaderReserved));
        }
        if out.iter().any(|(n, ..)| n.eq_ignore_ascii_case(name)) {
            return Err((i, ErrorCode::ProxyHeaderDuplicate));
        }
        if value.is_empty() || value.len() > MAX_VALUE || !value.chars().all(|c| c == ' ' || c.is_ascii_graphic()) {
            return Err((i, ErrorCode::ProxyHeaderValue));
        }
        let header = HeaderName::from_bytes(lower.as_bytes()).map_err(|_| (i, ErrorCode::ProxyHeaderName))?;
        let mut v = HeaderValue::from_str(value).map_err(|_| (i, ErrorCode::ProxyHeaderValue))?;
        v.set_sensitive(true);
        out.push((name.to_string(), header, v));
    }
    Ok(out)
}

/// Schéma, hôte, port : les en-têtes ne quittent pas ce triplet.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Origin(String, String, Option<u16>);

fn origin_of(url: &Url) -> Option<Origin> {
    Some(Origin(url.scheme().to_string(), url.host_str()?.to_ascii_lowercase(), url.port_or_known_default()))
}

/// Réseau local : là seulement, un secret peut passer en HTTP sans chiffrement.
pub fn is_local(url: &Url) -> bool {
    let Some(host) = url.host_str() else { return false };
    let host = host.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            let [a, b, ..] = ip.octets();
            ip.is_private() || ip.is_loopback() || ip.is_link_local() || (a == 100 && (64..128).contains(&b))
        }
        Ok(IpAddr::V6(ip)) => {
            let first = ip.segments()[0];
            ip.is_loopback() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
        }
        Err(_) => {
            !host.contains('.') || [".local", ".lan", ".home.arpa", ".internal", ".localhost"].iter().any(|s| host.ends_with(s))
        }
    }
}

/// Les en-têtes privés d'un serveur, liés à son adresse.
#[derive(Clone, Default, PartialEq)]
pub struct ProxyHeaders {
    origin: Option<Origin>,
    list: Arc<Vec<Prepared>>,
}

/// Noms seulement : les valeurs sont des secrets.
impl std::fmt::Debug for ProxyHeaders {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProxyHeaders").field("origin", &self.origin).field("names", &self.names()).finish()
    }
}

impl ProxyHeaders {
    /// Vérifie les en-têtes et les lie à `base` ; HTTP refusé hors du réseau local.
    pub fn new(base: &str, entries: &[HeaderEntry], kind: Kind) -> Result<Self, ErrorCode> {
        if entries.is_empty() {
            return Ok(Self::default());
        }
        let url = Url::parse(base).map_err(|_| ErrorCode::BadUrl)?;
        let list = validate(entries, kind).map_err(|(_, code)| code)?;
        match url.scheme() {
            "https" => {}
            "http" if is_local(&url) => {}
            "http" => return Err(ErrorCode::ProxyHeadersNeedHttps),
            _ => return Err(ErrorCode::BadUrl),
        }
        Ok(Self { origin: Some(origin_of(&url).ok_or(ErrorCode::BadUrl)?), list: Arc::new(list) })
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn names(&self) -> Vec<&str> {
        self.list.iter().map(|(n, ..)| n.as_str()).collect()
    }

    /// Pour l'enregistrement : tels que saisis.
    pub fn entries(&self) -> Vec<HeaderEntry> {
        self.list.iter().map(|(n, _, v)| HeaderEntry { name: n.clone(), value: v.to_str().unwrap_or_default().to_string() }).collect()
    }

    fn applies_to(&self, url: &Url) -> bool {
        self.origin.is_some() && origin_of(url) == self.origin
    }

    /// Requête vers `url` : en-têtes ajoutés s'il s'agit bien du serveur, redirections vers
    /// une autre adresse refusées.
    pub fn request(&self, method: Method, url: &str) -> RequestBuilder {
        if self.is_empty() {
            return crate::core::podcast::fetch::client().request(method, url);
        }
        let mut req = strict_client().request(method, url);
        if Url::parse(url).is_ok_and(|u| self.applies_to(&u)) {
            for (_, name, value) in self.list.iter() {
                req = req.header(name.clone(), value.clone());
            }
        }
        req
    }

    pub fn get(&self, url: &str) -> RequestBuilder {
        self.request(Method::GET, url)
    }

    pub fn post(&self, url: &str) -> RequestBuilder {
        self.request(Method::POST, url)
    }
}

/// Une redirection garde l'adresse d'origine (schéma, hôte, port), sinon elle est refusée :
/// reqwest renverrait les en-têtes privés à l'autre site.
pub(super) fn hop_allowed(first: &Url, next: &Url, hops: usize) -> bool {
    hops <= MAX_HOPS && origin_of(first).is_some() && origin_of(first) == origin_of(next)
}

#[derive(Debug)]
struct RedirectRefused;

impl std::fmt::Display for RedirectRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(ErrorCode::ProxyRedirectRefused.legacy())
    }
}

impl std::error::Error for RedirectRefused {}

/// Client des serveurs à en-têtes privés : mêmes réglages que le client partagé, redirections bornées.
fn strict_client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        let policy = reqwest::redirect::Policy::custom(|attempt| {
            let allowed = attempt.previous().first().is_some_and(|first| hop_allowed(first, attempt.url(), attempt.previous().len()));
            if allowed { attempt.follow() } else { attempt.error(RedirectRefused) }
        });
        reqwest::Client::builder()
            .user_agent(concat!("RustMusic/", env!("CARGO_PKG_VERSION"), " (+https://rustmusic.dev)"))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(45))
            .redirect(policy)
            .referer(false)
            .build()
            // Jamais le client par défaut : il suivrait toutes les redirections.
            .or_else(|_| reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build())
            .expect("client HTTP")
    })
}

/// Erreur d'envoi : une redirection refusée se dit telle quelle, le reste reste « injoignable ».
pub fn send_error(e: &reqwest::Error) -> String {
    if e.is_redirect() {
        return ErrorCode::ProxyRedirectRefused.legacy().into();
    }
    format!("server unreachable: {e}")
}
